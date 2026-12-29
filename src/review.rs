//! The tools that look at many files: outline, search, and diff.

use std::path::{Path, PathBuf};
use std::process::Command;

use ignore::WalkBuilder;
use ignore::overrides::OverrideBuilder;
use regex::RegexBuilder;
use schemars::JsonSchema;
use serde::Deserialize;

use crate::diff::semantic;
use crate::doc::Doc;
use crate::lang::Lang;
use crate::ops::{Answer, title};
use crate::render::{Block, Out, content_bytes, diff_lines, numbered};
use crate::store::Workspace;

#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OutlineParams {
    /// Files or directories
    pub paths: Vec<String>,
    /// Symbol names only
    #[serde(default)]
    pub map: bool,
    /// Maximum output tokens (default 8000)
    pub budget: Option<usize>,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SearchParams {
    pub pattern: String,
    /// Files or directories (default: the working directory)
    #[serde(default)]
    pub paths: Vec<String>,
    /// File filter, for example `*.rs`
    pub glob: Option<String>,
    /// `pattern` is a regular expression, not literal text
    #[serde(default)]
    pub regex: bool,
    #[serde(default)]
    pub ignore_case: bool,
    /// Lines around each match (default 0)
    #[serde(default)]
    pub context: usize,
    /// Maximum output tokens (default 8000)
    pub budget: Option<usize>,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DiffParams {
    /// Files (default: all changed files)
    #[serde(default)]
    pub paths: Vec<String>,
    /// Git revision to compare with (default HEAD)
    pub base: Option<String>,
    /// Changed lines in place of changed symbols
    #[serde(default)]
    pub text: bool,
    /// Maximum output tokens (default 8000)
    pub budget: Option<usize>,
}

/// Files below the paths. Obeys `.gitignore` and the deny rules.
fn files(ws: &Workspace, paths: &[String], glob: Option<&str>) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    let deny = ws.deny()?;
    for path in paths {
        let real = ws.resolve(path)?;
        if real.is_file() {
            out.push(real);
            continue;
        }
        let mut walk = WalkBuilder::new(&real);
        walk.sort_by_file_path(|a, b| a.cmp(b));
        if let Some(glob) = glob {
            // As in ripgrep, `src/*.rs` starts at the working directory, also if the path is `src`.
            let is_below = real.starts_with(&ws.cwd);
            let mut only = OverrideBuilder::new(if is_below { &ws.cwd } else { &real });
            only.add(glob).map_err(|e| e.to_string())?;
            walk.overrides(only.build().map_err(|e| e.to_string())?);
        }
        let found = walk.build().filter_map(Result::ok);
        out.extend(
            found
                .filter(|e| e.file_type().is_some_and(|t| t.is_file()))
                .map(|e| e.into_path())
                .filter(|p| !deny.blocks_read(p)),
        );
    }
    Ok(out)
}

pub fn outline(ws: &Workspace, p: &OutlineParams) -> Answer {
    let mut found = Vec::new();
    let named: Vec<PathBuf> = p.paths.iter().filter_map(|x| ws.resolve(x).ok()).collect();
    let explicit = |f: &Path| named.iter().any(|r| r == f);
    let mut space = content_bytes(p.budget);
    for file in files(ws, &p.paths, None)? {
        if Lang::from_path(&file).is_none() && !explicit(&file) {
            continue;
        }
        let all = ws.show(&file);
        if space == 0 {
            found.push(block(all.clone(), all, Vec::new(), &mut space));
            continue;
        }
        let doc = match ws.load(&file) {
            Ok(doc) => doc,
            Err(e) if explicit(&file) => return Err(e),
            Err(_) => continue,
        };
        let rows = outline_file(ws, &file, &doc, p.map);
        found.push(block(all.clone(), all, rows, &mut space));
    }
    Out::blocks(p.budget, &found)
}

/// `space` counts down to 0, so that the caller can stop to make rows that do not fit.
fn block(name: String, all: String, rows: Vec<String>, space: &mut usize) -> Block {
    let bytes: usize = rows.iter().map(|r| r.len() + 1).sum();
    *space = space.saturating_sub(bytes);
    let part = format!("{name} (part)");
    Block { rows, part, all }
}

