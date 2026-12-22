//! Edits that must not reach code that the caller did not select.
mod common;
use anchor_mcp::ops;
use common::{Bed, from};
use serde_json::{Value, json};

const ORDERS: &str = "fn preview() {\n    prepare();\n    submit();\n    finish();\n}\nfn publish() {\n    prepare();\n    save();\n    finish();\n}\n";

fn call(file: &str, version: Option<&str>, edit: Value) -> Value {
    json!({"path": file, "version": version, "edits": [edit]})
}

/// The edit and the check of the anchor must both fail, and the file must not change.
fn rejected(b: &Bed, file: &str, version: Option<&str>, edit: Value) {
    let before = b.text(file);
    let p = json!({"path": file, "version": version, "anchors": [edit["at"]]});
    let checked = ops::verify(&b.ws, &from(p)).unwrap();
    assert!(checked.contains("\ninvalid "), "{checked}");
    let e = b.edit(call(file, version, edit)).unwrap_err();
    assert!(e.contains("nothing written"), "{e}");
    assert_eq!(b.text(file), before);
}

#[test]
fn a_line_does_not_move_to_a_different_function() {
    // The same exchange in code with symbols, in text without symbols, and in one function.
    let one = ORDERS.replace("}\nfn publish() {\n", "    middle();\n");
    for (file, text) in [("a.rs", ORDERS), ("a.txt", ORDERS), ("one.rs", &one)] {
        let b = Bed::new(&[(file, text)]);
        let (v, at) = (b.version(file), b.at(file, 3));
        b.write(
            file,
            &text.replace("submit", "validate").replace("save", "submit"),
        );
        rejected(
            &b,
            file,
            Some(&v),
            json!({"op": "replace", "at": at, "text": "    simulate();"}),
        );
    }
}

#[test]
fn a_line_follows_its_own_function() {
    let b = Bed::new(&[("a.rs", ORDERS)]);
    let (v, at) = (b.version("a.rs"), b.at("a.rs", 3));
    let (first, second) = ORDERS.split_at(ORDERS.find("fn publish").unwrap());
    // The function moved below the other one, and a different line in it changed.
    b.write(
        "a.rs",
        &format!(
            "{second}{}",
            first.replace("fn preview() {\n", "fn preview() {\n    log();\n")
        ),
    );
    let out = b
        .edit(call(
            "a.rs",
            Some(&v),
            json!({"op": "replace", "at": at, "text": "    simulate();"}),
        ))
        .unwrap();
    assert!(out.contains("(moved 3 -> 9)"), "{out}");
    assert!(
        b.text("a.rs")
            .ends_with("    log();\n    prepare();\n    simulate();\n    finish();\n}\n")
    );
}

#[test]
fn a_checksum_does_not_select_a_different_class() {
    let a = "class A:\n    def run(self): return 1\n";
    let b = Bed::new(&[("s.py", a)]);
    let v = b.version("s.py");
    let shown = b.read(json!(["s.py::run"]));
    let sum = shown
        .lines()
        .nth(1)
        .unwrap()
        .rsplit_once('@')
        .unwrap()
        .1
        .to_string();
    b.write(
        "s.py",
        &format!(
            "{}class B:\n    def run(self): return 1\n",
            a.replace('1', "2")
        ),
    );
    for at in [
        "run".to_string(),
        format!("run@{sum}"),
        format!("A::run@{sum}"),
    ] {
        rejected(
            &b,
            "s.py",
            Some(&v),
            json!({"op": "replace_body", "at": at, "text": "return 3"}),
        );
    }
    rejected(
        &b,
        "s.py",
        None,
        json!({"op": "replace_body", "at": format!("run@{sum}"), "text": "return 3"}),
    );

    // The class moved and did not change.
    b.write(
        "s.py",
        &format!("class B:\n    def run(self): return 1\n{a}"),
    );
    rejected(
        &b,
        "s.py",
        Some(&v),
        json!({"op": "delete", "at": "run@00000000"}),
    );
    b.edit(call(
        "s.py",
        Some(&v),
        json!({"op": "replace_body", "at": format!("run@{sum}"), "text": "return 3"}),
    ))
    .unwrap();
    assert!(
        b.text("s.py")
            .ends_with("class A:\n    def run(self):\n        return 3\n")
    );
}

