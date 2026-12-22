use std::ops::Range;
use std::sync::{Arc, LazyLock};

use regex::Regex;
use schemars::JsonSchema;
use serde::Deserialize;

use crate::anchor::{Anchor, Place, Pos, parse_anchor};
use crate::clojure;
use crate::doc::Doc;
use crate::flow::steps;
use crate::lang::{Lang, Parsed, Splice, Symbol};
use crate::locate::{aligned, only, relocate};
use crate::render::hidden;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    Replace,
    Delete,
    InsertBefore,
    InsertAfter,
    ReplaceBody,
    Substitute,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    pub op: Op,
    /// `43:kd`, `42:ab-64:fx`, or a symbol such as `User::save`. For substitute also `*`, the full file
    pub at: String,
    /// For substitute: the text to replace, each time it occurs as a whole word in `at`
    pub find: Option<String>,
    /// New code, without line prefixes
    pub text: Option<String>,
}

/// How the caller proves that it knows the current code.
pub enum Proof {
    Current,
    Snapshot(Arc<Doc>),
    /// No version, or one that the server does not know.
    ChecksumOnly,
}

#[derive(Debug)]
pub struct Found<'a> {
    /// 0-based lines `start..end` of the current file.
    pub start: usize,
    pub end: usize,
    pub symbol: Option<&'a Symbol>,
    /// Old 1-based line, if the block moved.
    pub moved_from: Option<usize>,
}

pub fn resolve<'a>(cur: &'a Doc, proof: &Proof, anchor: &Anchor) -> Result<Found<'a>, String> {
    match &anchor.place {
        Place::Start => match proof {
            Proof::Current => Ok(Found {
                start: 0,
                end: 0,
                symbol: None,
                moved_from: None,
            }),
            _ => Err("`0` needs the current `version`".into()),
        },
        Place::File => match proof {
            Proof::Current => Ok(Found {
                start: 0,
                end: cur.lines.len(),
                symbol: None,
                moved_from: None,
            }),
            _ => Err("`*` needs the current `version`".into()),
        },
        Place::Lines(a, b) => lines(cur, proof, a, b, anchor.checksum),
        Place::Symbol(name) => {
            let symbol = symbol(cur, proof, name, anchor.checksum)?;
            Ok(Found {
                start: symbol.start,
                end: symbol.end,
                symbol: Some(symbol),
                moved_from: None,
            })
        }
    }
}

fn check(doc: &Doc, a: &Pos, b: &Pos, sum: Option<u32>) -> Result<(), String> {
    for p in [a, b] {
        if p.line > doc.lines.len() {
            return Err(format!("the file has {} lines only", doc.lines.len()));
        }
        let real = doc.tag(p.line - 1);
        if real != p.tag {
            return Err(format!("line {} has the tag `{real}`", p.line));
        }
    }
    match sum {
        Some(s) if s != doc.checksum(a.line - 1, b.line) => {
            Err("the checksum does not agree with the lines".into())
        }
        _ => Ok(()),
    }
}

fn lines<'a>(
    cur: &'a Doc,
    proof: &Proof,
    a: &Pos,
    b: &Pos,
    sum: Option<u32>,
) -> Result<Found<'a>, String> {
    let (start, end) = (a.line - 1, b.line);
    let at = |new_start: usize| Found {
        start: new_start,
        end: new_start + end - start,
        symbol: None,
        moved_from: (new_start != start).then_some(a.line),
    };
    match proof {
        Proof::Current => check(cur, a, b, sum).map(|_| at(start)),
        Proof::Snapshot(old) => {
            check(old, a, b, sum)
                .map_err(|e| format!("wrong anchor for version {:08x}: {e}", old.version))?;
            let solid = |i: usize| old.line(i).contains(char::is_alphanumeric);
            let new_start = relocate(&old.hashes(), start, end, &cur.hashes(), solid)
                .map_err(|e| format!("stale: {e}"))?;
            if same_place(old, start, end, cur, new_start) {
                Ok(at(new_start))
            } else {
                Err("stale: equal lines are now at a different place in the code, or under a different condition".into())
            }
        }
        // An older snapshot is not used here. The caller can mean a newer read of the same text.
        Proof::ChecksumOnly => {
            if sum.is_none() {
                return Err("a line anchor needs a known `version`".into());
            }
            check(cur, a, b, sum).map_err(|e| format!("stale: {e}. Send `version`"))?;
            let hashes = cur.hashes();
            only(&hashes, &hashes[start..end])
                .map(at)
                .ok_or("equal lines occur more than one time: send `version`".into())
        }
    }
}

