//! The `Read(...)` and `Edit(...)` deny rules of Claude Code.
//! Format: <https://code.claude.com/docs/en/permissions>

use std::fs;
use std::path::{Component, Path, PathBuf, Prefix};

use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde_json::Value;

#[derive(Default)]
pub struct Deny {
    read: Vec<Gitignore>,
    edit: Vec<Gitignore>,
}

struct Source {
    file: PathBuf,
    /// Where a `/path` rule of this file starts.
    anchor: PathBuf,
}

impl Deny {
    /// Reads the settings again on each call, so that a new rule applies immediately.
    pub fn load(cwd: &Path, roots: &[PathBuf]) -> Result<Deny, String> {
        let mut bases = vec![cwd.to_path_buf()];
        bases.extend(roots.iter().filter(|r| *r != cwd).cloned());
        let mut deny = Deny::default();
        for source in sources(&bases) {
            let name = source.file.display();
            let text = match fs::read_to_string(&source.file) {
                Ok(text) => text,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) if e.kind() == std::io::ErrorKind::NotADirectory => continue,
                Err(e) => return Err(format!("cannot read the deny rules in {name}: {e}")),
            };
            // No rules is not a safe result for a file that has some.
            let json: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
                .map_err(|e| format!("cannot read the deny rules in {name}: {e}"))?;
            let rules = json["permissions"]["deny"].as_array();
            let rules: Vec<&str> = rules
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            for (tool, list) in [("Read", &mut deny.read), ("Edit", &mut deny.edit)] {
                let patterns = rules.iter().filter_map(|r| pattern(r, tool));
                compile(&patterns.collect::<Vec<_>>(), &source.anchor, &bases, list)
                    .map_err(|e| format!("bad deny rule in {name}: {e}"))?;
            }
        }
        Ok(deny)
    }

    pub fn blocks_read(&self, path: &Path) -> bool {
        blocks(&self.read, path)
    }

    pub fn blocks_edit(&self, path: &Path) -> bool {
        self.blocks_read(path) || blocks(&self.edit, path)
    }
}

fn blocks(rules: &[Gitignore], path: &Path) -> bool {
    let path = posix(path);
    rules.iter().any(|rule| {
        let Ok(rest) = path.strip_prefix(rule.path()) else {
            return false;
        };
        // From the top: an exception cannot open a file in a blocked directory.
        let mut at = PathBuf::new();
        let count = rest.components().count();
        rest.components().enumerate().any(|(i, part)| {
            at.push(part);
            rule.matched(&at, i + 1 < count).is_ignore()
        })
    })
}

fn sources(bases: &[PathBuf]) -> Vec<Source> {
    let managed = if cfg!(target_os = "macos") {
        "/Library/Application Support/ClaudeCode"
    } else if cfg!(windows) {
        r"C:\Program Files\ClaudeCode"
    } else {
        "/etc/claude-code"
    };
    let managed = Path::new(managed);
    let mut files = vec![managed.join("managed-settings.json")];
    if let Ok(dir) = fs::read_dir(managed.join("managed-settings.d")) {
        let parts = dir.flatten().map(|e| e.path());
        files.extend(parts.filter(|p| p.extension().is_some_and(|e| e == "json")));
    }
    let source = |file, anchor: &Path| Source {
        file,
        anchor: anchor.to_path_buf(),
    };
    let mut out: Vec<_> = files.into_iter().map(|f| source(f, &bases[0])).collect();

    let user = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from);
    if let Some(dir) = user.or_else(|| Some(std::env::home_dir()?.join(".claude"))) {
        out.push(source(dir.join("settings.json"), &dir));
    }
    for base in bases {
        // A session in a subdirectory uses the settings of the repository root.
        let top = base
            .ancestors()
            .position(|d| d.join(".git").exists())
            .unwrap_or(0);
        for dir in base.ancestors().take(top + 1) {
            for name in ["settings.json", "settings.local.json"] {
                out.push(source(dir.join(".claude").join(name), base));
            }
        }
    }
    out
}

/// `Read(x)` gives `x`. `Read` gives a pattern for all files.
fn pattern<'a>(rule: &'a str, tool: &str) -> Option<&'a str> {
    let rest = rule.trim().strip_prefix(tool)?;
    if rest.is_empty() {
        return Some("//**");
    }
    rest.strip_prefix('(')?.strip_suffix(')')
}

