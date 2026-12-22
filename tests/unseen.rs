//! Work of a different agent that the caller did not see, and files that it must not see.
mod common;
use std::fs;
use std::process::Command;

use anchor_mcp::{ops, review};
use common::{Bed, from};
use serde_json::{Value, json};

const RS: &str = "fn first() {}\nfn second() { old(); }\n";

fn body(version: &str, name: &str, text: &str) -> Value {
    json!({"path": "a.rs", "version": version, "edits": [{"op": "replace_body", "at": name, "text": text}]})
}

fn version(out: &str) -> String {
    out.split_once(" @").unwrap().1[..8].to_string()
}

#[test]
fn the_version_after_a_rebase_does_not_cover_unseen_work() {
    let b = Bed::new(&[("a.rs", RS)]);
    let v1 = b.version("a.rs");
    b.write("a.rs", &RS.replace("old", "other_agent"));
    let out = b.edit(body(&v1, "first", "hello();")).unwrap();
    assert!(out.contains("changed after your version: second"), "{out}");
    let known = version(&out);

    // The next edit with the returned version, and a retry with the first one.
    for v in [&known, &v1] {
        let e = b.edit(body(v, "second", "world();")).unwrap_err();
        assert!(
            e.contains("stale")
                && e.contains("changed after your version: ")
                && e.contains("second"),
            "{e}"
        );
    }
    assert!(b.text("a.rs").contains("other_agent();"));
    // The caller knows its own edit, so it can continue there.
    let known = version(&b.edit(body(&known, "first", "hello_again();")).unwrap());

    // After a delta read, the caller knows all.
    let read = |v: &str| ops::read(&b.ws, &from(json!({"targets": ["a.rs"], "since": v}))).unwrap();
    let delta = read(&known);
    assert!(
        delta.contains("other_agent") && !delta.contains("hello_again"),
        "{delta}"
    );
    b.edit(body(&version(&delta), "second", "world();"))
        .unwrap();
    assert!(b.text("a.rs").contains("hello_again();") && b.text("a.rs").contains("world();"));
}

#[test]
fn an_incomplete_delta_does_not_give_the_current_version() {
    let long = format!("{}other_agent();", "x(); ".repeat(400));
    for (work, budgets) in [
        ("other_agent(); ".repeat(12), [0, 30]),
        ("other_agent();\n".repeat(40), [30, 100]),
        // Longer than the part of a line that a read shows.
        (long, [30, 400]),
    ] {
        let b = Bed::new(&[("a.rs", RS)]);
        let v1 = b.version("a.rs");
        b.write("a.rs", &RS.replace("old();", &work));
        let now = b.version("a.rs");
        let known = version(&b.edit(body(&v1, "first", "new();")).unwrap());
        let read = |budget: usize| {
            let p = json!({"targets": ["a.rs"], "since": known, "budget": budget});
            ops::read(&b.ws, &from(p)).unwrap()
        };
        let current = b.version("a.rs");
        let mut out = String::new();
        for budget in budgets {
            out = read(budget);
            assert!(
                out.contains("incomplete") && out.contains("second"),
                "{out}"
            );
            assert!(!out.contains(&current) && !out.contains(&now), "{out}");
            assert_eq!(version(&out), known);
            let e = b
                .edit(body(&version(&out), "second", "mine();"))
                .unwrap_err();
            assert!(e.contains("stale"), "{e}");
        }
        // The answer tells the budget that is sufficient, and not more.
        let need = out.split("`budget: ").nth(1).unwrap();
        let need: usize = need.split('`').next().unwrap().parse().unwrap();
        assert!(read(need - 1).contains("incomplete"));
        let full = read(need);
        assert!(!full.contains("not shown") && full.matches("other_agent").count() > 0);
        assert_eq!(version(&full), current);
        // A long line needs the checksum too.
        let shown = b.read(json!(["a.rs::second"]));
        let sum = shown.lines().nth(1).unwrap().rsplit_once('@').unwrap().1;
        let at = match work.len() > 1000 && !work.contains('\n') {
            true => format!("second@{sum}"),
            false => "second".to_string(),
        };
        b.edit(body(&version(&full), &at, "mine();")).unwrap();
        assert!(!b.text("a.rs").contains("other_agent"));
    }
}