fn outline_file(ws: &Workspace, file: &Path, doc: &Doc, map: bool) -> Vec<String> {
    let Some(parsed) = doc.parsed() else {
        let head = title(ws, file, doc);
        let count = doc.lines.len();
        return vec![format!(
            "{head} {count} lines, no outline for this file type"
        )];
    };
    if map {
        let names: Vec<_> = parsed.symbols.iter().map(|s| s.full_name()).collect();
        return vec![format!("{}: {}", ws.show(file), names.join(", "))];
    }
    let head = format!("{} {} lines", title(ws, file, doc), doc.lines.len());
    let rows = parsed.symbols.iter().map(|s| {
        let depth = s.scope.len();
        let method = doc.lang == Some(Lang::Go);
        let indent = "  ".repeat(if method { 0 } else { depth });
        format!("{indent}{}-{} {}", s.start + 1, s.end, s.signature)
    });
    std::iter::once(head).chain(rows).collect()
}

pub fn search(ws: &Workspace, p: &SearchParams) -> Answer {
    let pattern = if p.regex {
        p.pattern.clone()
    } else {
        regex::escape(&p.pattern)
    };
    let re = RegexBuilder::new(&pattern)
        .case_insensitive(p.ignore_case)
        .build()
        .map_err(|e| e.to_string())?;
    let here = [".".to_string()];
    let paths = if p.paths.is_empty() {
        &here
    } else {
        &p.paths[..]
    };
    let mut blocks = Vec::new();
    let mut space = content_bytes(p.budget);
    let files = files(ws, paths, p.glob.as_deref())?;
    if let (true, Some(glob)) = (files.is_empty(), &p.glob) {
        return Ok(format!("no matches: no file agrees with the glob `{glob}`"));
    }
    for file in files {
        let Ok(raw) = ws.read(&file) else { continue };
        let text = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
        let lines = text.lines().enumerate();
        let found: Vec<usize> = lines
            .filter(|(_, l)| re.is_match(l))
            .map(|(i, _)| i)
            .collect();
        if found.is_empty() {
            continue;
        }
        let rows = match space {
            // A file that is not shown must not push snapshots out of the cache.
            0 => Vec::new(),
            _ => search_file(ws, &file, &ws.doc(&file, raw), &found, p.context),
        };
        let all = format!("{} ({} matches)", ws.show(&file), found.len());
        blocks.push(block(ws.show(&file), all, rows, &mut space));
    }
    if blocks.is_empty() {
        return Ok("no matches".into());
    }
    Out::blocks(p.budget, &blocks)
}

fn search_file(
    ws: &Workspace,
    file: &Path,
    doc: &Doc,
    found: &[usize],
    context: usize,
) -> Vec<String> {
    let mut rows = vec![title(ws, file, doc)];
    let mut next = 0;
    let mut last_symbol = None;
    for &hit in found {
        let symbol = doc.parsed().and_then(|p| p.enclosing(hit));
        let name = symbol.map(|s| s.full_name());
        // The line itself shows the name if the match is on the declaration.
        let on_head = symbol.is_some_and(|s| doc.line_at(s.node.start) == hit);
        let start = hit.saturating_sub(context).max(next);
        if name != last_symbol && !on_head && hit >= next {
            rows.push(format!("# {}", name.as_deref().unwrap_or("(top level)")));
        } else if context > 0 && start > next && next > 0 {
            rows.push("--".into());
        }
        last_symbol = name;
        let end = (hit + context + 1).min(doc.lines.len());
        rows.extend((start..end).map(|i| numbered(doc, i)));
        next = next.max(end);
    }
    rows
}