fn compile(
    patterns: &[&str],
    anchor: &Path,
    bases: &[PathBuf],
    out: &mut Vec<Gitignore>,
) -> Result<(), ignore::Error> {
    let mut relative = Vec::new();
    for p in patterns {
        if let Some(rest) = p.strip_prefix("//") {
            let (top, rest) = drive(rest);
            anchored(&top, rest, out)?;
        } else if let Some(rest) = p.strip_prefix("~/") {
            if let Some(home) = std::env::home_dir() {
                anchored(&home, rest, out)?;
            }
        } else if let Some(rest) = p.strip_prefix('/') {
            anchored(anchor, rest, out)?;
        } else if p.starts_with("../") {
            for base in bases {
                anchored(base, p, out)?;
            }
        } else {
            relative.push(relative_line(p));
        }
    }
    // One matcher for all of them, because `!` applies to the rules before it.
    if !relative.is_empty() {
        for base in bases {
            out.push(build(base, &relative)?);
        }
    }
    Ok(())
}

/// The top and the rest of an absolute rule. On Windows, `c/a` is `a` on the drive `C:`.
fn drive(rest: &str) -> (PathBuf, &str) {
    match rest.split_once('/') {
        Some((d, tail))
            if cfg!(windows) && d.len() == 1 && d.as_bytes()[0].is_ascii_alphabetic() =>
        {
            (PathBuf::from(format!("{d}:/")), tail)
        }
        _ => (PathBuf::from("/"), rest),
    }
}

/// The form that Claude Code compares. On Windows, `C:\a` and `\\?\C:\a` are `/c/a`.
/// Other systems have no prefix, and the path stays the same.
fn posix(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::Prefix(prefix) => {
                out.push("/");
                match prefix.kind() {
                    Prefix::Disk(d) | Prefix::VerbatimDisk(d) => {
                        out.push(char::from(d.to_ascii_lowercase()).to_string());
                    }
                    Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => {
                        out.extend([server, share]);
                    }
                    Prefix::Verbatim(name) | Prefix::DeviceNS(name) => out.push(name),
                }
            }
            // After a prefix, it would remove the drive.
            Component::RootDir if !out.as_os_str().is_empty() => {}
            _ => out.push(part),
        }
    }
    out
}

fn relative_line(p: &str) -> String {
    let p = p.strip_prefix("./").unwrap_or(p);
    let one_dir = p
        .strip_suffix("/**")
        .is_some_and(|d| !d.contains('/') && !d.starts_with('!'));
    match p {
        // `secrets/**` applies at each depth in a deny rule. In gitignore it does not.
        _ if one_dir => format!("**/{p}"),
        _ if p.starts_with('#') => format!("\\{p}"),
        _ => p.to_string(),
    }
}

/// The part without wildcards becomes the root of the matcher, also in its real location,
/// so that a rule through a symbolic link protects the target.
fn anchored(anchor: &Path, rest: &str, out: &mut Vec<Gitignore>) -> Result<(), ignore::Error> {
    let mut dir = anchor.to_path_buf();
    let mut tail = rest;
    while let Some((part, next)) = tail.split_once('/') {
        if next.is_empty() || part.contains(['*', '?', '[', '\\']) {
            break;
        }
        dir.push(part);
        tail = next;
    }
    let line = [format!("/{tail}")];
    let plain = normalize(&dir);
    if let Ok(real) = dir.canonicalize()
        && real != plain
    {
        out.push(build(&real, &line)?);
    }
    // The last part can be a symbolic link too, for example `~/.ssh`.
    if let Ok(real) = dir.join(tail).canonicalize()
        && let (Some(parent), Some(name)) = (real.parent(), real.file_name())
    {
        out.push(build(
            parent,
            &[format!("/{}", escape(&name.to_string_lossy()))],
        )?);
    }
    out.push(build(&plain, &line)?);
    Ok(())
}

fn escape(name: &str) -> String {
    let special = |c: char| matches!(c, '*' | '?' | '[' | ']' | '{' | '}' | '\\' | ' ');
    let one = |c: char| {
        if special(c) {
            format!("\\{c}")
        } else {
            c.to_string()
        }
    };
    name.chars().map(one).collect()
}

fn build(root: &Path, lines: &[String]) -> Result<Gitignore, ignore::Error> {
    let mut b = GitignoreBuilder::new(posix(root));
    // The usual file systems there ignore the case.
    b.case_insensitive(cfg!(any(target_os = "macos", windows)))?;
    for line in lines {
        b.add_line(None, line)?;
    }
    b.build()
}

/// Removes `.` and `..` without a look at the disk.
pub fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => drop(out.pop()),
            _ => out.push(part),
        }
    }
    out
}
