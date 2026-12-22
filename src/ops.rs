//! The tools that read and edit. Each one takes its parameters and returns the text for the agent.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use schemars::JsonSchema;
use serde::Deserialize;

use crate::anchor::{Select, parse_anchor, parse_target, parse_version};
use crate::doc::Doc;
use crate::edit::{Change, Edit, Op, Proof, apply, find_symbol, plan, resolve};
use crate::render::{Out, clip, diff_lines, numbered};
use crate::store::Workspace;

pub type Answer = Result<String, String>;

#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReadParams {
    /// `path`, `path:10-25,40-50`, or `path::Type::method`
    pub targets: Vec<String>,
    /// Version from an earlier output. Returns only what changed since then
    pub since: Option<String>,
    /// No line anchors. Cheaper, and sufficient for symbol edits
    #[serde(default)]
    pub compact: bool,
    /// Maximum output tokens (default 8000)
    pub budget: Option<usize>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EditParams {
    /// All changes of the task, in all files. All apply, or none
    pub files: Vec<FileEdit>,
    /// Return the diff and write nothing
    #[serde(default)]
    pub dry_run: bool,
    /// Accept new syntax errors
    #[serde(default)]
    pub allow_syntax_errors: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FileEdit {
    pub path: String,
    /// The `@version` of the file from the latest output. Necessary for line anchors
    pub version: Option<String>,
    /// All anchors refer to the file before the call
    #[serde(default)]
    pub edits: Vec<Edit>,
    /// Undo: write this older version back, in place of `edits`
    pub restore: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VerifyParams {
    pub path: String,
    /// The version that the anchors came from
    pub version: Option<String>,
    /// Anchors to check
    #[serde(default)]
    pub anchors: Vec<String>,
}

pub fn title(ws: &Workspace, path: &Path, doc: &Doc) -> String {
    format!("{} @{:08x}", ws.show(path), doc.version)
}

pub fn read(ws: &Workspace, p: &ReadParams) -> Answer {
    if let Some(since) = &p.since {
        return delta(ws, p, since);
    }
    let mut out = Out::new(p.budget);
    let mut errors = Vec::new();
    let mut last = None;
    let mut full = false;
    for target in &p.targets {
        if full {
            out.omit(target.clone());
            continue;
        }
        let (path, select) = parse_target(target);
        let (real, doc) = match ws.resolve(&path).and_then(|r| Ok((ws.load(&r)?, r))) {
            Ok((doc, real)) => (real, doc),
            Err(e) => {
                errors.push(e);
                continue;
            }
        };
        let parts = match blocks(&doc, &select) {
            Ok(parts) => parts,
            Err(e) => {
                errors.push(format!("{target}: {e}"));
                continue;
            }
        };
        if last.as_ref() != Some(&real) {
            out.line(&title(ws, &real, &doc));
            last = Some(real);
        }
        for (head, start, end) in parts {
            if !full && let Some(head) = head {
                out.line(&head);
            }
            let row = |i| match p.compact {
                true => clip(doc.line(i)),
                false => numbered(&doc, i),
            };
            let cut = (start..end).find(|i| full || !out.line(&row(*i)));
            if let Some(cut) = cut {
                full = true;
                out.omit(format!("{path}:{}-{end}", cut + 1));
            }
        }
    }
    let text = out.finish();
    if errors.is_empty() {
        Ok(text)
    } else if text.is_empty() {
        Err(errors.join("\n"))
    } else {
        Ok(format!("{text}\nERROR {}", errors.join("\nERROR ")))
    }
}

type Block = (Option<String>, usize, usize);

fn blocks(doc: &Doc, select: &Select) -> Result<Vec<Block>, String> {
    let count = doc.lines.len();
    match select {
        Select::All => Ok(vec![(None, 0, count)]),
        Select::Symbol(name) => {
            let s = find_symbol(doc, name)?;
            let head = format!("# {} {}", s.full_name(), doc.anchor_sum(s.start, s.end));
            Ok(vec![(Some(head), s.start, s.end)])
        }
        Select::Lines(ranges) => ranges
            .iter()
            .map(|&(a, b)| {
                let b = b.min(count);
                if a > b {
                    return Err(format!("the file has {count} lines only"));
                }
                Ok((Some(format!("# {}", doc.anchor_sum(a - 1, b))), a - 1, b))
            })
            .collect(),
    }
}

fn delta(ws: &Workspace, p: &ReadParams, since: &str) -> Answer {
    let [target] = &p.targets[..] else {
        return Err("`since` needs exactly one target".into());
    };
    let (path, Select::All) = parse_target(target) else {
        return Err("`since` needs a path without a range or a symbol".into());
    };
    let real = ws.resolve(&path)?;
    let new = ws.load(&real)?;
    let version = parse_version(since)?;
    let Some(old) = ws.snapshot(&real, version) else {
        return Err(format!(
            "version {version:08x} is not known: read the file again"
        ));
    };
    if old.version == new.version {
        return Ok(format!("{} unchanged", title(ws, &real, &new)));
    }
    let mut out = Out::new(p.budget);
    out.line(&format!(
        "{} (was @{version:08x}; `-` has old line numbers)",
        title(ws, &real, &new)
    ));
    let lines = diff_lines(&old, &new, false);
    let shown = lines.iter().take_while(|l| out.line(l)).count();
    if shown < lines.len() {
        out.omit(format!("{} changed lines", lines.len() - shown));
    }
    Ok(out.finish())
}

fn proof(ws: &Workspace, path: &Path, cur: &Doc, version: Option<&str>) -> Result<Proof, String> {
    let version = version.map(parse_version).transpose()?;
    if version == Some(cur.version) {
        return Ok(Proof::Current);
    }
    Ok(match version.and_then(|v| ws.snapshot(path, v)) {
        Some(old) => Proof::Snapshot(old),
        None => {
            let mut history = ws.history(path);
            history.retain(|d| d.version != cur.version);
            Proof::ChecksumOnly(history)
        }
    })
}

/// A checked change of one file that is not written yet.
struct Ready {
    path: PathBuf,
    old: Arc<Doc>,
    new: Arc<Doc>,
    report: String,
}

pub fn edit(ws: &Workspace, p: &EditParams) -> Answer {
    if p.files.is_empty() {
        return Err("`files` is empty".into());
    }
    let paths = p.files.iter().map(|f| ws.resolve_edit(&f.path));
    let paths: Vec<PathBuf> = paths.collect::<Result<_, _>>()?;
    // Always in the same sequence, so that two calls cannot wait for each other.
    let sorted: BTreeSet<&PathBuf> = paths.iter().collect();
    if sorted.len() < paths.len() {
        return Err("a file is in `files` two times: put all its edits in one entry".into());
    }
    let _locks: Vec<File> = sorted
        .into_iter()
        .map(|f| ws.lock(f))
        .collect::<Result<_, _>>()?;

    let (mut ready, mut problems) = (Vec::new(), Vec::new());
    for (path, file) in paths.into_iter().zip(&p.files) {
        let name = ws.show(&path);
        match prepare(ws, path, file, p.allow_syntax_errors) {
            Ok(r) => ready.push(r),
            Err(e) => problems.push(format!("{name}: {e}")),
        }
    }
    if !problems.is_empty() {
        let list = problems.join("\n");
        return Err(format!("REJECTED: nothing written, in all files\n{list}"));
    }
    if p.dry_run {
        let all = ready.iter().map(|r| preview(ws, &r.path, &r.old, &r.new));
        return Ok(all.collect::<Vec<_>>().join("\n"));
    }
    write_all(ws, &ready)?;
    let all = ready.into_iter().map(|r| r.report);
    Ok(all.collect::<Vec<_>>().join("\n"))
}

fn write_all(ws: &Workspace, ready: &[Ready]) -> Result<(), String> {
    for (i, r) in ready.iter().enumerate() {
        if r.old.version == r.new.version {
            continue;
        }
        if let Err(e) = ws.replace(&r.path, &r.old, &r.new) {
            let undo = ready[..i].iter().filter(|r| r.old.version != r.new.version);
            let left: Vec<String> = undo
                .filter_map(|r| ws.replace(&r.path, &r.new, &r.old).err())
                .collect();
            return Err(if left.is_empty() {
                format!("REJECTED: nothing written, in all files\n{e}")
            } else {
                format!(
                    "FAILED: {e}\nsome files keep the new content: {}",
                    left.join("; ")
                )
            });
        }
    }
    Ok(())
}

fn prepare(ws: &Workspace, path: PathBuf, f: &FileEdit, broken: bool) -> Result<Ready, String> {
    let old = ws.load(&path)?;
    if let Some(version) = &f.restore {
        let new = restore(ws, f, &path, &old, version)?;
        let report = format!("{} restored", title(ws, &path, &new));
        return Ok(Ready {
            path,
            old,
            new,
            report,
        });
    }
    let proof = proof(ws, &path, &old, f.version.as_deref())?;
    let changes = plan(&old, &proof, &f.edits)?;
    let (text, spans) = apply(&old, &changes);
    let new = Arc::new(Doc::after(&old, &text, &changes, &path));
    if !broken {
        syntax(&old, &new)?;
    }
    let report = if new.version == old.version {
        format!("{} no change", title(ws, &path, &new))
    } else {
        let head = format!("{} (was @{:08x})", title(ws, &path, &new), old.version);
        format!("{head}{}", places(&new, &changes, &spans))
    };
    Ok(Ready {
        path,
        old,
        new,
        report,
    })
}

const MAX_PLACES: usize = 12;

/// One line for each edit, in the sequence of the request.
fn places(new: &Doc, changes: &[Change], spans: &[Range<usize>]) -> String {
    let mut all: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for (c, span) in changes.iter().zip(spans) {
        let place = match c.op {
            Op::Delete => "deleted".to_string(),
            _ if new.lines.is_empty() => "empty file".to_string(),
            _ => {
                let joined = c.op == Op::InsertAfter
                    && span.start > 0
                    && !new.text[..span.start].ends_with('\n');
                let start = span.start + if joined { new.eol().len() } else { 0 };
                let first = new.line_at(start).min(new.lines.len() - 1);
                let last = new
                    .line_at(span.end.max(start + 1) - 1)
                    .min(new.lines.len() - 1);
                new.anchor(first, last + 1)
            }
        };
        let moved = c
            .moved
            .map_or(String::new(), |(a, b)| format!(" (moved {a} -> {b})"));
        let list = all.entry(c.index).or_default();
        let place = place + &moved;
        if list.last() != Some(&place) {
            list.push(place);
        }
    }
    all.iter()
        .map(|(i, list)| {
            let more = match list.len().saturating_sub(MAX_PLACES) {
                0 => String::new(),
                n => format!(" and {n} more"),
            };
            let shown = &list[..list.len().min(MAX_PLACES)];
            format!("\n{} {}{more}", i + 1, shown.join(" "))
        })
        .collect()
}

fn restore(
    ws: &Workspace,
    f: &FileEdit,
    path: &Path,
    cur: &Doc,
    version: &str,
) -> Result<Arc<Doc>, String> {
    if !f.edits.is_empty() {
        return Err("use `restore` or `edits`, not both".into());
    }
    if f.version.as_deref().map(parse_version).transpose()? != Some(cur.version) {
        return Err(format!(
            "`restore` needs the current `version`, which is {:08x}",
            cur.version
        ));
    }
    let version = parse_version(version)?;
    ws.snapshot(path, version)
        .ok_or(format!("version {version:08x} is not known"))
}

fn preview(ws: &Workspace, path: &Path, cur: &Doc, new: &Doc) -> String {
    let lines = diff_lines(cur, new, true).join("\n");
    format!("{} dry run, nothing written\n{lines}", title(ws, path, cur))
}

fn syntax(old: &Doc, new: &Doc) -> Result<(), String> {
    let (Some(before), Some(after)) = (old.parsed(), new.parsed()) else {
        return Ok(());
    };
    if after.errors.len() <= before.errors.len() {
        return Ok(());
    }
    let is_old = |line: usize| {
        let hash = new.lines.get(line - 1).map(|l| l.hash);
        let mut known = before.errors.iter();
        known.any(|e| old.lines.get(e.line - 1).map(|l| l.hash) == hash)
    };
    let mut fresh: Vec<_> = after.errors.iter().filter(|e| !is_old(e.line)).collect();
    if fresh.is_empty() {
        fresh = after.errors.iter().collect();
    }
    let list: Vec<_> = fresh
        .iter()
        .take(3)
        .map(|e| format!("line {}:{} of the result: {}", e.line, e.column, e.what))
        .collect();
    Err(format!("new syntax error: {}", list.join("; ")))
}

pub fn verify(ws: &Workspace, p: &VerifyParams) -> Answer {
    let path = ws.resolve(&p.path)?;
    let cur = ws.load(&path)?;
    let proof = proof(ws, &path, &cur, p.version.as_deref())?;
    let mut out = title(ws, &path, &cur);
    for text in &p.anchors {
        out += "\n";
        out += &match parse_anchor(text).and_then(|a| resolve(&cur, &proof, &a)) {
            Ok(f) if f.moved_from.is_some() => {
                format!("moved {text} -> {}", cur.anchor_sum(f.start, f.end))
            }
            Ok(_) => format!("ok {text}"),
            Err(e) => format!("invalid {text}: {e}"),
        };
    }
    for e in cur.parsed().map_or(&[][..], |p| &p.errors).iter().take(5) {
        out += &format!("\nsyntax error {}:{}: {}", e.line, e.column, e.what);
    }
    Ok(out)
}
