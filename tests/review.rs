//! `anchor_diff` must not say that a change of the behavior is harmless.
mod common;
use std::process::Command;

use anchor_mcp::review;
use common::{Bed, from};
use serde_json::json;

const HARMLESS: &str = "only whitespace, comments, or order changed";

fn diff(file: &str, old: &str, new: &str) -> String {
    let b = Bed::new(&[(file, old)]);
    let git = "git init -q && git add . && git -c user.name=t -c user.email=t@t -c commit.gpgsign=false commit -qm x";
    let done = Command::new("sh")
        .args(["-c", git])
        .current_dir(b.dir.path())
        .status()
        .unwrap();
    assert!(done.success());
    b.write(file, new);
    review::diff(&b.ws, &from(json!({"paths": [file]}))).unwrap()
}

#[test]
fn a_change_of_the_behavior_is_shown() {
    for (file, old, new, want) in [
        (
            "a.rs",
            "#[cfg(test)]\nfn only_test() {}\n",
            "fn only_test() {}\n",
            "only_test",
        ),
        (
            "b.rs",
            "struct S;\nimpl S {\n    #[inline]\n    fn f() {}\n}\n",
            "struct S;\nimpl S {\n    #[cold]\n    fn f() {}\n}\n",
            "S::f",
        ),
        (
            "c.rs",
            "#[derive(Debug)]\n/// Doc.\nstruct S {\n    a: u8,\n}\n",
            "#[derive(Clone)]\n/// Doc.\nstruct S {\n    a: u8,\n}\n",
            "S ",
        ),
        (
            "d.rs",
            "const A: &str = \"a b\";\n",
            "const A: &str = \"a  b\";\n",
            "body A",
        ),
        (
            "e.rs",
            "const A: &str = \"a\\\\n  b\";\n",
            "const A: &str = \"a\\\\n b\";\n",
            "body A",
        ),
        (
            "a.py",
            "def spaces():\n    return \"a b\"\n",
            "def spaces():\n    return \"a  b\"\n",
            "body spaces",
        ),
        (
            "b.py",
            "def f():\n    '''\n    a\n    '''\n",
            "def f():\n    '''\n      a\n    '''\n",
            "body f",
        ),
        (
            "c.py",
            "def f():\n    if a:\n        b()\n        c()\n",
            "def f():\n    if a:\n        b()\n    c()\n",
            "body f",
        ),
        (
            "d.py",
            "if a:\n    b()\n    c()\n",
            "if a:\n    b()\nc()\n",
            "outside symbols",
        ),
        ("e.py", "x('a b')\n", "x('a  b')\n", "outside symbols"),
        (
            "a.js",
            "function f() {\n  return a;\n}\n",
            "function f() {\n  return\n  a;\n}\n",
            "body f",
        ),
        (
            "b.js",
            "function f() {\n  return `a ${b} c`;\n}\n",
            "function f() {\n  return `a ${b}  c`;\n}\n",
            "body f",
        ),
        (
            "c.js",
            "function f() {\n  return /a b/;\n}\n",
            "function f() {\n  return /a  b/;\n}\n",
            "body f",
        ),
        (
            "a.ts",
            "class A {\n  @x() m() {}\n}\n",
            "class A {\n  @y() m() {}\n}\n",
            "A",
        ),
        (
            "a.go",
            "package a\n\nfunc F() string {\n\treturn `a b`\n}\n",
            "package a\n\nfunc F() string {\n\treturn `a  b`\n}\n",
            "body F",
        ),
        (
            "b.go",
            "package a\n\ntype T struct {\n\tA int\n}\n",
            "package a\n\ntype T struct {\n\tA int8\n}\n",
            "body T",
        ),
        (
            "a.rb",
            "def f\n  \"a b\"\nend\n",
            "def f\n  \"a  b\"\nend\n",
            "body f",
        ),
        (
            "b.rb",
            "def f\n  <<~T\n    a b\n  T\nend\n",
            "def f\n  <<~T\n    a  b\n  T\nend\n",
            "body f",
        ),
    ] {
        let out = diff(file, old, new);
        assert!(
            out.contains(want) && !out.contains(HARMLESS),
            "{file}: {out}"
        );
    }
}

