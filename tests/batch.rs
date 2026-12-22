mod common;
use common::Bed;
use serde_json::{Value, json};

const A: &str = "fn line_at() {}\n\n/// Uses line_at.\nfn b() {\n    line_at(); newline_at(); line_at_2();\n}\n";

fn file(b: &Bed, name: &str, edits: Value) -> Value {
    json!({"path": name, "version": b.version(name), "edits": edits})
}

#[test]
fn a_rename_in_many_files_is_one_call() {
    let b = Bed::new(&[
        ("a.rs", A),
        ("b.rs", "use a::line_at;\nfn c() { line_at() }\n"),
    ]);
    let word = json!([{"op": "substitute", "at": "*", "find": "line_at", "text": "row_of"}]);
    let out = b
        .edit(json!({"files": [file(&b, "a.rs", word.clone()), file(&b, "b.rs", word)]}))
        .unwrap();
    assert_eq!(
        b.text("a.rs"),
        "fn row_of() {}\n\n/// Uses row_of.\nfn b() {\n    row_of(); newline_at(); line_at_2();\n}\n"
    );
    assert_eq!(b.text("b.rs"), "use a::row_of;\nfn c() { row_of() }\n");
    let anchors = format!(
        "1 {} {} {}",
        b.at("a.rs", 1),
        b.at("a.rs", 3),
        b.at("a.rs", 5)
    );
    assert!(out.contains(&anchors) && out.contains("\nb.rs @"), "{out}");
}

#[test]
fn one_bad_file_stops_all_files() {
    let b = Bed::new(&[("a.rs", A), ("b.rs", "fn c() {}\n"), ("c.txt", "1\n")]);
    let good = file(&b, "a.rs", json!([{"op": "delete", "at": "b"}]));
    let syntax = file(
        &b,
        "b.rs",
        json!([{"op": "replace_body", "at": "c", "text": "("}]),
    );
    let stale =
        json!({"path": "c.txt", "version": "00000000", "edits": [{"op": "delete", "at": "1:aa"}]});
    let e = b.edit(json!({"files": [good, syntax, stale]})).unwrap_err();
    assert!(
        e.contains("b.rs: new syntax error") && e.contains("c.txt: edit 1"),
        "{e}"
    );
    assert_eq!(b.text("a.rs"), A);
    let twice = json!({"files": [good, file(&b, "./a.rs", json!([{"op": "delete", "at": "b"}]))]});
    assert!(b.edit(twice).unwrap_err().contains("two times"));
    assert!(b.edit(json!({"files": []})).is_err());
}

/// The second file cannot be written, so the first one gets its old content back.
#[cfg(unix)]
#[test]
fn a_write_error_restores_the_other_files() {
    use std::os::unix::fs::PermissionsExt;
    let b = Bed::new(&[("a.txt", "1\n")]);
    let locked = b.dir.path().join("locked");
    std::fs::create_dir(&locked).unwrap();
    b.write("locked/b.txt", "1\n");
    let mode = |m| std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(m)).unwrap();
    let add = json!([{"op": "insert_after", "at": "0", "text": "new"}]);
    let files = json!([
        file(&b, "a.txt", add.clone()),
        file(&b, "locked/b.txt", add)
    ]);
    mode(0o555);
    let is_root = std::fs::write(locked.join("probe"), "").is_ok();
    let result = b.edit(json!({ "files": files }));
    mode(0o755);
    if !is_root {
        assert!(result.unwrap_err().contains("nothing written"));
        assert_eq!(b.text("a.txt"), "1\n");
    }
}

#[test]
fn substitute_stays_in_its_place() {
    let b = Bed::new(&[("a.rs", A), ("w.txt", "x = 1;\r\ny = 1;\r\nx = 1;\r\n")]);
    b.edit(file(
        &b,
        "a.rs",
        json!([
        {"op": "substitute", "at": "b", "find": "line_at();", "text": "go();\n    stop();"},
        {"op": "insert_before", "at": "b", "text": "// new\n"}]),
    ))
    .unwrap();
    assert_eq!(
        b.text("a.rs"),
        "fn line_at() {}\n\n// new\n/// Uses line_at.\nfn b() {\n    go();\n    stop(); newline_at(); line_at_2();\n}\n"
    );

    let (l1, l2) = (b.at("w.txt", 1), b.at("w.txt", 2));
    b.edit(file(
        &b,
        "w.txt",
        json!([{"op": "substitute", "at": format!("{l1}-{l2}"), "find": "1;\ny", "text": "2;\nz"}]),
    ))
    .unwrap();
    assert_eq!(b.text("w.txt"), "x = 2;\r\nz = 1;\r\nx = 1;\r\n");

    // The line moved. The place is found again, and the words in it change.
    let v = b.version("w.txt");
    let l2 = b.at("w.txt", 2);
    b.write("w.txt", "0\r\nx = 2;\r\nz = 1;\r\nx = 1;\r\n");
    b.edit(json!({"path": "w.txt", "version": v, "edits": [{"op": "substitute", "at": l2, "find": "1", "text": ""}]}))
        .unwrap();
    assert_eq!(b.text("w.txt"), "0\r\nx = 2;\r\nz = ;\r\nx = 1;\r\n");
}