fn git(dir: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

fn top_level(dir: &Path) -> Result<PathBuf, String> {
    let out = git(dir, &["rev-parse", "--show-toplevel"])?;
    let path = String::from_utf8_lossy(&out).trim_end().to_string();
    PathBuf::from(path)
        .canonicalize()
        .map_err(|e| e.to_string())
}

pub fn diff(ws: &Workspace, p: &DiffParams) -> Answer {
    let base = p.base.as_deref().unwrap_or("HEAD");
    if base.starts_with('-') {
        return Err("bad `base`".into());
    }
    let files: Vec<PathBuf> = if p.paths.is_empty() {
        let top = top_level(&ws.cwd)?;
        let mut names = git(
            &top,
            &["diff", "--name-only", "--no-renames", "-z", base, "--"],
        )?;
        names.extend(git(
            &top,
            &["ls-files", "--others", "--exclude-standard", "-z"],
        )?);
        let names = String::from_utf8_lossy(&names).to_string();
        let all = names.split('\0').filter(|n| !n.is_empty());
        let deny = ws.deny()?;
        all.map(|n| top.join(n))
            .filter(|f| ws.allows(f) && !deny.blocks_read(f))
            .collect()
    } else {
        let real = p.paths.iter().map(|x| ws.resolve_deleted(x));
        real.collect::<Result<_, _>>()?
    };
    let mut blocks = Vec::new();
    let mut space = content_bytes(p.budget);
    for file in &files {
        let name = ws.show(file);
        let rows = match space {
            0 => Vec::new(),
            _ => match diff_file(ws, file, base, p.text)? {
                rows if rows.is_empty() => continue,
                rows => rows,
            },
        };
        blocks.push(block(name.clone(), name, rows, &mut space));
    }
    if blocks.is_empty() {
        return Ok(format!("no changes against {base}"));
    }
    Out::blocks(p.budget, &blocks)
}

/// The files on the disk are read only if no part of the path is a symbolic link. Git does
/// not follow links, and the target can be a file that the caller must not see.
fn diff_file(ws: &Workspace, file: &Path, base: &str, text: bool) -> Result<Vec<String>, String> {
    let name = ws.show(file);
    if file.symlink_metadata().is_ok_and(|m| m.is_symlink()) {
        return Ok(vec![format!("{name} symbolic link, not followed")]);
    }
    let is_real = |d: &&Path| d.is_dir() && d.canonicalize().is_ok_and(|r| r == **d);
    // The directory of a deleted file can be deleted too, or can be a link now.
    let dir = file.ancestors().skip(1).find(is_real);
    let top = top_level(dir.unwrap_or(&ws.cwd))?;
    let exists = file.canonicalize().is_ok_and(|r| r == file);
    let rel = file.strip_prefix(&top).map_err(|e| e.to_string())?;
    let spec = format!("{base}:{}", rel.to_string_lossy().replace('\\', "/"));
    let commit = format!("{base}^{{commit}}");
    git(&top, &["rev-parse", "--verify", "--quiet", &commit])
        .map_err(|_| format!("no revision `{base}`"))?;
    let old = match git(&top, &["show", &spec]).map(String::from_utf8) {
        Ok(Ok(raw)) => Some(Doc::new(raw, file)),
        Ok(Err(_)) => return Ok(vec![format!("{name} binary file changed")]),
        Err(_) => None,
    };
    if !exists {
        return match old {
            Some(_) => Ok(vec![format!("{name} deleted")]),
            None => Err(format!("{name}: no such file, also not in {base}")),
        };
    }
    let new = match ws.load(file) {
        Ok(doc) => doc,
        Err(e) => return Ok(vec![e]),
    };
    let head = title(ws, file, &new);
    let Some(old) = old else {
        if text {
            let head = format!("{head} {} lines (new file)", new.lines.len());
            let added = (0..new.lines.len()).map(|i| format!("+{}", numbered(&new, i)));
            return Ok(std::iter::once(head).chain(added).collect());
        }
        let mut rows = outline_file(ws, file, &new, false);
        rows[0].push_str(" (new file)");
        return Ok(rows);
    };
    if old.version == new.version {
        return Ok(Vec::new());
    }
    let mut rows = vec![head];
    if text || new.lang.is_none() {
        rows.extend(diff_lines(&old, &new, true));
    } else {
        rows.extend(semantic(&old, &new));
    }
    if rows.len() == 1 {
        rows.push("only whitespace, comments, or order changed".into());
    }
    Ok(rows)
}