fn named<'a>(parsed: &'a Parsed, full: &str) -> Vec<&'a Symbol> {
    let all = parsed.symbols.iter();
    all.filter(|s| s.full_name() == full).collect()
}

/// Two blocks with `#[cfg]` can have equal names, and a new one can be the copy of the old one.
fn copied(old: &Doc, new: &Doc, full: &str) -> bool {
    let count = |d: &Doc| d.parsed().map_or(0, |p| named(p, full).len());
    count(new) > 1 && count(old) != count(new)
}

/// The lines must be in the same symbol, and a comparison of its two versions must keep them.
/// Without a symbol, the comparison is of the full files.
fn same_place(old: &Doc, start: usize, end: usize, new: &Doc, new_start: usize) -> bool {
    let home = |d: &Doc, a: usize, b: usize| {
        let name = |line| Some(d.parsed()?.enclosing(line)?.full_name());
        (name(a), name(b - 1))
    };
    let names = home(old, start, end);
    if names != home(new, new_start, new_start + end - start) {
        return false;
    }
    if [&names.0, &names.1]
        .into_iter()
        .flatten()
        .any(|n| copied(old, new, n))
    {
        return false;
    }
    let branch = |d: &Doc, a: usize, b: usize| {
        let bytes = d.lines[a].start..d.lines[b - 1].end;
        let code = &d.text[bytes.clone()];
        let first = bytes.start + code.len() - code.trim_start().len();
        let last = first + code.trim().len();
        Some(steps(d.parsed()?.root(), &d.text, first..last))
    };
    if branch(old, start, end) != branch(new, new_start, new_start + end - start) {
        return false;
    }
    let region = |d: &Doc| {
        let name = names.0.as_ref().filter(|n| names.1.as_ref() == Some(n))?;
        match named(d.parsed()?, name)[..] {
            [s] => Some(s.start..s.end),
            _ => None,
        }
    };
    let (before, after) = match (region(old), region(new)) {
        (Some(o), Some(n)) => (o, n),
        _ => (0..old.lines.len(), 0..new.lines.len()),
    };
    let place = aligned(
        &old.hashes()[before.clone()],
        start - before.start,
        end - before.start,
        &new.hashes()[after.clone()],
    );
    place.is_some_and(|p| p + after.start == new_start)
}

fn one<'a>(doc: &Doc, name: &str, found: Vec<&'a Symbol>) -> Result<&'a Symbol, String> {
    match found[..] {
        [s] => Ok(s),
        [] => Err(format!("no symbol `{name}`")),
        _ => {
            let list: Vec<_> = found
                .iter()
                .map(|s| format!("{} {}", s.full_name(), doc.anchor_sum(s.start, s.end)))
                .collect();
            Err(format!("`{name}` is ambiguous: {}", list.join(", ")))
        }
    }
}

pub fn find_symbol<'a>(doc: &'a Doc, name: &str) -> Result<&'a Symbol, String> {
    let parsed = doc.parsed().ok_or("no symbol support for this file type")?;
    one(doc, name, parsed.find(name))
}

