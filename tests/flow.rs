//! A line keeps its place in `if`, `match`, loops, and `try`.
mod common;
use common::Bed;
use serde_json::json;

const MOVED: [&str; 3] = ["prepare", "submit", "finish"];

/// Fills `A` and `B`, which stand alone on their lines, with calls.
fn fill(text: &str, a: &[&str], b: &[&str]) -> String {
    let mut out = String::new();
    for line in text.lines() {
        // `A;` is for a language that needs the `;`.
        let mark = line.trim();
        let end = &mark[mark.trim_end_matches(';').len()..];
        let calls = match mark.trim_end_matches(';') {
            "A" => a,
            "B" => b,
            _ => {
                out += &format!("{line}\n");
                continue;
            }
        };
        let indent = &line[..line.len() - mark.len()];
        for c in calls {
            out += &format!("{indent}{c}(){end}\n");
        }
    }
    out
}

/// Edits the line `submit()` of `old` after a different agent wrote `new`.
fn edit(file: &str, old: &str, new: &str) -> (Result<String, String>, String) {
    let b = Bed::new(&[(file, old)]);
    let is_call = |l: &str| l.trim().trim_end_matches(';') == "submit()";
    let row = old.lines().position(is_call).unwrap() + 1;
    let (v, at) = (b.version(file), b.at(file, row));
    b.write(file, new);
    let line = old
        .lines()
        .nth(row - 1)
        .unwrap()
        .replace("submit", "simulate");
    let edits = json!([{"op": "replace", "at": at, "text": line}]);
    let p = json!({"path": file, "version": v, "edits": edits, "dry_run": false});
    (b.edit(p), b.text(file))
}

const CASES: [(&str, &str); 40] = [
    (
        "a.rs",
        "fn go(t: bool) {\n    if t {\n        A\n    } else {\n        B\n    }\n}\n",
    ),
    (
        "b.rs",
        "fn go(t: u8) {\n    match t {\n        1 => {\n            A\n        }\n        2 => {\n            B\n        }\n        _ => {}\n    }\n}\n",
    ),
    (
        "c.rs",
        "fn go(t: u8) {\n    while t {\n        A\n    }\n    loop {\n        B\n    }\n}\n",
    ),
    (
        "a.go",
        "package a\n\nfunc a(t bool) {\n\tif t {\n\t\tA\n\t} else {\n\t\tB\n\t}\n}\n",
    ),
    (
        "b.go",
        "package a\n\nfunc a(t int) {\n\tswitch t {\n\tcase 1:\n\t\tA\n\tdefault:\n\t\tB\n\t}\n}\n",
    ),
    (
        "c.go",
        "package a\n\nfunc a(t int) {\n\tselect {\n\tcase <-x:\n\t\tA\n\tcase <-y:\n\t\tB\n\t}\n}\n",
    ),
    (
        "a.ts",
        "function a(t) {\n  if (t) {\n    A\n  } else {\n    B\n  }\n}\n",
    ),
    (
        "b.js",
        "function a(t) {\n  switch (t) {\n    case 1:\n      A\n      break\n    case 2:\n      B\n      break\n  }\n}\n",
    ),
    (
        "c.js",
        "function a(t) {\n  try {\n    A\n  } catch (e) {\n    B\n  }\n}\n",
    ),
    (
        "d.js",
        "function a(t) {\n  if (t) {\n    A\n  } else if (u) {\n    B\n  }\n}\n",
    ),
    (
        "a.py",
        "def a(t):\n    if t:\n        A\n    else:\n        B\n",
    ),
    (
        "b.py",
        "def a(t):\n    if t:\n        x()\n    elif u:\n        A\n    elif v:\n        B\n",
    ),
    (
        "c.py",
        "def a(t):\n    try:\n        A\n    except E:\n        B\n",
    ),
    (
        "a.rb",
        "def a(t)\n  if t\n    A\n  else\n    B\n  end\nend\n",
    ),
    (
        "b.rb",
        "def a(t)\n  case t\n  when 1\n    A\n  when 2\n    B\n  end\nend\n",
    ),
    (
        "c.rb",
        "def a(t)\n  begin\n    A\n  rescue E\n    B\n  ensure\n    z()\n  end\nend\n",
    ),
    (
        "a.clj",
        "(defn a [t]\n  (if t\n    (do\n      A\n      nil)\n    (do\n      B\n      nil)))\n",
    ),
    (
        "b.clj",
        "(defn a [t]\n  (cond\n    (= t 1) (do\n      A\n      nil)\n    :else (do\n      B\n      nil)))\n",
    ),
    (
        "c.clj",
        "(defn a [t]\n  (case t\n    1 (do\n      A\n      nil)\n    (do\n      B\n      nil)))\n",
    ),
    (
        "d.clj",
        "(defn a [t]\n  (try\n    (do\n      A\n      nil)\n    (catch E e\n      B\n      nil)))\n",
    ),
    (
        "a.dart",
        "void a(t) {\n  if (t) {\n    A;\n  } else {\n    B;\n  }\n}\n",
    ),
    (
        "b.dart",
        "void a(t) {\n  switch (t) {\n    case 1:\n      A;\n    default:\n      B;\n  }\n}\n",
    ),
    (
        "c.dart",
        "void a(t) {\n  try {\n    A;\n  } on E {\n    B;\n  }\n}\n",
    ),
    (
        "d.dart",
        "void a(t) {\n  try {\n    x();\n  } on E {\n    A;\n  } on F catch (e) {\n    B;\n  }\n}\n",
    ),
    (
        "a.swift",
        "func a(t: Bool) {\n    if t {\n        A\n    } else {\n        B\n    }\n}\n",
    ),
    (
        "b.swift",
        "func a(t: Bool) {\n    if t {\n        A\n    } else if u {\n        B\n    }\n}\n",
    ),
    (
        "c.swift",
        "func a(t: Int) {\n    switch t {\n    case 1:\n        A\n    default:\n        B\n    }\n}\n",
    ),
    (
        "d.swift",
        "func a(t: Int) {\n    do {\n        A\n    } catch {\n        B\n    }\n}\n",
    ),
    (
        "e.swift",
        "func a(t: Bool) {\n    guard t else {\n        A\n        return\n    }\n    B\n}\n",
    ),
    (
        "a.kt",
        "fun a(t: Boolean) {\n    if (t) {\n        A\n    } else {\n        B\n    }\n}\n",
    ),
    (
        "b.kt",
        "fun a(t: Int) {\n    when (t) {\n        1 -> {\n            A\n        }\n        else -> {\n            B\n        }\n    }\n}\n",
    ),
    (
        "c.kt",
        "fun a(t: Int) {\n    try {\n        A\n    } catch (e: E) {\n        B\n    }\n}\n",
    ),
    (
        "f.swift",
        "func a() {\n    #if DEBUG\n    A\n    #else\n    B\n    #endif\n}\n",
    ),
    (
        "g.swift",
        "func a() {\n    #if os(iOS)\n    x()\n    #elseif os(macOS)\n    A\n    #else\n    B\n    #endif\n}\n",
    ),
    (
        "h.swift",
        "func a() {\n    #if DEBUG\n    A\n    #endif\n    B\n}\n",
    ),
    (
        "i.swift",
        "func a() {\n    #if DEBUG\n    #if X\n    x()\n    #endif\n    A\n    #else\n    if t {\n        B\n    }\n    #endif\n}\n",
    ),
    (
        "a.cpp",
        "void go(int t) {\n    if (t) {\n        A;\n    } else {\n        B;\n    }\n}\n",
    ),
    (
        "b.cpp",
        "void go(int t) {\n    switch (t) {\n    case 1:\n        A;\n        break;\n    case 2:\n        B;\n        break;\n    }\n}\n",
    ),
    (
        "c.cpp",
        "void go() {\n    try {\n        A;\n    } catch (const E& e) {\n        B;\n    }\n}\n",
    ),
    (
        "d.cpp",
        "void go() {\n#ifdef X\n    A;\n#else\n    B;\n#endif\n}\n",
    ),
];

