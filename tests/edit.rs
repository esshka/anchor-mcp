mod common;
use common::Bed;
use serde_json::json;

const RS: &str = "use std::fmt;\n\nstruct User;\n\nimpl User {\n    /// Doc.\n    #[inline]\n    fn ok(&self) -> bool {\n        self.active\n    }\n\n    fn id(&self) -> u32 { 1 }\n}\n";

#[test]
fn line_edits_in_one_batch() {
    let b = Bed::new(&[("a.txt", "1\n2\n3\n4\n5\n")]);
    let v = b.version("a.txt");
    let (l1, l2, l3, l5) = (
        b.at("a.txt", 1),
        b.at("a.txt", 2),
        b.at("a.txt", 3),
        b.at("a.txt", 5),
    );
    let out = b
        .edit(json!({"path": "a.txt", "version": v, "edits": [
            {"op": "insert_after", "at": l5, "text": "end"},
            {"op": "replace", "at": format!("{l2}-{l3}"), "text": "two\nthree\nmore\n"},
            {"op": "insert_before", "at": l1, "text": "zero"},
        ]}))
        .unwrap();
    assert_eq!(b.text("a.txt"), "zero\n1\ntwo\nthree\nmore\n4\n5\nend\n");
    let rows: Vec<_> = out.lines().skip(1).collect();
    assert_eq!(rows[0], format!("1 {}", b.at("a.txt", 8)));
    assert_eq!(
        rows[1],
        format!("2 {}-{}", b.at("a.txt", 3), b.at("a.txt", 5))
    );
    assert_eq!(rows[2], format!("3 {}", b.at("a.txt", 1)));
}

#[test]
fn one_bad_edit_rejects_all() {
    let b = Bed::new(&[("a.txt", "1\n2\n3\n")]);
    let v = b.version("a.txt");
    let l1 = b.at("a.txt", 1);
    let e = b
        .edit(json!({"path": "a.txt", "version": v, "edits": [
            {"op": "delete", "at": l1}, {"op": "delete", "at": "3:zz"}]}))
        .unwrap_err();
    assert!(
        e.contains("REJECTED") && e.contains("edit 2") && e.contains("3:"),
        "{e}"
    );
    let twice = json!({"path": "a.txt", "version": v, "edits": [
        {"op": "delete", "at": l1}, {"op": "replace", "at": l1, "text": "x"}]});
    assert!(b.edit(twice).unwrap_err().contains("overlap"));
    assert_eq!(b.text("a.txt"), "1\n2\n3\n");
}

#[test]
fn a_tag_without_a_version_is_not_a_proof() {
    let b = Bed::new(&[("a.txt", "1\n2\n")]);
    let l1 = b.at("a.txt", 1);
    let e = b.edit(json!({"path": "a.txt", "edits": [{"op": "delete", "at": l1}]}));
    assert!(e.unwrap_err().contains("needs a known `version`"));
}

#[test]
fn keeps_line_endings_and_the_missing_last_newline() {
    let b = Bed::new(&[
        ("a.txt", "\u{feff}1\r\n2\r\n3"),
        ("e.txt", ""),
        ("b.txt", "x\n\ny\n"),
    ]);
    let v = b.version("a.txt");
    let (l1, l3) = (b.at("a.txt", 1), b.at("a.txt", 3));
    b.edit(json!({"path": "a.txt", "version": v, "edits": [
        {"op": "replace", "at": l1, "text": "one\nuno"},
        {"op": "insert_after", "at": l3, "text": "4"}]}))
        .unwrap();
    assert_eq!(b.text("a.txt"), "\u{feff}one\r\nuno\r\n2\r\n3\r\n4");

    let v = b.version("e.txt");
    b.edit(json!({"path": "e.txt", "version": v, "edits": [
        {"op": "insert_after", "at": "0", "text": "first"}]}))
        .unwrap();
    assert_eq!(b.text("e.txt"), "first\n");

    let v = b.version("b.txt");
    let l2 = b.at("b.txt", 2);
    b.edit(json!({"path": "b.txt", "version": v, "edits": [
        {"op": "replace", "at": l2, "text": "mid"},
        {"op": "insert_before", "at": l2, "text": "up"}]}))
        .unwrap();
    assert_eq!(b.text("b.txt"), "x\nup\nmid\ny\n");
}

