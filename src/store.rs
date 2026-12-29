use std::collections::{HashMap, VecDeque};
use std::fs::{self, File, Permissions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use tempfile::NamedTempFile;
use xxhash_rust::xxh3::xxh3_64;

use crate::deny::{Deny, normalize};
use crate::doc::Doc;

const MAX_FILE: u64 = 10 * 1024 * 1024;
const MAX_CACHE: usize = 64 * 1024 * 1024;
/// Most binary files have a zero byte here, so the rest of a larger file is not read.
const HEAD: u64 = 64 * 1024;

/// The file access layer: path checks, snapshots, and safe writes.
pub struct Workspace {
    pub cwd: PathBuf,
    /// Empty: no limit.
    roots: Vec<PathBuf>,
    snapshots: Mutex<VecDeque<Snapshot>>,
    /// The permissions of the files that Anchor removed.
    modes: Mutex<HashMap<PathBuf, Permissions>>,
}

struct Snapshot {
    path: PathBuf,
    doc: Arc<Doc>,
    /// False for a text that only shows what a caller knows.
    on_disk: bool,
    /// The version on the disk before the last edit that made this one.
    before: Option<u32>,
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
            modes: Mutex::default(),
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
        let real = self.open(path, |p| deny.blocks_edit(p))?;
        self.guard(path, &real)
    }

    /// The path of a file that does not exist yet. `source` is the file that moves there.
    pub fn resolve_new(&self, path: &str, source: Option<&Path>) -> Result<PathBuf, String> {
        let plain = normalize(&self.cwd.join(path));
        let deny = self.deny()?;
        let target = self.place(path, &plain, |p| deny.blocks_edit(p))?;
        // On macOS and Windows, `A.rs` exists if `a.rs` does. It can still get the new name.
        let same = source.is_some() && plain.canonicalize().ok().as_deref() == source;
        if plain.symlink_metadata().is_ok() && (!same || plain.is_symlink()) {
            return Err(format!("{path}: the path already exists"));
        }
        self.guard(path, &target)
    }

    pub fn exists(&self, path: &str) -> bool {
        self.cwd.join(path).symlink_metadata().is_ok()
    }

    pub fn is_link(&self, path: &str) -> bool {
        let meta = self.cwd.join(path).symlink_metadata();
        meta.is_ok_and(|m| m.is_symlink())
    }

    /// A write there could start programs or remove the deny rules.
    fn guard(&self, path: &str, real: &Path) -> Result<PathBuf, String> {
        let parts: Vec<String> = real
            .components()
            .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
            .collect();
        let settings = match &parts[..] {
            [.., dir, file] => dir == ".claude" && file.starts_with("settings"),
            _ => false,
        };
        if settings || parts.iter().any(|p| p == ".git") {
            return Err(format!(
                "{path}: Anchor does not change Git data or Claude settings"
            ));
        }
        Ok(real.to_path_buf())
    }

    fn open(&self, path: &str, blocked: impl Fn(&Path) -> bool) -> Result<PathBuf, String> {
        // Before the disk: the error must not show if a blocked file exists.
        let plain = normalize(&self.cwd.join(path));
        if blocked(&plain) {
            return self.check(path, &plain, |_| true);
        }
        let real = self
            .cwd
            .join(path)
            .canonicalize()
            .map_err(|e| format!("{path}: {e}"))?;
        self.check(path, &real, blocked)
    }

    fn check(
        &self,
        path: &str,
        real: &Path,
        blocked: impl Fn(&Path) -> bool,
    ) -> Result<PathBuf, String> {
        if blocked(real) {
            Err(format!(
                "{path}: blocked by a deny rule in the Claude Code settings"
            ))
        } else if self.allows(real) {
            Ok(real.to_path_buf())
        } else {
            Err(format!(
                "{path}: outside the allowed roots. Start the server with `--root <dir>` to allow it"
            ))
        }
    }

    /// Like `resolve`, but the file can be deleted.
    pub fn resolve_deleted(&self, path: &str) -> Result<PathBuf, String> {
        let plain = normalize(&self.cwd.join(path));
        if plain.symlink_metadata().is_ok() {
            return self.resolve(path);
        }
        let deny = self.deny()?;
        self.place(path, &plain, |p| deny.blocks_read(p))
    }

    /// The real place of a path without a file: its nearest directory, without links.
    fn place(
        &self,
        path: &str,
        plain: &Path,
        blocked: impl Fn(&Path) -> bool,
    ) -> Result<PathBuf, String> {
        let mut above = plain.ancestors().skip(1);
        let dir = above.find(|d| d.symlink_metadata().is_ok());
        let dir = dir.ok_or("no directory")?;
        let real = dir.canonicalize().map_err(|e| format!("{path}: {e}"))?;
        let rest = plain.strip_prefix(dir).map_err(|e| e.to_string())?;
        let target = self.check(path, &real.join(rest), |p| blocked(p) || blocked(plain))?;
        if real.is_dir() {
            Ok(target)
        } else {
            Err(format!("{path}: {} is not a directory", self.show(dir)))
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

    pub fn load(&self, path: &Path) -> Result<Arc<Doc>, String> {
        Ok(self.doc(path, self.read(path)?))
    }

    /// Keeps a text from `read`. An unchanged file gives the same `Doc`, with its parsed symbols.
    pub fn doc(&self, path: &Path, raw: String) -> Arc<Doc> {
        let version = xxh3_64(raw.as_bytes()) as u32;
        let known = self.snapshot(path, version).filter(|d| d.raw() == raw);
        let doc = known.unwrap_or_else(|| Arc::new(Doc::new(raw, path)));
        self.remember(path, &doc);
        doc
    }

    /// The text of the file, without a snapshot.
    pub fn read(&self, path: &Path) -> Result<String, String> {
        let name = self.show(path);
        let meta = fs::metadata(path).map_err(|e| format!("{name}: {e}"))?;
        if !meta.is_file() {
            return Err(format!("{name}: not a regular file"));
        }
        if meta.len() > MAX_FILE {
            return Err(format!("{name}: larger than 10 MB"));
        }
        let fail = |e: std::io::Error| format!("{name}: {e}");
        let bad = |e: &str| format!("{name}: {e}");
        let file = File::open(path).map_err(fail)?;
        let mut bytes = Vec::with_capacity(meta.len() as usize + 1);
        if meta.len() > HEAD {
            (&file).take(HEAD).read_to_end(&mut bytes).map_err(fail)?;
            readable(&bytes).map_err(bad)?;
        }
        (&file).read_to_end(&mut bytes).map_err(fail)?;
        readable(&bytes).map_err(bad)?;
        String::from_utf8(bytes).map_err(|_| format!("{name}: not UTF-8"))
    }

    /// Keeps a text that is or was on the disk. After a write, call this only when the writes of
    /// all files are done: a text that an undo removed must not come back.
    pub fn remember(&self, path: &Path, doc: &Arc<Doc>) {
        self.keep(path, doc, true);
    }

    /// Keeps a text that is not on the disk: what a caller saw, plus its edits.
    pub fn remember_view(&self, path: &Path, doc: &Arc<Doc>) {
        self.keep(path, doc, false);
    }

    fn keep(&self, path: &Path, doc: &Arc<Doc>, on_disk: bool) {
        let mut all = lock(&self.snapshots);
        let known = all.iter().position(|s| s.is(path, doc.version));
        let known = known.and_then(|i| all.remove(i));
        all.push_back(Snapshot {
            path: path.to_path_buf(),
            doc: doc.clone(),
            on_disk: on_disk || known.as_ref().is_some_and(|s| s.on_disk),
            before: known.and_then(|s| s.before),
        });
        let mut size: usize = all.iter().map(|s| s.doc.text.len()).sum();
        while size > MAX_CACHE && all.len() > 1 {
            size -= all.pop_front().map_or(0, |s| s.doc.text.len());
        }
    }

    /// Notes that an edit changed the file from `old` to `new`, for an undo.
    pub fn edited(&self, path: &Path, old: u32, new: u32) {
        let mut all = lock(&self.snapshots);
        if let Some(s) = all.iter_mut().find(|s| s.is(path, new)) {
            s.before = Some(old);
        }
    }

    pub fn before(&self, path: &Path, version: u32) -> Option<u32> {
        let all = lock(&self.snapshots);
        all.iter().find(|s| s.is(path, version))?.before
    }

    pub fn snapshot(&self, path: &Path, version: u32) -> Option<Arc<Doc>> {
        let all = lock(&self.snapshots);
        let found = all.iter().find(|s| s.is(path, version));
        found.map(|s| s.doc.clone())
    }

    /// Like `snapshot`, but only for a text that was on the disk.
    pub fn disk_snapshot(&self, path: &Path, version: u32) -> Option<Arc<Doc>> {
        let all = lock(&self.snapshots);
        let found = all.iter().find(|s| s.is(path, version) && s.on_disk);
        found.map(|s| s.doc.clone())
    }

    pub fn removed_mode(&self, path: &Path) -> Option<Permissions> {
        lock(&self.modes).get(path).cloned()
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

    /// A file next to the target with the content, ready for a rename.
    fn staged(
        &self,
        path: &Path,
        doc: &Doc,
        mode: Option<Permissions>,
    ) -> Result<NamedTempFile, String> {
        let fail = |e: std::io::Error| format!("{}: {e}", self.show(path));
        let mut builder = tempfile::Builder::new();
        builder.prefix(".anchor-");
        // The system removes the bits of the umask, as for each new file.
        // A private file must be private before it gets its text.
        #[cfg(unix)]
        builder.permissions(match &mode {
            Some(mode) => mode.clone(),
            None => std::os::unix::fs::PermissionsExt::from_mode(0o666),
        });
        let dir = path.parent().ok_or("no parent directory")?;
        let mut tmp = builder.tempfile_in(dir).map_err(fail)?;
        tmp.write_all(doc.raw().as_bytes()).map_err(fail)?;
        if let Some(mode) = mode {
            tmp.as_file().set_permissions(mode).map_err(fail)?;
        }
        // Not `sync_data`: on macOS it flushes the drive, which takes about 20 ms.
        #[cfg(unix)]
        rustix::fs::fsync(tmp.as_file()).map_err(|e| fail(e.into()))?;
        #[cfg(not(unix))]
        tmp.as_file().sync_data().map_err(fail)?;
        Ok(tmp)
    }

    fn still(&self, path: &Path, doc: &Doc) -> Result<(), String> {
        if self.read(path)? == doc.raw() {
            return Ok(());
        }
        let name = self.show(path);
        Err(format!(
            "{name}: a different program changed the file during the edit. Try again"
        ))
    }

    /// Replaces the file, if it still has the content of `old`. Hold the lock.
    pub fn replace(&self, path: &Path, old: &Doc, new: &Arc<Doc>) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("{}: {e}", self.show(path));
        let mode = fs::metadata(path).map_err(fail)?.permissions();
        let tmp = self.staged(path, new, Some(mode))?;
        self.still(path, old)?;
        tmp.persist(path).map_err(|e| fail(e.error))?;
        Ok(())
    }

    /// Writes a new file and its directories. It never replaces a file.
    pub fn create(
        &self,
        path: &Path,
        doc: &Arc<Doc>,
        mode: Option<Permissions>,
    ) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("{}: {e}", self.show(path));
        with_directories(path, || {
            let tmp = self.staged(path, doc, mode)?;
            tmp.persist_noclobber(path).map_err(|e| fail(e.error))?;
            Ok(())
        })
    }

    /// Removes the file, if it still has this content. For `restore`, remember it.
    pub fn remove(&self, path: &Path, doc: &Arc<Doc>) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("{}: {e}", self.show(path));
        self.still(path, doc)?;
        let mode = fs::metadata(path).map_err(fail)?.permissions();
        fs::remove_file(path).map_err(fail)?;
        lock(&self.modes).insert(path.to_path_buf(), mode);
        Ok(())
    }

    /// Moves the file, if it still has this content. It never replaces a file.
    pub fn rename(&self, from: &Path, to: &Path, doc: &Doc) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("{}: {e}", self.show(to));
        self.still(from, doc)?;
        // `to` is also the source if only the case of the name changes.
        let same = |a: PathBuf| from.canonicalize().is_ok_and(|b| a == b);
        let only_case = !to.is_symlink() && to.canonicalize().is_ok_and(same);
        with_directories(to, || match only_case {
            true => fs::rename(from, to).map_err(fail),
            false => move_to_free(from, to).map_err(fail),
        })
    }
}