#[test]
fn a_change_of_the_format_is_harmless() {
    for (file, old, new) in [
        (
            "a.rs",
            "#[cfg(test)]\nfn f(a: u8, b: u8) { g(a, b) }\nconst A: [u8; 2] = [1, 2];\n",
            "#[cfg( test )]\n// note\nfn f(\n    a: u8,\n    b: u8\n) {\n    g(a,\n      b)\n}\n\nconst A: [u8; 2] = [\n    1, 2\n];\n",
        ),
        (
            "b.rs",
            "fn a() { 1 }\nfn b() { 2 }\n",
            "fn b() { 2 }\nfn a() { 1 }\n",
        ),
        (
            "a.py",
            "def f(a):\n  if a:\n    b(\"x y\")\nx = [1, 2]\n",
            "def f( a ):\n    if a:\n\n        b(\"x y\")\nx = [1,\n     2]\n",
        ),
        (
            "a.ts",
            "export const f = (a: T) => { return a; };\n",
            "export const f = (a: T) => {\n  return a;\n};\n",
        ),
        (
            "a.go",
            "package a\n\nfunc F(a int) { g(a) }\n",
            "package a\n\nfunc F(a int) {\n\tg(a)\n}\n",
        ),
        (
            "a.rb",
            "class A\n  def f(a); g(a); end\nend\n",
            "class A\n  def f(a)\n    g(a)\n  end\nend\n",
        ),
        (
            "a.clj",
            "(defn f [x] (g {:a 1, :b 2} x))\n",
            "(defn f\n  [x]\n  (g {:a 1\n      :b 2}\n     x))\n",
        ),
    ] {
        let out = diff(file, old, new);
        assert!(out.contains(HARMLESS), "{file}: {out}");
    }
}

#[test]
fn a_new_file_shows_its_text() {
    let b = Bed::new(&[("old.txt", "1\n")]);
    let sh = |script: &str| {
        let done = Command::new("sh")
            .args(["-c", script])
            .current_dir(b.dir.path())
            .status()
            .unwrap();
        assert!(done.success());
    };
    sh(
        "git init -q && git add . && git -c user.name=t -c user.email=t@t -c commit.gpgsign=false commit -qm x",
    );
    b.write("extra.txt", "visible new text\n");
    b.write("added.rs", "fn f() {\n    1\n}\n");
    b.write("empty.txt", "");
    b.write("big.txt", &"line\n".repeat(5000));
    sh("git add added.rs");
    let run = |p: serde_json::Value| review::diff(&b.ws, &from(p)).unwrap();
    for file in ["extra.txt", "added.rs", "empty.txt"] {
        let one = run(json!({"paths": [file], "text": true}));
        let all = run(json!({"text": true, "budget": 1_000_000}));
        assert!(all.contains(&one), "{one}\n{all}");
        assert!(one.lines().next().unwrap().ends_with("(new file)"), "{one}");
        let rows: String = one
            .lines()
            .skip(1)
            .map(|l| format!("{}\n", l.split_once('|').unwrap().1))
            .collect();
        assert_eq!(rows, b.text(file));
    }
    let at = run(json!({"paths": ["extra.txt"], "text": true}));
    let at = at.lines().nth(1).unwrap().split('|').next().unwrap();
    assert_eq!(at[1..], b.at("extra.txt", 1));
    let big = run(json!({"paths": ["big.txt"], "text": true, "budget": 200}));
    assert!(
        big.len() <= 600 && big.contains("omitted (budget)"),
        "{big}"
    );
    let symbols = run(json!({"paths": ["added.rs"]}));
    assert!(symbols.contains("1-3 fn f()") && !symbols.contains("+1"));
}
