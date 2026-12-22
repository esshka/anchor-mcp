use std::collections::BTreeSet;

use crate::doc::Doc;
use crate::lang::{Lang, Symbol};
use crate::render::diff_lines;

const MAX_MINI_DIFF: usize = 10;

struct Item<'a> {
    symbol: &'a Symbol,
    full: String,
    head: String,
    body: String,
}

fn squash(text: &str, lang: Option<Lang>) -> String {
    let line = |l: &str| {
        let words = l.split_whitespace().collect::<Vec<_>>().join(" ");
        // In Python the indentation is part of the logic.
        let indent = match lang {
            Some(Lang::Python) => l.len() - l.trim_start().len(),
            _ => 0,
        };
        " ".repeat(indent) + &words
    };
    let lines = text.lines().filter(|l| !l.trim().is_empty());
    lines.map(line).collect::<Vec<_>>().join("\n")
}

/// Splits each symbol in head and body. Text of nested symbols is not in the body.
fn items(doc: &Doc) -> Vec<Item<'_>> {
    let symbols = doc.parsed().map_or(&[][..], |p| &p.symbols);
    symbols
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let split = s.body.as_ref().map_or_else(
                || {
                    let text = &doc.text[s.node.clone()];
                    s.node.start + text.find('\n').unwrap_or(text.len())
                },
                |b| b.start,
            );
            let mut body = String::new();
            let mut at = split;
            let nested = symbols[i + 1..]
                .iter()
                .take_while(|n| n.node.start < s.node.end);
            for n in nested {
                if n.node.start >= at {
                    // The comments of a nested symbol belong to it.
                    let start = doc.lines[n.start].start.clamp(at, n.node.start);
                    body.push_str(&doc.text[at..start]);
                    at = n.node.end;
                }
            }
            body.push_str(&doc.text[at..s.node.end]);
            Item {
                symbol: s,
                full: s.full_name(),
                head: squash(&doc.text[s.node.start..split], None),
                body: squash(&body, doc.lang),
            }
        })
        .collect()
}

/// Lines that are not in a symbol, such as imports.
fn outside(doc: &Doc) -> Vec<&str> {
    let mut covered = vec![false; doc.lines.len()];
    for s in doc.parsed().map_or(&[][..], |p| &p.symbols) {
        covered[s.start..s.end].fill(true);
    }
    (0..doc.lines.len())
        .filter(|i| !covered[*i])
        .map(|i| doc.line(i).trim())
        .filter(|l| !l.is_empty())
        .collect()
}

pub fn semantic(old: &Doc, new: &Doc) -> Vec<String> {
    let (before, after) = (items(old), items(new));
    let mut free: Vec<&Item> = after.iter().collect();
    let mut take = |accept: &dyn Fn(&Item) -> bool| -> Option<&Item> {
        let i = free.iter().position(|n| accept(n))?;
        Some(free.remove(i))
    };
    let mut pairs = Vec::new();
    let mut lost = Vec::new();
    let mut rest = Vec::new();
    // Equal symbols first: an overload that did not change must not lose its partner.
    for o in &before {
        match take(&|n| n.full == o.full && n.head == o.head && n.body == o.body) {
            Some(_) => {}
            None => rest.push(o),
        }
    }
    for o in rest {
        match take(&|n| n.full == o.full) {
            Some(n) => pairs.push((o, n)),
            None => lost.push(o),
        }
    }
    let mut out = Vec::new();
    let mut renamed = BTreeSet::new();
    let has_logic = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).count() > 3;
    for o in lost {
        let same_body = |n: &Item| n.body == o.body && has_logic(&n.body);
        let without_name = |i: &Item| i.head.replacen(&i.symbol.name, "", 1);
        let same_head = |n: &Item| without_name(n) == without_name(o);
        let next = take(&|n| same_body(n) && same_head(n)).or_else(|| take(&same_body));
        let Some(n) = next else {
            out.push(format!("- {}", o.full));
            continue;
        };
        let parents = (parent(&o.full), parent(&n.full));
        // The rename of a container is reported one time, not for each member.
        if o.symbol.name != n.symbol.name || !renamed.contains(&parents) {
            out.push(format!("rename {} -> {}", o.full, n.full));
        }
        renamed.insert((o.full.clone(), n.full.clone()));
        if !same_head(n) {
            out.push(signature(o, n));
        }
    }
    for n in free {
        out.push(format!("+ {} {}", n.full, place(n)));
    }
    for (o, n) in pairs {
        if o.head != n.head {
            out.push(signature(o, n));
        }
        if o.body != n.body {
            out.push(format!("body {} {}", n.full, place(n)));
            out.extend(mini_diff(old, o.symbol, new, n.symbol));
        }
    }
    if outside(old) != outside(new) {
        out.push("lines outside symbols changed: use `text: true`".into());
    }
    out
}

fn parent(full: &str) -> String {
    full.rsplit_once("::").map_or("", |(p, _)| p).to_string()
}

fn place(i: &Item) -> String {
    format!("{}-{}", i.symbol.start + 1, i.symbol.end)
}

fn signature(o: &Item, n: &Item) -> String {
    format!(
        "signature {} {}: {} -> {}",
        n.full,
        place(n),
        o.symbol.signature,
        n.symbol.signature
    )
}

fn mini_diff(old: &Doc, o: &Symbol, new: &Doc, n: &Symbol) -> Vec<String> {
    let in_symbol = |line: &String| {
        let digits = line[1..].split([':', '|']).next().unwrap_or("");
        let row = digits.parse::<usize>().unwrap_or(0);
        let s = if line.starts_with('-') { o } else { n };
        (s.start + 1..=s.end).contains(&row)
    };
    let lines: Vec<_> = diff_lines(old, new, true)
        .into_iter()
        .filter(in_symbol)
        .collect();
    if lines.len() > MAX_MINI_DIFF {
        return Vec::new();
    }
    lines.into_iter().map(|l| format!("  {l}")).collect()
}
