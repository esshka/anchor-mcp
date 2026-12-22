mod common;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use anchor_mcp::{ops, review};
use common::{Bed, from};
use serde_json::{Value, json};

const RS: &str = "use a;\n\nstruct P;\n\nimpl P {\n    fn x(&self) -> i32 {\n        let long = 1;\n        long\n    }\n    fn y(&self) -> i32 {\n        2 + 2 + 200\n    }\n}\n\nimpl Clone for P {\n    fn clone(&self) -> P {\n        P\n    }\n}\n";
const GO: &str = "package a\n\n// T doc\ntype T struct {\n\tA int\n}\n\nconst (\n\tX = 1\n\tY = 2\n)\n\nfunc (t *T) Run(a int) error {\n\treturn nil\n}\n\nfunc Map[K any](k K) {}\n";
const TS: &str = "import x from 'x';\nexport interface I { a: string }\nexport default class C {\n  f = () => { return 1; };\n  static async g(a: string): Promise<void> {\n  }\n}\nexport const h = (a: number) => {\n  return a;\n};\nnamespace N {\n  export function k() {}\n}\n";
const JS: &str = "class A {\n  #p = 1;\n  m() {}\n}\nfunction* gen() {}\n";
const PY: &str = "import os\nX = 1\n\n@dec\ndef f(a):\n    return a\n\nclass K(B):\n    y = 2\n    async def m(self):\n        pass\n";

const RB: &str = "X = 1\nclass A < B\n  def m; end\n  def self.n = 1\nend\n";

fn names(b: &Bed, file: &str) -> String {
    let out = review::outline(&b.ws, &from(json!({"paths": [file], "map": true}))).unwrap();
    out.split_once(": ").unwrap().1.to_string()
}

#[test]
fn outline_of_each_language() {
    let b = Bed::new(&[
        ("a.rs", RS),
        ("a.go", GO),
        ("a.ts", TS),
        ("a.js", JS),
        ("a.py", PY),
        ("a.rb", RB),
        ("a.md", "x\n"),
    ]);
    assert_eq!(
        names(&b, "a.rs"),
        "P, impl P, P::x, P::y, impl Clone for P, impl Clone for P::clone"
    );
    assert_eq!(names(&b, "a.go"), "T, X, Y, T::Run, Map");
    assert_eq!(names(&b, "a.ts"), "I, C, C::f, C::g, h, N, N::k");
    assert_eq!(names(&b, "a.js"), "A, A::#p, A::m, gen");
    assert_eq!(names(&b, "a.py"), "X, f, K, K::y, K::m");
    assert_eq!(names(&b, "a.rb"), "X, A, A::m, A::n");
    let out = review::outline(&b.ws, &from(json!({"paths": ["a.go", "a.py", "a.md"]}))).unwrap();
    assert!(out.contains("13-15 func (t *T) Run(a int) error"), "{out}");
    assert!(out.contains("4-6 @dec def f(a):"), "{out}");
    assert!(out.contains("  10-11 async def m(self):"), "{out}");
    assert!(out.contains("no outline"), "{out}");
    let doc = b.ws.load(&b.ws.resolve("a.go").unwrap()).unwrap();
    assert_eq!(doc.parsed().unwrap().find("T")[0].start, 2);
}

#[test]
fn an_ambiguous_symbol_lists_the_candidates() {
    let b = Bed::new(&[(
        "a.rs",
        &format!("{RS}struct Q;\nimpl Q {{\n    fn x() {{}}\n}}\n"),
    )]);
    let e = ops::read(&b.ws, &from(json!({"targets": ["a.rs::x"]}))).unwrap_err();
    assert!(e.contains("P::x 6:") && e.contains("Q::x"), "{e}");
    assert!(
        b.read(json!(["a.rs::P::clone"]))
            .contains("# impl Clone for P::clone")
    );
}

