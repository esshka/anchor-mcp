use std::ops::Range;
use std::path::Path;

use tree_sitter::{InputEdit, Node, Parser, Point, Tree};

use crate::clojure;
use crate::cpp;
use crate::doc::Doc;
use crate::edit::Change;
use crate::mobile;
pub use crate::symbol::{Shared, Symbol};
use crate::syntax::{SyntaxError, errors};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Rust,
    Go,
    Ts,
    Tsx,
    Js,
    Python,
    Ruby,
    Clojure,
    Dart,
    Swift,
    Kotlin,
    Cpp,
}

pub struct Parsed {
    pub symbols: Vec<Symbol>,
    pub errors: Vec<SyntaxError>,
    tree: Tree,
}

impl Lang {
    pub fn from_path(path: &Path) -> Option<Lang> {
        Some(match path.extension()?.to_str()? {
            "rs" => Lang::Rust,
            "go" => Lang::Go,
            "ts" | "mts" | "cts" => Lang::Ts,
            "tsx" => Lang::Tsx,
            "js" | "mjs" | "cjs" | "jsx" => Lang::Js,
            "py" | "pyi" => Lang::Python,
            "rb" | "rake" | "gemspec" | "ru" | "rbi" => Lang::Ruby,
            "clj" | "cljs" | "cljc" | "bb" => Lang::Clojure,
            "dart" => Lang::Dart,
            "swift" => Lang::Swift,
            "kt" | "kts" => Lang::Kotlin,
            "cpp" | "cc" | "cxx" | "h" | "hpp" | "hh" | "hxx" | "inl" | "ipp" => Lang::Cpp,
            _ => return None,
        })
    }

    fn grammar(self) -> tree_sitter::Language {
        match self {
            Lang::Rust => tree_sitter_rust::LANGUAGE.into(),
            Lang::Go => tree_sitter_go::LANGUAGE.into(),
            Lang::Ts => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Lang::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
            Lang::Js => tree_sitter_javascript::LANGUAGE.into(),
            Lang::Python => tree_sitter_python::LANGUAGE.into(),
            Lang::Ruby => tree_sitter_ruby::LANGUAGE.into(),
            Lang::Clojure => tree_sitter_clojure_orchard::LANGUAGE.into(),
            Lang::Dart => tree_sitter_dart::LANGUAGE.into(),
            Lang::Swift => tree_sitter_swift::LANGUAGE.into(),
            Lang::Kotlin => tree_sitter_kotlin::LANGUAGE.into(),
            Lang::Cpp => tree_sitter_cpp::LANGUAGE.into(),
        }
    }

    pub fn indent_unit(self) -> &'static str {
        match self {
            Lang::Go => "\t",
            Lang::Rust | Lang::Python | Lang::Swift | Lang::Kotlin | Lang::Cpp => "    ",
            _ => "  ",
        }
    }
}

impl Parsed {
    pub fn root(&self) -> Node<'_> {
        self.tree.root_node()
    }

    /// Symbols with this full path, or else with this path suffix.
    pub fn find(&self, query: &str) -> Vec<&Symbol> {
        let all: Vec<_> = self
            .symbols
            .iter()
            .filter_map(|s| s.matches(query).map(|full| (full, s)))
            .collect();
        let any_full = all.iter().any(|(full, _)| *full);
        all.into_iter()
            .filter(|(full, _)| *full == any_full)
            .map(|(_, s)| s)
            .collect()
    }

    pub fn enclosing(&self, line: usize) -> Option<&Symbol> {
        self.symbols
            .iter()
            .filter(|s| (s.start..s.end).contains(&line))
            .min_by_key(|s| s.end - s.start)
    }
}

/// Replaces the bytes `span` with `text`.
pub struct Splice {
    pub span: Range<usize>,
    pub text: String,
}