#[test]
fn edits_without_other_work_need_no_new_read() {
    let b = Bed::new(&[("a.rs", RS)]);
    let out = b
        .edit(body(&b.version("a.rs"), "first", "hello();"))
        .unwrap();
    assert!(!out.contains("changed after your version"), "{out}");
    assert_eq!(version(&out), b.version("a.rs"));
    b.edit(body(&version(&out), "second", "world();")).unwrap();
}

#[test]
fn anchors_after_a_rebase_are_valid_for_the_returned_version() {
    let b = Bed::new(&[("a.txt", "a\nb\nc\nd\ne\nf\n")]);
    let (v, l3) = (b.version("a.txt"), b.at("a.txt", 3));
    b.write("a.txt", "new 1\nnew 2\na\nb\nc\nd\ne\nchanged\n");
    let out = b
        .edit(json!({"path": "a.txt", "version": v, "edits": [{"op": "replace", "at": l3, "text": "C1\nC2"}]}))
        .unwrap();
    let row = out.lines().nth(1).unwrap();
    assert!(row.ends_with("(moved 3 -> 5)"), "{out}");
    let at = row.split(' ').nth(1).unwrap();
    b.edit(json!({"path": "a.txt", "version": version(&out), "edits": [{"op": "replace", "at": at, "text": "C"}]}))
        .unwrap();
    assert_eq!(b.text("a.txt"), "new 1\nnew 2\na\nb\nC\nd\ne\nchanged\n");
}

/// Each answer that has a version lets the caller edit the full file.
#[test]
fn other_answers_do_not_give_a_version_for_unseen_work() {
    let b = Bed::new(&[("a.rs", RS)]);
    let v1 = b.version("a.rs");
    let sum = b
        .read(json!(["a.rs::first"]))
        .lines()
        .nth(1)
        .unwrap()
        .rsplit_once('@')
        .unwrap()
        .1
        .to_string();
    b.write("a.rs", &RS.replace("old", "other_agent"));
    let now = b.version("a.rs");
    let checked = ops::verify(
        &b.ws,
        &from(json!({"path": "a.rs", "version": v1, "anchors": ["first"]})),
    )
    .unwrap();
    assert!(
        !checked.contains(&now) && checked.contains("changed after your version: second"),
        "{checked}"
    );
    let mut dry = body(&v1, "first", "hello();");
    dry["dry_run"] = true.into();
    let shown = b.edit(dry).unwrap();
    assert!(!shown.contains(&now), "{shown}");
    // Without a version, the server cannot know what the caller saw.
    let out = b
        .edit(json!({"path": "a.rs", "edits": [{"op": "replace_body", "at": format!("first@{sum}"), "text": "x();"}]}))
        .unwrap();
    assert!(
        !out.contains(&format!(" @{}", b.version("a.rs"))) && out.contains("read"),
        "{out}"
    );
}

