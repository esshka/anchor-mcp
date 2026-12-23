//! Create, rename, and remove files with `anchor_edit`.
mod common;
use std::fs;

use common::Bed;
use serde_json::{Value, json};

const RS: &str = "mod a;\nfn main() { a::go() }\n";

fn bed() -> Bed {
    Bed::new(&[("main.rs", RS), ("a.rs", "pub fn go() {}\n")])
}

fn files(all: Value) -> Value {
    json!({ "files": all })
}

/// All paths below the directory, to show that an error leaves nothing.
fn tree(b: &Bed) -> Vec<String> {
    fn walk(dir: &std::path::Path, out: &mut Vec<String>) {
        for e in fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            out.push(p.display().to_string().replace('\\', "/"));
            if p.is_dir() && !p.is_symlink() {
                walk(&p, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(b.dir.path(), &mut out);
    out.sort();
    out
}

#[test]
fn one_call_creates_renames_edits_and_removes() {
    let b = bed();
    b.write("old.rs", "fn unused() {}\n");
    let (main, a, old) = (b.version("main.rs"), b.version("a.rs"), b.version("old.rs"));
    let word =
        |find: &str, text: &str| json!({"op": "substitute", "at": "*", "find": find, "text": text});
    let out = b
        .edit(files(json!([
            {"path": "main.rs", "version": main, "edits": [word("a", "worker")]},
            {"path": "a.rs", "version": a, "rename_to": "deep/dir/worker.rs", "edits": [word("{}", "{ run() }")]},
            {"path": "new/run.rs", "create": "pub fn run() {}\n"},
            {"path": "old.rs", "version": old, "remove": true}
        ])))
        .unwrap();
    assert_eq!(
        b.text("main.rs"),
        "mod worker;\nfn main() { worker::go() }\n"
    );
    assert_eq!(b.text("deep/dir/worker.rs"), "pub fn go() { run() }\n");
    assert_eq!(b.text("new/run.rs"), "pub fn run() {}\n");
    assert!(!b.dir.path().join("a.rs").exists() && !b.dir.path().join("old.rs").exists());
    let out = out.replace('\\', "/");
    for want in [
        "deep/dir/worker.rs @",
        "renamed from a.rs",
        "new/run.rs @",
        "created",
        "old.rs removed (was @",
    ] {
        assert!(out.contains(want), "no `{want}` in:\n{out}");
    }
    // The returned versions are valid for the next edit.
    let v = out.split("worker.rs @").nth(1).unwrap()[..8].to_string();
    b.edit(json!({"path": "deep/dir/worker.rs", "version": v, "edits": [{"op": "delete", "at": "go"}]})).unwrap();
    // A removed file comes back.
    b.edit(json!({"path": "old.rs", "restore": old})).unwrap();
    assert_eq!(b.text("old.rs"), "fn unused() {}\n");
}

#[test]
fn an_error_leaves_no_trace() {
    let b = bed();
    b.write("last.txt", "1\n");
    let before = tree(&b);
    let (main, a) = (b.version("main.rs"), b.version("a.rs"));
    let good = json!([
        {"path": "x/y/new.rs", "create": "fn n() {}\n"},
        {"path": "a.rs", "version": a, "rename_to": "z/b.rs", "edits": [{"op": "replace_body", "at": "go", "text": "x();"}]},
        {"path": "main.rs", "version": main, "remove": true}
    ]);
    let with = |bad: Value| {
        let mut all = good.clone();
        all.as_array_mut().unwrap().push(bad);
        files(all)
    };
    // Found before the first write.
    b.edit(with(
        json!({"path": "last.txt", "version": "00000000", "remove": true}),
    ))
    .unwrap_err();
    assert_eq!(tree(&b), before);
    // Found during the writes: the directory of the last file does not accept a new file.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let locked = b.dir.path().join("locked");
        fs::create_dir(&locked).unwrap();
        let mode = |m| fs::set_permissions(&locked, fs::Permissions::from_mode(m)).unwrap();
        mode(0o555);
        let is_root = fs::write(locked.join("probe"), "").is_ok();
        let result = b.edit(with(json!({"path": "locked/n.txt", "create": "1\n"})));
        mode(0o755);
        if !is_root {
            assert!(result.unwrap_err().contains("nothing written"));
            fs::remove_dir(&locked).unwrap();
            let mut now = tree(&b);
            // Directories that the call made can stay, if they are empty.
            now.retain(|p| !std::path::Path::new(p).is_dir());
            assert_eq!(now, before);
            assert_eq!(b.text("main.rs"), RS);
            assert_eq!(b.text("a.rs"), "pub fn go() {}\n");
        }
    }
}

#[test]
fn a_file_is_never_replaced_or_removed_without_proof() {
    let b = bed();
    let (main, a) = (b.version("main.rs"), b.version("a.rs"));
    b.write("a.rs", "pub fn go() { other_agent() }\n");
    let bad = [
        (json!({"path": "main.rs", "create": "x"}), "already exists"),
        (
            json!({"path": "main.rs", "version": main, "rename_to": "a.rs"}),
            "already exists",
        ),
        (json!({"path": "a.rs", "remove": true}), "current `version`"),
        (
            json!({"path": "a.rs", "version": a, "remove": true}),
            "changed after your version: go",
        ),
        (
            json!({"path": "a.rs", "version": a, "rename_to": "b.rs"}),
            "changed after your version: go",
        ),
        (json!({"path": "none.rs", "remove": true}), "none.rs"),
        (json!({"path": "n.rs", "create": "fn ("}), "syntax error"),
        (
            json!({"path": "main.rs", "version": main, "remove": true, "edits": [{"op": "delete", "at": "main"}]}),
            "use one of",
        ),
        (json!({"path": "main.rs"}), "`edits` is empty"),
        (
            json!({"path": "main.rs/x.rs", "create": "x"}),
            "not a directory",
        ),
    ];
    let before = tree(&b);
    for (file, want) in bad {
        let e = b.edit(files(json!([file]))).unwrap_err();
        assert!(e.contains(want), "{file}: {e}");
    }
    let twice = json!([{"path": "n.rs", "create": ""}, {"path": "main.rs", "version": main, "rename_to": "n.rs"}]);
    assert!(b.edit(files(twice)).unwrap_err().contains("two times"));
    assert_eq!(tree(&b), before);
    assert_eq!(b.text("a.rs"), "pub fn go() { other_agent() }\n");
}

#[test]
fn new_paths_obey_the_same_limits() {
    let outside = tempfile::tempdir().unwrap();
    let b = bed();
    let v = b.version("main.rs");
    fs::create_dir_all(b.dir.path().join(".claude")).unwrap();
    fs::create_dir_all(b.dir.path().join(".git/hooks")).unwrap();
    b.write(".git/config", "x\n");
    b.write(
        ".claude/settings.json",
        r#"{"permissions":{"deny":["Read(.env)","Edit(gen/**)"]}}"#,
    );
    let git = b.version(".git/config");
    let claude = b.version(".claude/settings.json");
    let out = outside.path().join("x.rs").display().to_string();
    let mut bad = vec![
        (out.clone(), "outside"),
        ("../x.rs".into(), "outside"),
        (".env".into(), "deny rule"),
        ("sub/.env".into(), "deny rule"),
        ("gen/a/b.rs".into(), "deny rule"),
        (".git/hooks/pre-commit".into(), "Git data"),
        (".claude/settings.local.json".into(), "Claude settings"),
        (".Claude/Settings.local.json".into(), ""),
    ];
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(outside.path(), b.dir.path().join("link")).unwrap();
        std::os::unix::fs::symlink(b.dir.path().join("a.rs"), b.dir.path().join("ln.rs")).unwrap();
        bad.push(("link/x.rs".into(), "outside"));
        let e = b
            .edit(json!({"path": "ln.rs", "version": b.version("a.rs"), "remove": true}))
            .unwrap_err();
        assert!(e.contains("symbolic link"), "{e}");
        assert!(b.dir.path().join("a.rs").exists());
    }
    for (path, want) in bad {
        for file in [
            json!({"path": path, "create": "x\n"}),
            json!({"path": "main.rs", "version": v, "rename_to": path}),
        ] {
            let e = b.edit(files(json!([file]))).unwrap_err();
            assert!(e.contains(want), "{path}: {e}");
        }
    }
    let add = json!([{"op": "insert_after", "at": "0", "text": "y"}]);
    for (path, version) in [(".git/config", git), (".claude/settings.json", claude)] {
        let e = b
            .edit(json!({"path": path, "version": version, "edits": add}))
            .unwrap_err();
        assert!(e.contains("does not change"), "{e}");
    }
    assert!(fs::read_dir(outside.path()).unwrap().next().is_none());
}

#[test]
fn dry_run_and_other_details() {
    let b = bed();
    let before = tree(&b);
    let v = b.version("a.rs");
    let mut all = files(json!([
        {"path": "n/new.txt", "create": "1\n2"},
        {"path": "a.rs", "version": v, "rename_to": "A.rs"},
        {"path": "main.rs", "version": b.version("main.rs"), "remove": true}
    ]));
    all["dry_run"] = true.into();
    let out = b.edit(all.clone()).unwrap().replace('\\', "/");
    assert!(
        out.contains("n/new.txt: create, 2 lines")
            && out.contains("rename to A.rs")
            && out.contains("main.rs: remove"),
        "{out}"
    );
    assert_eq!(tree(&b), before);
    all["dry_run"] = false.into();
    b.edit(all).unwrap();
    assert_eq!(b.text("n/new.txt"), "1\n2");
    // The new name is on the disk also if the file system ignores the case.
    assert!(
        tree(&b).iter().any(|p| p.ends_with("/A.rs"))
            && !tree(&b).iter().any(|p| p.ends_with("/a.rs"))
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |f: &str| {
            b.dir
                .path()
                .join(f)
                .metadata()
                .unwrap()
                .permissions()
                .mode()
                & 0o777
        };
        fs::write(b.dir.path().join("plain"), "").unwrap();
        assert_eq!(mode("n/new.txt"), mode("plain"));
        b.write("run.sh", "x\n");
        fs::set_permissions(
            b.dir.path().join("run.sh"),
            fs::Permissions::from_mode(0o755),
        )
        .unwrap();
        b.edit(json!({"path": "run.sh", "version": b.version("run.sh"), "rename_to": "go.sh", "edits": [{"op": "insert_after", "at": "0", "text": "y"}]})).unwrap();
        assert_eq!(mode("go.sh"), 0o755);
    }
}

#[test]
fn a_result_that_anchor_cannot_read_is_not_written() {
    const MAX: usize = 10 * 1024 * 1024;
    // With a byte order mark and `\r\n`: both count.
    let big = format!("\u{feff}{}\r\n", "x".repeat(MAX - 3 - 2 - 4));
    let b = Bed::new(&[("a.txt", "important\n"), ("big.txt", &big)]);
    let before = tree(&b);
    let (a, v) = (b.version("a.txt"), b.version("big.txt"));
    let add = |text: &str| json!([{"op": "insert_after", "at": "0", "text": text}]);
    for (bad, want) in [
        (
            json!({"path": "a.txt", "version": a, "edits": add("x\u{0}")}),
            "binary",
        ),
        (
            json!({"path": "a.txt", "version": a, "edits": add("x\u{0}"), "rename_to": "b.txt"}),
            "binary",
        ),
        (json!({"path": "n.txt", "create": "x\u{0}"}), "binary"),
        (
            json!({"path": "n.txt", "create": "x".repeat(MAX + 1)}),
            "10 MB",
        ),
        (
            json!({"path": "big.txt", "version": v, "edits": add("123")}),
            "10 MB",
        ),
    ] {
        for dry_run in [true, false] {
            let good = json!({"path": "ok.txt", "create": "1\n"});
            let e = b
                .edit(json!({"files": [good, bad], "dry_run": dry_run}))
                .unwrap_err();
            assert!(e.contains("nothing written") && e.contains(want), "{e}");
            assert_eq!(tree(&b), before);
            assert_eq!(b.version("a.txt"), a);
            assert_eq!(b.version("big.txt"), v);
        }
    }
    // Exactly the limit. The version from before the errors is still valid.
    b.edit(json!({"path": "big.txt", "version": v, "edits": add("12")}))
        .unwrap();
    assert_eq!(b.text("big.txt").len(), MAX);
    b.version("big.txt");
    b.edit(json!({"path": "a.txt", "version": a, "edits": add("x")}))
        .unwrap();
    assert_eq!(b.text("a.txt"), "x\nimportant\n");
}

#[cfg(unix)]
#[test]
fn a_failed_move_gives_the_old_text_back() {
    use std::os::unix::fs::PermissionsExt;
    let b = bed();
    let locked = b.dir.path().join("locked");
    fs::create_dir(&locked).unwrap();
    let mode = |m| fs::set_permissions(&locked, fs::Permissions::from_mode(m)).unwrap();
    mode(0o555);
    let is_root = fs::write(locked.join("probe"), "").is_ok();
    let edits = json!([{"op": "insert_after", "at": "0", "text": "// new"}]);
    let result = b.edit(files(json!([
        {"path": "main.rs", "version": b.version("main.rs"), "edits": edits},
        {"path": "a.rs", "version": b.version("a.rs"), "edits": edits, "rename_to": "locked/a.rs"}
    ])));
    mode(0o755);
    if !is_root {
        let e = result.unwrap_err();
        assert!(e.contains("nothing written"), "{e}");
        assert_eq!(b.text("main.rs"), RS);
        assert_eq!(b.text("a.rs"), "pub fn go() {}\n");
        assert!(!locked.join("a.rs").exists());
    }
}

#[cfg(unix)]
#[test]
fn a_rename_does_not_replace_a_link() {
    let b = Bed::new(&[("orig.txt", "Hi")]);
    let dir = b.dir.path();
    std::os::unix::fs::symlink("orig.txt", dir.join("alias.txt")).unwrap();
    fs::hard_link(dir.join("orig.txt"), dir.join("hard.txt")).unwrap();
    let v = b.version("orig.txt");
    for to in ["alias.txt", "hard.txt"] {
        for dry_run in [true, false] {
            let file = json!({"path": "orig.txt", "version": v, "rename_to": to});
            let e = b
                .edit(json!({"files": [file], "dry_run": dry_run}))
                .unwrap_err();
            assert!(e.contains("already exists"), "{e}");
        }
    }
    let link = fs::read_link(dir.join("alias.txt")).unwrap();
    assert_eq!(link.to_str(), Some("orig.txt"));
    assert_eq!(b.text("orig.txt"), "Hi");
    b.edit(json!({"path": "orig.txt", "version": v, "rename_to": "Orig.txt"}))
        .unwrap();
    assert!(tree(&b).iter().any(|p| p.ends_with("/Orig.txt")));
}

#[test]
fn a_new_file_cannot_be_a_directory_too() {
    let b = bed();
    let before = tree(&b);
    let v = b.version("a.rs");
    let file = |p: &str| json!({"path": p, "create": "1"});
    let moved = |p: &str| json!({"path": "a.rs", "version": v, "rename_to": p});
    for (one, two) in [
        (file("dir"), file("dir/sub")),
        (file("dir"), file("dir/deep/sub")),
        (moved("dir"), file("dir/sub")),
        (file("dir"), moved("dir/a.rs")),
    ] {
        for all in [json!([one, two]), json!([two, one])] {
            for dry_run in [true, false] {
                let e = b
                    .edit(json!({"files": all, "dry_run": dry_run}))
                    .unwrap_err();
                assert!(e.contains("nothing written") && e.contains("dir: "), "{e}");
                assert!(e.replace('\\', "/").contains("dir/"), "{e}");
                assert_eq!(tree(&b), before);
            }
        }
    }
    // A name that only starts with the other name is not in it.
    let mut good = files(json!([
        file("dir/a"),
        file("dir/b"),
        file("dir2"),
        file("dir/a2/c")
    ]));
    good["dry_run"] = true.into();
    b.edit(good.clone()).unwrap();
    assert_eq!(tree(&b), before);
    good["dry_run"] = false.into();
    b.edit(good).unwrap();
    assert_eq!(b.text("dir/a2/c"), "1");
}

#[cfg(unix)]
#[test]
fn a_failed_call_leaves_no_version_to_restore() {
    use std::os::unix::fs::PermissionsExt;
    let b = bed();
    b.write("sample.txt", "candidate\n");
    let (v, main) = (b.version("sample.txt"), b.version("main.rs"));
    let locked = b.dir.path().join("locked");
    fs::create_dir(&locked).unwrap();
    let mode = |m| fs::set_permissions(&locked, fs::Permissions::from_mode(m)).unwrap();
    mode(0o555);
    let is_root = fs::write(locked.join("probe"), "").is_ok();
    let add = json!([{"op": "insert_after", "at": "0", "text": "// new"}]);
    let first = json!([
        {"path": "transient.txt", "create": "candidate\n"},
        {"path": "main.rs", "version": main, "edits": add}
    ]);
    let mut bad = first.clone();
    let last = json!({"path": "locked/n", "create": "1"});
    bad.as_array_mut().unwrap().push(last);
    let result = b.edit(files(bad));
    mode(0o755);
    if is_root {
        return;
    }
    assert!(result.unwrap_err().contains("nothing written"));
    let restore = json!({"path": "transient.txt", "restore": v});
    assert!(b.edit(restore.clone()).unwrap_err().contains("not known"));
    assert!(!b.dir.path().join("transient.txt").exists());
    // The text of the failed edit of `main.rs`.
    let new = format!("// new\n{RS}");
    b.write("other.rs", &new);
    let undone = b.version("other.rs");
    fs::remove_file(b.dir.path().join("main.rs")).unwrap();
    let back = |v: &str| b.edit(json!({"path": "main.rs", "restore": v}));
    assert!(back(&undone).unwrap_err().contains("not known"));
    back(&main).unwrap();
    assert_eq!(b.text("main.rs"), RS);

    // After a success, the versions are there.
    b.edit(files(first)).unwrap();
    let remove = json!({"path": "transient.txt", "version": v, "remove": true});
    b.edit(remove).unwrap();
    b.edit(restore).unwrap();
    b.edit(json!({"path": "main.rs", "version": undone, "restore": main}))
        .unwrap();
    assert_eq!(b.text("main.rs"), RS);
}