#[test]
fn symbol_edits() {
    let b = Bed::new(&[("a.rs", RS)]);
    let shown = b.read(json!(["a.rs::User::ok"]));
    assert!(shown.contains("/// Doc.") && shown.contains("#[inline]"));
    let v = b.version("a.rs");
    b.edit(json!({"path": "a.rs", "version": v, "edits": [
        {"op": "replace_body", "at": "User::ok", "text": "let a = 1;\nif a > 0 {\n    return true;\n}\nself.active"},
        {"op": "replace_body", "at": "User::id", "text": "2"},
        {"op": "insert_before", "at": "User::ok", "text": "    fn new() -> Self { User }\n\n"}]}))
        .unwrap();
    let want = "impl User {\n    fn new() -> Self { User }\n\n    /// Doc.\n    #[inline]\n    fn ok(&self) -> bool {\n        let a = 1;\n        if a > 0 {\n            return true;\n        }\n        self.active\n    }\n\n    fn id(&self) -> u32 {\n        2\n    }\n}\n";
    assert!(b.text("a.rs").ends_with(want), "{}", b.text("a.rs"));
}

#[test]
fn symbol_checksum_is_a_proof() {
    let b = Bed::new(&[("a.rs", RS)]);
    let shown = b.read(json!(["a.rs::ok"]));
    let sum = &shown.lines().nth(1).unwrap().rsplit_once('@').unwrap().1;
    b.write("a.rs", &format!("// new\n{RS}"));
    b.edit(json!({"path": "a.rs", "edits": [{"op": "delete", "at": format!("User::ok@{sum}")}]}))
        .unwrap();
    assert!(!b.text("a.rs").contains("fn ok"));
    let e = b.edit(json!({"path": "a.rs", "edits": [{"op": "delete", "at": "User::id@00000000"}]}));
    assert!(e.unwrap_err().contains("changed"));
}

#[test]
fn python_and_typescript_bodies() {
    let py = "class A:\n    @staticmethod\n    def f(x):  # why\n        # note\n\n        # more\n        return x\n\n    def g(self): return 1\n";
    let ts = "export const add = (a: number) => {\n  return a;\n};\n\nexport class B {\n  run(): void {}\n}\n";
    let b = Bed::new(&[("a.py", py), ("a.ts", ts)]);
    let v = b.version("a.py");
    b.edit(json!({"path": "a.py", "version": v, "edits": [
        {"op": "replace_body", "at": "A.f", "text": "if x:\n    return 2\nreturn 3"},
        {"op": "replace_body", "at": "A.g", "text": "return 4"}]}))
        .unwrap();
    assert_eq!(
        b.text("a.py"),
        "class A:\n    @staticmethod\n    def f(x):  # why\n        if x:\n            return 2\n        return 3\n\n    def g(self):\n        return 4\n"
    );
    let v = b.version("a.ts");
    b.edit(json!({"path": "a.ts", "version": v, "edits": [
        {"op": "replace_body", "at": "add", "text": "return a + 1;"},
        {"op": "replace_body", "at": "B.run", "text": "go();"}]}))
        .unwrap();
    assert_eq!(
        b.text("a.ts"),
        "export const add = (a: number) => {\n  return a + 1;\n};\n\nexport class B {\n  run(): void {\n    go();\n  }\n}\n"
    );
}

#[test]
fn syntax_check() {
    let b = Bed::new(&[("a.rs", RS), ("bad.rs", "fn a() {\n    1\n}\nfn b( {\n}\n")]);
    let v = b.version("a.rs");
    let bad = |allow| {
        json!({"path": "a.rs", "version": v, "allow_syntax_errors": allow,
        "edits": [{"op": "replace_body", "at": "User::ok", "text": "if {"}]})
    };
    assert!(b.edit(bad(false)).unwrap_err().contains("new syntax error"));
    assert_eq!(b.text("a.rs"), RS);
    b.edit(bad(true)).unwrap();
    // A file that is already broken can still be edited.
    let v = b.version("bad.rs");
    let l2 = b.at("bad.rs", 2);
    b.edit(json!({"path": "bad.rs", "version": v, "edits": [{"op": "replace", "at": l2, "text": "    2"}]}))
        .unwrap();
}

