//! The code of a file without its format, for a comparison of two versions.

use std::ops::Range;

use tree_sitter::Node;

use crate::doc::Doc;
use crate::lang::{Lang, Parsed};

#[derive(PartialEq)]
pub enum Kind {
    /// A word or a sign, or a full text literal.
    Leaf,
    Comment,
    /// The start of a syntax node. With the depths, two equal lists mean two equal trees.
    Node,
}

pub struct Token {
    /// The bytes of the full node.
    pub bytes: Range<usize>,
    pub depth: usize,
    pub kind: Kind,
    pub text: String,
}

/// All tokens, in the sequence of the file.
pub fn tokens(doc: &Doc, parsed: &Parsed) -> Vec<Token> {
    let mut out = Vec::new();
    add(doc, parsed.root(), 0, &mut out);
    out
}

fn add(doc: &Doc, node: Node, depth: usize, out: &mut Vec<Token>) {
    let mut push = |bytes: Range<usize>, kind: Kind, text: String| {
        out.push(Token {
            bytes,
            depth,
            kind,
            text,
        });
    };
    let (bytes, name) = (node.byte_range(), node.kind());
    let text = &doc.text[bytes.clone()];
    if name.contains("comment") {
        let words: Vec<_> = text.split_whitespace().collect();
        return push(bytes, Kind::Comment, words.join(" "));
    }
    // The spaces in a literal are a part of the program.
    let literal = ["string", "template", "heredoc", "regex", "char"];
    if node.child_count() == 0 || node.is_named() && literal.iter().any(|l| name.contains(l)) {
        // In these languages a line end is equal to a `;`.
        let is_end = text == ";"
            && matches!(
                doc.lang,
                Some(Lang::Go | Lang::Ruby | Lang::Swift | Lang::Kotlin)
            );
        if !text.trim().is_empty() && !is_end {
            push(bytes, Kind::Leaf, text.to_string());
        }
        return;
    }
    push(bytes.clone(), Kind::Node, name.to_string());
    let mut at = bytes.start;
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        gap(doc, at..child.start_byte(), depth, out);
        add(doc, child, depth + 1, out);
        at = at.max(child.end_byte());
    }
    gap(doc, at..bytes.end, depth, out);
}

/// Text that the grammar gives to no child.
fn gap(doc: &Doc, bytes: Range<usize>, depth: usize, out: &mut Vec<Token>) {
    let text = doc.text.get(bytes.clone()).unwrap_or("").trim();
    // In Clojure, a comma is a space.
    let is_space = text == ";"
        || doc.lang == Some(Lang::Clojure)
            && text.trim_matches([',', ' ', '\t', '\n', '\r']).is_empty();
    if !text.is_empty() && !is_space {
        out.push(Token {
            bytes,
            depth,
            kind: Kind::Leaf,
            text: text.to_string(),
        });
    }
}