#[test]
fn bad_substitutes_are_rejected() {
    let b = Bed::new(&[("a.rs", A), ("e.txt", "x\n")]);
    let v = b.version("a.rs");
    for (edit, want) in [
        (
            json!({"op": "substitute", "at": "b", "find": "line", "text": "x"}),
            "whole word",
        ),
        (
            json!({"op": "substitute", "at": "b", "text": "x"}),
            "needs `find`",
        ),
        (
            json!({"op": "substitute", "at": "b", "find": "b"}),
            "needs `text`",
        ),
        (json!({"op": "delete", "at": "*"}), "`substitute` only"),
        (
            json!({"op": "replace", "at": "b", "find": "b", "text": "x"}),
            "`substitute` only",
        ),
    ] {
        let e = b
            .edit(json!({"path": "a.rs", "version": v, "edits": [edit]}))
            .unwrap_err();
        assert!(e.contains(want), "{e}");
    }
    // A full file has no context to find it again, so an old version is not sufficient.
    b.write("a.rs", &format!("// x\n{A}"));
    let all = json!({"path": "a.rs", "version": v, "edits": [{"op": "substitute", "at": "*", "find": "b", "text": "x"}]});
    assert!(b.edit(all).unwrap_err().contains("current `version`"));
    let overlap = json!([{"op": "substitute", "at": "*", "find": "x", "text": "y"}, {"op": "replace", "at": b.at("e.txt", 1), "text": "z"}]);
    assert!(
        b.edit(file(&b, "e.txt", overlap))
            .unwrap_err()
            .contains("overlap")
    );
    b.edit(file(
        &b,
        "e.txt",
        json!([{"op": "substitute", "at": "*", "find": "x\n", "text": ""}]),
    ))
    .unwrap_err();
}

#[test]
fn substitute_knows_the_names_of_each_language() {
    for (file, before, find, after) in [
        (
            "a.js",
            "let foo = 1, $foo = 2, foo$bar = 3, foo_ = 4, foo1 = 5;\n",
            "foo",
            "let next = 1, $foo = 2, foo$bar = 3, foo_ = 4, foo1 = 5;\n",
        ),
        (
            "a.ts",
            "class A { #foo = 1; foo = 2; f() { return `${foo}` + this.#foo; } }\n",
            "foo",
            "class A { #foo = 1; next = 2; f() { return `${next}` + this.#foo; } }\n",
        ),
        // A combining mark, and a joiner.
        (
            "b.js",
            "let foo = 1, foo\u{301} = 2, foo\u{200d}a = 3;\n",
            "foo",
            "let next = 1, foo\u{301} = 2, foo\u{200d}a = 3;\n",
        ),
        (
            "c.js",
            "$foo = a$foo + $foo;\n",
            "$foo",
            "next = a$foo + next;\n",
        ),
        (
            "a.py",
            "foo = 1\nfoo\u{301} = 2\n",
            "foo",
            "next = 1\nfoo\u{301} = 2\n",
        ),
        (
            "a.rb",
            "save; save!; save?; @save = 1; @@save = 2; $save = 3; save!=1; x.save\n",
            "save",
            "next; save!; save?; @save = 1; @@save = 2; $save = 3; next!=1; x.next\n",
        ),
        (
            "b.rb",
            "save; save!; @save\n",
            "save!",
            "save; next; @save\n",
        ),
        ("c.rb", "@save; @@save\n", "@save", "next; @@save\n"),
        // Text and other languages: `$` is not a part of a name.
        ("a.txt", "$foo foo! x.foo\n", "foo", "$next next! x.next\n"),
    ] {
        // The full file, a line.
        for whole in [true, false] {
            let b = Bed::new(&[(file, before)]);
            let at = if whole { "*".into() } else { b.at(file, 1) };
            let edit = json!({"op": "substitute", "at": at, "find": find, "text": "next"});
            b.edit(json!({"path": file, "version": b.version(file), "edits": [edit], "allow_syntax_errors": true}))
                .unwrap();
            assert_eq!(b.text(file), after);
        }
    }
}