#[cfg(unix)]
#[test]
fn an_automatic_diff_does_not_follow_links() {
    use std::os::unix::fs::symlink;
    let outside = tempfile::tempdir().unwrap();
    for name in ["secret.rs", "a.rs"] {
        fs::write(outside.path().join(name), "fn SECRET() {}\n").unwrap();
    }
    let b = Bed::new(&[
        (".env", "SECRET=1\n"),
        ("out.rs", "fn a() {}\n"),
        ("env.txt", "x\n"),
        ("ok.rs", "fn a() {}\n"),
        ("gone.rs", "fn a() {}\n"),
    ]);
    let dir = b.dir.path();
    fs::create_dir(dir.join("sub")).unwrap();
    fs::create_dir(dir.join("lost")).unwrap();
    b.write("sub/a.rs", "fn a() {}\n");
    b.write("lost/a.rs", "fn a() {}\n");
    let git = |args: &[&str]| {
        let id = [
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ];
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(id)
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
    };
    git(&["init", "-q"]);
    git(&["add", "-f", "."]);
    git(&["commit", "-qm", "x"]);
    fs::create_dir(dir.join(".claude")).unwrap();
    b.write(
        ".claude/settings.json",
        r#"{"permissions":{"deny":["Read(.env)"]}}"#,
    );
    b.write(".env", "SECRET=2\n");
    b.write("ok.rs", "fn a() { new(); }\n");
    for gone in ["out.rs", "env.txt", "gone.rs"] {
        fs::remove_file(dir.join(gone)).unwrap();
    }
    fs::remove_dir_all(dir.join("sub")).unwrap();
    fs::remove_dir_all(dir.join("lost")).unwrap();
    symlink(outside.path().join("secret.rs"), dir.join("out.rs")).unwrap();
    symlink(dir.join(".env"), dir.join("env.txt")).unwrap();
    symlink(outside.path(), dir.join("sub")).unwrap();
    symlink(outside.path().join("secret.rs"), dir.join("new.rs")).unwrap();

    let run = |p: Value| review::diff(&b.ws, &from(p));
    for text in [false, true] {
        let out = run(json!({ "text": text })).unwrap();
        assert!(!out.contains("SECRET"), "{out}");
        for want in [
            "out.rs symbolic link",
            "env.txt symbolic link",
            "new.rs symbolic link",
            "gone.rs deleted",
            "lost/a.rs deleted",
            "sub/a.rs deleted",
            "new();",
        ] {
            assert!(out.contains(want), "no `{want}` in:\n{out}");
        }
        assert!(!out.contains(".env "), "{out}");
        for path in ["out.rs", "env.txt", "sub/a.rs", "new.rs", ".env"] {
            let e = run(json!({"paths": [path], "text": text})).unwrap_err();
            assert!(
                !e.contains("SECRET") && (e.contains("outside") || e.contains("deny rule")),
                "{path}: {e}"
            );
        }
        for path in ["gone.rs", "lost/a.rs"] {
            assert_eq!(
                run(json!({"paths": [path], "text": text})).unwrap(),
                format!("{path} deleted")
            );
        }
    }
    b.write(
        ".claude/settings.json",
        r#"{"permissions":{"deny":["Read(gone.rs)"]}}"#,
    );
    assert!(
        run(json!({"paths": ["gone.rs"]}))
            .unwrap_err()
            .contains("deny rule")
    );
    assert!(!run(json!({})).unwrap().contains("gone.rs"));
    assert!(run(json!({"paths": ["never.rs"]})).is_err());
    assert!(
        run(json!({"paths": ["../never.rs"]}))
            .unwrap_err()
            .contains("outside")
    );
}

#[test]
fn a_change_of_spaces_only_is_reported() {
    let js = "function one(){\n  foo();\n}\nfunction two(){\n  bar();\n}\n";
    for (new, row) in [
        (format!("{js}\n"), "+7:"),
        (js.replace("}\nf", "}\n\n\nf"), "+4:"),
        (js.replace('\n', "\r\n"), "only line endings"),
        (js.trim_end().to_string(), "only line endings"),
        (format!("\u{feff}{js}"), "only line endings"),
    ] {
        let b = Bed::new(&[("f.js", js)]);
        let v = b.version("f.js");
        b.write("f.js", &new);
        let edits = json!([{"op": "replace_body", "at": "one", "text": "z();"}]);
        let out = b
            .edit(json!({"path": "f.js", "version": v, "edits": edits}))
            .unwrap();
        assert!(
            out.contains("changed after your version: only") && out.contains("`since`"),
            "{out}"
        );
        let seen = version(&out);
        let moved = |v: &str| {
            b.edit(json!({"path": "f.js", "version": v, "rename_to": "g.js", "dry_run": true}))
        };
        assert!(
            moved(&seen)
                .unwrap_err()
                .contains("changed after your version")
        );
        let p = json!({"targets": ["f.js"], "since": seen});
        let delta = ops::read(&b.ws, &from(p)).unwrap();
        assert!(delta.contains(row), "{delta}");
        moved(&version(&delta)).unwrap();
    }
}