#[test]
fn a_line_does_not_move_to_a_different_branch() {
    for (file, text) in CASES {
        for (from, to) in [
            (
                fill(text, &MOVED, &["save"]),
                fill(text, &["check"], &MOVED),
            ),
            (
                fill(text, &["save"], &MOVED),
                fill(text, &MOVED, &["check"]),
            ),
        ] {
            let (result, after) = edit(file, &from, &to);
            let e = result.expect_err(file);
            assert!(e.contains("stale"), "{file}: {e}");
            assert_eq!(after, to);
        }
    }
}

#[test]
fn a_line_in_the_same_branch_still_moves() {
    for (file, text) in CASES {
        let old = fill(text, &MOVED, &["save"]);
        // More lines in both branches. For Go, the first line stays the package.
        let new = fill(
            text,
            &["log", "prepare", "submit", "finish", "log"],
            &["load", "save"],
        );
        let (result, after) = edit(file, &old, &new);
        let out = result.expect(file);
        assert!(out.contains("(moved "), "{file}: {out}");
        assert_eq!(after, new.replacen("submit()", "simulate()", 1), "{file}");
    }
}

#[test]
fn a_changed_condition_makes_the_line_stale() {
    for (file, text, condition, other) in [
        ("a.rs", CASES[0].1, "if t ", "if !t "),
        ("b.rs", CASES[1].1, "1 =>", "3 =>"),
        ("a.ts", CASES[6].1, "(t) {\n    A", "(!t) {\n    A"),
        ("a.py", CASES[10].1, "if t:", "if not t:"),
        ("a.rb", CASES[13].1, "if t", "unless t"),
        ("a.dart", CASES[20].1, "if (t)", "if (!t)"),
        ("a.swift", CASES[24].1, "if t ", "if !t "),
        ("a.kt", CASES[29].1, "if (t)", "if (!t)"),
        ("f.swift", CASES[32].1, "#if DEBUG", "#if !DEBUG"),
        ("a.cpp", CASES[36].1, "if (t)", "if (!t)"),
        ("d.cpp", CASES[39].1, "#ifdef X", "#ifndef X"),
        (
            "m.rb",
            "def a(t)\n  [\n    A\n  ].x if t\nend\n",
            "if t",
            "if u",
        ),
        (
            "w.js",
            "function a(t) {\n  do {\n    A\n  } while (t)\n}\n",
            "while (t)",
            "while (u)",
        ),
    ] {
        let old = fill(text, &MOVED, &["save"]);
        let new = fill(&text.replace(condition, other), &MOVED, &["save"]);
        assert_ne!(old, new, "{file}");
        let (result, after) = edit(file, &old, &new);
        assert!(result.expect_err(file).contains("stale"));
        assert_eq!(after, new);
    }
}
