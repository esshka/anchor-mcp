//! The tools that read and edit. Each one takes its parameters and returns the text for the agent.

use std::path::Path;

use schemars::JsonSchema;
use serde::Deserialize;

use crate::anchor::{Select, parse_anchor, parse_target, parse_version};
use crate::batch::unseen;
pub use crate::batch::{EditParams, edit};
use crate::doc::Doc;
use crate::edit::{Proof, find_symbol, resolve};
use crate::render::{
    DEFAULT_BUDGET, Out, answer_bytes, clip, diff_lines, hidden, numbered, numbered_full,
};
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
    Out::render(p.budget, |out| read_all(ws, p, out))
}

fn read_all(ws: &Workspace, p: &ReadParams, out: &mut Out) {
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
                out.error(e);
                continue;
            }
        };
        let parts = match blocks(&doc, &select) {
            Ok(parts) => parts,
            Err(e) => {
                out.error(format!("{target}: {e}"));
                continue;
            }
        };
        // A line must never be below the title of a different file, so the titles wait for it.
        let mut heads = Vec::new();
        if last.as_ref() != Some(&real) {
            heads.push(title(ws, &real, &doc));
            last = Some(real.clone());
        }
        let row = |i, is_all: bool| match (p.compact, is_all) {
            (true, true) => clip(doc.line(i)),
            (true, false) => doc.line(i).to_string(),
            (false, true) => numbered(&doc, i),
            (false, false) => numbered_full(&doc, i),
        };
        for (head, start, end) in parts {
            let is_all = head.is_none();
            heads.extend(head);
            let mut fits = |i: usize| {
                let row = row(i, is_all);
                let lines: Vec<&str> = heads.iter().chain([&row]).map(String::as_str).collect();
                let fits = out.lines(&lines);
                if fits {
                    heads.clear();
                }
                fits
            };
            if let Some(cut) = (start..end).find(|i| full || !fits(*i)) {
                // A second call with the same budget must not stop at the same line.
                let next = [
                    title(ws, &real, &doc),
                    format!("# {}", doc.anchor_sum(cut, end)),
                    row(cut, is_all),
                ];
                let need = Out::budget_with_rest(&next);
                let note = match !full && !hidden(doc.line(cut)).is_empty() {
                    true => format!(" (line {} needs `budget: {need}`)", cut + 1),
                    false => String::new(),
                };
                full = true;
                out.omit(format!("{path}:{}-{end}{note}", cut + 1));
            }
        }
        // Only an empty file has a title without lines.
        if doc.lines.is_empty() && !out.line(&heads.concat()) {
            full = true;
            out.omit(target.clone());
        }
    }
}

type Part = (Option<String>, usize, usize);

fn blocks(doc: &Doc, select: &Select) -> Result<Vec<Part>, String> {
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
    let head = format!(
        "{} (was @{version:08x}; `-` has old line numbers)",
        title(ws, &real, &new)
    );
    let mut lines = [vec![head], diff_lines(&old, &new, false)].concat();
    if lines.len() == 1 {
        lines.push("only line endings changed".into());
    }
    let need = Out::budget_for(&lines);
    if need <= p.budget.unwrap_or(DEFAULT_BUDGET) {
        return Ok(lines.join("\n"));
    }
    // The new version, or its anchors, would let the caller edit lines that it did not see.
    let text = format!(
        "{} incomplete: {} changed lines not shown. Repeat with `budget: {need}`",
        title(ws, &real, &old),
        lines.len() - 1,
    );
    let note = unseen(&Proof::Snapshot(old), &new);
    let fits = text.len() + note.len() <= answer_bytes(p.budget);
    Ok(if fits { text + &note } else { text })
}

pub fn proof(
    ws: &Workspace,
    path: &Path,
    cur: &Doc,
    version: Option<&str>,
) -> Result<Proof, String> {
    let version = version.map(parse_version).transpose()?;
    if version == Some(cur.version) {
        return Ok(Proof::Current);
    }
    Ok(match version.and_then(|v| ws.snapshot(path, v)) {
        Some(old) => Proof::Snapshot(old),
        None => Proof::ChecksumOnly,
    })
}

pub fn verify(ws: &Workspace, p: &VerifyParams) -> Answer {
    let path = ws.resolve(&p.path)?;
    let cur = ws.load(&path)?;
    let proof = proof(ws, &path, &cur, p.version.as_deref())?;
    let mut out = match &proof {
        Proof::Current => title(ws, &path, &cur),
        Proof::Snapshot(seen) => format!("{} changed after @{:08x}", ws.show(&path), seen.version),
        Proof::ChecksumOnly => format!("{}, no known version", ws.show(&path)),
    };
    for text in &p.anchors {
        out += "\n";
        let found = parse_anchor(text).and_then(|a| Ok((resolve(&cur, &proof, &a)?, a.checksum)));
        out += &match found {
            // A checksum says that the caller saw the full text, so it does not get a new one.
            Ok((f, sum)) if f.moved_from.is_some() => {
                let now = match sum {
                    Some(_) => cur.anchor_sum(f.start, f.end),
                    None => cur.anchor(f.start, f.end),
                };
                format!("moved {text} -> {now}")
            }
            Ok(_) => format!("ok {text}"),
            Err(e) => format!("invalid {text}: {e}"),
        };
    }
    for e in cur.parsed().map_or(&[][..], |p| &p.errors).iter().take(5) {
        out += &format!("\nsyntax error {}:{}: {}", e.line, e.column, e.what);
    }
    Ok(out + &unseen(&proof, &cur))
}
