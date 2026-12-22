use std::ops::Range;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::Deserialize;

use crate::anchor::{Anchor, Place, Pos, parse_anchor};
use crate::doc::Doc;
use crate::lang::{Lang, Splice, Symbol};
use crate::locate::{only, relocate};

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
    /// No usable version. The list has the older versions that the server knows.
    ChecksumOnly(Vec<Arc<Doc>>),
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
    let rebase = |old: &Doc| {
        let solid = |i: usize| old.line(i).contains(char::is_alphanumeric);
        relocate(&old.hashes(), start, end, &cur.hashes(), solid).map(at)
    };
    match proof {
        Proof::Current => check(cur, a, b, sum).map(|_| at(start)),
        Proof::Snapshot(old) => {
            check(old, a, b, sum)
                .map_err(|e| format!("wrong anchor for version {:08x}: {e}", old.version))?;
            rebase(old).map_err(|e| format!("stale: {e}"))
        }
        Proof::ChecksumOnly(history) => {
            if sum.is_none() {
                return Err("a line anchor needs a known `version`".into());
            }
            let known = history.iter().find(|d| check(d, a, b, sum).is_ok());
            if let Some(Ok(found)) = known.map(|old| rebase(old)) {
                return Ok(found);
            }
            check(cur, a, b, sum).map_err(|e| format!("stale: {e}"))?;
            let hashes = cur.hashes();
            only(&hashes, &hashes[start..end])
                .map(at)
                .ok_or("equal lines occur more than one time: send `version`".into())
        }
    }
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
        (Proof::Snapshot(old), None) => {
            let before = find_symbol(old, name)?;
            let full = before.full_name();
            let same_name = parsed.symbols.iter().filter(|s| s.full_name() == full);
            equal(same_name.collect(), old.checksum(before.start, before.end))
        }
        (Proof::ChecksumOnly(_), None) => {
            return Err("a symbol needs a known `version` or a checksum".into());
        }
        (_, Some(sum)) => equal(parsed.find(name), sum),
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
            (_, place) => Ok(vec![change(cur, edit, &f, place == Place::Start, index)?]),
        });
        match made {
            Ok(c) => changes.extend(c),
            Err(e) => problems.push(format!(
                "edit {} at `{}`: {e}{}",
                index + 1,
                edit.at,
                nearby(cur, &edit.at)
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
fn nearby(cur: &Doc, at: &str) -> String {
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
    format!("{shown}\n(current version {:08x})", cur.version)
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

/// One change for each time that `find` occurs. A part of a longer name is not a match.
fn substitute(cur: &Doc, edit: &Edit, at: &Found, index: usize) -> Result<Vec<Change>, String> {
    let eol = cur.eol();
    let lines = |t: &str| t.replace("\r\n", "\n").replace('\n', eol);
    let find = edit.find.as_deref().filter(|f| !f.is_empty());
    let find = lines(find.ok_or("`substitute` needs `find`")?);
    let text = lines(edit.text.as_deref().ok_or("`substitute` needs `text`")?);
    let scope = match (cur.lines.get(at.start), at.end.checked_sub(1)) {
        (Some(first), Some(last)) => first.start..cur.lines[last].end,
        _ => 0..0,
    };
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let (first, last) = (word(find.chars().next()), word(find.chars().next_back()));
    let changes: Vec<Change> = cur.text[scope.clone()]
        .match_indices(&find)
        .map(|(i, _)| scope.start + i..scope.start + i + find.len())
        .filter(|s| !(first && word(cur.text[..s.start].chars().next_back())))
        .filter(|s| !(last && word(cur.text[s.end..].chars().next())))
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

/// Symbol edits replace full lines, so no other code can be on them.
fn own_lines(cur: &Doc, s: &Symbol) -> Result<(), String> {
    let first = cur.line_at(s.node.start);
    let before = &cur.text[cur.lines[first].start..s.node.start];
    let after = &cur.text[s.node.end.min(cur.lines[s.end - 1].end)..cur.lines[s.end - 1].end];
    let after = after.trim_start().trim_start_matches([';', ',']).trim();
    let comment = after.is_empty() || ["//", "/*", "#"].iter().any(|c| after.starts_with(c));
    if before.trim().is_empty() && comment {
        Ok(())
    } else {
        Err(format!(
            "`{}` shares a line with other code: use a line anchor",
            s.name
        ))
    }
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
        let new = format!("{eol}{}", reindent(text, &indent, eol));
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
    let new = format!("{eol}{}{eol}{close}", reindent(text, &indent, eol));
    Ok((b.start + 1..b.end - 1, new))
}

fn reindent(text: &str, indent: &str, eol: &str) -> String {
    let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let given = indent_of(first);
    if given.starts_with(indent) {
        return text.replace('\n', eol);
    }
    let fix = |l: &str| match l.trim().is_empty() {
        true => String::new(),
        false => format!("{indent}{}", l.strip_prefix(given).unwrap_or(l)),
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