impl Snapshot {
    fn is(&self, path: &Path, version: u32) -> bool {
        self.path == path && self.doc.version == version
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The limits for the content of a file. A write obeys them too: `still` must read the result.
pub fn readable(bytes: &[u8]) -> Result<(), &'static str> {
    if bytes.len() as u64 > MAX_FILE {
        Err("larger than 10 MB")
    } else if bytes.contains(&0) {
        Err("binary file")
    } else {
        Ok(())
    }
}

fn move_to_free(from: &Path, to: &Path) -> std::io::Result<()> {
    #[cfg(any(target_vendor = "apple", target_os = "linux"))]
    {
        use rustix::fs::{CWD, RenameFlags, renameat_with};
        use rustix::io::Errno;
        match renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE) {
            // Some file systems do not have this operation.
            Err(Errno::INVAL | Errno::NOTSUP | Errno::NOSYS) => {}
            result => return result.map_err(Into::into),
        }
    }
    if to.symlink_metadata().is_ok() {
        return Err(std::io::ErrorKind::AlreadyExists.into());
    }
    fs::rename(from, to)
}

/// Makes the missing directories of the path. After an error, removes them again.
fn with_directories(path: &Path, work: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    let dir = path.parent().ok_or("no parent directory")?;
    let missing: Vec<&Path> = dir.ancestors().take_while(|d| !d.exists()).collect();
    let made = fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()));
    let result = made.and_then(|_| work());
    if result.is_err() {
        for d in missing {
            let _ = fs::remove_dir(d);
        }
    }
    result
}
