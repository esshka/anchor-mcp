//! The declarations of Dart, Swift, and Kotlin.

use std::ops::Range;

use tree_sitter::Node;

use crate::lang::{Decl, Shared};

pub fn dart<'t>(text: &str, n: Node<'t>) -> Option<Decl<'t>> {
    let body = n.child_by_field_name("body");
    match n.kind() {
        "member_declaration" => dart(text, child(n, &["method_declaration", "declaration"])?),
        "class_declaration"
        | "mixin_declaration"
        | "enum_declaration"
        | "extension_type_declaration" => {
            if let Some(alias) = child(n, &["mixin_application_class"]) {
                return Some(Decl::new(&text[alias.named_child(0)?.byte_range()], None));
            }
            Some(container(field(text, n, "name")?, body))
        }
        "extension_declaration" => Some(match field(text, n, "name") {
            Some(name) => container(name, body),
            None => container(&head(text, n, "extension", body?)?, body),
        }),
        "type_alias" => Some(Decl::new(kind_text(text, n, "type_identifier")?, None)),
        "declaration"
        | "method_declaration"
        | "function_declaration"
        | "getter_declaration"
        | "setter_declaration"
        | "external_function_declaration"
        | "external_getter_declaration"
        | "external_setter_declaration"
        | "top_level_variable_declaration" => {
            let decl = dart_name(text, n)?;
            // The `async` before the block belongs to the signature.
            let block = body.map(|b| child(b, &["block"]).unwrap_or(b));
            Some(Decl {
                body: block.or(decl.body),
                ..decl
            })
        }
        _ => None,
    }
}

/// The name, and the body if the value of a variable is a function with a block.
fn dart_name<'t>(text: &str, n: Node<'t>) -> Option<Decl<'t>> {
    let mut cursor = n.walk();
    for c in n.named_children(&mut cursor) {
        match c.kind() {
            "method_signature" => return dart_name(text, c),
            "operator_signature" => {
                let parameters = c.child_by_field_name("parameters")?;
                return Some(Decl::new(&head(text, c, "operator", parameters)?, None));
            }
            // As in Dart itself, so that a getter and its setter have different names.
            "setter_signature" => {
                let name = format!("{}=", field(text, c, "name")?);
                return Some(Decl::new(&name, None));
            }
            "initialized_identifier_list" | "static_final_declaration_list" | "identifier_list" => {
                let mut cursor = c.walk();
                let all = c.named_children(&mut cursor);
                let all: Vec<_> = all.filter(|v| !v.kind().contains("comment")).collect();
                let first = *all.first()?;
                let block = first
                    .child_by_field_name("value")
                    .filter(|v| v.kind() == "function_expression")
                    .and_then(|v| v.child_by_field_name("body"))
                    .map(|b| child(b, &["block"]).unwrap_or(b))
                    .filter(|b| text[b.byte_range()].starts_with('{'));
                let name = first.child_by_field_name("name").unwrap_or(first);
                return Some(Decl {
                    shared: Shared::new(all.iter().map(|v| vec![v.byte_range()]).collect()),
                    ..Decl::new(&text[name.byte_range()], block)
                });
            }
            kind if kind.ends_with("_signature") => {
                // `P` and `P.named`: the last name is the constructor.
                let mut names = c.walk();
                let last = c.children_by_field_name("name", &mut names).last()?;
                return Some(Decl::new(&text[last.byte_range()], None));
            }
            _ => {}
        }
    }
    None
}

pub fn swift<'t>(text: &str, n: Node<'t>) -> Option<Decl<'t>> {
    let body = n.child_by_field_name("body");
    match n.kind() {
        "class_declaration" if token(n, "extension").is_some() => {
            // With the protocols and the `where` clause, because a type can have many extensions.
            let name = head(text, n, "extension", body?)?;
            let ty = field(text, n, "name")?.split('<').next()?;
            let mut scope_names = vec![name.clone(), ty.to_string()];
            scope_names.extend(ty.rsplit_once('.').map(|(_, last)| last.to_string()));
            Some(Decl {
                scope_names,
                ..container(&name, body)
            })
        }
        "class_declaration" | "protocol_declaration" => {
            Some(container(field(text, n, "name")?, body))
        }
        // An operator has no name field.
        "function_declaration" | "protocol_function_declaration" => {
            let name = token(n, "func")?.next_sibling()?;
            Some(Decl::new(&text[name.byte_range()], body))
        }
        "init_declaration" => Some(Decl::new("init", body)),
        "deinit_declaration" => Some(Decl::new("deinit", body)),
        "subscript_declaration" => Some(Decl::new("subscript", child(n, &["computed_property"]))),
        "property_declaration" | "protocol_property_declaration" => {
            let name = n.child_by_field_name("name")?;
            Some(Decl {
                shared: Shared::new(swift_names(n)),
                ..Decl::new(
                    field(text, name, "bound_identifier")?,
                    n.child_by_field_name("computed_value"),
                )
            })
        }
        "typealias_declaration" | "associatedtype_declaration" => {
            Some(Decl::new(field(text, n, "name")?, None))
        }
        "macro_declaration" => Some(Decl::new(kind_text(text, n, "simple_identifier")?, None)),
        _ => None,
    }
}

