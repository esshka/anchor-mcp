//! What Anchor accepts as a correct result, and what it says about hidden text.
mod common;
use anchor_mcp::{ops, review};
use common::{Bed, from};
use serde_json::{Value, json};

fn edit(b: &Bed, file: &str, edit: Value) -> Result<String, String> {
    let version = b.version(file);
    b.edit(json!({"path": file, "version": version, "edits": [edit]}))
}

#[test]
fn a_newline_is_not_a_text() {
    for (file, text, at) in [
        ("p.txt", "last", "line"),
        ("p.txt", "a\nlast\n", "line"),
        ("a.rs", "fn f() { x() }\n", "f"),
    ] {
        let b = Bed::new(&[(file, text)]);
        let at = if at == "line" {
            b.at(file, 1)
        } else {
            at.into()
        };
        for empty in ["\n", "\r\n", ""] {
            for op in ["replace", "replace_body"] {
                for dry_run in [true, false] {
                    let edits = json!([{"op": op, "at": at, "text": empty}]);
                    let p = json!({"path": file, "version": b.version(file), "edits": edits, "dry_run": dry_run});
                    assert!(b.edit(p).unwrap_err().contains("`text` is empty"));
                    assert_eq!(b.text(file), text);
                }
            }
        }
        // It is an empty line for an insert.
        edit(
            &b,
            file,
            json!({"op": "insert_before", "at": at, "text": "\n"}),
        )
        .unwrap();
        assert_eq!(b.text(file), format!("\n{text}"));
    }
    // A delete can make the file empty. The version is good for the next edit.
    let b = Bed::new(&[("p.txt", "last"), ("q.txt", "1\n2\n")]);
    let (l1, l2) = (b.at("q.txt", 1), b.at("q.txt", 2));
    let all = json!([
        {"path": "p.txt", "version": b.version("p.txt"), "edits": [{"op": "delete", "at": b.at("p.txt", 1)}]},
        {"path": "q.txt", "version": b.version("q.txt"), "edits": [{"op": "delete", "at": l1}, {"op": "delete", "at": l2}]}
    ]);
    b.edit(json!({"files": all, "dry_run": true})).unwrap();
    b.edit(json!({"files": all})).unwrap();
    assert_eq!((b.text("p.txt"), b.text("q.txt")), ("".into(), "".into()));
    edit(
        &b,
        "p.txt",
        json!({"op": "insert_after", "at": "0", "text": "x"}),
    )
    .unwrap();
    assert_eq!(b.text("p.txt"), "x\n");
}

#[test]
fn a_python_block_must_have_code() {
    let verify = |b: &Bed| ops::verify(&b.ws, &from(json!({"path": "a.py"}))).unwrap();
    for (text, line) in [
        ("def f():\n    pass\n", 2),
        ("def f():\n    # note\n    pass\nx = 1\n", 3),
        (
            "class A:\n    def f(self):\n        pass\n\n    def g(self): return 1\n",
            3,
        ),
        ("if a:\n    b()\nelse:\n    c()\n", 2),
        ("if a:\n    b()\nelse:\n    c()\n", 4),
        ("try:\n    a()\nexcept E:  # note\n    pass\n", 4),
        ("def f(\n    a,\n):\n    pass\n", 4),
        (
            "match a:\n    case 1:\n        b()\n    case 2:\n        c()\n",
            3,
        ),
    ] {
        let b = Bed::new(&[("a.py", text)]);
        assert!(!verify(&b).contains("syntax error"), "{text}");
        let delete = json!({"op": "delete", "at": b.at("a.py", line)});
        let e = edit(&b, "a.py", delete.clone()).unwrap_err();
        assert!(
            e.contains("new syntax error") && e.contains("no code"),
            "{e}"
        );
        assert_eq!(b.text("a.py"), text);
        let v = b.version("a.py");
        b.edit(
            json!({"path": "a.py", "version": v, "edits": [delete], "allow_syntax_errors": true}),
        )
        .unwrap();
        assert!(verify(&b).contains("syntax error"), "{}", b.text("a.py"));
        // The file was broken before, so a different edit is possible.
        edit(
            &b,
            "a.py",
            json!({"op": "insert_after", "at": "0", "text": "import os"}),
        )
        .unwrap();
    }
    let fine = "x = {\n    'a:':\n    1,\n    'b':\n    2}\ny = x[\n1:\n]\ndef f(): return 1\nclass A: ...\nz = lambda: 0\ns = '''\nif a:\n'''\n";
    let b = Bed::new(&[("a.py", fine)]);
    assert!(!verify(&b).contains("syntax error"), "{}", verify(&b));
}