#[test]
fn budget_gives_targets_to_continue() {
    let long: String = (0..100).map(|i| format!("some text {i}\n")).collect();
    let b = Bed::new(&[("a.txt", &long), ("b.txt", "b\n")]);
    let p = json!({"targets": ["a.txt", "b.txt"], "budget": 200});
    let out = ops::read(&b.ws, &from(p)).unwrap();
    assert!(out.len() < 700, "{}", out.len());
    let rest = out
        .lines()
        .last()
        .unwrap()
        .strip_prefix("omitted (budget): ")
        .unwrap();
    let (first, second) = rest.split_once(' ').unwrap();
    assert_eq!(second, "b.txt");
    let next: usize = first["a.txt:".len()..]
        .split_once('-')
        .unwrap()
        .0
        .parse()
        .unwrap();
    assert!(out.contains(&format!("some text {}\n", next - 2)));
    assert!(b.read(json!([first])).ends_with("some text 99"));
}

#[test]
fn delta_shows_only_changes() {
    let b = Bed::new(&[("a.txt", "1\n2\n3\n4\n5\n")]);
    let v = b.version("a.txt");
    let delta = || ops::read(&b.ws, &from(json!({"targets": ["a.txt"], "since": v})));
    assert!(delta().unwrap().ends_with("unchanged"));
    b.write("a.txt", "1\ntwo\n3\n5\n6\n");
    let out = delta().unwrap();
    let rows: Vec<_> = out
        .lines()
        .skip(1)
        .map(|l| l.split(':').next().unwrap())
        .collect();
    assert_eq!(rows, ["~2", "-4", "+5"]);
    let bad = json!({"targets": ["a.txt"], "since": "00000000"});
    assert!(
        ops::read(&b.ws, &from(bad))
            .unwrap_err()
            .contains("not known")
    );
}

#[test]
fn search_gives_anchors_for_an_edit() {
    let b = Bed::new(&[("a.rs", RS), ("b.txt", "long\n")]);
    let find = |p: Value| review::search(&b.ws, &from(p)).unwrap();
    let out = find(json!({"pattern": "long", "glob": "*.rs"}));
    assert!(
        !out.contains("b.txt") && out.contains("# P::x\n7:"),
        "{out}"
    );
    let version = out.split_once(" @").unwrap().1[..8].to_string();
    let at = out.lines().last().unwrap().split_once('|').unwrap().0;
    b.edit(json!({"path": "a.rs", "version": version, "edits": [{"op": "replace", "at": at, "text": "        9"}]}))
        .unwrap();
    assert!(b.text("a.rs").contains("let long = 1;\n        9\n"));
    let out =
        find(json!({"pattern": "^FN|2 \\+", "regex": true, "ignore_case": true, "context": 1}));
    assert_eq!(out.lines().filter(|l| l.contains('|')).count(), 3, "{out}");
    assert_eq!(find(json!({"pattern": "absent"})), "no matches");
}

#[test]
fn verify_reports_each_state() {
    let b = Bed::new(&[("a.rs", RS)]);
    let v = b.version("a.rs");
    let (l1, l8) = (b.at("a.rs", 1), b.at("a.rs", 8));
    b.write(
        "a.rs",
        &format!("// n\n{}}}\n", RS.replace("use a", "use b")),
    );
    let p = json!({"path": "a.rs", "version": v, "anchors": [l1, l8, "P::x"]});
    let out = ops::verify(&b.ws, &from(p)).unwrap();
    let rows: Vec<_> = out.lines().collect();
    assert!(rows[1].starts_with("invalid 1:"), "{out}");
    assert!(rows[2].starts_with(&format!("moved {l8} -> 9:")), "{out}");
    assert_eq!(rows[3], "ok P::x");
    assert!(rows[4].starts_with("syntax error"), "{out}");
}

