//! The conditions, loops, and cases around a place in the code.

use std::ops::Range;

use tree_sitter::Node;

use crate::clojure;

/// One step into a control-flow node: its kind, the part of it, and its condition.
#[derive(Debug, PartialEq)]
pub struct Step {
    kind: String,
    part: Option<String>,
    head: String,
}

/// The steps from the root to the smallest node with these bytes.
pub fn steps(root: Node, text: &str, bytes: Range<usize>) -> Vec<Step> {
    let mut out = directives(root, text, bytes.start);
    let mut node = root;
    loop {
        let mut cursor = node.walk();
        let mut next = None;
        let mut more = cursor.goto_first_child();
        while more {
            let c = cursor.node();
            if c.start_byte() <= bytes.start && bytes.end <= c.end_byte() {
                next = Some((c, cursor.field_name()));
                break;
            }
            more = c.start_byte() <= bytes.start && cursor.goto_next_sibling();
        }
        let Some((child, part)) = next else {
            // In Clojure, a line can have more than one form of a list.
            let mut cursor = node.walk();
            let first = node
                .children(&mut cursor)
                .find(|c| c.end_byte() > bytes.start);
            out.extend(first.and_then(|c| clojure_step(node, c, text)));
            return out;
        };
        if is_control(node.kind()) {
            out.push(Step {
                kind: node.kind().to_string(),
                part: part.map(str::to_string),
                head: head(node, child, text),
            });
        }
        out.extend(clojure_step(node, child, text));
        node = child;
    }
}

/// The open `#if` blocks of Swift. In the grammar, a directive is next to its code, not around it.
fn directives(root: Node, text: &str, end: usize) -> Vec<Step> {
    let mut open: Vec<Step> = Vec::new();
    let mut at = 0;
    for line in text[..end].split_inclusive('\n') {
        let word = line.trim_start();
        let start = at + line.len() - word.len();
        at += line.len();
        if !word.starts_with('#') {
            continue;
        }
        // The kind is different in a comment, in a string, and in the other languages.
        let leaf = root.descendant_for_byte_range(start, start + 1);
        match leaf.map_or("", |n| n.kind()) {
            "#if" => open.push(Step {
                kind: "#if".to_string(),
                part: None,
                head: word.trim_end().to_string(),
            }),
            "#elseif" | "#else" => {
                if let Some(step) = open.last_mut() {
                    step.head += word.trim_end();
                }
            }
            "#endif" => {
                open.pop();
            }
            _ => {}
        }
    }
    open
}

fn clojure_step(node: Node, child: Node, text: &str) -> Option<Step> {
    Some(Step {
        kind: node.kind().to_string(),
        part: None,
        head: clojure::branch(text, node, child)?,
    })
}

fn is_control(kind: &str) -> bool {
    const WORDS: [&str; 24] = [
        "if", "guard", "unless", "elif", "elsif", "else", "match", "arm", "switch", "case", "when",
        "for", "while", "until", "loop", "do", "try", "catch", "except", "rescue", "finally",
        "ensure", "select", "with",
    ];
    let mut words = kind.split('_');
    let other = [
        "in_clause",
        "default_case",
        "preproc_ifdef",
        "preproc_elifdef",
    ];
    other.contains(&kind) || words.any(|w| WORDS.contains(&w))
}

/// The text of the node before its code, such as `if a > b`, and a condition after the code.
fn head(node: Node, child: Node, text: &str) -> String {
    // The code of a C++ `#if` follows directly, without a node around it.
    if node.kind().starts_with("preproc_") {
        let first = text[node.byte_range()].lines().next();
        return first.unwrap_or("").trim_end().to_string();
    }
    let mut out = String::new();
    let mut add = |n: Node| {
        out += &text[n.byte_range()];
        out.push(' ');
    };
    let mut cursor = node.walk();
    let mut more = cursor.goto_first_child();
    while more {
        let c = cursor.node();
        if c == child || is_code(c, cursor.field_name()) {
            break;
        }
        add(c);
        // In Ruby, the statements follow directly.
        if matches!(c.kind(), "else" | "ensure") {
            break;
        }
        more = cursor.goto_next_sibling();
    }
    for n in before(cursor.node(), child) {
        add(n);
    }
    let after = node.child_by_field_name("condition");
    if let Some(c) = after.filter(|c| c.start_byte() > cursor.node().start_byte()) {
        add(c);
    }
    out
}

/// The nodes between the previous code and `child`, such as the `else` of Swift or the `on E`
/// of Dart. The grammars of these languages have no name for the parts.
fn before<'t>(first: Node<'t>, child: Node<'t>) -> Vec<Node<'t>> {
    let mut out = Vec::new();
    if !matches!(child.kind(), "statements" | "block") {
        return out;
    }
    let mut next = child.prev_sibling();
    while let Some(n) = next.filter(|n| n.start_byte() >= first.start_byte()) {
        if matches!(n.kind(), "}" | "block") {
            break;
        }
        if !n.kind().contains("comment") {
            out.insert(0, n);
        }
        next = n.prev_sibling();
    }
    out
}

fn is_code(n: Node, field: Option<&str>) -> bool {
    matches!(field, Some("body" | "consequence" | "alternative"))
        || matches!(n.kind(), "{" | ":" | "=>" | "block")
        || n.is_named() && matches!(n.kind(), "when" | "in_clause")
}
