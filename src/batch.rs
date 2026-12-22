//! `anchor_edit`: the changes of many files in one call. All of them are written, or none.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use schemars::JsonSchema;
use serde::Deserialize;
use similar::{Algorithm, DiffOp, capture_diff_slices};

use crate::anchor::parse_version;
use crate::doc::Doc;
use crate::edit::{Change, Edit, Op, Proof, apply, plan};
use crate::lang::Lang;
use crate::ops::{Answer, proof, title};
use crate::render::{Block, Out, diff_lines};
use crate::store::{Workspace, readable};
use crate::syntax;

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
    /// Undo the last edit: the version before it, in place of `edits`. Also for a removed file
    pub restore: Option<String>,
    /// The content of a new file. The path must not exist
    pub create: Option<String>,
    /// Delete the file. Needs the current `version`
    #[serde(default)]
    pub remove: bool,
    /// Move the file to this path, after its `edits`. Needs the current `version`
    pub rename_to: Option<String>,
}

enum Action {
    /// The file already has the result.
    Nothing,
    Write {
        old: Arc<Doc>,
        new: Arc<Doc>,
    },
    Create {
        new: Arc<Doc>,
        /// The file comes back after a removal.
        again: bool,
    },
    Remove {
        old: Arc<Doc>,
    },
    /// First the edits, then the move.
    Move {
        to: PathBuf,
        old: Arc<Doc>,
        new: Arc<Doc>,
    },
}

/// A checked change of one file that is not written yet.
struct Ready {
    path: PathBuf,
    action: Action,
    /// What the caller knows after the edit, if that is not the full new file.
    known: Option<Arc<Doc>>,
    report: String,
}

pub fn edit(ws: &Workspace, p: &EditParams) -> Answer {
    if p.files.is_empty() {
        return Err("`files` is empty".into());
    }
    let mut paths = Vec::new();
    for f in &p.files {
        let from = source(ws, f)?;
        let to = match &f.rename_to {
            Some(to) => Some(ws.resolve_new(to, Some(&from))?),
            None => None,
        };
        paths.push((from, to));
    }
    let all: Vec<&PathBuf> = paths
        .iter()
        .flat_map(|(from, to)| to.iter().filter(move |to| *to != from).chain([from]))
        .collect();
    // Always in the same sequence, so that two calls cannot wait for each other.
    let sorted: BTreeSet<&PathBuf> = all.iter().copied().collect();
    if sorted.len() < all.len() {
        return Err("a path is in `files` two times: put all its changes in one entry".into());
    }
    no_file_in_file(ws, p, &paths)?;
    let locks = sorted.into_iter().map(|f| ws.lock(f));
    let _locks: Vec<File> = locks.collect::<Result<_, _>>()?;

    let (mut ready, mut problems) = (Vec::new(), Vec::new());
    for ((path, to), file) in paths.into_iter().zip(&p.files) {
        let name = ws.show(&path);
        let made = prepare(ws, path, to, file, p.allow_syntax_errors);
        match made.and_then(checked) {
            Ok(r) => ready.push(r),
            Err(e) => problems.push(block(&name, format!("{name}: {e}"))),
        }
    }
    if !problems.is_empty() {
        let first = &mut problems[0].rows;
        first.insert(0, "REJECTED: nothing written, in all files".into());
        return Err(Out::blocks(None, &problems)?);
    }
    if p.dry_run {
        let all = ready
            .iter()
            .map(|r| block(&ws.show(&r.path), preview(ws, r)));
        return Out::blocks(None, &all.collect::<Vec<_>>());
    }
    write_all(ws, &ready)?;
    for (r, file) in ready.iter().zip(&p.files) {
        match &r.action {
            Action::Nothing => {}
            Action::Write { new, .. } | Action::Create { new, .. } => ws.remember(&r.path, new),
            Action::Remove { old } => ws.remember(&r.path, old),
            Action::Move { to, new, .. } => {
                ws.remember(to, &Arc::new(Doc::new(new.raw(), to)));
            }
        }
        if let Some(known) = &r.known {
            ws.remember_view(&r.path, known);
        }
        // An undo is not noted, so that the next one goes further back.
        if let (Action::Write { old, new }, None) = (&r.action, &file.restore) {
            ws.edited(&r.path, old.version, new.version);
        }
    }
    let all = ready.into_iter().map(|r| r.report);
    Ok(all.collect::<Vec<_>>().join("\n"))
}