/// Parses the result of an edit from the tree of the old version, which is much faster.
/// The changes are in file order. Gives `None` if the result has syntax errors, because
/// the error recovery can then differ from a full parse.
pub fn reparse(lang: Lang, old: &Doc, changes: &[Change], new: &Doc) -> Option<Parsed> {
    let mut tree = old.parsed()?.tree.clone();
    let point = |byte: usize| {
        let row = old.line_at(byte);
        let start = old.lines.get(row).map_or(old.text.len(), |l| l.start);
        Point::new(row, byte - start)
    };
    // From the end, so that the old positions of the other changes stay correct.
    for s in changes.iter().rev().map(|c| &c.splice) {
        let start = point(s.span.start);
        let rows = s.text.matches('\n').count();
        let column = match s.text.rfind('\n') {
            Some(i) => s.text.len() - i - 1,
            None => start.column + s.text.len(),
        };
        tree.edit(&InputEdit {
            start_byte: s.span.start,
            old_end_byte: s.span.end,
            new_end_byte: s.span.start + s.text.len(),
            start_position: start,
            old_end_position: point(s.span.end),
            new_end_position: Point::new(start.row + rows, column),
        });
    }
    Some(parse(lang, new, Some(&tree))).filter(|p| !p.root().has_error())
}

pub fn parse(lang: Lang, doc: &Doc, old: Option<&Tree>) -> Parsed {
    let mut parser = Parser::new();
    parser
        .set_language(&lang.grammar())
        .expect("grammar version agrees with tree-sitter");
    let tree = parser
        .parse(&doc.text, old)
        .expect("no timeout or cancellation is set");
    let mut walk = Walk {
        lang,
        doc,
        symbols: Vec::new(),
    };
    walk.members(tree.root_node(), &[]);
    let errors = errors(lang, doc, tree.root_node());
    Parsed {
        symbols: walk.symbols,
        errors,
        tree,
    }
}

pub(crate) struct Decl<'t> {
    pub(crate) name: String,
    /// Names for the scope of the members. Empty: use `name`.
    pub(crate) scope_names: Vec<String>,
    pub(crate) receiver: Option<String>,
    pub(crate) body: Option<Node<'t>>,
    /// The last node of the declaration, if it has more than one.
    pub(crate) last: Option<Node<'t>>,
    /// The bytes of the body, if they are not the bytes of the `body` node.
    pub(crate) span: Option<Range<usize>>,
    /// A docstring in the head. The signature does not show it.
    pub(crate) doc: Option<Range<usize>>,
    pub(crate) has_members: bool,
    /// The name of the outer class is also a name for the scope of the members.
    pub(crate) is_companion: bool,
    pub(crate) shared: Option<Shared>,
}

impl<'t> Decl<'t> {
    pub(crate) fn new(name: &str, body: Option<Node<'t>>) -> Self {
        Decl {
            name: name.to_string(),
            scope_names: Vec::new(),
            receiver: None,
            body,
            last: None,
            span: None,
            doc: None,
            has_members: false,
            is_companion: false,
            shared: None,
        }
    }
}

struct Walk<'d> {
    lang: Lang,
    doc: &'d Doc,
    symbols: Vec<Symbol>,
}

