//! The declarations of C++, and the correct code that its grammar does not know.

use std::ops::Range;

use tree_sitter::Node;

use crate::lang::{Decl, Shared};

pub fn classify<'t>(text: &str, n: Node<'t>) -> Option<Decl<'t>> {
    let name = || n.child_by_field_name("name").map(|c| &text[c.byte_range()]);
    match n.kind() {
        "namespace_definition" => {
            let name = name()?;
            let last = name.rsplit("::").next().unwrap_or(name);
            Some(Decl {
                scope_names: vec![name.to_string(), last.to_string()],
                has_members: true,
                ..Decl::new(name, n.child_by_field_name("body"))
            })
        }
        "class_specifier" | "struct_specifier" | "union_specifier" | "enum_specifier" => {
            // The `;` is not in the node.
            let end = n.next_sibling().filter(|s| s.kind() == ";");
            Some(Decl {
                last: end,
                ..type_definition(text, n)?
            })
        }
        "template_declaration" => {
            let mut cursor = n.walk();
            let mut all = n.named_children(&mut cursor);
            Some(Decl {
                last: None,
                ..all.find_map(|c| classify(text, c))?
            })
        }
        "linkage_specification" => classify(text, n.child_by_field_name("body")?),
        "function_definition" => {
            let (receiver, name) = declared(text, n.child_by_field_name("declarator")?)?;
            Some(Decl {
                receiver,
                ..Decl::new(&name, n.child_by_field_name("body"))
            })
        }
        "declaration" | "field_declaration" | "type_definition" => {
            let ty = n.child_by_field_name("type");
            let mut names = declarators(n);
            // `enum Kind { A } kind;` has a type and a variable. The type is the symbol.
            if let Some((ty, decl)) = ty.and_then(|t| Some((t, type_definition(text, t)?))) {
                names.insert(0, vec![ty.byte_range()]);
                return Some(Decl {
                    shared: Shared::new(names),
                    ..decl
                });
            }
            let mut cursor = n.walk();
            // The grammar does not know `float A::*x`, and would give the name `A`.
            if n.children(&mut cursor).any(|c| c.is_error()) {
                return None;
            }
            let (receiver, name) = declared(text, n.child_by_field_name("declarator")?)?;
            Some(Decl {
                receiver,
                shared: Shared::new(names),
                ..Decl::new(&name, None)
            })
        }
        "alias_declaration"
        | "concept_definition"
        | "namespace_alias_definition"
        | "preproc_def"
        | "preproc_function_def" => Some(Decl::new(name()?, None)),
        _ => None,
    }
}

/// The node whose children belong to the scope around it.
pub fn transparent(n: Node) -> Option<Node> {
    match n.kind() {
        "namespace_definition" | "linkage_specification" => n.child_by_field_name("body"),
        "preproc_if" | "preproc_ifdef" | "preproc_elif" | "preproc_elifdef" | "preproc_else" => {
            Some(n)
        }
        _ => None,
    }
}

/// `= {}` and `enum : int` are correct, but the grammar wants a type or a name there.
pub fn is_correct(missing: Node) -> bool {
    let parent = missing.parent().map_or("", |p| p.kind());
    missing.kind() == "type_identifier"
        && matches!(parent, "compound_literal_expression" | "enum_specifier")
}

/// `None` for `struct A;`, which only says that there is an `A`.
fn type_definition<'t>(text: &str, n: Node<'t>) -> Option<Decl<'t>> {
    let body = n.child_by_field_name("body")?;
    let name = n.child_by_field_name("name")?;
    let full = &text[name.byte_range()];
    let base = plain(text, name);
    (!full.is_empty()).then(|| Decl {
        scope_names: vec![full.to_string(), base.to_string()],
        has_members: n.kind() != "enum_specifier",
        ..Decl::new(full, Some(body))
    })
}

/// `V` for `V<int>`.
fn plain<'d>(text: &'d str, n: Node) -> &'d str {
    let name = n.child_by_field_name("name").unwrap_or(n);
    &text[name.byte_range()]
}

/// The scope and the name in a declarator: `A::B` and `f` for `*A<T>::B::f(int)`.
fn declared(text: &str, declarator: Node) -> Option<(Option<String>, String)> {
    let mut scope: Vec<&str> = Vec::new();
    let mut n = declarator;
    let name = loop {
        let own = &text[n.byte_range()];
        n = match n.kind() {
            "identifier" | "field_identifier" | "type_identifier" => break own.to_string(),
            "destructor_name" => break own.split_whitespace().collect(),
            "operator_name" => break operator(own),
            "operator_cast" => {
                let end = n.child_by_field_name("declarator")?.start_byte();
                break operator(&text[n.start_byte()..end]);
            }
            "qualified_identifier" => {
                scope.extend(n.child_by_field_name("scope").map(|s| plain(text, s)));
                n.child_by_field_name("name")?
            }
            "template_function" => n.child_by_field_name("name")?,
            _ => {
                // In `A::*x`, the `A` is a part of the type.
                scope.clear();
                n.child_by_field_name("declarator").or_else(|| {
                    let mut cursor = n.walk();
                    n.named_children(&mut cursor).find(|c| {
                        let kind = c.kind();
                        kind.ends_with("identifier") || kind.ends_with("declarator")
                    })
                })?
            }
        };
    };
    Some(((!scope.is_empty()).then(|| scope.join("::")), name))
}

/// `operator==` and `operator bool`, with the same spaces for each style.
fn operator(text: &str) -> String {
    let words: Vec<_> = text.split_whitespace().collect();
    let sign = words.concat();
    match sign.strip_prefix("operator") {
        Some(rest) if !rest.starts_with(|c: char| c.is_alphabetic() || c == '_') => sign,
        _ => words.join(" "),
    }
}

/// For `int a = 1, *b`, each name with its value.
fn declarators(n: Node) -> Vec<Vec<Range<usize>>> {
    let mut parts: Vec<Vec<Range<usize>>> = Vec::new();
    let mut is_open = false;
    let mut cursor = n.walk();
    let mut more = cursor.goto_first_child();
    while more {
        let c = cursor.node();
        if cursor.field_name() == Some("declarator") {
            parts.push(vec![c.byte_range()]);
            is_open = true;
        } else if matches!(c.kind(), "," | ";") {
            is_open = false;
        } else if let (true, Some(part)) = (is_open, parts.last_mut()) {
            part[0].end = c.end_byte();
        }
        more = cursor.goto_next_sibling();
    }
    parts
}