#[test]
fn an_old_snapshot_does_not_change_the_place_of_a_new_range() {
    let a = "A\nx\ny\nend A\n";
    let b = Bed::new(&[("t.txt", a)]);
    let range = |b: &Bed| b.read(json!(["t.txt:2-3"])).lines().nth(1).unwrap()[2..].to_string();
    let first = b.version("t.txt");
    range(&b);
    b.write("t.txt", &format!("B\nx\ny\nend B\n{a}"));
    let at = range(&b);
    let edit = json!({"op": "replace", "at": at, "text": "CHANGED"});
    rejected(&b, "t.txt", None, edit.clone());
    rejected(&b, "t.txt", Some("00000000"), edit.clone());
    let now = b.version("t.txt");
    b.edit(call("t.txt", Some(&now), edit.clone())).unwrap();
    assert_eq!(b.text("t.txt"), format!("B\nCHANGED\nend B\n{a}"));
    b.edit(call("t.txt", Some(&first), edit)).unwrap();
    assert_eq!(b.text("t.txt"), "B\nCHANGED\nend B\nA\nCHANGED\nend A\n");
}

#[test]
fn a_symbol_edit_keeps_the_code_next_to_it() {
    let shared = [
        (
            "a.rs",
            "fn first() {} /* separator */ fn second() {}\nfn last() {}\n",
            "first",
        ),
        ("b.rs", "fn first() {} #[inline] fn second() {}\n", "first"),
        (
            "c.rs",
            "fn first() {} /* open\n*/ fn second() {}\n",
            "first",
        ),
        ("a.ts", "export const a = 1, b = 2;\nconsole.log(b);\n", "a"),
        ("a.js", "let a = 1, b = 2;\n", "a"),
        (
            "b.js",
            "function a() {} /* x */ /* y */ function b() {}\n",
            "a",
        ),
        ("a.go", "package a\n\nvar a, b = 1, 2\n", "a"),
        ("b.go", "package a\n\nvar a = 1; var b = 2\n", "a"),
        ("c.go", "package a\n\nconst (\n\ta, b = 1, 2\n)\n", "a"),
        ("a.py", "a = b = 1\n", "a"),
        ("b.py", "a = 1; b = 2\n", "a"),
    ];
    for (file, text, name) in shared {
        let b = Bed::new(&[(file, text)]);
        let v = b.version(file);
        for edit in [
            json!({"op": "delete", "at": name}),
            json!({"op": "replace", "at": name, "text": "x"}),
        ] {
            let e = b.edit(call(file, Some(&v), edit)).unwrap_err();
            assert!(e.contains("shares"), "{file}: {e}");
        }
        assert_eq!(b.text(file), text);
    }
    for (file, text, name) in [
        ("a.rs", "fn first() {} // note\nfn last() {}\n", "first"),
        ("b.rs", "fn first() {} /* note */\nfn last() {}\n", "first"),
        ("a.ts", "const a = 1; // note\nfn();\n", "a"),
        ("a.py", "a = 1  # note\nb = 2\n", "a"),
    ] {
        let b = Bed::new(&[(file, text)]);
        let v = b.version(file);
        b.edit(call(file, Some(&v), json!({"op": "delete", "at": name})))
            .unwrap();
        assert_eq!(b.text(file), text.split_once('\n').unwrap().1);
    }
    // `substitute` changes the symbol only, not the full line.
    let b = Bed::new(&[("a.rs", "fn a() { x() } fn b() { x() }\n")]);
    let v = b.version("a.rs");
    b.edit(call(
        "a.rs",
        Some(&v),
        json!({"op": "substitute", "at": "a", "find": "x", "text": "y"}),
    ))
    .unwrap();
    assert_eq!(b.text("a.rs"), "fn a() { y() } fn b() { x() }\n");
}

#[test]
fn a_method_does_not_move_to_a_different_implementation() {
    let method = |n: u32| format!("    fn value(&self) -> u32 {{\n        {n}\n    }}\n");
    let part = |head: &str, n: u32| format!("{head} {{\n{}}}\n", method(n));
    // The first head is the one that the caller selects.
    for (mine, other, name) in [
        ("impl S<u8>", "impl S<u16>", "S::value"),
        ("impl S<a::T>", "impl S<b::T>", "S::value"),
        ("impl One for S", "impl Two for S", "S::value"),
        ("impl One<u8> for S", "impl One<u16> for S", "S::value"),
        (
            "#[cfg(unix)]\nimpl S",
            "#[cfg(windows)]\nimpl S",
            "S::value",
        ),
        ("mod one", "mod two", "value"),
    ] {
        let b = Bed::new(&[("a.rs", &part(mine, 1))]);
        let v = b.version("a.rs");
        let shown = b.read(json!([format!("a.rs::{name}")]));
        let sum = shown.lines().nth(1).unwrap().rsplit_once('@').unwrap().1;
        let line = b.at("a.rs", part(mine, 1).lines().count() - 2);
        b.write("a.rs", &(part(mine, 2) + &part(other, 1)));
        for at in [name.to_string(), format!("{name}@{sum}")] {
            let edit = json!({"op": "replace_body", "at": at, "text": "3"});
            rejected(&b, "a.rs", Some(&v), edit);
        }
        rejected(
            &b,
            "a.rs",
            Some(&v),
            json!({"op": "replace", "at": line, "text": "        3"}),
        );
        if !mine.starts_with('#') {
            let edit = json!({"op": "replace_body", "at": format!("{name}@{sum}"), "text": "3"});
            rejected(&b, "a.rs", None, edit);
        }

        // The method did not change, but its place in the file did.
        if !mine.starts_with('#') {
            b.write("a.rs", &(part(other, 1) + &part(mine, 1)));
            let edit = json!({"op": "replace_body", "at": name, "text": "3"});
            b.edit(call("a.rs", Some(&v), edit)).unwrap();
            assert_eq!(b.text("a.rs"), part(other, 1) + &part(mine, 3));
        }
    }
}

