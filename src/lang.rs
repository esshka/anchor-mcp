use std::ops::Range;
use std::path::Path;

use tree_sitter::{InputEdit, Node, Parser, Point, Tree};

use crate::doc::Doc;
use crate::edit::Change;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Rust,
    Go,
    Ts,
    Tsx,
    Js,
    Python,
    Ruby,
}

#[derive(Debug)]
pub struct Symbol {
    pub name: String,
    /// Enclosing names. Each entry lists the accepted spellings, the main one first.
    pub scope: Vec<Vec<String>>,
    /// 0-based lines `start..end`, with the attached comments and attributes.
    pub start: usize,
    pub end: usize,
    pub signature: String,
    pub node: Range<usize>,
    pub body: Option<Range<usize>>,
    /// The declaration has more than one name, for example `let a = 1, b = 2`.
    pub shared: bool,
}

pub struct SyntaxError {
    pub line: usize,
    pub column: usize,
    pub what: String,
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
        }
    }

    pub fn indent_unit(self) -> &'static str {
        match self {
            Lang::Go => "\t",
            Lang::Rust | Lang::Python => "    ",
            _ => "  ",
        }
    }
}

impl Symbol {
    pub fn full_name(&self) -> String {
        let mut parts: Vec<&str> = self.scope.iter().map(|s| s[0].as_str()).collect();
        parts.push(&self.name);
        parts.join("::")
    }

    pub fn is_full_name(&self, query: &str) -> bool {
        self.matches(query) == Some(true)
    }

    /// `Some(true)` for the full path, `Some(false)` for a shorter suffix of it.
    fn matches(&self, query: &str) -> Option<bool> {
        if query == self.name {
            return Some(self.scope.is_empty());
        }
        matches_scope(strip_part(query, &self.name)?, &self.scope)
    }
}

fn strip_part<'a>(query: &'a str, part: &str) -> Option<&'a str> {
    let rest = query.strip_suffix(part)?;
    rest.strip_suffix("::")
        .or_else(|| rest.strip_suffix(['.', '#']))
}

fn matches_scope(query: &str, scope: &[Vec<String>]) -> Option<bool> {
    let (last, outer) = scope.split_last()?;
    last.iter()
        .filter_map(|name| {
            if query == name {
                Some(outer.is_empty())
            } else {
                matches_scope(strip_part(query, name)?, outer)
            }
        })
        .max()
}

impl Parsed {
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
    Some(parse(lang, new, Some(&tree))).filter(|p| p.errors.is_empty())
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
    let mut errors = Vec::new();
    syntax_errors(tree.root_node(), &doc.text, &mut errors);
    Parsed {
        symbols: walk.symbols,
        errors,
        tree,
    }
}

fn syntax_errors(node: Node, text: &str, out: &mut Vec<SyntaxError>) {
    if !node.has_error() {
        return;
    }
    if node.is_error() || node.is_missing() {
        let p = node.start_position();
        let what = if node.is_missing() {
            format!("missing `{}`", node.kind())
        } else {
            let first = text[node.byte_range()].lines().next().unwrap_or("");
            format!(
                "unexpected `{}`",
                first.chars().take(40).collect::<String>()
            )
        };
        out.push(SyntaxError {
            line: p.row + 1,
            column: p.column + 1,
            what,
        });
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        syntax_errors(child, text, out);
    }
}

struct Decl<'t> {
    name: String,
    /// Names for the scope of the members. Empty: use `name`.
    scope_names: Vec<String>,
    receiver: Option<String>,
    body: Option<Node<'t>>,
    /// The bytes of the body, if they are not the bytes of the `body` node.
    span: Option<Range<usize>>,
    has_members: bool,
    shared: bool,
}

impl<'t> Decl<'t> {
    fn new(name: &str, body: Option<Node<'t>>) -> Self {
        Decl {
            name: name.to_string(),
            scope_names: Vec::new(),
            receiver: None,
            body,
            span: None,
            has_members: false,
            shared: false,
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
        let (end, end_row) = match heredoc_end(node) {
            Some(h) => (h.end_byte(), last_row(h)),
            None => (node.end_byte(), last_row(node)),
        };
        // A heredoc starts below its line, so the other code on that line is in the range too.
        let rest = self.doc.text[node.end_byte()..end].lines().next();
        let rest = rest.unwrap_or("").trim_start();
        self.symbols.push(Symbol {
            name: decl.name.clone(),
            scope: scope.clone(),
            start: self.attached_start(node),
            end: end_row + 1,
            signature: self.signature(node, body.as_ref().map(|b| b.start)),
            node: node.start_byte()..end,
            body,
            shared: decl.shared || !(rest.is_empty() || rest.starts_with('#')),
        });
        if let (true, Some(body)) = (decl.has_members, decl.body) {
            scope.push(if decl.scope_names.is_empty() {
                vec![decl.name]
            } else {
                decl.scope_names
            });
            self.members(body, &scope);
        }
    }

    fn signature(&self, node: Node, body: Option<usize>) -> String {
        let text = match body {
            Some(b) => &self.doc.text[node.start_byte()..b],
            None => self.text(node).lines().next().unwrap_or(""),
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
                "comment" | "line_comment" | "block_comment" | "attribute_item"
            ) && !text.starts_with("//!")
                && !text.starts_with("/*!")
                && (self.lang != Lang::Ruby || !file_comment(text));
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
                let (name, scope_names) = match self.field(n, "trait") {
                    Some(t) => {
                        let name = format!("impl {t} for {}", self.text(ty));
                        (name.clone(), vec![name, base])
                    }
                    None => (format!("impl {}", self.text(ty)), vec![base]),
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
                Some(Decl {
                    shared: n.children_by_field_name("name", &mut cursor).count() > 1,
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
                (left.kind() == "identifier").then(|| Decl {
                    shared: value.is_some_and(|v| v.kind() == "assignment"),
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
                // `Point = Struct.new(:x) do ... end` has methods.
                let block = value.and_then(|v| v.child_by_field_name("block"));
                let block = block.filter(|b| b.kind() == "do_block");
                Some(Decl {
                    receiver,
                    span: block.and_then(ruby_body),
                    has_members: true,
                    shared: many || value.is_some_and(|v| v.kind() == "assignment"),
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
                let mut all = n
                    .named_children(&mut cursor)
                    .filter(|c| c.kind() == "variable_declarator");
                let first = all.next()?;
                let value = first.child_by_field_name("value");
                Some(Decl {
                    shared: all.next().is_some(),
                    ..Decl::new(self.field(first, "name")?, value.and_then(function_body))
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

/// A Ruby comment for the file, not for the code below it.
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
