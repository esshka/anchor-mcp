//! `restore` undoes the last edit. It must not remove the work of others.
mod common;
use std::fs;

use anchor_mcp::ops;
use common::{Bed, from};
use serde_json::{Value, json};

fn put(b: &Bed, version: &str, text: &str) -> String {
    let edits = json!([{"op": "replace", "at": b.at("a.txt", 1), "text": text}]);
    b.edit(json!({"path": "a.txt", "version": version, "edits": edits}))
        .unwrap();
    b.version("a.txt")
}

fn undo(version: &str, to: &str) -> Value {
    json!({"path": "a.txt", "version": version, "restore": to})
}

#[test]
fn an_undo_goes_back_one_edit_at_a_time() {
    let b = Bed::new(&[("a.txt", "0\n")]);
    let v0 = b.version("a.txt");
    let v1 = put(&b, &v0, "1");
    let v2 = put(&b, &v1, "2");
    let e = b.edit(undo(&v2, &v0)).unwrap_err();
    assert!(e.contains(&format!("`restore: \"{v1}\"`")), "{e}");
    let mut dry = undo(&v2, &v1);
    dry["dry_run"] = true.into();
    b.edit(dry).unwrap();
    assert_eq!(b.text("a.txt"), "2\n");
    b.edit(undo(&v2, &v1)).unwrap();
    assert_eq!(b.text("a.txt"), "1\n");
    // A second call after a success changes nothing.
    assert!(b.edit(undo(&v1, &v1)).unwrap().contains("no change"));
    b.edit(undo(&v1, &v0)).unwrap();
    assert_eq!(b.text("a.txt"), "0\n");
    assert!(b.edit(undo(&v0, "00000000")).is_err());
}

#[test]
fn an_undo_keeps_the_work_of_others() {
    let b = Bed::new(&[("a.txt", "initial\n")]);
    let v1 = b.version("a.txt");
    let v2 = put(&b, &v1, "our change");
    b.write("a.txt", "our change\nother change\n");
    // Also after a read, when the caller has the current version.
    let v3 = b.version("a.txt");
    for (version, to) in [(&v2, &v1), (&v3, &v1), (&v3, &v2)] {
        for dry_run in [true, false] {
            let mut p = undo(version, to);
            p["dry_run"] = dry_run.into();
            b.edit(p).unwrap_err();
            assert_eq!(b.text("a.txt"), "our change\nother change\n");
        }
    }
    // The other change is gone, so the file is again the result of our edit.
    b.write("a.txt", "our change\n");
    b.edit(undo(&v2, &v1)).unwrap();
    assert_eq!(b.text("a.txt"), "initial\n");
}

#[test]
fn a_text_that_was_never_on_the_disk_is_not_restored() {
    let rs = "fn first() {}\nfn second() { a(); }\n";
    let b = Bed::new(&[("x.rs", rs)]);
    let v = b.version("x.rs");
    b.write("x.rs", &rs.replace("a()", "b()"));
    let before = b.text("x.rs");
    let body = json!([{"op": "replace_body", "at": "first", "text": "hello();"}]);
    let out = b
        .edit(json!({"path": "x.rs", "version": v, "edits": body}))
        .unwrap();
    let seen = out.split_once(" @").unwrap().1[..8].to_string();
    let after = b.text("x.rs");
    let read = || ops::read(&b.ws, &from(json!({"targets": ["x.rs"], "since": seen}))).unwrap();
    let disk = read().split_once(" @").unwrap().1[..8].to_string();
    let undo = |to: &str| b.edit(json!({"path": "x.rs", "version": disk, "restore": to}));
    let e = undo(&seen).unwrap_err();
    assert_eq!(b.text("x.rs"), after);
    // The error gives the version that was on the disk before our edit, with `b()` in it.
    let real = e.split("`restore: \"").nth(1).unwrap()[..8].to_string();

    fs::remove_file(b.dir.path().join("x.rs")).unwrap();
    let back = |to: &str| b.edit(json!({"path": "x.rs", "restore": to}));
    assert!(back(&seen).is_err());
    assert!(!b.dir.path().join("x.rs").exists());
    back(&disk).unwrap();
    assert_eq!(b.text("x.rs"), after);
    // The old text can still show the difference.
    assert!(read().contains("b();"));
    undo(&real).unwrap();
    assert_eq!(b.text("x.rs"), before);

    // The same text is on the disk later, so it is a real version from then on.
    b.write("x.rs", &after.replace("b()", "a()"));
    assert_eq!(b.version("x.rs"), seen);
    fs::remove_file(b.dir.path().join("x.rs")).unwrap();
    back(&seen).unwrap();
}

#[cfg(unix)]
#[test]
fn a_file_that_comes_back_keeps_its_mode() {
    use std::os::unix::fs::PermissionsExt;
    let b = Bed::new(&[("run.sh", "echo\n"), ("plain", "")]);
    let path = |n: &str| b.dir.path().join(n);
    let mode = |n: &str| path(n).metadata().unwrap().permissions().mode() & 0o7777;
    let set = |n: &str, m| fs::set_permissions(path(n), fs::Permissions::from_mode(m)).unwrap();
    fs::create_dir(path("locked")).unwrap();
    set("locked", 0o555);
    let is_root = fs::write(path("locked/probe"), "").is_ok();
    let v = b.version("run.sh");
    let remove = json!({"path": "run.sh", "version": v, "remove": true});
    for m in [0o755, 0o700, 0o600] {
        set("run.sh", m);
        if !is_root {
            let bad = json!({"path": "locked/n", "create": "1"});
            let e = b.edit(json!({"files": [remove, bad]})).unwrap_err();
            assert!(e.contains("nothing written"), "{e}");
            assert_eq!((b.text("run.sh"), mode("run.sh")), ("echo\n".into(), m));
        }
        b.edit(json!({"files": [remove]})).unwrap();
        b.edit(json!({"path": "run.sh", "restore": v})).unwrap();
        assert_eq!((b.text("run.sh"), mode("run.sh")), ("echo\n".into(), m));
    }
    // A new file at the same path is not the old one.
    b.edit(json!({"files": [remove]})).unwrap();
    b.edit(json!({"path": "run.sh", "create": "echo\n"}))
        .unwrap();
    assert_eq!(mode("run.sh"), mode("plain"));
    set("locked", 0o755);
}