#[test]
fn semantic_diff_against_git() {
    let b = Bed::new(&[
        ("a.rs", RS),
        ("gone.rs", "fn g() {}\n"),
        ("b.txt", "1\n2\n"),
    ]);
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
            .arg(b.dir.path())
            .args(id)
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
    };
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "x"]);
    let run = |p: Value| review::diff(&b.ws, &from(p));
    assert_eq!(run(json!({})).unwrap(), "no changes against HEAD");
    let new = RS
        .replace("fn x(&self)", "fn renamed(&self)")
        .replace("2 + 200", "3")
        .replace("fn clone(&self) -> P", "fn clone(&self) -> Self")
        .replace("struct P;", "struct P;\nfn added() {}")
        .replace("use a", "use b")
        .replace("impl P {\n", "impl P {\n    /// Doc.\n    fn z() {}\n");
    b.write("a.rs", &new);
    b.write("new.py", "def f(): pass\n");
    b.write("b.txt", "1\n3\n");
    std::fs::remove_file(b.dir.path().join("gone.rs")).unwrap();
    let out = run(json!({})).unwrap();
    for want in [
        "rename P::x -> P::renamed",
        "+ added 4-4",
        "body P::y 13-15\n  -11|        2 + 2 + 200\n  +14:",
        "signature impl Clone for P::clone 19-21: fn clone(&self) -> P -> fn clone(&self) -> Self",
        "lines outside symbols changed",
        "gone.rs deleted",
        "lines (new file)\n1-1 def f():",
        "-2|2\n+2:",
    ] {
        assert!(out.contains(want), "no `{want}` in:\n{out}");
    }
    assert!(!out.contains("body impl P"), "{out}");
    assert!(
        !out.contains("- P::x") && !out.contains("body P::renamed"),
        "{out}"
    );
    assert!(
        run(json!({"paths": ["a.rs"], "text": true}))
            .unwrap()
            .contains("-1|use a;")
    );
    assert!(run(json!({"base": "nope", "paths": ["a.rs"]})).is_err());
    assert!(run(json!({"base": "--output=x"})).is_err());
}

#[test]
fn mcp_session_over_stdio() {
    let b = Bed::new(&[("a.rs", RS)]);
    let mut server = Command::new(env!("CARGO_BIN_EXE_anchor"))
        .arg("mcp")
        .current_dir(b.dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = server.stdin.take().unwrap();
    let mut output = BufReader::new(server.stdout.take().unwrap()).lines();
    let mut call = |id: i32, method: &str, params: Value| -> Value {
        let msg = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        writeln!(input, "{msg}").unwrap();
        if id == 1 {
            let _ = output.by_ref();
        }
        let answer: Value = serde_json::from_str(&output.next().unwrap().unwrap()).unwrap();
        if id == 1 {
            writeln!(
                input,
                r#"{{"jsonrpc":"2.0","method":"notifications/initialized"}}"#
            )
            .unwrap();
        }
        assert_eq!(answer["id"], id);
        answer["result"].clone()
    };
    let hello = json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}});
    let info = call(1, "initialize", hello);
    assert_eq!(info["serverInfo"]["name"], "anchor");
    let tools = call(2, "tools/list", json!({}));
    assert_eq!(tools["tools"].as_array().unwrap().len(), 6);
    let read = call(
        3,
        "tools/call",
        json!({"name": "anchor_read", "arguments": {"targets": ["a.rs::P::y"]}}),
    );
    let text = read["content"][0]["text"].as_str().unwrap();
    let version = &text.split_once(" @").unwrap().1[..8];
    let edit = |body: &str| {
        json!({"name": "anchor_edit", "arguments": {"files": [{"path": "a.rs", "version": version,
        "edits": [{"op": "replace_body", "at": "P::y", "text": body}]}]}})
    };
    let bad = call(4, "tools/call", edit("("));
    assert_eq!(bad["isError"], true);
    let good = call(5, "tools/call", edit("7"));
    assert_ne!(good["isError"], true, "{good}");
    assert!(b.text("a.rs").contains("        7\n"));
    let outside = call(
        6,
        "tools/call",
        json!({"name": "anchor_read", "arguments": {"targets": ["/etc/hosts"]}}),
    );
    assert_eq!(outside["isError"], true);
    drop(input);
    assert!(server.wait().unwrap().success());
}

#[test]
fn cli_reads_and_edits() {
    let b = Bed::new(&[("a.rs", RS)]);
    let run = |args: &[&str], input: &str| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_anchor"))
            .args(args)
            .current_dir(b.dir.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        let out = c.wait_with_output().unwrap();
        (out.status.success(), String::from_utf8(out.stdout).unwrap())
    };
    let (ok, text) = run(&["read", "a.rs::P::y", "--compact"], "");
    assert!(
        ok && text.contains("\n    fn y(&self) -> i32 {\n"),
        "{text}"
    );
    let version = &text.split_once(" @").unwrap().1[..8];
    let edit = json!({"files": [{"path": "a.rs", "version": version, "edits": [{"op": "delete", "at": "P::y"}]}]});
    assert!(run(&["edit"], &edit.to_string()).0);
    assert!(!b.text("a.rs").contains("fn y"));
    assert!(!run(&["edit"], &edit.to_string()).0);
}