fn symbol<'a>(
    cur: &'a Doc,
    proof: &Proof,
    name: &str,
    sum: Option<u32>,
) -> Result<&'a Symbol, String> {
    let parsed = cur.parsed().ok_or("no symbol support for this file type")?;
    let equal = |found: Vec<&'a Symbol>, sum: u32| -> Vec<&'a Symbol> {
        found
            .into_iter()
            .filter(|s| cur.checksum(s.start, s.end) == sum)
            .collect()
    };
    let found = match (proof, sum) {
        (Proof::Current, None) => parsed.find(name),
        (Proof::Current, Some(sum)) => equal(parsed.find(name), sum),
        (Proof::Snapshot(old), _) => {
            // The old version tells which symbol the name means. It can mean a different one now.
            let before = symbol(old, &Proof::Current, name, sum)
                .map_err(|e| format!("wrong anchor for version {:08x}: {e}", old.version))?;
            let full = before.full_name();
            if copied(old, cur, &full) {
                return Err(format!(
                    "stale: there are now more or fewer symbols `{full}`"
                ));
            }
            equal(named(parsed, &full), old.checksum(before.start, before.end))
        }
        (Proof::ChecksumOnly, None) => {
            return Err("a symbol needs a known `version` or a checksum".into());
        }
        (Proof::ChecksumOnly, Some(sum)) => {
            let full = parsed.find(name);
            if full.iter().any(|s| !s.is_full_name(name)) {
                return Err(
                    "a short name needs a known `version`: send it, or the full name".into(),
                );
            }
            equal(full, sum)
        }
    };
    if found.is_empty() && !parsed.find(name).is_empty() {
        return Err(format!("stale: `{name}` changed"));
    }
    one(cur, name, found)
}

pub struct Change {
    pub splice: Splice,
    insert: bool,
    /// Index in the request.
    pub index: usize,
    pub op: Op,
    pub moved: Option<(usize, usize)>,
}