#[test]
fn a_checksum_without_a_version_accepts_each_separator() {
    for (file, text, name) in [
        (
            "a.rb",
            "class User\n  def save\n    1\n  end\nend\n",
            "User#save",
        ),
        (
            "a.py",
            "class User:\n    def save(self):\n        1\n",
            "User.save",
        ),
        (
            "a.rs",
            "impl S<a::T> {\n    fn v() {\n        1\n    }\n}\n",
            "impl S<a::T>::v",
        ),
    ] {
        let b = Bed::new(&[(file, text)]);
        let shown = b.read(json!([format!("{file}::{name}")]));
        let sum = shown.lines().nth(1).unwrap().rsplit_once('@').unwrap().1;
        let edit = json!({"op": "replace_body", "at": format!("{name}@{sum}"), "text": "2"});
        b.edit(call(file, None, edit)).unwrap();
        assert_eq!(b.text(file), text.replace('1', "2"));
    }
}

#[test]
fn an_exact_name_selects_one_implementation() {
    let text = "impl S<u8> { fn v() { old() } }\nimpl S<u16> { fn v() { old() } }\n";
    let b = Bed::new(&[("a.rs", text)]);
    let v = b.version("a.rs");
    let edit = |at: &str| json!({"op": "substitute", "at": at, "find": "old", "text": "next"});
    let e = b.edit(call("a.rs", Some(&v), edit("S::v"))).unwrap_err();
    assert!(
        e.contains("ambiguous") && e.contains("impl S<u16>::v "),
        "{e}"
    );
    b.edit(call("a.rs", Some(&v), edit("impl S<u16>::v")))
        .unwrap();
    assert_eq!(
        b.text("a.rs"),
        "impl S<u8> { fn v() { old() } }\nimpl S<u16> { fn v() { next() } }\n"
    );
}