fn block(name: &str, text: String) -> Block {
    Block {
        rows: text.lines().map(str::to_string).collect(),
        part: format!("{name} (part)"),
        all: name.to_string(),
    }
}

/// A new path cannot be a file if a different new path is below it.
fn no_file_in_file(
    ws: &Workspace,
    p: &EditParams,
    paths: &[(PathBuf, Option<PathBuf>)],
) -> Result<(), String> {
    let new = paths.iter().zip(&p.files).filter_map(|((from, to), f)| {
        let makes = f.create.is_some() || f.restore.is_some() && !from.exists();
        to.as_ref().or(makes.then_some(from))
    });
    let new: Vec<&PathBuf> = new.collect();
    for file in &new {
        if let Some(below) = new.iter().find(|n| *n != file && n.starts_with(file)) {
            return Err(format!(
                "REJECTED: nothing written, in all files\n{}: cannot be a file, because {} is below it",
                ws.show(file),
                ws.show(below)
            ));
        }
    }
    Ok(())
}

fn checked(r: Ready) -> Result<Ready, String> {
    if let Action::Write { new, .. } | Action::Create { new, .. } | Action::Move { new, .. } =
        &r.action
    {
        readable(new.raw().as_bytes()).map_err(|e| format!("cannot write the result: {e}"))?;
    }
    Ok(r)
}

/// The real path of the file, and a check that the entry asks for one thing.
fn source(ws: &Workspace, f: &FileEdit) -> Result<PathBuf, String> {
    let asks = [
        !f.edits.is_empty() || f.rename_to.is_some(),
        f.restore.is_some(),
        f.create.is_some(),
        f.remove,
    ];
    match asks.iter().filter(|a| **a).count() {
        0 => return Err(format!("{}: `edits` is empty", f.path)),
        1 => {}
        _ => {
            return Err(format!(
                "{}: use one of `edits`, `restore`, `create`, or `remove`. Only `rename_to` can have `edits` too",
                f.path
            ));
        }
    }
    if f.create.is_some() {
        return ws.resolve_new(&f.path, None);
    }
    if f.restore.is_some() && !ws.exists(&f.path) {
        return ws.resolve_new(&f.path, None);
    }
    if (f.remove || f.rename_to.is_some()) && ws.is_link(&f.path) {
        return Err(format!("{}: a symbolic link. Use a shell command", f.path));
    }
    ws.resolve_edit(&f.path)
}

fn write_all(ws: &Workspace, ready: &[Ready]) -> Result<(), String> {
    for (i, r) in ready.iter().enumerate() {
        let Err((e, own)) = write(ws, r) else {
            continue;
        };
        let undo = ready[..i].iter().rev().filter_map(|r| undo(ws, r).err());
        let left: Vec<String> = own.into_iter().chain(undo).collect();
        return Err(if left.is_empty() {
            format!("REJECTED: nothing written, in all files\n{e}")
        } else {
            let left = left.join("; ");
            format!("FAILED: {e}\nsome files keep the new state: {left}")
        });
    }
    Ok(())
}