/// Finds all anchors and makes the byte changes, in file order.
pub fn plan(cur: &Doc, proof: &Proof, edits: &[Edit]) -> Result<Vec<Change>, String> {
    if edits.is_empty() {
        return Err("`edits` is empty".into());
    }
    let mut changes = Vec::new();
    let mut problems = Vec::new();
    for (index, edit) in edits.iter().enumerate() {
        let found = parse_anchor(&edit.at).and_then(|a| Ok((resolve(cur, proof, &a)?, a)));
        let made = found.and_then(|(f, a)| match (edit.op, a.place) {
            (Op::Substitute, _) => substitute(cur, edit, &f, index),
            (_, Place::File) => Err("`*` is valid for `substitute` only".into()),
            (_, place) => {
                let change = change(cur, edit, &f, place == Place::Start, index)?;
                if a.checksum.is_none() {
                    no_hidden_text(cur, edit, &change)?;
                }
                Ok(vec![change])
            }
        });
        match made {
            Ok(c) => changes.extend(c),
            Err(e) => problems.push(format!(
                "edit {} at `{}`: {e}{}",
                index + 1,
                edit.at,
                nearby(cur, proof, &edit.at)
            )),
        }
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    changes.sort_by_key(|c| (c.splice.span.start, !c.insert, c.index));
    for w in changes.windows(2) {
        let same_start =
            !w[0].insert && !w[1].insert && w[0].splice.span.start == w[1].splice.span.start;
        if w[0].splice.span.end > w[1].splice.span.start || same_start {
            return Err(format!(
                "edits {} and {} overlap",
                w[0].index + 1,
                w[1].index + 1
            ));
        }
    }
    Ok(changes)
}

/// The current lines at a rejected line anchor, so that the agent does not need a read.
fn nearby(cur: &Doc, proof: &Proof, at: &str) -> String {
    let Ok(Anchor {
        place: Place::Lines(a, b),
        ..
    }) = parse_anchor(at)
    else {
        return String::new();
    };
    let start = a.line.saturating_sub(3).min(cur.lines.len());
    let end = (b.line + 2).min(start + 12).min(cur.lines.len());
    let shown: String = (start..end)
        .map(|i| format!("\n{}|{}", cur.anchor(i, i + 1), cur.line(i)))
        .collect();
    // Only a caller with the current version knows the other lines of the file too.
    match proof {
        Proof::Current => format!("{shown}\n(current version {:08x})", cur.version),
        _ => shown,
    }
}

fn change(
    cur: &Doc,
    edit: &Edit,
    at: &Found,
    is_start: bool,
    index: usize,
) -> Result<Change, String> {
    let eol = cur.eol();
    if edit.find.is_some() {
        return Err("`find` is valid for `substitute` only".into());
    }
    let text = match (edit.op, edit.text.as_deref()) {
        (Op::Delete, None | Some("")) => String::new(),
        (Op::Delete, _) => return Err("`delete` has no `text`".into()),
        (_, None | Some("")) => return Err("`text` is empty: use `delete` to remove code".into()),
        (_, Some(t)) => {
            let t = t.replace("\r\n", "\n");
            t.strip_suffix('\n').unwrap_or(&t).to_string()
        }
    };
    if text.is_empty() && matches!(edit.op, Op::Replace | Op::ReplaceBody) {
        return Err("`text` is empty: use `delete` to remove code".into());
    }
    if is_start && edit.op != Op::InsertAfter {
        return Err("`0` is valid for `insert_after` only".into());
    }
    if let Some(s) = at.symbol {
        own_lines(cur, s)?;
    }
    let (span, text) = match edit.op {
        Op::Replace => (
            cur.lines[at.start].start..cur.lines[at.end - 1].end,
            text.replace('\n', eol),
        ),
        Op::Delete => (
            cur.lines[at.start].start..cur.lines[at.end - 1].next,
            String::new(),
        ),
        Op::InsertAfter if is_start => (0..0, text.replace('\n', eol) + eol),
        Op::InsertBefore => {
            let p = cur.lines[at.start].start;
            (p..p, text.replace('\n', eol) + eol)
        }
        Op::InsertAfter => {
            let last = &cur.lines[at.end - 1];
            let text = text.replace('\n', eol);
            let text = if last.next > last.end {
                text + eol
            } else {
                format!("{eol}{text}")
            };
            (last.next..last.next, text)
        }
        Op::Substitute => return Err("`substitute` is not a line edit".into()),
        Op::ReplaceBody => body(
            cur,
            at.symbol.ok_or("`replace_body` needs a symbol")?,
            &text,
        )?,
    };
    Ok(Change {
        splice: Splice { span, text },
        insert: matches!(edit.op, Op::InsertBefore | Op::InsertAfter),
        index,
        op: edit.op,
        moved: at.moved_from.map(|old| (old, at.start + 1)),
    })
}

/// A read of the full file and a search cut long lines. The caller must not remove the rest
/// without knowing it. A checksum comes from a read that shows all.
fn no_hidden_text(cur: &Doc, edit: &Edit, change: &Change) -> Result<(), String> {
    let span = &change.splice.span;
    for i in cur.line_at(span.start)..cur.lines.len() {
        let line = &cur.lines[i];
        if line.start >= span.end {
            break;
        }
        let rest = hidden(cur.line(i));
        let kept = edit.text.as_ref().is_some_and(|t| t.contains(rest));
        if !rest.is_empty() && !kept && span.end > line.end - rest.len() {
            return Err(format!(
                "line {} has {} bytes that a full read or a search does not show. Read this line, range, or symbol, and send its anchor with the `@checksum`",
                i + 1,
                rest.len()
            ));
        }
    }
    Ok(())
}

/// One change for each time that `find` occurs. A part of a longer name is not a match.
fn substitute(cur: &Doc, edit: &Edit, at: &Found, index: usize) -> Result<Vec<Change>, String> {
    let eol = cur.eol();
    let lines = |t: &str| t.replace("\r\n", "\n").replace('\n', eol);
    let find = edit.find.as_deref().filter(|f| !f.is_empty());
    let find = lines(find.ok_or("`substitute` needs `find`")?);
    let text = lines(edit.text.as_deref().ok_or("`substitute` needs `text`")?);
    let mut scope = match (cur.lines.get(at.start), at.end.checked_sub(1)) {
        (Some(first), Some(last)) => first.start..cur.lines[last].end,
        _ => 0..0,
    };
    if let Some(s) = at.symbol {
        // Other code can be on its first and last line.
        if cur.line_at(s.node.start) == s.start {
            scope.start = s.node.start;
        }
        scope.end = scope.end.min(s.node.end);
    }
    let first = find
        .chars()
        .next()
        .is_some_and(|c| starts_name(c, cur.lang));
    let last = continues_name(
        &find[find.char_indices().next_back().map_or(0, |(i, _)| i)..],
        cur.lang,
    );
    let mut spans: Vec<Range<usize>> = cur.text[scope.clone()]
        .match_indices(&find)
        .map(|(i, _)| scope.start + i..scope.start + i + find.len())
        .filter(|s| {
            let before = cur.text[..s.start].chars().next_back();
            !(first && before.is_some_and(|c| starts_name(c, cur.lang)))
        })
        .filter(|s| !(last && continues_name(&cur.text[s.end..], cur.lang)))
        .collect();
    if let Some(shared) = at.symbol.and_then(|s| s.shared.as_ref()) {
        let is_in = |parts: &[Range<usize>], s: &Range<usize>| {
            parts.iter().any(|p| p.start <= s.start && s.end <= p.end)
        };
        let found = !spans.is_empty();
        spans.retain(|s| !is_in(&shared.others, s));
        if found && (spans.is_empty() || !spans.iter().all(|s| is_in(&shared.own, s))) {
            return Err(
                "`find` also belongs to a different name in this declaration: use a line anchor"
                    .into(),
            );
        }
    }
    let changes: Vec<Change> = spans
        .into_iter()
        .map(|span| Change {
            splice: Splice {
                span,
                text: text.clone(),
            },
            insert: false,
            index,
            op: edit.op,
            moved: at.moved_from.map(|old| (old, at.start + 1)),
        })
        .collect();
    if changes.is_empty() {
        return Err("`find` does not occur there as a whole word".into());
    }
    Ok(changes)
}

/// `\w` also has the marks and joiners that a name can have after its first letter.
fn in_name(c: char) -> bool {
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\w").expect("a valid pattern"));
    c.is_alphanumeric() || c == '_' || !c.is_ascii() && WORD.is_match(c.encode_utf8(&mut [0; 4]))
}

fn is_script(lang: Option<Lang>) -> bool {
    matches!(lang, Some(Lang::Js | Lang::Ts | Lang::Tsx))
}

/// True if this character before a word makes it a different name: `$foo`, `#foo`, `@foo`.
fn starts_name(c: char, lang: Option<Lang>) -> bool {
    in_name(c)
        || is_script(lang) && matches!(c, '$' | '#')
        || lang == Some(Lang::Ruby) && matches!(c, '$' | '@')
        || lang == Some(Lang::Clojure) && clojure::is_word(c)
}

/// True if this text after a word makes it a different name: `foo$bar`, or in Ruby `foo!`.
fn continues_name(rest: &str, lang: Option<Lang>) -> bool {
    let mut chars = rest.chars();
    let Some(c) = chars.next() else { return false };
    in_name(c)
        || is_script(lang) && c == '$'
        || lang == Some(Lang::Clojure) && clojure::is_word_after(c)
        || lang == Some(Lang::Ruby) && (c == '?' || c == '!' && chars.next() != Some('='))
}

/// Symbol edits replace full lines, so no other code can be on them.
fn own_lines(cur: &Doc, s: &Symbol) -> Result<(), String> {
    let first = cur.line_at(s.node.start);
    let before = &cur.text[cur.lines[first].start..s.node.start];
    let after = &cur.text[s.node.end.min(cur.lines[s.end - 1].end)..cur.lines[s.end - 1].end];
    if before.trim().is_empty() && no_code(after, cur.lang) && s.shared.is_none() {
        Ok(())
    } else {
        Err(format!(
            "`{}` shares a line or a declaration with other code: use a line anchor or `substitute`",
            s.name
        ))
    }
}

/// True if the rest of a line has only separators and closed comments.
fn no_code(rest: &str, lang: Option<Lang>) -> bool {
    if lang == Some(Lang::Clojure) {
        let rest = rest.trim_start_matches([' ', '\t', ',']);
        return rest.is_empty() || rest.starts_with(';');
    }
    let rest = rest
        .trim_start()
        .trim_start_matches([';', ','])
        .trim_start();
    let line_comment = if matches!(lang, Some(Lang::Python | Lang::Ruby)) {
        "#"
    } else {
        "//"
    };
    if rest.is_empty() || rest.starts_with(line_comment) {
        return true;
    }
    let closed = rest.strip_prefix("/*").and_then(|c| c.split_once("*/"));
    closed.is_some_and(|(_, next)| no_code(next, lang))
}

fn indent_of(line: &str) -> &str {
    &line[..line.len() - line.trim_start().len()]
}

fn body(cur: &Doc, s: &Symbol, text: &str) -> Result<(Range<usize>, String), String> {
    let eol = cur.eol();
    let b = s.body.clone().ok_or("the symbol has no body")?;
    let outer = indent_of(cur.line(cur.line_at(s.node.start)));
    let (first, last) = (cur.line_at(b.start), cur.line_at(b.end - 1));
    let default = || {
        let unit = cur.lang.map_or("    ", Lang::indent_unit);
        format!("{outer}{unit}")
    };
    if cur.lang == Some(Lang::Python) {
        let own_line = cur.text[cur.lines[first].start..b.start].trim().is_empty();
        let indent = if own_line {
            indent_of(cur.line(first)).to_string()
        } else {
            default()
        };
        // Comments between the `:` and the first statement are not in the block node.
        let head = cur.text[..b.start].trim_end();
        let mut row = cur.line_at(head.len().max(1) - 1);
        let skip = |l: &str| l.trim().is_empty() || l.trim_start().starts_with('#');
        while own_line && skip(cur.line(row)) {
            row -= 1;
        }
        let start = if own_line {
            cur.lines[row].end
        } else {
            head.len()
        };
        let new = format!("{eol}{}", reindent(text, &indent, &indent, eol));
        return Ok((start..b.end, new));
    }
    if cur.lang == Some(Lang::Ruby) {
        let head = cur.lines[first].end.min(b.end);
        let note = cur.text[b.start..head].trim_start();
        let start = if note.is_empty() || note.starts_with('#') {
            head
        } else {
            b.start
        };
        // A `rescue` can be the first line. It has the indentation of the `def`.
        let indent = (first + 1..cur.line_at(b.end))
            .map(|i| cur.line(i))
            .find(|l| !l.trim().is_empty() && indent_of(l).len() > outer.len())
            .map_or_else(default, |l| indent_of(l).to_string());
        let new = format!("{eol}{}{eol}{outer}", reindent(text, &indent, outer, eol));
        return Ok((start..b.end, new));
    }
    if cur.lang == Some(Lang::Clojure) {
        let indent = default();
        // The arities start with their own `(`, after the white space of the head.
        let start = cur.text[..b.start].trim_end().len();
        let new = format!("{eol}{}", reindent(text, &indent, &indent, eol));
        return Ok((start..b.end, new));
    }
    if !cur.text[b.clone()].starts_with('{') || !cur.text[b.clone()].ends_with('}') {
        return Err("the body has no braces: use `replace`".into());
    }
    let indent = (first + 1..last)
        .map(|i| cur.line(i))
        .find(|l| !l.trim().is_empty())
        .map_or_else(default, |l| indent_of(l).to_string());
    let close = indent_of(cur.line(last));
    let close = if cur.line(last)[close.len()..].starts_with('}') {
        close
    } else {
        outer
    };
    let new = format!("{eol}{}{eol}{close}", reindent(text, &indent, &indent, eol));
    Ok((b.start + 1..b.end - 1, new))
}

/// `outer` is for the lines with less indentation than the first one, such as a Ruby `rescue`.
fn reindent(text: &str, indent: &str, outer: &str, eol: &str) -> String {
    let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let given = indent_of(first);
    if given.starts_with(indent) {
        return text.replace('\n', eol);
    }
    let fix = |l: &str| match l.trim().is_empty() {
        true => String::new(),
        false => match l.strip_prefix(given) {
            Some(rest) => format!("{indent}{rest}"),
            None => format!("{outer}{l}"),
        },
    };
    text.split('\n').map(fix).collect::<Vec<_>>().join(eol)
}

/// The new text, and the new byte range of each change.
pub fn apply(cur: &Doc, changes: &[Change]) -> (String, Vec<Range<usize>>) {
    let mut out = String::with_capacity(cur.text.len());
    let mut spans = Vec::new();
    let mut at = 0;
    for c in changes {
        out.push_str(&cur.text[at..c.splice.span.start]);
        let start = out.len();
        out.push_str(&c.splice.text);
        spans.push(start..out.len());
        at = c.splice.span.end;
    }
    out.push_str(&cur.text[at..]);
    (out, spans)
}
