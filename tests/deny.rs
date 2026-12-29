mod common;
use std::fs;
use std::path::Path;
use std::process::Command;

use anchor_mcp::deny::Deny;
use anchor_mcp::{ops, review};
use common::{Bed, from};
use serde_json::{Value, json};

fn rules(dir: &Path, file: &str, deny: Value) {
    fs::create_dir_all(dir.join(".claude")).unwrap();
    let text = json!({ "permissions": { "deny": deny } }).to_string();
    fs::write(dir.join(".claude").join(file), text).unwrap();
}

/// The form of an absolute path in a rule. On Windows, `C:\a` is `/c/a`.
fn posix(path: &Path) -> String {
    let text = path.display().to_string();
    if !cfg!(windows) {
        return text;
    }
    let (drive, rest) = text.trim_start_matches(r"\\?\").split_once(':').unwrap();
    format!("/{}{}", drive.to_lowercase(), rest.replace('\\', "/"))
}

/// The examples of the Claude Code documentation.
#[test]
fn rules_match_as_in_claude_code() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let abs = format!("Read(/{}/abs/*.key)", posix(&root));
    let home = std::env::home_dir().unwrap();
    let cases: &[(&[&str], &[&str], &[&str])] = &[
        (
            &["Read(.env)"],
            &[".env", "a/b/.env"],
            &[".env.example", "a.env"],
        ),
        (&["Read(./.env)"], &[".env"], &["env"]),
        (
            &["Read(*.env)", "Read(!sample.env)"],
            &["x.env", "a/x.env"],
            &["a/sample.env"],
        ),
        (&["Read(!sample.env)", "Read(*.env)"], &["sample.env"], &[]),
        (
            &["Read(secrets/**)"],
            &["secrets/a", "x/secrets/b/c"],
            &["secret/a", "secrets.rs"],
        ),
        (
            &["Read(secrets/**)", "Read(!secrets/public/**)"],
            &["secrets/public/a"],
            &[],
        ),
        (&["Read(/src/**)"], &["src/a", "src/b/c"], &["vendor/src/a"]),
        (
            &["Read(src/components/**)"],
            &["src/components/a"],
            &["x/src/components/a"],
        ),
        (&["Read(src/*)"], &["src/deep/a.ts"], &["a.ts"]),
        (
            &["Read(./Finance (2024)/**)"],
            &["Finance (2024)/a"],
            &["Finance/a"],
        ),
        (
            &["Read(//**/.env)"],
            &[".env", "/else/.env"],
            &["/else/env"],
        ),
        (
            &["Read(~/.zshrc)"],
            &["HOME/.zshrc"],
            &[".zshrc", "HOME/a/.zshrc"],
        ),
        (&["Read(~/.ssh/**)"], &["HOME/.ssh/id"], &["HOME/x"]),
        (&["Read(../other/**)"], &["../other/a"], &["other/a"]),
        (&["Read(#x)"], &["#x"], &["x"]),
        (&["Read"], &["a", "/else/b"], &[]),
        (&[&abs], &["abs/a.key"], &["abs/a", "abs/b/a.key"]),
        (
            &["Bash(cat .env)", "ReadMe", "Edit(.env)", "WebFetch"],
            &[],
            &[".env"],
        ),
    ];
    for (deny, blocked, free) in cases {
        rules(&root, "settings.json", json!(deny));
        let loaded = Deny::load(&root, &[]).unwrap();
        let path = |p: &str| match p.strip_prefix("HOME/") {
            Some(rest) => home.join(rest),
            None => anchor_mcp::deny::normalize(&root.join(p)),
        };
        for p in *blocked {
            assert!(loaded.blocks_read(&path(p)), "{deny:?} must block {p}");
        }
        for p in *free {
            assert!(!loaded.blocks_read(&path(p)), "{deny:?} must not block {p}");
        }
    }
}

#[cfg(windows)]
#[test]
fn absolute_rules_match_windows_paths() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let cases: &[(&str, &[&str], &[&str])] = &[
        (
            "Read(//c/none/**)",
            &[r"C:\none\a", r"c:\none\a", r"\\?\C:\none\b\c"],
            &[r"D:\none\a", r"C:\c\none\a", r"C:\other"],
        ),
        ("Read(//C/none/a)", &[r"C:\none\a"], &[r"C:\none\b"]),
        (
            "Read(//c/**/.env)",
            &[r"C:\.env", r"\\?\C:\a\b\.env"],
            &[r"D:\.env"],
        ),
        (
            "Read(//**/.env)",
            &[
                r"C:\a\.env",
                r"D:\a\.env",
                r"\\?\D:\.env",
                r"\\server\share\.env",
            ],
            &[r"D:\a\env"],
        ),
        ("Read", &[r"C:\a", r"D:\a", r"\\?\UNC\server\share\a"], &[]),
    ];
    for (rule, blocked, free) in cases {
        rules(&root, "settings.json", json!([rule]));
        let loaded = Deny::load(&root, &[]).unwrap();
        for p in *blocked {
            assert!(loaded.blocks_read(Path::new(p)), "{rule} must block {p}");
        }
        for p in *free {
            assert!(
                !loaded.blocks_read(Path::new(p)),
                "{rule} must not block {p}"
            );
        }
    }
}

