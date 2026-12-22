//! The definitions in Clojure. Its grammar has only lists, so the first word gives the kind.

use std::ops::Range;

use tree_sitter::Node;

use crate::lang::Decl;

/// True for a form whose definitions are at the top level too.
pub fn is_container(text: &str, n: Node) -> bool {
    match n.kind() {
        "read_cond_lit" | "splicing_read_cond_lit" => true,
        _ => matches!(head(text, n), Some("do" | "let")),
    }
}

pub fn classify<'t>(text: &str, n: Node<'t>) -> Option<Decl<'t>> {
    let head = head(text, n)?;
    let known = matches!(
        head,
        "def"
            | "defn"
            | "defn-"
            | "defmacro"
            | "defmulti"
            | "defmethod"
            | "defprotocol"
            | "defrecord"
            | "deftype"
            | "deftest"
    );
    let all = values(n);
    let name_node = *all.get(1).filter(|_| known)?;
    let name = symbol_name(text, name_node)?;
    let mut decl = Decl::new(name, None);
    match head {
        "defn" | "defn-" | "defmacro" => {
            let mut rest = &all[2..];
            if let [doc, _, ..] = rest
                && doc.kind() == "str_lit"
            {
                decl.doc = Some(doc.byte_range());
                rest = &rest[1..];
            }
            if let [meta, _, ..] = rest
                && meta.kind() == "map_lit"
            {
                rest = &rest[1..];
            }
            decl.span = function_body(n, rest);
        }
        "defmethod" => {
            let value = *all.get(2)?;
            let value = text[value.byte_range()].split_whitespace();
            decl.name = format!("{name} {}", value.collect::<Vec<_>>().join(" "));
            let rest = &all[3..];
            // A method can have a name for stack traces.
            let named = rest.first().is_some_and(|v| v.kind() == "sym_lit");
            decl.span = function_body(n, &rest[usize::from(named)..]);
        }
        "deftest" => decl.span = to_end(n, name_node),
        _ => {}
    }
    Some(decl)
}

/// The code after the parameters, or all arities. `None` for an unknown form, such as the
/// `:- Type` of `s/defn`, because a type can look like the parameters.
fn function_body(n: Node, rest: &[Node]) -> Option<Range<usize>> {
    let first = rest.first()?;
    match first.kind() {
        "vec_lit" => to_end(n, *first),
        "list_lit" => Some(first.start_byte()..close(n)?),
        _ => None,
    }
}

fn to_end(n: Node, before: Node) -> Option<Range<usize>> {
    Some(before.end_byte()..close(n)?)
}

/// The start of the last `)`.
fn close(n: Node) -> Option<usize> {
    let last = n.child(n.child_count().checked_sub(1)?)?;
    (last.kind() == ")" && !last.is_missing()).then(|| last.start_byte())
}

/// The condition for a part of a form such as `if` or `cond`. `None` for all other forms.
pub fn branch(text: &str, n: Node, part: Node) -> Option<String> {
    let head = head(text, n)?;
    let all = values(n);
    let at = all.iter().position(|v| *v == part).unwrap_or(0);
    let form = |i: usize| all.get(i).map_or("", |v| &text[v.byte_range()]);
    // The number of forms before the pairs of a test and its result.
    let pairs = match head {
        "if" | "if-not" | "if-let" | "if-some" => return Some(format!("{head} {} {at}", form(1))),
        "when" | "when-not" | "when-let" | "when-some" | "when-first" | "while" | "catch"
        | "finally" => return Some(format!("{head} {}", form(1))),
        "cond" => 1,
        "case" | "cond->" | "cond->>" => 2,
        "condp" => 3,
        _ => return None,
    };
    let test = match at > pairs && (at - pairs) % 2 == 1 {
        true => form(at - 1),
        false => "",
    };
    Some(format!(
        "{head} {} {test}",
        if pairs > 1 { form(1) } else { "" }
    ))
}

fn head<'d>(text: &'d str, n: Node) -> Option<&'d str> {
    (n.kind() == "list_lit").then_some(())?;
    symbol_name(text, *values(n).first()?)
}

/// The name without the metadata and the namespace.
fn symbol_name<'d>(text: &'d str, n: Node) -> Option<&'d str> {
    let name = n.child_by_field_name("name")?;
    (n.kind() == "sym_lit").then(|| &text[name.byte_range()])
}

/// The forms of a list, without comments and `#_` forms.
fn values(n: Node) -> Vec<Node> {
    let mut cursor = n.walk();
    n.children_by_field_name("value", &mut cursor).collect()
}

/// `-`, `?`, and others are part of a name: `user` is not a word in `user-id`.
pub fn is_word(c: char) -> bool {
    c.is_alphanumeric() || "_-*+!?<>=".contains(c)
}

/// `x'` and `x#` are names, but `'x` is the name `x` with a quote.
pub fn is_word_after(c: char) -> bool {
    is_word(c) || c == '\'' || c == '#'
}