impl<'d> Walk<'d> {
    fn text(&self, n: Node) -> &'d str {
        &self.doc.text[n.byte_range()]
    }

    fn field(&self, n: Node, name: &str) -> Option<&'d str> {
        n.child_by_field_name(name).map(|c| self.text(c))
    }

    fn members(&mut self, parent: Node, scope: &[Vec<String>]) {
        let mut cursor = parent.walk();
        let children: Vec<Node> = parent.named_children(&mut cursor).collect();
        for node in children {
            let grouped = self.lang == Lang::Go
                && matches!(
                    node.kind(),
                    "type_declaration" | "const_declaration" | "var_declaration"
                )
                && has_token(node, "(");
            if grouped || node.kind() == "var_spec_list" {
                self.members(node, scope);
            } else if let Some(decl) = self.classify(node) {
                self.push(node, decl, scope);
            } else if self.lang == Lang::Ruby
                && let Some(body) = ruby_block(node)
            {
                self.members(body, scope);
            } else if self.lang == Lang::Clojure && clojure::is_container(&self.doc.text, node) {
                self.members(node, scope);
            } else if self.lang == Lang::Cpp
                && let Some(body) = cpp::transparent(node)
            {
                self.members(body, scope);
            }
        }
    }

    fn push(&mut self, node: Node, decl: Decl, scope: &[Vec<String>]) {
        let mut scope = scope.to_vec();
        if let Some(receiver) = &decl.receiver {
            let parts = receiver.split("::").filter(|p| !p.is_empty());
            scope.extend(parts.map(|p| vec![p.to_string()]));
        }
        let body = decl.span.or(decl.body.map(|b| b.byte_range()));
        let last = decl.last.unwrap_or(node);
        let (end, end_row) = match heredoc_end(last) {
            Some(h) => (h.end_byte(), last_row(h)),
            None => (last.end_byte(), last_row(last)),
        };
        // A heredoc starts below its line, so the other code on that line is in the range too.
        let rest = self.doc.text[last.end_byte()..end].lines().next();
        let rest = rest.unwrap_or("");
        let row_end = last.end_byte() + rest.len();
        let rest = rest.trim_start();
        let alone = rest.is_empty() || rest.starts_with('#');
        let shared = decl.shared.or_else(|| {
            (!alone).then(|| Shared {
                own: vec![node.byte_range(), row_end..end],
                others: std::iter::once(last.end_byte()..row_end).collect(),
            })
        });
        self.symbols.push(Symbol {
            name: decl.name.clone(),
            scope: scope.clone(),
            start: self.attached_start(node),
            end: end_row + 1,
            signature: self.signature(node, body.as_ref().map(|b| b.start), decl.doc),
            node: node.start_byte()..end,
            body,
            shared,
        });
        if let (true, Some(body)) = (decl.has_members, decl.body) {
            if decl.is_companion
                && let Some(outer) = scope.pop()
            {
                // Kotlin code writes `A.make()` for a member of the companion of `A`.
                let full = |sign| format!("{}{sign}{}", outer[0], decl.name);
                let own = vec![full("::"), full("."), decl.name.clone()];
                scope.push([own, outer].concat());
                return self.members(body, &scope);
            }
            scope.push(if decl.scope_names.is_empty() {
                vec![decl.name]
            } else {
                decl.scope_names
            });
            self.members(body, &scope);
        }
    }

    fn signature(&self, node: Node, body: Option<usize>, doc: Option<Range<usize>>) -> String {
        let text = &self.doc.text;
        let text = match (body, doc) {
            (Some(b), Some(d)) => {
                &format!("{}{}", &text[node.start_byte()..d.start], &text[d.end..b])
            }
            (Some(b), None) => &text[node.start_byte()..b],
            (None, _) => self.text(node).lines().next().unwrap_or(""),
        };
        let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if one_line.chars().count() > 160 {
            one_line.chars().take(157).collect::<String>() + "..."
        } else {
            one_line
        }
    }

    /// First row of the comments and attributes directly above the node.
    fn attached_start(&self, node: Node) -> usize {
        let mut start = node.start_position().row;
        let mut prev = previous(node);
        while let Some(p) = prev {
            let text = self.text(p);
            let attached = matches!(
                p.kind(),
                "comment"
                    | "line_comment"
                    | "block_comment"
                    | "multiline_comment"
                    | "documentation_comment"
                    | "attribute_item"
            ) && !text.starts_with("//!")
                && !text.starts_with("/*!")
                && (!matches!(self.lang, Lang::Ruby | Lang::Clojure) || !file_comment(text));
            let row = p.start_position().row;
            let line_start = self.doc.lines[row].start;
            let own_line = self.doc.text[line_start..p.start_byte()].trim().is_empty();
            if !attached || !own_line || last_row(p) + 1 < start {
                break;
            }
            start = row;
            prev = previous(p);
        }
        start
    }

    fn classify<'t>(&self, n: Node<'t>) -> Option<Decl<'t>> {
        match self.lang {
            Lang::Rust => self.rust(n),
            Lang::Go => self.go(n),
            Lang::Python => self.python(n),
            Lang::Ruby => self.ruby(n),
            Lang::Clojure => clojure::classify(&self.doc.text, n),
            Lang::Dart => mobile::dart(&self.doc.text, n),
            Lang::Swift => mobile::swift(&self.doc.text, n),
            Lang::Kotlin => mobile::kotlin(&self.doc.text, n),
            Lang::Cpp => cpp::classify(&self.doc.text, n),
            _ => self.script(n),
        }
    }

    fn rust<'t>(&self, n: Node<'t>) -> Option<Decl<'t>> {
        let body = n.child_by_field_name("body");
        match n.kind() {
            "impl_item" => {
                let ty = n.child_by_field_name("type")?;
                let base = ty.child_by_field_name("type").unwrap_or(ty);
                let base = self.text(base).to_string();
                let one_line = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
                let ty = one_line(self.text(ty));
                // The main name of the members must not be equal for two implementations.
                let (name, scope_names) = match self.field(n, "trait") {
                    Some(t) => {
                        let name = format!("impl {} for {ty}", one_line(t));
                        (name.clone(), vec![name, base])
                    }
                    None if ty == base => (format!("impl {ty}"), vec![base]),
                    None => (format!("impl {ty}"), vec![format!("impl {ty}"), base]),
                };
                Some(Decl {
                    scope_names,
                    has_members: true,
                    ..Decl::new(&name, body)
                })
            }
            "trait_item" | "mod_item" => Some(Decl {
                has_members: true,
                ..Decl::new(self.field(n, "name")?, body)
            }),
            "function_item"
            | "function_signature_item"
            | "struct_item"
            | "enum_item"
            | "union_item"
            | "const_item"
            | "static_item"
            | "type_item"
            | "associated_type"
            | "macro_definition" => Some(Decl::new(self.field(n, "name")?, body)),
            _ => None,
        }
    }

    fn go<'t>(&self, n: Node<'t>) -> Option<Decl<'t>> {
        match n.kind() {
            "function_declaration" => Some(Decl::new(
                self.field(n, "name")?,
                n.child_by_field_name("body"),
            )),
            "method_declaration" => {
                let receiver = self.field(n, "receiver")?;
                let ty = receiver.trim_matches(['(', ')']).split('[').next()?;
                let ty = ty.split([' ', '*']).rfind(|s| !s.is_empty())?;
                Some(Decl {
                    receiver: Some(ty.to_string()),
                    ..Decl::new(self.field(n, "name")?, n.child_by_field_name("body"))
                })
            }
            "type_declaration" | "const_declaration" | "var_declaration" => {
                self.go(n.named_child(0)?)
            }
            "type_spec" | "type_alias" | "const_spec" | "var_spec" => {
                let mut cursor = n.walk();
                // For `const`, the field has the commas too.
                let names = n.children_by_field_name("name", &mut cursor);
                let names = names.filter(|c| c.is_named());
                let mut parts: Vec<_> = names.map(|c| vec![c.byte_range()]).collect();
                let mut cursor = n.walk();
                let values: Vec<_> = n
                    .child_by_field_name("value")
                    .into_iter()
                    .flat_map(|v| v.named_children(&mut cursor).collect::<Vec<_>>())
                    .filter(|v| v.kind() != "comment")
                    .collect();
                // In `a, b = f()` the value belongs to all names.
                if values.len() == parts.len() {
                    for (part, value) in parts.iter_mut().zip(values) {
                        part.push(value.byte_range());
                    }
                }
                Some(Decl {
                    shared: Shared::new(parts),
                    ..Decl::new(self.field(n, "name")?, None)
                })
            }
            _ => None,
        }
    }

    fn python<'t>(&self, n: Node<'t>) -> Option<Decl<'t>> {
        let body = n.child_by_field_name("body");
        match n.kind() {
            "decorated_definition" => self.python(n.child_by_field_name("definition")?),
            "function_definition" => Some(Decl::new(self.field(n, "name")?, body)),
            "class_definition" => Some(Decl {
                has_members: true,
                ..Decl::new(self.field(n, "name")?, body)
            }),
            "expression_statement" => {
                let left = n.named_child(0).filter(|c| c.kind() == "assignment")?;
                let value = left.child_by_field_name("right");
                let left = left.child_by_field_name("left")?;
                let next = value.filter(|v| v.kind() == "assignment");
                let next = next.and_then(|v| v.child_by_field_name("left"));
                let parts = [Some(left), next].into_iter().flatten();
                (left.kind() == "identifier").then(|| Decl {
                    shared: Shared::new(parts.map(|p| vec![p.byte_range()]).collect()),
                    ..Decl::new(self.text(left), None)
                })
            }
            _ => None,
        }
    }

    fn ruby<'t>(&self, n: Node<'t>) -> Option<Decl<'t>> {
        let body = n.child_by_field_name("body");
        match n.kind() {
            "class" | "module" => {
                let (receiver, name) = self.constant(n.child_by_field_name("name")?)?;
                Some(Decl {
                    receiver,
                    span: ruby_body(n),
                    has_members: true,
                    ..Decl::new(name, body)
                })
            }
            "method" | "singleton_method" => Some(Decl {
                receiver: self
                    .field(n, "object")
                    .filter(|o| *o != "self")
                    .map(str::to_string),
                span: ruby_body(n),
                ..Decl::new(self.field(n, "name")?, None)
            }),
            // `private def f`, and other calls that get only a method.
            "call" => {
                let args = n.child_by_field_name("arguments")?;
                let inner = args
                    .named_child(0)
                    .filter(|_| args.named_child_count() == 1)?;
                matches!(inner.kind(), "method" | "singleton_method" | "call")
                    .then(|| self.ruby(inner))
                    .flatten()
            }
            "assignment" | "operator_assignment" => {
                let left = n.child_by_field_name("left")?;
                let value = n.child_by_field_name("right");
                let many = left.kind() == "left_assignment_list";
                let first = if many { left.named_child(0)? } else { left };
                let (receiver, name) = self.constant(first)?;
                let chain = value.filter(|v| v.kind() == "assignment");
                let mut others: Vec<Node> = chain
                    .and_then(|v| v.child_by_field_name("left"))
                    .into_iter()
                    .collect();
                if many {
                    let mut cursor = left.walk();
                    others.extend(left.named_children(&mut cursor).skip(1));
                }
                // `Point = Struct.new(:x) do ... end` has methods.
                let block = value.and_then(|v| v.child_by_field_name("block"));
                let block = block.filter(|b| b.kind() == "do_block");
                Some(Decl {
                    receiver,
                    span: block.and_then(ruby_body),
                    has_members: true,
                    shared: (many || chain.is_some()).then(|| Shared {
                        own: vec![first.byte_range()],
                        others: others.iter().map(Node::byte_range).collect(),
                    }),
                    ..Decl::new(name, block.and_then(|b| b.child_by_field_name("body")))
                })
            }
            _ => None,
        }
    }

    /// `A::B::C` gives the scope `A::B` and the name `C`.
    fn constant(&self, n: Node) -> Option<(Option<String>, &'d str)> {
        match n.kind() {
            "constant" => Some((None, self.text(n))),
            "scope_resolution" => {
                let scope = self.field(n, "scope").map(str::to_string);
                Some((scope, self.field(n, "name")?))
            }
            _ => None,
        }
    }

    fn script<'t>(&self, n: Node<'t>) -> Option<Decl<'t>> {
        let body = n.child_by_field_name("body");
        match n.kind() {
            "export_statement" => {
                if let Some(d) = n.child_by_field_name("declaration") {
                    return Some(self.script(d).unwrap_or(Decl::new("default", None)));
                }
                let value = n.child_by_field_name("value")?;
                Some(Decl::new("default", function_body(value)))
            }
            "ambient_declaration" | "expression_statement" => {
                let inner = n.named_child(0)?;
                let ok = n.kind() == "ambient_declaration" || inner.kind() == "internal_module";
                ok.then(|| self.script(inner)).flatten()
            }
            "function_declaration"
            | "generator_function_declaration"
            | "function_signature"
            | "method_definition"
            | "abstract_method_signature"
            | "interface_declaration"
            | "type_alias_declaration"
            | "enum_declaration" => Some(Decl::new(self.field(n, "name")?, body)),
            "class_declaration" | "abstract_class_declaration" | "internal_module" | "module" => {
                Some(Decl {
                    has_members: true,
                    ..Decl::new(self.field(n, "name").unwrap_or("default"), body)
                })
            }
            "lexical_declaration" | "variable_declaration" => {
                let mut cursor = n.walk();
                let all = n.named_children(&mut cursor);
                let all: Vec<_> = all.filter(|c| c.kind() == "variable_declarator").collect();
                let first = all.first()?;
                let value = first.child_by_field_name("value");
                Some(Decl {
                    shared: Shared::new(all.iter().map(|d| vec![d.byte_range()]).collect()),
                    ..Decl::new(self.field(*first, "name")?, value.and_then(function_body))
                })
            }
            "public_field_definition" | "field_definition" => {
                let name = self
                    .field(n, "name")
                    .or_else(|| self.field(n, "property"))?;
                let value = n.child_by_field_name("value");
                Some(Decl::new(name, value.and_then(function_body)))
            }
            _ => None,
        }
    }
}

