//! The syntax errors of a file, and the check that an edit adds none.

use std::ops::Range;

use tree_sitter::Node;

use crate::cpp;
use crate::doc::Doc;
use crate::edit::Change;
use crate::lang::Lang;

pub struct SyntaxError {
    pub line: usize,
    pub column: usize,
    pub what: String,
    bytes: Range<usize>,
}

pub fn errors(lang: Lang, doc: &Doc, root: Node) -> Vec<SyntaxError> {
    let mut out = Vec::new();
    in_tree(root, &doc.text, &mut out);
    if lang == Lang::Python {
        empty_blocks(doc, root, &mut out);
        out.sort_by_key(|e| e.bytes.start);
    }
    out
}

fn error(node: Node, what: String) -> SyntaxError {
    let p = node.start_position();
    SyntaxError {
        line: p.row + 1,
        column: p.column + 1,
        what,
        bytes: node.byte_range(),
    }
}

fn in_tree(node: Node, text: &str, out: &mut Vec<SyntaxError>) {
    if !node.has_error() {
        return;
    }
    if node.is_missing() {
        if cpp::is_correct(node) {
            return;
        }
        out.push(error(node, format!("missing `{}`", node.kind())));
        return;
    }
    if node.is_error() {
        let first = text[node.byte_range()].lines().next().unwrap_or("");
        let first: String = first.chars().take(40).collect();
        out.push(error(node, format!("unexpected `{first}`")));
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        in_tree(child, text, out);
    }
}

/// The grammar accepts a Python block without code. Python does not.
/// The text finds the possible places, because a walk of the full tree is slow.
fn empty_blocks(doc: &Doc, root: Node, out: &mut Vec<SyntaxError>) {
    let indent = |l: &str| l.len() - l.trim_start().len();
    let mut next_indent = 0;
    for i in (0..doc.lines.len()).rev() {
        let line = doc.line(i);
        let code = line.trim_start();
        if code.is_empty() || code.starts_with('#') {
            continue;
        }
        let deeper = std::mem::replace(&mut next_indent, indent(line)) > indent(line);
        if deeper {
            continue;
        }
        for (at, _) in line.match_indices(':') {
            let at = doc.lines[i].start + at;
            let colon = root.descendant_for_byte_range(at, at + 1);
            let Some(colon) = colon.filter(|n| n.kind() == ":") else {
                continue;
            };
            // `next_sibling` does not find a node without text.
            let Some(parent) = colon.parent() else {
                continue;
            };
            let mut cursor = parent.walk();
            let mut after = parent.children(&mut cursor).skip_while(|n| *n != colon);
            let Some(block) = after.find(|n| n.kind() == "block") else {
                continue;
            };
            let mut cursor = block.walk();
            let mut code = block.named_children(&mut cursor);
            if code.all(|c| c.kind() == "comment") {
                out.push(error(colon, "no code after `:`".into()));
            }
        }
    }
}

/// `spans` are the new places of the `changes`.
pub fn check(
    old: &Doc,
    new: &Doc,
    changes: &[Change],
    spans: &[Range<usize>],
) -> Result<(), String> {
    let Some(after) = new.parsed().filter(|p| !p.errors.is_empty()) else {
        return Ok(());
    };
    let before = old.parsed().map_or(&[][..], |p| &p.errors);
    let is_old = |e: &&SyntaxError| {
        let at = e.bytes.start;
        // Bytes that the changes before this place added and removed.
        let (mut added, mut removed) = (0, 0);
        for (c, span) in changes.iter().zip(spans) {
            let gone = &c.splice.span;
            if span.contains(&at) {
                // The new code is in a larger part that was not correct before.
                let mut all = before.iter().map(|b| &b.bytes);
                return all
                    .any(|b| b.start <= gone.start && gone.end <= b.end && b.len() > gone.len());
            }
            if span.start > at {
                break;
            }
            added += span.len();
            removed += gone.len();
        }
        let at = at + removed - added;
        before
            .iter()
            .any(|b| b.bytes.start == at || b.bytes.contains(&at))
    };
    let mut fresh: Vec<_> = after.errors.iter().filter(|e| !is_old(e)).collect();
    if fresh.is_empty() {
        if after.errors.len() <= before.len() {
            return Ok(());
        }
        fresh = after.errors.iter().collect();
    }
    let list: Vec<_> = fresh
        .iter()
        .take(3)
        .map(|e| format!("line {}:{} of the result: {}", e.line, e.column, e.what))
        .collect();
    Err(format!("new syntax error: {}", list.join("; ")))
}