#[test]
fn dry_run_and_restore() {
    let b = Bed::new(&[("a.txt", "1\n2\n")]);
    let v = b.version("a.txt");
    let l1 = b.at("a.txt", 1);
    let edit = |dry| {
        json!({"path": "a.txt", "version": v, "dry_run": dry,
        "edits": [{"op": "replace", "at": l1, "text": "one"}]})
    };
    let shown = b.edit(edit(true)).unwrap();
    assert!(
        shown.contains("-1|1\n+1:") && b.text("a.txt") == "1\n2\n",
        "{shown}"
    );
    b.edit(edit(false)).unwrap();
    let now = b.version("a.txt");
    let undo = |v: &str| json!({"path": "a.txt", "version": v, "restore": &edit(true)["version"]});
    b.write("a.txt", "other\n");
    assert!(
        b.edit(undo(&now))
            .unwrap_err()
            .contains("current `version`")
    );
    b.write("a.txt", "one\n2\n");
    b.edit(undo(&now)).unwrap();
    assert_eq!(b.text("a.txt"), "1\n2\n");
}

#[test]
fn paths_outside_the_roots_are_rejected() {
    let b = Bed::new(&[("a.txt", "1\n")]);
    let other = tempfile::tempdir().unwrap();
    let hosts = other.path().join("hosts");
    std::fs::write(&hosts, "1\n").unwrap();
    let e = b
        .edit(json!({"path": &hosts, "edits": [{"op": "delete", "at": "1:aa"}]}))
        .unwrap_err();
    assert!(e.contains("outside"), "{e}");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&hosts, b.dir.path().join("link")).unwrap();
        assert!(
            b.edit(json!({"path": "link", "edits": [{"op": "delete", "at": "1:aa"}]}))
                .unwrap_err()
                .contains("outside")
        );
    }
}

#[cfg(unix)]
#[test]
fn a_write_keeps_the_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let b = Bed::new(&[("a.sh", "1\n")]);
    let path = b.dir.path().join("a.sh");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o751)).unwrap();
    let v = b.version("a.sh");
    b.edit(json!({"path": "a.sh", "version": v, "edits": [{"op": "insert_after", "at": "0", "text": "x"}]}))
        .unwrap();
    assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o751);
}

/// Each thread edits its own line from the first version, as parallel agents do.
#[test]
fn parallel_edits_do_not_lose_work() {
    let start: String = (0..16).map(|i| format!("line {i}\n")).collect();
    let b = Bed::new(&[("a.txt", &start)]);
    let v = b.version("a.txt");
    let anchors: Vec<_> = (0..8).map(|i| b.at("a.txt", i * 2 + 1)).collect();
    // A second workspace has its own snapshots, as a second server process has.
    let other = anchor_mcp::store::Workspace::new(b.dir.path(), &[]).unwrap();
    other.load(&other.resolve("a.txt").unwrap()).unwrap();
    std::thread::scope(|s| {
        for (i, at) in anchors.iter().enumerate() {
            let ws = if i % 2 == 0 { &b.ws } else { &other };
            let p = json!({"path": "a.txt", "version": v, "edits": [
                {"op": "insert_after", "at": at, "text": format!("new {i}")}]});
            s.spawn(move || anchor_mcp::ops::edit(ws, &common::one_file(p)).unwrap());
        }
    });
    let want: String = (0..16)
        .map(|i| match i % 2 {
            0 => format!("line {i}\nnew {}\n", i / 2),
            _ => format!("line {i}\n"),
        })
        .collect();
    assert_eq!(b.text("a.txt"), want);
}

