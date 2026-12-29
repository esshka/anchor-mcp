//! `no matches` must be true, and a search must not read or keep more than it shows.
mod common;
use std::fs;

use anchor_mcp::doc::Doc;
use anchor_mcp::store::Workspace;
use anchor_mcp::{ops, review};
use common::{Bed, from};
use serde_json::{Value, json};

fn search(ws: &Workspace, p: Value) -> String {
    review::search(ws, &from(p)).unwrap().replace('\\', "/")
}

/// The files with matches, in the sequence of the answer.
fn files(out: &str) -> Vec<&str> {
    let titles = out.lines().filter_map(|l| l.split_once(" @"));
    titles.map(|(name, _)| name).collect()
}

fn tree() -> Bed {
    let b = Bed::new(&[("c.rs", "hit\n")]);
    for dir in ["src/sub", "lib/sub"] {
        fs::create_dir_all(b.dir.path().join(dir)).unwrap();
    }
    for file in ["src/a.rs", "src/sub/b.rs", "lib/sub/d.rs"] {
        b.write(file, "hit\n");
    }
    b
}

#[test]
fn a_glob_with_a_directory_starts_at_the_working_directory() {
    let b = tree();
    let cases: &[(&str, &str, &[&str])] = &[
        ("src", "src/**/*.rs", &["src/a.rs", "src/sub/b.rs"]),
        ("src", "src/*.rs", &["src/a.rs"]),
        ("src/sub", "src/**/*.rs", &["src/sub/b.rs"]),
        ("src", "*.rs", &["src/a.rs", "src/sub/b.rs"]),
        ("src", "**/sub/*.rs", &["src/sub/b.rs"]),
        ("src", "!src/sub/**", &["src/a.rs"]),
        (".", "src/*.rs", &["src/a.rs"]),
    ];
    for (path, glob, want) in cases {
        let out = search(
            &b.ws,
            json!({"pattern": "hit", "paths": [path], "glob": glob}),
        );
        assert_eq!(files(&out), *want, "{path} {glob}: {out}");
    }
}

#[test]
fn outside_the_working_directory_a_glob_starts_at_the_path() {
    let b = tree();
    let top = b.dir.path();
    let ws = Workspace::new(&top.join("src"), &[top.into()]).unwrap();
    let out = search(
        &ws,
        json!({"pattern": "hit", "paths": ["../lib"], "glob": "sub/*.rs"}),
    );
    assert!(out.contains("lib/sub/d.rs @"), "{out}");
}

#[test]
fn an_answer_says_that_the_glob_has_no_files() {
    let b = tree();
    for glob in ["*.rss", "sub/*.rs"] {
        let out = search(
            &b.ws,
            json!({"pattern": "hit", "paths": ["src"], "glob": glob}),
        );
        assert_eq!(
            out,
            format!("no matches: no file agrees with the glob `{glob}`")
        );
    }
    let out = search(&b.ws, json!({"pattern": "absent", "glob": "*.rs"}));
    assert_eq!(out, "no matches");
}

#[test]
fn a_search_keeps_only_the_files_that_it_shows() {
    let b = tree();
    let is_known = |file: &str| {
        let path = b.ws.resolve(file).unwrap();
        let version = Doc::new(b.text(file), &path).version;
        b.ws.snapshot(&path, version).is_some()
    };
    let out = search(&b.ws, json!({"pattern": "hit", "budget": 0}));
    assert!(out.contains("src/a.rs (1 matches)"), "{out}");
    assert!(!is_known("src/a.rs"));
    search(&b.ws, json!({"pattern": "absent"}));
    assert!(!is_known("src/a.rs"));
    search(&b.ws, json!({"pattern": "hit", "paths": ["src"]}));
    assert!(is_known("src/a.rs") && !is_known("c.rs"));
}

#[test]
fn a_search_skips_large_and_binary_files() {
    let late = format!("hit\n{}\0", "x".repeat(20_000));
    let b = Bed::new(&[
        ("a_early.bin", "hit\n\0"),
        ("b_late.bin", &late),
        ("c_large.txt", &"hit\n".repeat(3_000_000)),
        ("d_mark.txt", "\u{feff}hit\r\nno\r\n"),
    ]);
    let out = search(&b.ws, json!({"pattern": "^hit$", "regex": true}));
    assert_eq!(files(&out), ["d_mark.txt"], "{out}");
    assert!(
        out.lines()
            .any(|l| l.starts_with("1:") && l.ends_with("|hit"))
    );
    for file in ["a_early.bin", "b_late.bin"] {
        let e = ops::read(&b.ws, &from(json!({"targets": [file]}))).unwrap_err();
        assert!(e.contains("binary file"), "{e}");
    }
}

#[test]
fn a_wrong_symbol_name_gives_similar_names() {
    let types = ["Alpha", "Beta", "Gamma", "Zeta"];
    let of = |t: &&str| format!("struct {t};\nimpl {t} {{\n    fn save(&self) {{}}\n}}\n");
    let code: String = types.iter().map(of).collect();
    let b = Bed::new(&[("a.rs", &format!("fn outline() {{}}\n{code}"))]);
    let read = |name: &str| {
        let target = format!("a.rs::{name}");
        ops::read(&b.ws, &from(json!({"targets": [target]}))).unwrap_err()
    };
    let similar = |list: &str| format!(". Similar names: {list}");
    for (name, want) in [
        ("outlne", similar("outline")),
        // The scope selects between equal names.
        ("Zeta::sav", similar("Zeta::save, Alpha::save, Beta::save")),
        // A correct name in a wrong scope.
        (
            "UserRepository::save",
            similar("Alpha::save, Beta::save, Gamma::save"),
        ),
        ("xyz", String::new()),
    ] {
        assert_eq!(
            read(name),
            format!("a.rs::{name}: no symbol `{name}`{want}")
        );
    }
    let edits = json!([{"op": "delete", "at": "outlne"}]);
    let e = b
        .edit(json!({"path": "a.rs", "version": b.version("a.rs"), "edits": edits}))
        .unwrap_err();
    assert!(e.contains("Similar names: outline"), "{e}");
}
