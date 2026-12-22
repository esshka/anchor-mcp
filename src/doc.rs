use std::path::Path;
use std::sync::OnceLock;

use xxhash_rust::xxh3::xxh3_64;

use crate::edit::Change;
use crate::lang::{Lang, Parsed, parse, reparse};

pub struct Line {
    pub start: usize,
    /// End of the content, before the line ending.
    pub end: usize,
    /// Start of the next line.
    pub next: usize,
    pub hash: u64,
}

/// One immutable version of a file.
pub struct Doc {
    pub text: String,
    pub lines: Vec<Line>,
    pub version: u32,
    pub lang: Option<Lang>,
    bom: bool,
    parsed: OnceLock<Option<Parsed>>,
}

impl Doc {
    pub fn new(raw: String, path: &Path) -> Doc {
        let version = xxh3_64(raw.as_bytes()) as u32;
        let (bom, text) = match raw.strip_prefix('\u{feff}') {
            Some(rest) => (true, rest.to_string()),
            None => (false, raw),
        };
        let mut lines = Vec::new();
        let mut start = 0;
        for part in text.split_inclusive('\n') {
            let next = start + part.len();
            let content = part.strip_suffix('\n').unwrap_or(part);
            let content = content.strip_suffix('\r').unwrap_or(content);
            lines.push(Line {
                start,
                end: start + content.len(),
                next,
                hash: xxh3_64(content.as_bytes()),
            });
            start = next;
        }
        Doc {
            lines,
            version,
            lang: Lang::from_path(path),
            bom,
            parsed: OnceLock::new(),
            text,
        }
    }

    /// The next version of `old`, with its symbols made from the old ones.
    pub fn after(old: &Doc, text: &str, changes: &[Change], path: &Path) -> Doc {
        let doc = Doc::new(old.wrap(text), path);
        if let Some(parsed) = doc.lang.and_then(|l| reparse(l, old, changes, &doc)) {
            let _ = doc.parsed.set(Some(parsed));
        }
        doc
    }

    /// The file bytes, for a write or a comparison with the disk.
    pub fn raw(&self) -> String {
        self.wrap(&self.text)
    }

    /// Adds the byte order mark back to a changed text of this file.
    fn wrap(&self, text: &str) -> String {
        format!("{}{text}", if self.bom { "\u{feff}" } else { "" })
    }

    pub fn parsed(&self) -> Option<&Parsed> {
        self.parsed
            .get_or_init(|| self.lang.map(|l| parse(l, self, None)))
            .as_ref()
    }

    pub fn line(&self, i: usize) -> &str {
        &self.text[self.lines[i].start..self.lines[i].end]
    }

    pub fn eol(&self) -> &'static str {
        match self.lines.first() {
            Some(l) if l.next - l.end == 2 => "\r\n",
            _ => "\n",
        }
    }

    pub fn tag(&self, i: usize) -> String {
        let h = self.lines[i].hash;
        let letter = |n: u64| (b'a' + (n % 26) as u8) as char;
        [letter(h), letter(h / 26)].iter().collect()
    }

    pub fn hashes(&self) -> Vec<u64> {
        self.lines.iter().map(|l| l.hash).collect()
    }

    /// Checksum of the lines `a..b`, 0-based.
    pub fn checksum(&self, a: usize, b: usize) -> u32 {
        let bytes: Vec<u8> = self.lines[a..b]
            .iter()
            .flat_map(|l| l.hash.to_le_bytes())
            .collect();
        xxh3_64(&bytes) as u32
    }

    /// `42:ab` or `42:ab-64:fx` for the lines `a..b`, 0-based.
    pub fn anchor(&self, a: usize, b: usize) -> String {
        let one = |i: usize| format!("{}:{}", i + 1, self.tag(i));
        if a + 1 == b {
            one(a)
        } else {
            format!("{}-{}", one(a), one(b - 1))
        }
    }

    pub fn anchor_sum(&self, a: usize, b: usize) -> String {
        format!("{}@{:08x}", self.anchor(a, b), self.checksum(a, b))
    }

    /// 0-based index of the line that contains the byte.
    pub fn line_at(&self, byte: usize) -> usize {
        self.lines.partition_point(|l| l.next <= byte)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_lines_and_ignores_line_endings_in_hashes() {
        let a = Doc::new("x\ny\n".into(), Path::new("a"));
        let b = Doc::new("\u{feff}x\r\ny".into(), Path::new("a"));
        assert_eq!(a.lines.len(), 2);
        assert_eq!(a.checksum(0, 2), b.checksum(0, 2));
        assert_ne!(a.version, b.version);
        assert_eq!(b.raw(), "\u{feff}x\r\ny");
        assert_eq!(b.eol(), "\r\n");
        assert!(Doc::new(String::new(), Path::new("a")).lines.is_empty());
    }
}
