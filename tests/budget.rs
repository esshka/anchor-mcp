//! The size of an answer: a budget of N tokens is N * 3 bytes, and never less than 300 bytes.
mod common;
use std::process::Command;

use anchor_mcp::{ops, review};
use common::{Bed, from};
use serde_json::{Value, json};

fn limit(budget: usize) -> usize {
    (budget * 3).max(300)
}

/// 40 files with long names, Unicode text, and some symbols.
fn bed() -> (Bed, Vec<String>) {
    let names: Vec<String> = (0..40)
        .map(|i| format!("файл_{}_{i}.rs", "long".repeat(i % 7)))
        .collect();
    let text = "fn é() {\n    \"語語語語\";\n}\nfn hit() {}\n".repeat(3);
    let files: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), text.as_str())).collect();
    (Bed::new(&files), names)
}

#[test]
fn each_answer_obeys_its_budget() {
    let (b, names) = bed();
    let git = "git init -q && git -c user.name=t -c user.email=t@t -c commit.gpgsign=false commit -q --allow-empty -m x";
    let done = Command::new("sh")
        .args(["-c", git])
        .current_dir(b.dir.path())
        .status()
        .unwrap();
    assert!(done.success());
    let mut targets: Vec<String> = names.clone();
    for i in 0..30 {
        targets.insert(i * 2, format!("missing_{i}_ж.rs"));
    }
    type Call<'a> = (
        &'a str,
        Box<dyn Fn(Option<usize>) -> Result<String, String> + 'a>,
    );
    let calls: [Call; 7] = [
        (
            "read",
            Box::new(|n| ops::read(&b.ws, &from(json!({"targets": targets, "budget": n})))),
        ),
        (
            "missing",
            Box::new(|n| {
                ops::read(
                    &b.ws,
                    &from(json!({"targets": vec![targets[0].clone(); 30], "budget": n})),
                )
            }),
        ),
        (
            "outline",
            Box::new(|n| review::outline(&b.ws, &from(json!({"paths": ["."], "budget": n})))),
        ),
        (
            "map",
            Box::new(|n| {
                review::outline(
                    &b.ws,
                    &from(json!({"paths": ["."], "map": true, "budget": n})),
                )
            }),
        ),
        (
            "search",
            Box::new(|n| review::search(&b.ws, &from(json!({"pattern": "hit", "budget": n})))),
        ),
        (
            "diff",
            Box::new(|n| review::diff(&b.ws, &from(json!({"budget": n})))),
        ),
        (
            "text",
            Box::new(|n| review::diff(&b.ws, &from(json!({"budget": n, "text": true})))),
        ),
    ];
    for (name, call) in &calls {
        let text = |n| match call(n) {
            Ok(t) | Err(t) => t,
        };
        let all = text(Some(1_000_000));
        assert!(!all.contains("(budget"), "{name}");
        let exact = all.len().div_ceil(3) + 1;
        for budget in [
            0,
            1,
            10,
            33,
            100,
            101,
            200,
            350,
            700,
            exact - 2,
            exact,
            20_000,
        ] {
            let out = text(Some(budget));
            assert!(
                out.len() <= limit(budget),
                "{name} {budget}: {} bytes\n{out}",
                out.len()
            );
            assert_eq!(
                out == all,
                !out.contains("(budget"),
                "{name} {budget}: {out}"
            );
        }
        assert_eq!(text(Some(exact)), all, "{name}");
    }
}

#[test]
fn the_omitted_targets_lead_to_the_full_text() {
    let long: String = (0..400).map(|i| format!("text {i}\n")).collect();
    let b = Bed::new(&[
        ("a.txt", &long),
        ("b.txt", &format!("{}\nend\n", "y".repeat(3000))),
    ]);
    for budget in [100, 150, 400] {
        let (mut target, mut seen, mut calls) = ("a.txt".to_string(), String::new(), 0);
        loop {
            let p = json!({"targets": [target], "budget": budget});
            let out = ops::read(&b.ws, &from(p)).unwrap();
            for l in out.lines().filter(|l| l.contains('|')) {
                seen += &format!("{}\n", l.split_once('|').unwrap().1);
            }
            calls += 1;
            assert!(calls < 200, "no progress at {target}");
            match out
                .lines()
                .last()
                .unwrap()
                .strip_prefix("omitted (budget): ")
            {
                Some(rest) => target = rest.to_string(),
                None => break,
            }
        }
        assert_eq!(seen, long);
    }
    // A long line gives the budget that is sufficient, also if more lines follow.
    let read =
        |n: usize| ops::read(&b.ws, &from(json!({"targets": ["b.txt:1-2"], "budget": n}))).unwrap();
    let out = read(200);
    let need = out
        .split("needs `budget: ")
        .nth(1)
        .unwrap()
        .split('`')
        .next()
        .unwrap();
    assert!(read(need.parse().unwrap()).contains(&"y".repeat(3000)));
}

#[test]
fn previews_and_rejections_have_a_limit() {
    const MAX: usize = 8000 * 3;
    let long = format!("let a = \"{}\";\n", "語".repeat(5000));
    let text = long.repeat(60);
    let b = Bed::new(&[("a.txt", &text), ("b.txt", "1\n")]);
    let v = b.version("a.txt");
    let anchors: Vec<String> = (1..=60).map(|i| b.at("a.txt", i)).collect();
    let edits = |bad: &str| -> Value {
        let all = anchors.iter().map(
            |a| json!({"op": "insert_before", "at": a.replace(':', bad), "text": "x".repeat(900)}),
        );
        all.collect()
    };
    let call = |edits: Value| {
        b.edit(json!({"files": [
            {"path": "a.txt", "version": v, "edits": edits},
            {"path": "b.txt", "version": b.version("b.txt"), "edits": [{"op": "delete", "at": b.at("b.txt", 1)}]}
        ], "dry_run": true}))
    };
    let shown = call(edits(":")).unwrap();
    assert!(
        shown.len() <= MAX && shown.contains("omitted (budget)"),
        "{}",
        shown.len()
    );
    assert!(shown.starts_with("dry run, nothing written: a.txt") && shown.contains("b.txt"));
    // Each anchor has a wrong line number.
    let wrong: Value = (1..=60)
        .map(|i| json!({"op": "delete", "at": format!("{i}:zz")}))
        .collect();
    let e = call(wrong).unwrap_err();
    assert!(e.len() <= MAX, "{}", e.len());
    assert!(e.starts_with("REJECTED: nothing written") && e.contains("edit 1 at `1:zz`"));
    assert!(
        e.contains("edit 60 at `60:zz`") && e.contains("(current version "),
        "{}",
        &e[e.len() - 900..]
    );
    assert_eq!(b.text("a.txt"), text);
}