/// The second part of the error is set if the file itself keeps a new state.
fn write(ws: &Workspace, r: &Ready) -> Result<(), (String, Option<String>)> {
    let done = match &r.action {
        Action::Nothing => Ok(()),
        Action::Write { old, new } => ws.replace(&r.path, old, new),
        Action::Create { new, again } => {
            let mode = again.then(|| ws.removed_mode(&r.path)).flatten();
            ws.create(&r.path, new, mode)
        }
        Action::Remove { old } => ws.remove(&r.path, old),
        Action::Move { to, old, new } => {
            let edited = old.version != new.version;
            if edited {
                ws.replace(&r.path, old, new).map_err(|e| (e, None))?;
            }
            return ws.rename(&r.path, to, new).map_err(|e| {
                let back = edited.then(|| ws.replace(&r.path, new, old));
                (e, back.and_then(Result::err))
            });
        }
    };
    done.map_err(|e| (e, None))
}

fn undo(ws: &Workspace, r: &Ready) -> Result<(), String> {
    match &r.action {
        Action::Nothing => Ok(()),
        Action::Write { old, new } => ws.replace(&r.path, new, old),
        Action::Create { new, .. } => ws.remove(&r.path, new),
        Action::Remove { old } => ws.create(&r.path, old, ws.removed_mode(&r.path)),
        Action::Move { to, old, new } => {
            ws.rename(to, &r.path, new)
                .map_err(|e| format!("{} (still at {})", e, ws.show(to)))?;
            if old.version != new.version {
                ws.replace(&r.path, new, old)?;
            }
            Ok(())
        }
    }
}

fn prepare(
    ws: &Workspace,
    path: PathBuf,
    to: Option<PathBuf>,
    f: &FileEdit,
    broken: bool,
) -> Result<Ready, String> {
    let done = |path, action, report| Ready {
        path,
        action,
        known: None,
        report,
    };
    if let Some(text) = &f.create {
        let new = Arc::new(Doc::new(text.clone(), &path));
        if !broken {
            syntax::check(&Doc::new(String::new(), &path), &new, &[], &[])?;
        }
        let report = format!("{} created", title(ws, &path, &new));
        let again = false;
        return Ok(done(path, Action::Create { new, again }, report));
    }
    if let (Some(version), false) = (&f.restore, path.exists()) {
        let version = parse_version(version)?;
        let new = on_disk(ws, &path, version)?;
        let report = format!("{} restored", title(ws, &path, &new));
        let again = true;
        return Ok(done(path, Action::Create { new, again }, report));
    }
    let old = ws.load(&path)?;
    let proof = proof(ws, &path, &old, f.version.as_deref())?;
    let is_current = matches!(proof, Proof::Current);
    let needs = |what: &str| {
        let hint = "The file changed after yours, or you sent none: read it";
        let note = unseen(&proof, &old);
        format!("{what} needs the current `version`. {hint}{note}")
    };
    if let Some(version) = &f.restore {
        if !is_current {
            return Err(needs("`restore`"));
        }
        let version = parse_version(version)?;
        if version == old.version {
            let report = format!("{} no change", title(ws, &path, &old));
            return Ok(done(path, Action::Nothing, report));
        }
        match ws.before(&path, old.version) {
            Some(before) if before == version => {}
            Some(before) => {
                return Err(format!(
                    "`restore` undoes only the last edit: use `restore: \"{before:08x}\"`"
                ));
            }
            None => {
                return Err("`restore` undoes only the last edit, and this version is not the result of one. An undo can remove the work of others: use `edits`".into());
            }
        }
        let new = on_disk(ws, &path, version)?;
        let report = format!("{} restored", title(ws, &path, &new));
        return Ok(done(path, Action::Write { old, new }, report));
    }
    if f.remove {
        if !is_current {
            return Err(needs("`remove`"));
        }
        let version = old.version;
        let report = format!("{} removed (was @{version:08x})", ws.show(&path));
        return Ok(done(path, Action::Remove { old }, report));
    }
    if to.is_some() && !is_current {
        return Err(needs("`rename_to`"));
    }
    let changes = match f.edits.is_empty() {
        true => Vec::new(),
        false => plan(&old, &proof, &f.edits).map_err(|e| e + &unseen(&proof, &old))?,
    };
    let (text, spans) = apply(&old, &changes);
    let new = Arc::new(Doc::after(&old, &text, &changes, &path));
    let target = to.as_deref().filter(|t| Lang::from_path(t) != old.lang);
    match target {
        _ if broken => {}
        // The errors of the old language say nothing about the new one.
        Some(to) => {
            let empty = Doc::new(String::new(), to);
            syntax::check(&empty, &Doc::new(new.raw(), to), &[], &[])?;
        }
        None => syntax::check(&old, &new, &changes, &spans)?,
    }
    let moved = changes.iter().filter_map(|c| Some((c.index, c.moved?)));
    let moved: BTreeMap<_, _> = moved.collect();
    let name = ws.show(&path);
    if let Some(to) = to {
        let places = places(&new, &changes, &spans, &moved);
        let head = title(ws, &to, &new);
        let report = format!("{head} renamed from {name}{places}");
        return Ok(done(path, Action::Move { to, old, new }, report));
    }
    let (known, report) = match &proof {
        Proof::Current if new.version == old.version => {
            (None, format!("{} no change", title(ws, &path, &new)))
        }
        Proof::Current => {
            let head = format!("{} (was @{:08x})", title(ws, &path, &new), old.version);
            (None, head + &places(&new, &changes, &spans, &moved))
        }
        // The new version must not say that the caller knows the work of others.
        // It is the version that the caller has seen, plus the edits of the caller.
        Proof::Snapshot(seen) => {
            let own = plan(seen, &Proof::Current, &f.edits)?;
            let (text, spans) = apply(seen, &own);
            let known = Arc::new(Doc::after(seen, &text, &own, &path));
            let head = format!("{} (was @{:08x})", title(ws, &path, &known), seen.version);
            let report = head + &places(&known, &own, &spans, &moved) + &unseen(&proof, &old);
            (Some(known), report)
        }
        Proof::ChecksumOnly => {
            let head = format!("{name} changed. No known `version`: read before the next edit");
            (None, head + &places(&new, &changes, &spans, &moved))
        }
    };
    let action = match old.version == new.version {
        true => Action::Nothing,
        false => Action::Write { old, new },
    };
    Ok(Ready {
        path,
        action,
        known,
        report,
    })
}