#[test]
fn each_tool_obeys_the_rules() {
    let b = Bed::new(&[
        (".env", "KEY=1\n"),
        ("env.txt", "KEY=2\n"),
        ("a.py", "KEY = 3\n"),
        ("b.py", "KEY = 4\n"),
    ]);
    let dir = b.dir.path();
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
    git(&["add", "-f", ".env", "a.py"]);
    git(&["commit", "-qm", "x"]);
    b.write(".env", "KEY=changed\n");
    let version = b.version("a.py");
    rules(dir, "settings.json", json!(["Read(.env)", "Read(b.py)"]));
    rules(dir, "settings.local.json", json!(["Edit(a.py)"]));

    let is_denied = |r: ops::Answer| {
        let e = r.unwrap_err();
        assert!(e.contains("deny rule") && !e.contains("KEY"), "{e}");
    };
    is_denied(ops::read(&b.ws, &from(json!({"targets": [".env"]}))));
    is_denied(ops::read(&b.ws, &from(json!({"targets": ["x/../.env:1"]}))));
    is_denied(ops::read(
        &b.ws,
        &from(json!({"targets": [".env"], "since": version})),
    ));
    is_denied(ops::verify(
        &b.ws,
        &from(json!({"path": ".env", "anchors": ["1:aa"]})),
    ));
    is_denied(b.edit(json!({"path": ".env", "edits": [{"op": "delete", "at": "1:aa"}]})));
    is_denied(b.edit(json!({"path": "a.py", "version": version, "edits": [{"op": "insert_after", "at": "0", "text": "#"}]})));
    is_denied(review::diff(&b.ws, &from(json!({"paths": [".env"]}))));
    is_denied(review::search(
        &b.ws,
        &from(json!({"pattern": "KEY", "paths": [".env"]})),
    ));
    is_denied(review::outline(&b.ws, &from(json!({"paths": ["b.py"]}))));

    assert!(b.read(json!(["a.py"])).contains("KEY = 3"));
    let found = review::search(&b.ws, &from(json!({"pattern": "KEY"}))).unwrap();
    assert!(
        found.contains("a.py") && found.contains("env.txt") && !found.contains("b.py"),
        "{found}"
    );
    let map = review::outline(&b.ws, &from(json!({"paths": ["."], "map": true}))).unwrap();
    assert!(map.contains("a.py") && !map.contains("b.py"), "{map}");
    let diff = review::diff(&b.ws, &from(json!({"text": true}))).unwrap();
    assert!(
        diff.contains("+1:") && diff.contains("KEY=2") && !diff.contains("KEY=changed"),
        "{diff}"
    );
    // The rules in the settings file have the name `b.py`, but its text must not be there.
    assert!(
        !diff.contains("KEY = 4") && !diff.contains("b.py @"),
        "{diff}"
    );
}

#[cfg(unix)]
#[test]
fn symbolic_links_do_not_avoid_a_rule() {
    let b = Bed::new(&[(".env", "KEY=1\n")]);
    let dir = b.dir.path();
    fs::create_dir(dir.join("real")).unwrap();
    fs::write(dir.join("real/a"), "KEY=1\n").unwrap();
    std::os::unix::fs::symlink(dir.join(".env"), dir.join("plain.txt")).unwrap();
    std::os::unix::fs::symlink(dir.join("real"), dir.join("link")).unwrap();
    rules(
        dir,
        "settings.json",
        json!(["Read(.env)", "Read(/link/**)"]),
    );
    for target in ["plain.txt", "link/a", "real/a"] {
        let e = ops::read(&b.ws, &from(json!({"targets": [target]}))).unwrap_err();
        assert!(e.contains("deny rule"), "{target}: {e}");
    }
}

#[test]
fn settings_files() {
    let b = Bed::new(&[("a.txt", "1\n")]);
    let dir = b.dir.path();
    // Damaged settings must not open the files that they protect.
    fs::create_dir(dir.join(".claude")).unwrap();
    fs::write(dir.join(".claude/settings.json"), "{").unwrap();
    let e = ops::read(&b.ws, &from(json!({"targets": ["a.txt"]}))).unwrap_err();
    assert!(e.contains("cannot read the deny rules"), "{e}");
    fs::write(dir.join(".claude/settings.json"), "\u{feff}{}").unwrap();
    b.read(json!(["a.txt"]));

    // A session in a subdirectory, and the user settings.
    fs::create_dir_all(dir.join("sub")).unwrap();
    fs::create_dir(dir.join(".git")).unwrap();
    fs::write(dir.join("sub/x.key"), "1\n").unwrap();
    fs::write(dir.join("sub/x.pem"), "1\n").unwrap();
    rules(dir, "settings.json", json!(["Read(*.key)"]));
    let user = tempfile::tempdir().unwrap();
    fs::write(
        user.path().join("settings.json"),
        r#"{"permissions":{"deny":["Read(*.pem)"]}}"#,
    )
    .unwrap();
    for file in ["x.key", "x.pem"] {
        let out = Command::new(env!("CARGO_BIN_EXE_anchor"))
            .args(["read", file])
            .current_dir(dir.join("sub"))
            .env("CLAUDE_CONFIG_DIR", user.path())
            .output()
            .unwrap();
        assert!(!out.status.success() && out.stdout.is_empty(), "{file}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("deny rule"));
    }
}