/// For `let a = 1, b: Int = 2`, each name with its type and its value.
fn swift_names(n: Node) -> Vec<Vec<Range<usize>>> {
    let mut parts: Vec<Vec<Range<usize>>> = Vec::new();
    let mut is_open = false;
    let mut cursor = n.walk();
    let mut more = cursor.goto_first_child();
    while more {
        let c = cursor.node();
        if cursor.field_name() == Some("name") {
            parts.push(vec![c.byte_range()]);
            is_open = true;
        } else if c.kind() == "," {
            is_open = false;
        } else if let (true, Some(part)) = (is_open, parts.last_mut()) {
            part[0].end = c.end_byte();
        }
        more = cursor.goto_next_sibling();
    }
    parts
}

pub fn kotlin<'t>(text: &str, n: Node<'t>) -> Option<Decl<'t>> {
    let name = |kind| kind_text(text, n, kind);
    let members = child(n, &["class_body", "enum_class_body"]);
    match n.kind() {
        "class_declaration" | "object_declaration" => {
            Some(container(name("type_identifier")?, members))
        }
        "companion_object" => Some(Decl {
            is_companion: true,
            ..container(name("type_identifier").unwrap_or("Companion"), members)
        }),
        "function_declaration" => Some(Decl {
            receiver: kotlin_receiver(text, n),
            ..Decl::new(name("simple_identifier")?, child(n, &["function_body"]))
        }),
        "property_declaration" => {
            let variable = child(n, &["variable_declaration"])?;
            // The accessors are siblings of the property in this grammar.
            let mut last = n;
            while let Some(next) = last.next_named_sibling()
                && matches!(next.kind(), "getter" | "setter")
            {
                last = next;
            }
            Some(Decl {
                receiver: kotlin_receiver(text, n),
                last: Some(last),
                ..Decl::new(kind_text(text, variable, "simple_identifier")?, None)
            })
        }
        "secondary_constructor" => Some(Decl::new("constructor", None)),
        "anonymous_initializer" => Some(Decl::new("init", None)),
        "type_alias" => Some(Decl::new(name("type_identifier")?, None)),
        _ => None,
    }
}

/// `List` for `fun List<Int>?.sum()`. An extension in a class belongs to the class.
fn kotlin_receiver(text: &str, n: Node) -> Option<String> {
    n.parent().filter(|p| p.kind() == "source_file")?;
    let ty = field(text, n, "receiver")?.split('<').next()?;
    Some(ty.trim_matches(['(', ')', '?']).to_string())
}

fn container<'t>(name: &str, body: Option<Node<'t>>) -> Decl<'t> {
    Decl {
        has_members: true,
        ..Decl::new(name, body)
    }
}

/// The text from a token to a different child, on one line.
fn head(text: &str, n: Node, from: &str, to: Node) -> Option<String> {
    let words = text[token(n, from)?.start_byte()..to.start_byte()].split_whitespace();
    Some(words.collect::<Vec<_>>().join(" "))
}

fn field<'d>(text: &'d str, n: Node, name: &str) -> Option<&'d str> {
    n.child_by_field_name(name).map(|c| &text[c.byte_range()])
}

fn kind_text<'d>(text: &'d str, n: Node, kind: &str) -> Option<&'d str> {
    child(n, &[kind]).map(|c| &text[c.byte_range()])
}

/// First child of one of these kinds.
fn child<'t>(n: Node<'t>, kinds: &[&str]) -> Option<Node<'t>> {
    let mut cursor = n.walk();
    n.named_children(&mut cursor)
        .find(|c| kinds.contains(&c.kind()))
}

fn token<'t>(n: Node<'t>, kind: &str) -> Option<Node<'t>> {
    let mut cursor = n.walk();
    n.children(&mut cursor).find(|c| c.kind() == kind)
}