fn on_disk(ws: &Workspace, path: &Path, version: u32) -> Result<Arc<Doc>, String> {
    let hint = "is not known as a version of this file on the disk";
    ws.disk_snapshot(path, version)
        .ok_or(format!("version {version:08x} {hint}"))
}

fn preview(ws: &Workspace, r: &Ready) -> String {
    let name = ws.show(&r.path);
    let lines = |old: &Doc, new: &Doc| -> String {
        let all = diff_lines(old, new, true);
        all.iter().map(|l| format!("\n{l}")).collect()
    };
    let what = match &r.action {
        Action::Nothing => ": no change".to_string(),
        Action::Write { old, new } => lines(old, new),
        Action::Create { new, .. } => format!(": create, {} lines", new.lines.len()),
        Action::Remove { old } => format!(": remove, {} lines", old.lines.len()),
        Action::Move { to, old, new } => {
            format!(": rename to {}{}", ws.show(to), lines(old, new))
        }
    };
    format!("dry run, nothing written: {name}{what}")
}

const MAX_UNSEEN: usize = 8;

/// The changes after the version that the caller has seen.
pub fn unseen(proof: &Proof, cur: &Doc) -> String {
    let Proof::Snapshot(seen) = proof else {
        return String::new();
    };
    let mut names: Vec<String> = Vec::new();
    for op in capture_diff_slices(Algorithm::Myers, &seen.hashes(), &cur.hashes()) {
        let (doc, lines) = match op {
            DiffOp::Equal { .. } => continue,
            DiffOp::Delete { .. } => (&**seen, op.old_range()),
            _ => (cur, op.new_range()),
        };
        for i in lines.filter(|i| !doc.line(*i).trim().is_empty()) {
            let symbol = doc.parsed().and_then(|p| p.enclosing(i));
            let name = match symbol {
                Some(s) => s.full_name(),
                None if matches!(op, DiffOp::Delete { .. }) => "deleted lines".to_string(),
                None => format!("line {}", i + 1),
            };
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    if names.is_empty() {
        return "\nchanged after your version: only empty lines or line endings. Read this with `since` to get the current version".into();
    }
    let more = match names.len().saturating_sub(MAX_UNSEEN) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    names.truncate(MAX_UNSEEN);
    format!(
        "\nchanged after your version: {}{more}. Read this with `since` before you edit there",
        names.join(", ")
    )
}

const MAX_PLACES: usize = 12;

/// One line for each edit, in the sequence of the request.
fn places(
    new: &Doc,
    changes: &[Change],
    spans: &[Range<usize>],
    moved: &BTreeMap<usize, (usize, usize)>,
) -> String {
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
        let moved = moved.get(&c.index);
        let moved = moved.map_or(String::new(), |(a, b)| format!(" (moved {a} -> {b})"));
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A NUL makes the undo fail. `checked` stops it before `write_all`, so only this test gets here.
    #[test]
    fn a_failed_undo_names_the_files() {
        let dir = tempfile::tempdir().unwrap();
        let ws = Workspace::new(dir.path(), &[]).unwrap();
        let path = |name: &str| ws.cwd.join(name);
        let doc = |text: &str| Arc::new(Doc::new(text.into(), Path::new("a.txt")));
        let ready = |name: &str, action| Ready {
            path: path(name),
            action,
            known: None,
            report: String::new(),
        };
        let (old, good, bad) = (doc("old\n"), doc("new\n"), doc("\0\n"));
        let text = |name: &str| std::fs::read_to_string(path(name)).unwrap();
        let reset = || {
            for name in ["a.txt", "b.txt", "c.txt"] {
                std::fs::write(path(name), "old\n").unwrap();
            }
        };
        let write = |name: &str, new: &Arc<Doc>| {
            let (old, new) = (old.clone(), new.clone());
            ready(name, Action::Write { old, new })
        };
        let moved = |new: &Arc<Doc>, to: &str| {
            let (old, new, to) = (old.clone(), new.clone(), path(to));
            ready("b.txt", Action::Move { to, old, new })
        };

        // `c.txt` exists, so the move fails after a good replacement.
        reset();
        let e = write_all(&ws, &[write("a.txt", &good), moved(&good, "c.txt")]).unwrap_err();
        assert!(e.starts_with("REJECTED: nothing written"), "{e}");
        assert_eq!(
            (text("a.txt"), text("b.txt")),
            ("old\n".into(), "old\n".into())
        );

        // The file of the failed move does not get its old text back. The earlier one does.
        let e = write_all(&ws, &[write("a.txt", &good), moved(&bad, "new.txt")]).unwrap_err();
        assert!(
            e.starts_with("FAILED") && !e.contains("nothing written"),
            "{e}"
        );
        let left = e.split_once("keep the new state: ").unwrap().1;
        assert!(left.contains("b.txt") && !left.contains("a.txt"), "{e}");
        assert_eq!(
            (text("a.txt"), text("b.txt")),
            ("old\n".into(), "\0\n".into())
        );

        // An earlier file does not get its old text back.
        reset();
        let e = write_all(&ws, &[write("a.txt", &bad), moved(&good, "c.txt")]).unwrap_err();
        let left = e.split_once("keep the new state: ").unwrap().1;
        assert!(left.contains("a.txt") && !left.contains("b.txt"), "{e}");
        assert_eq!(
            (text("a.txt"), text("b.txt")),
            ("\0\n".into(), "old\n".into())
        );
    }
}
