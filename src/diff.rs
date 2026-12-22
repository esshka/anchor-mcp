use std::collections::BTreeSet;

use crate::doc::Doc;
use crate::lang::Symbol;
use crate::render::diff_lines;
use crate::tokens::{Kind, Token, tokens};

const MAX_MINI_DIFF: usize = 10;
/// In place of the name of the symbol, so that a rename changes nothing else.
const NAME: &str = "name";

struct Item<'a> {
    symbol: &'a Symbol,
    full: String,
    /// The attributes and the declaration, without the attached comments.
    head: Vec<String>,
    body: Vec<String>,
    /// Letters and digits in the body.
    logic: usize,
}

/// The first byte of the symbol, with its comments and attributes.
fn start(doc: &Doc, s: &Symbol) -> usize {
    // Other code can be before a symbol on its first line.
    match doc.line_at(s.node.start) == s.start {
        true => s.node.start,
        false => doc.lines[s.start].start,
    }
}

/// Splits each symbol in head and body. Code of nested symbols is not in the body.
/// The second result is the code that is not in a symbol, such as imports.
fn items(doc: &Doc) -> (Vec<Item<'_>>, Vec<String>) {
    let Some(parsed) = doc.parsed() else {
        return (Vec::new(), Vec::new());
    };
    let symbols = &parsed.symbols;
    let mut parts: Vec<Vec<Token>> = symbols.iter().map(|_| Vec::new()).collect();
    let mut outside = Vec::new();
    let (mut open, mut next): (Vec<usize>, usize) = (Vec::new(), 0);
    for t in tokens(doc, parsed) {
        while next < symbols.len() && start(doc, &symbols[next]) <= t.bytes.start {
            open.push(next);
            next += 1;
        }
        open.retain(|s| symbols[*s].node.end > t.bytes.start);
        let mut inner = open.iter().rev();
        match inner.find(|s| {
            t.bytes.end <= symbols[**s].node.end && start(doc, &symbols[**s]) <= t.bytes.start
        }) {
            Some(s) => parts[*s].push(t),
            // The nodes around all symbols are always there.
            None if t.kind == Kind::Node && t.depth == 0 => {}
            None => outside.push(format!("{} {}", t.depth, t.text)),
        }
    }
    let item = |(symbol, all): (&'_ Symbol, Vec<Token>)| {
        let sign = |t: &&Token| t.kind == Kind::Leaf && matches!(&t.text[..], "=" | "{");
        let split = match &symbol.body {
            Some(b) => b.start,
            None => all
                .iter()
                .find(sign)
                .map_or(symbol.node.end, |t| t.bytes.start),
        };
        let top = all.first().map_or(0, |t| t.depth);
        let (mut head, mut body, mut logic) = (Vec::new(), Vec::new(), 0);
        for t in all {
            let is_head = t.bytes.start < split;
            let attached = t.bytes.start < symbol.node.start;
            if t.kind == Kind::Leaf && !is_head {
                logic += t.text.chars().filter(|c| c.is_alphanumeric()).count();
            }
            if !(attached && t.kind == Kind::Comment) {
                let row = if t.text == symbol.name {
                    NAME.into()
                } else {
                    format!("{} {}", t.depth - top, t.text)
                };
                if is_head {
                    head.push(row)
                } else {
                    body.push(row)
                }
            }
        }
        (head, body, logic)
    };
    let all = symbols.iter().zip(parts).map(|(symbol, part)| {
        let (head, body, logic) = item((symbol, part));
        Item {
            symbol,
            full: symbol.full_name(),
            head,
            body,
            logic,
        }
    });
    (all.collect(), outside)
}

pub fn semantic(old: &Doc, new: &Doc) -> Vec<String> {
    let ((before, old_outside), (after, new_outside)) = (items(old), items(new));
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
    for o in lost {
        let same_body = |n: &Item| n.body == o.body && n.logic > 3;
        let without_name = |i: &Item| i.symbol.signature.replacen(&i.symbol.name, "", 1);
        let same_head = |n: &Item| n.head == o.head || without_name(n) == without_name(o);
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
        let same_signature = o.symbol.signature == n.symbol.signature;
        if o.head != n.head && !same_signature {
            out.push(signature(o, n));
        }
        let what = match (o.body != n.body, o.head != n.head && same_signature) {
            (true, _) => "body",
            // An attribute, or a part that the signature does not show.
            (false, true) => "declaration",
            (false, false) => continue,
        };
        out.push(format!("{what} {} {}", n.full, place(n)));
        out.extend(mini_diff(old, o.symbol, new, n.symbol));
    }
    if old_outside != new_outside {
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