#[test]
fn a_new_error_does_not_take_the_place_of_an_old_one() {
    let text = "fn a() { let x = ; }\nfn b() {}\nfn c() {}\n";
    let b = Bed::new(&[("a.rs", text)]);
    let both =
        json!({"op": "replace", "at": b.at("a.rs", 1), "text": "fn a() {}\nfn d() { let y = ; }"});
    assert!(edit(&b, "a.rs", both).unwrap_err().contains("line 2:"));
    // One edit corrects the old error, and a different one makes a new error.
    let two = json!([
        {"op": "replace", "at": b.at("a.rs", 1), "text": "fn a() {}"},
        {"op": "replace", "at": b.at("a.rs", 3), "text": "fn c() { let y = ; }"}
    ]);
    let p = json!({"path": "a.rs", "version": b.version("a.rs"), "edits": two});
    assert!(b.edit(p).unwrap_err().contains("line 3:"));
    assert_eq!(b.text("a.rs"), text);

    // The old error moves down, or stays on a line that changes next to it.
    edit(
        &b,
        "a.rs",
        json!({"op": "insert_after", "at": "0", "text": "fn n() {}\nfn m() {}"}),
    )
    .unwrap();
    edit(
        &b,
        "a.rs",
        json!({"op": "replace_body", "at": "b", "text": "x();"}),
    )
    .unwrap();
    edit(
        &b,
        "a.rs",
        json!({"op": "substitute", "at": b.at("a.rs", 3), "find": "a", "text": "long_name"}),
    )
    .unwrap();
    assert!(
        b.text("a.rs")
            .contains("fn long_name() { let x = ; }\nfn b() {\n    x();\n}")
    );
    // The correction of an error is always possible.
    edit(
        &b,
        "a.rs",
        json!({"op": "replace", "at": b.at("a.rs", 3), "text": "fn a() {}"}),
    )
    .unwrap();
}

#[test]
fn a_renamed_file_obeys_its_new_language() {
    for (from, to, text, good) in [
        ("a.txt", "a.rs", "fn broken( {\n", "fn ok() {}"),
        ("a.js", "a.ts", "let a = <b>c</b>;\n", "let a = 1;"),
        ("a.ts", "a.tsx", "let a = <T>b;\n", "let a = b as T;"),
        ("a.ts", "a.js", "let a: T = 1;\n", "let a = 1;"),
        ("a.txt", "a.py", "def f():\n", "def f(): pass"),
    ] {
        let b = Bed::new(&[(from, text), ("other.txt", "1\n")]);
        let (v, other) = (b.version(from), b.version("other.txt"));
        let change = json!([{"op": "replace", "at": b.at(from, 1), "text": good}]);
        for dry_run in [true, false] {
            let all = json!([
                {"path": "other.txt", "version": other, "remove": true},
                {"path": from, "version": v, "rename_to": to}
            ]);
            let e = b
                .edit(json!({"files": all, "dry_run": dry_run}))
                .unwrap_err();
            assert!(e.contains("new syntax error"), "{to}: {e}");
            assert_eq!(
                (b.text(from), b.text("other.txt")),
                (text.into(), "1\n".into())
            );
        }
        b.edit(json!({"path": from, "version": v, "rename_to": "forced.x", "allow_syntax_errors": true})).unwrap();
        b.edit(json!({"path": "forced.x", "version": v, "rename_to": from, "allow_syntax_errors": true})).unwrap();
        b.edit(json!({"path": from, "version": v, "rename_to": to, "edits": change}))
            .unwrap();
        let out = ops::verify(&b.ws, &from_path(to)).unwrap();
        assert!(!out.contains("syntax error"), "{out}");
    }
    // The language is the same, so an old error does not stop the move.
    let b = Bed::new(&[("a.rs", "fn broken( {\n")]);
    b.edit(json!({"path": "a.rs", "version": b.version("a.rs"), "rename_to": "b.rs"}))
        .unwrap();
}

fn from_path(path: &str) -> ops::VerifyParams {
    from(json!({ "path": path }))
}