fn function_body(value: Node) -> Option<Node> {
    let is_fn = matches!(value.kind(), "arrow_function" | "function_expression");
    value
        .child_by_field_name("body")
        .filter(|b| is_fn && b.kind() == "statement_block")
}

/// The code of `class << self` and of a call with a block, such as `included do`.
fn ruby_block(n: Node) -> Option<Node> {
    let owner = match n.kind() {
        "singleton_class" => {
            n.child_by_field_name("value")
                .filter(|v| v.kind() == "self")?;
            n
        }
        _ => n
            .child_by_field_name("block")
            .filter(|b| b.kind() == "do_block")?,
    };
    owner.child_by_field_name("body")
}

/// From the end of the head to the `end`. The grammar has no comments and no empty body in its node.
fn ruby_body(n: Node) -> Option<Range<usize>> {
    let end = n.child(n.child_count().checked_sub(1)?)?;
    let head = ["superclass", "parameters", "name"]
        .iter()
        .find_map(|f| n.child_by_field_name(f))
        .or_else(|| n.child(0))?;
    (end.kind() == "end").then(|| head.end_byte()..end.start_byte())
}

/// The last heredoc that starts on the last line of the node. Its text is not in the node.
fn heredoc_end(node: Node) -> Option<Node> {
    let mut row = node.end_position().row;
    let mut found = None;
    let mut next = node.next_sibling();
    while let Some(n) = next.filter(|n| n.start_position().row <= row) {
        if n.kind() == "heredoc_body" {
            row = n.end_position().row;
            found = Some(n);
        }
        next = n.next_sibling();
    }
    found
}

/// The node before this one. In Ruby, a comment before the first member is outside the body node.
fn previous(node: Node) -> Option<Node> {
    node.prev_sibling().or_else(|| {
        let parent = node.parent().filter(|p| p.kind() == "body_statement")?;
        parent.prev_sibling()
    })
}

/// A Ruby comment or a `#!` line for the file, not for the code below it.
fn file_comment(text: &str) -> bool {
    let words = text.trim_start_matches(['#', ' ']);
    let magic = [
        "frozen_string_literal:",
        "encoding:",
        "coding:",
        "typed:",
        "-*-",
    ];
    text.starts_with("#!") || magic.iter().any(|m| words.starts_with(m))
}

fn has_token(node: Node, token: &str) -> bool {
    let mut cursor = node.walk();
    node.children(&mut cursor).any(|c| c.kind() == token)
}

/// Some nodes, such as Rust doc comments, end at column 0 of the next row.
fn last_row(node: Node) -> usize {
    let (start, end) = (node.start_position(), node.end_position());
    if end.column == 0 && end.row > start.row {
        end.row - 1
    } else {
        end.row
    }
}