#[test]
fn substitute_keeps_the_other_names_of_a_declaration() {
    let go = |s: &str| format!("package p\n{s}\n");
    let (go1, go2) = (
        go("var a, b = old(), old()"),
        go("var a, b = next(), old()"),
    );
    for (file, before, after) in [
        (
            "a.ts",
            "export const a = old(), b = old();\n",
            "export const a = next(), b = old();\n",
        ),
        (
            "a.js",
            "let a = old(),\n    b = old();\n",
            "let a = next(),\n    b = old();\n",
        ),
        ("a.go", &go1, &go2),
        (
            "a.rb",
            "a = 1\nA = f(<<~T); g(old)\n  old\nT\n",
            "a = 1\nA = f(<<~T); g(old)\n  next\nT\n",
        ),
        (
            "b.go",
            "package p\nconst (\n\ta, b = old(),\n\t\told()\n)\n",
            "package p\nconst (\n\ta, b = next(),\n\t\told()\n)\n",
        ),
    ] {
        let b = Bed::new(&[(file, before)]);
        let at = if file == "a.rb" { "A" } else { "a" };
        let edit = json!({"op": "substitute", "at": at, "find": "old", "text": "next"});
        b.edit(call(file, Some(&b.version(file)), edit)).unwrap();
        assert_eq!(b.text(file), after);
    }
    for (file, text) in [
        // The match belongs to `b` only.
        ("a.ts", "const a = 1, b = old();\n"),
        ("a.js", "let a = 1,\n    b = old();\n"),
        ("a.go", "package p\nvar a, b = 1, old()\n"),
        // The match belongs to all names.
        ("b.go", "package p\nvar a, b = old()\n"),
        ("c.go", "package p\nvar a, b old = old(1), 2\n"),
        ("a.py", "a = b = old()\n"),
        ("a.rb", "A = B = old()\n"),
        ("b.rb", "A, B = old(), old()\n"),
    ] {
        let b = Bed::new(&[(file, text), ("ok.txt", "old\n")]);
        let (v, ok) = (b.version(file), b.version("ok.txt"));
        let edit =
            |at: &str| json!([{"op": "substitute", "at": at, "find": "old", "text": "next"}]);
        let e = b
            .edit(json!({"files": [
                {"path": "ok.txt", "version": ok, "edits": edit("*")},
                {"path": file, "version": v, "edits": edit(if file.ends_with("rb") { "A" } else { "a" })}
            ]}))
            .unwrap_err();
        assert!(e.contains("a different name"), "{file}: {e}");
        assert_eq!(
            (b.text(file), b.text("ok.txt")),
            (text.into(), "old\n".into())
        );
    }
}

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// Small functions with almost equal lines, changed as a different agent does it.
/// An edit can be rejected, but it must never reach a different function.
/// In one function, equal lines with equal neighbors can have a different origin. No text can show it.
#[test]
fn random_changes_never_move_an_edit_to_a_different_function() {
    use anchor_mcp::anchor::parse_anchor;
    use anchor_mcp::doc::Doc;
    use anchor_mcp::edit::{Proof, resolve};
    use std::{path::Path, sync::Arc};

    const WORDS: [&str; 6] = ["load", "check", "save", "send", "close", "log"];
    // A statement is (identity, word). The identity stays when a statement moves in its function.
    type Function = (usize, Vec<(usize, usize)>);
    let doc = |all: &[Function]| {
        let one = |(name, body): &Function| {
            let lines: String = body
                .iter()
                .map(|(_, w)| format!("    {}();\n", WORDS[*w]))
                .collect();
            format!("fn f{name}() {{\n{lines}}}\n")
        };
        Doc::new(all.iter().map(one).collect(), Path::new("a.rs"))
    };
    let mut rng = Rng(0x2545f4914f6cdd1d);
    let (mut done, mut other_line) = (0, 0);
    for round in 0..2000 {
        let mut id = 0;
        let mut statement = |rng: &mut Rng| {
            id += 1;
            (id, rng.below(WORDS.len()))
        };
        let old: Vec<Function> = (0..5)
            .map(|name| {
                (
                    name,
                    (0..3 + rng.below(4)).map(|_| statement(&mut rng)).collect(),
                )
            })
            .collect();
        let mut new = old.clone();
        for _ in 0..1 + rng.below(4) {
            let f = rng.below(new.len());
            let s = rng.below(new[f].1.len());
            match rng.below(6) {
                0 => new[f].1[s] = statement(&mut rng),
                1 => new[f].1.insert(s, statement(&mut rng)),
                2 if new[f].1.len() > 2 => drop(new[f].1.remove(s)),
                3 => {
                    let moved = new.remove(f);
                    let to = rng.below(new.len() + 1);
                    new.insert(to, moved);
                }
                4 => new.insert(
                    f,
                    (
                        10 + round,
                        vec![
                            statement(&mut rng),
                            statement(&mut rng),
                            statement(&mut rng),
                        ],
                    ),
                ),
                _ => {
                    // Two functions exchange a line.
                    let g = rng.below(new.len());
                    let t = rng.below(new[g].1.len());
                    let (a, b) = (new[f].1[s].1, new[g].1[t].1);
                    new[f].1[s] = (statement(&mut rng).0, b);
                    new[g].1[t] = (statement(&mut rng).0, a);
                }
            }
        }
        let (before, after) = (Arc::new(doc(&old)), doc(&new));
        let owner = |all: &[Function], line: usize| -> (usize, usize) {
            let rows = all.iter().flat_map(|(name, body)| {
                let ids = body.iter().map(|(id, _)| (*name, *id));
                std::iter::once((*name, 0)).chain(ids).chain([(*name, 0)])
            });
            rows.collect::<Vec<_>>()[line]
        };
        for line in 0..before.lines.len() {
            let anchor = parse_anchor(&before.anchor(line, line + 1)).unwrap();
            let Ok(found) = resolve(&after, &Proof::Snapshot(before.clone()), &anchor) else {
                continue;
            };
            let (from, to) = (owner(&old, line), owner(&new, found.start));
            assert_eq!(from.0, to.0, "round {round}, line {line}");
            assert_eq!(before.line(line), after.line(found.start));
            done += 1;
            other_line += usize::from(from.1 != to.1);
        }
    }
    println!("found {done}, an equal line in the same function: {other_line}");
    assert!(done > 20_000 && other_line * 100 < done);
}
