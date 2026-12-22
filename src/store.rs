use std::collections::VecDeque;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use xxhash_rust::xxh3::xxh3_64;

use crate::deny::{Deny, normalize};
use crate::doc::Doc;

const MAX_FILE: u64 = 10 * 1024 * 1024;
const MAX_CACHE: usize = 64 * 1024 * 1024;

/// The file access layer: path checks, snapshots, and safe writes.
pub struct Workspace {
    pub cwd: PathBuf,
    /// Empty: no limit.
    roots: Vec<PathBuf>,
    snapshots: Mutex<VecDeque<(PathBuf, Arc<Doc>)>>,
}

impl Workspace {
    pub fn new(cwd: &Path, roots: &[PathBuf]) -> Result<Workspace, String> {
        let real = |p: &Path| {
            p.canonicalize()
                .map_err(|e| format!("{}: {e}", p.display()))
        };
        Ok(Workspace {
            cwd: real(cwd)?,
            roots: roots.iter().map(|r| real(r)).collect::<Result<_, _>>()?,
            snapshots: Mutex::default(),
        })
    }

    pub fn deny(&self) -> Result<Deny, String> {
        Deny::load(&self.cwd, &self.roots)
    }

    /// The real path of a file or directory that the caller can read.
    pub fn resolve(&self, path: &str) -> Result<PathBuf, String> {
        let deny = self.deny()?;
        self.open(path, |p| deny.blocks_read(p))
    }

    pub fn resolve_edit(&self, path: &str) -> Result<PathBuf, String> {
        let deny = self.deny()?;
        self.open(path, |p| deny.blocks_edit(p))
    }

    fn open(&self, path: &str, blocked: impl Fn(&Path) -> bool) -> Result<PathBuf, String> {
        // Before the disk: the error must not show if a blocked file exists.
        let denied = format!("{path}: blocked by a deny rule in the Claude Code settings");
        if blocked(&normalize(&self.cwd.join(path))) {
            return Err(denied);
        }
        let real = self
            .cwd
            .join(path)
            .canonicalize()
            .map_err(|e| format!("{path}: {e}"))?;
        if blocked(&real) {
            Err(denied)
        } else if self.allows(&real) {
            Ok(real)
        } else {
            Err(format!(
                "{path}: outside the allowed roots. Start the server with `--root <dir>` to allow it"
            ))
        }
    }

    pub fn allows(&self, real: &Path) -> bool {
        self.roots.is_empty() || self.roots.iter().any(|r| real.starts_with(r))
    }

    pub fn show(&self, path: &Path) -> String {
        path.strip_prefix(&self.cwd)
            .unwrap_or(path)
            .display()
            .to_string()
    }

    /// Reads the file. An unchanged file gives the same `Doc`, with its parsed symbols.
    pub fn load(&self, path: &Path) -> Result<Arc<Doc>, String> {
        let raw = self.read(path)?;
        let version = xxh3_64(raw.as_bytes()) as u32;
        let known = self.snapshot(path, version).filter(|d| d.raw() == raw);
        let doc = known.unwrap_or_else(|| Arc::new(Doc::new(raw, path)));
        self.remember(path, &doc);
        Ok(doc)
    }

    fn read(&self, path: &Path) -> Result<String, String> {
        let name = self.show(path);
        let meta = fs::metadata(path).map_err(|e| format!("{name}: {e}"))?;
        if !meta.is_file() {
            return Err(format!("{name}: not a regular file"));
        }
        if meta.len() > MAX_FILE {
            return Err(format!("{name}: larger than 10 MB"));
        }
        let bytes = fs::read(path).map_err(|e| format!("{name}: {e}"))?;
        if bytes.contains(&0) {
            return Err(format!("{name}: binary file"));
        }
        String::from_utf8(bytes).map_err(|_| format!("{name}: not UTF-8"))
    }

    fn remember(&self, path: &Path, doc: &Arc<Doc>) {
        let mut all = self.snapshots.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|(p, d)| !(p == path && d.version == doc.version));
        all.push_back((path.to_path_buf(), doc.clone()));
        let mut size: usize = all.iter().map(|(_, d)| d.text.len()).sum();
        while size > MAX_CACHE && all.len() > 1 {
            size -= all.pop_front().map_or(0, |(_, d)| d.text.len());
        }
    }

    pub fn snapshot(&self, path: &Path, version: u32) -> Option<Arc<Doc>> {
        self.history(path)
            .into_iter()
            .find(|d| d.version == version)
    }

    /// Known versions of the file, the most recent first.
    pub fn history(&self, path: &Path) -> Vec<Arc<Doc>> {
        let all = self.snapshots.lock().unwrap_or_else(|e| e.into_inner());
        all.iter()
            .rev()
            .filter(|(p, _)| p == path)
            .map(|(_, d)| d.clone())
            .collect()
    }

    /// Stops other `anchor` processes from a write to this file until the drop.
    /// The lock file is separate, because a rename replaces the inode of the target.
    pub fn lock(&self, path: &Path) -> Result<File, String> {
        let user = std::env::var("USER").unwrap_or_default();
        let dir = std::env::temp_dir().join(format!("anchor-mcp-{user}"));
        let name = format!("{:016x}.lock", xxh3_64(path.as_os_str().as_encoded_bytes()));
        let open = || {
            fs::create_dir_all(&dir)?;
            let file = File::options()
                .create(true)
                .truncate(false)
                .write(true)
                .open(dir.join(name))?;
            file.lock()?;
            Ok(file)
        };
        open().map_err(|e: std::io::Error| format!("cannot lock {}: {e}", self.show(path)))
    }

    /// Replaces the file, if it still has the content of `old`. Hold the lock.
    pub fn replace(&self, path: &Path, old: &Doc, new: &Arc<Doc>) -> Result<(), String> {
        let name = self.show(path);
        let fail = |e: std::io::Error| format!("{name}: {e}");
        let dir = path.parent().ok_or("no parent directory")?;
        let mut tmp = tempfile::Builder::new()
            .prefix(".anchor-")
            .tempfile_in(dir)
            .map_err(fail)?;
        tmp.write_all(new.raw().as_bytes()).map_err(fail)?;
        let mode = fs::metadata(path).map_err(fail)?.permissions();
        tmp.as_file().set_permissions(mode).map_err(fail)?;
        // Not `sync_data`: on macOS it flushes the drive, which takes about 20 ms.
        #[cfg(unix)]
        rustix::fs::fsync(tmp.as_file()).map_err(|e| fail(e.into()))?;
        #[cfg(not(unix))]
        tmp.as_file().sync_data().map_err(fail)?;
        if self.read(path)? != old.raw() {
            return Err(format!(
                "{name}: a different program changed the file during the edit. Try again"
            ));
        }
        tmp.persist(path).map_err(|e| fail(e.error))?;
        self.remember(path, new);
        Ok(())
    }
}