/// The symbols after an edit come from an incremental parse. They must be equal to a full parse.
#[test]
fn incremental_parse_is_equal_to_a_full_parse() {
    let source = include_str!("../src/lang.rs");
    let b = Bed::new(&[("a.rs", source)]);
    let path = b.ws.resolve("a.rs").unwrap();
    let mut doc = b.ws.load(&path).unwrap();
    let names: Vec<String> = doc
        .parsed()
        .unwrap()
        .symbols
        .iter()
        .map(|s| s.full_name())
        .collect();
    for (i, name) in names.iter().enumerate() {
        let next = &names[(i + 5) % names.len()];
        // The removal of an `impl` would remove most of the other names.
        let delete = i % 3 == 0 && next.contains("::");
        let _ = b.edit(
            json!({"path": "a.rs", "version": format!("{:08x}", doc.version), "edits": [
            {"op": "insert_before", "at": name, "text": format!("// é {i}\nconst N{i}: u8 = 1;\n")},
            {"op": if delete { "delete" } else { "insert_after" }, "at": next,
             "text": if delete { "" } else { "\n// after" }}]}),
        );
        doc = b.ws.load(&path).unwrap();
        let full = anchor_mcp::doc::Doc::new(doc.raw(), &path);
        let list = |d: &anchor_mcp::doc::Doc| -> Vec<String> {
            let p = d.parsed().unwrap();
            assert!(p.errors.is_empty());
            p.symbols
                .iter()
                .map(|s| {
                    format!(
                        "{} {}-{} {:?} {:?}",
                        s.full_name(),
                        s.start,
                        s.end,
                        s.node,
                        s.body
                    )
                })
                .collect()
        };
        assert_eq!(list(&doc), list(&full), "after edit {i}");
    }
    assert!(doc.text.matches("const N").count() > names.len() / 2);
}

#[test]
fn edits_at_a_last_line_without_a_line_end() {
    let (del, ins) = ("delete", "insert_after");
    for (text, edits, want) in [
        (
            "one\ntwo",
            vec![(del, 2, ""), (ins, 2, "three")],
            "one\nthree",
        ),
        (
            "one\ntwo",
            vec![(ins, 2, "three"), (del, 2, "")],
            "one\nthree",
        ),
        (
            "one\ntwo\n",
            vec![(del, 2, ""), (ins, 2, "three")],
            "one\nthree\n",
        ),
        (
            "one\r\ntwo",
            vec![(del, 2, ""), (ins, 2, "three")],
            "one\r\nthree",
        ),
        (
            "one\r\ntwo\r\n",
            vec![(del, 2, ""), (ins, 2, "three")],
            "one\r\nthree\r\n",
        ),
        ("two", vec![(del, 1, ""), (ins, 1, "three")], "three"),
        (
            "one\ntwo",
            vec![(del, 2, ""), (ins, 2, "3"), (ins, 2, "4")],
            "one\n3\n4",
        ),
        ("one\ntwo", vec![(del, 2, ""), (ins, 2, "\n3")], "one\n\n3"),
        ("one\ntwo", vec![(ins, 2, "three")], "one\ntwo\nthree"),
        (
            "one\ntwo",
            vec![("replace", 2, "2"), (ins, 2, "three")],
            "one\n2\nthree",
        ),
        (
            "one\ntwo",
            vec![(del, 1, ""), (del, 2, ""), (ins, 2, "three")],
            "three",
        ),
    ] {
        for file in ["a.txt", "a.py"] {
            let b = Bed::new(&[(file, text)]);
            let v = b.version(file);
            let edits: Vec<serde_json::Value> = edits
                .iter()
                .map(|(op, line, text)| json!({"op": op, "at": b.at(file, *line), "text": text}))
                .collect();
            let call = |dry: bool| {
                b.edit(json!({"path": file, "version": v, "edits": edits, "dry_run": dry}))
            };
            let shown = call(true).unwrap();
            let out = call(false).unwrap();
            assert_eq!(b.text(file), want, "{edits:?}");
            // The preview has the same new lines.
            for l in shown.lines().filter_map(|l| l.strip_prefix('+')) {
                let now = b.read(json!([file]));
                assert!(now.lines().any(|n| n == l), "{l} is not in {now}");
            }
            // The anchor of the insert has only the new text.
            if let Some(i) = edits.iter().position(|e| e["text"] == "three") {
                let row = out.lines().find(|l| l.starts_with(&format!("{} ", i + 1)));
                let at = row.unwrap().split(' ').nth(1).unwrap();
                let now = b.read(json!([file]));
                assert!(now.contains(&format!("{at}|three")), "{out} {now}");
            }
        }
    }
}