#[test]
fn each_line_is_below_its_own_file() {
    let b = Bed::new(&[
        ("a.txt", "ok\n"),
        ("a_longer_path.txt", "xx\nyy\n"),
        ("s.rs", "fn f() {\n    1\n}\n"),
    ]);
    for compact in [false, true] {
        for targets in [
            json!(["a.txt", "a_longer_path.txt"]),
            json!(["a.txt:1", "a_longer_path.txt:1,2", "a.txt:1"]),
            json!(["a.txt", "s.rs::f", "a_longer_path.txt:2", "s.rs:1"]),
        ] {
            for budget in 0..80 {
                let p = json!({"targets": targets, "budget": budget, "compact": compact});
                let out = ops::read(&b.ws, &from(p)).unwrap();
                let (mut file, mut rows, mut head) = ("", 0, "");
                for line in out.lines() {
                    if let Some((name, _)) =
                        line.split_once(" @").filter(|_| !line.starts_with('#'))
                    {
                        (file, head) = (name, line);
                    } else if line.starts_with('#') {
                        head = line;
                    } else if !line.starts_with("omitted") {
                        rows += 1;
                        let code = line.split_once('|').map_or(line, |(_, c)| c);
                        assert!(b.text(file).lines().any(|l| l == code), "{budget}: {out}");
                    }
                    // A header is never alone.
                    if line == head {
                        let next = out.lines().skip_while(|l| *l != line).nth(1);
                        assert!(
                            next.is_some_and(|n| !n.starts_with("omitted")),
                            "{budget}: {out}"
                        );
                    }
                }
                let all = ops::read(
                    &b.ws,
                    &from(json!({"targets": targets, "compact": compact})),
                )
                .unwrap();
                assert_eq!(
                    out == all,
                    !out.contains("omitted (budget)"),
                    "{budget}: {out}"
                );
                assert!(
                    rows > 0 || out.starts_with("omitted (budget): a.txt"),
                    "{out}"
                );
            }
        }
    }
}

#[test]
fn hidden_text_is_not_lost() {
    for letter in ["x", "é", "語"] {
        let long = format!("let a = \"{}\"; SECRET()", letter.repeat(1100));
        let text = format!("fn f() {{\n{long}\n}}\nfn g() {{}}\n");
        let b = Bed::new(&[("a.rs", &text)]);
        let v = b.version("a.rs");
        let find = json!({"pattern": "let a", "paths": ["a.rs"]});
        let shown = [
            b.read(json!(["a.rs"])),
            ops::read(&b.ws, &from(json!({"targets": ["a.rs"], "compact": true}))).unwrap(),
            review::search(&b.ws, &from(find)).unwrap(),
        ];
        for out in &shown {
            assert!(
                !out.contains("SECRET") && out.contains("bytes not shown"),
                "{out}"
            );
            assert!(out.contains("`path:line`"));
        }
        let line = b.at("a.rs", 2);
        let range = format!("{}-{}", b.at("a.rs", 1), b.at("a.rs", 3));
        for change in [
            json!({"op": "replace", "at": line, "text": "let a = 1;"}),
            json!({"op": "delete", "at": line}),
            json!({"op": "delete", "at": range}),
            json!({"op": "delete", "at": "f"}),
            json!({"op": "replace_body", "at": "f", "text": "1"}),
        ] {
            let e = edit(&b, "a.rs", change).unwrap_err();
            assert!(e.contains("line 2 has ") && e.contains("@checksum"), "{e}");
            assert_eq!(b.text("a.rs"), text);
        }
        // These edits keep the hidden text.
        for change in [
            json!({"op": "replace", "at": line, "text": format!("{long};")}),
            json!({"op": "substitute", "at": "f", "find": "a", "text": "b"}),
            json!({"op": "insert_before", "at": line, "text": "x();"}),
            json!({"op": "delete", "at": "g"}),
        ] {
            let p = json!({"path": "a.rs", "version": v, "edits": [change], "dry_run": true});
            b.edit(p).unwrap();
        }
        // A read of the line, a range, or the symbol shows all, and gives the checksum.
        for target in ["2", "1-3", ":f"] {
            let out = b.read(json!([format!("a.rs:{target}")]));
            assert!(
                out.contains("SECRET()") && !out.contains("not shown"),
                "{out}"
            );
            let head = out.lines().nth(1).unwrap();
            let at = head.strip_prefix("# ").unwrap();
            let at = at.strip_prefix("f ").unwrap_or(at);
            let sum = at.rsplit_once('@').unwrap().1;
            let at = if target == ":f" {
                format!("f@{sum}")
            } else {
                at.to_string()
            };
            let p = json!({"path": "a.rs", "version": v, "edits": [{"op": "delete", "at": at}], "dry_run": true});
            b.edit(p).unwrap();
        }
    }
    // A line that is larger than the budget.
    let b = Bed::new(&[("a.txt", &format!("1\n{}\n3\n", "x".repeat(40_000)))]);
    let out = b.read(json!(["a.txt:1-3"]));
    let need = out.split("needs `budget: ").nth(1).unwrap();
    let need: usize = need.split('`').next().unwrap().parse().unwrap();
    assert!(out.contains("a.txt:2-3"), "{out}");
    let p =
        |n: usize| ops::read(&b.ws, &from(json!({"targets": ["a.txt:2-3"], "budget": n}))).unwrap();
    // The budget has space for the list of the rest, at most 300 tokens.
    assert!(p(need).contains(&"x".repeat(40_000)) && !p(need - 301).contains("xx"));
    // A normal line needs no checksum.
    edit(&b, "a.txt", json!({"op": "delete", "at": b.at("a.txt", 1)})).unwrap();
}
