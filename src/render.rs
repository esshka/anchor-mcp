use std::fmt::Write;

use similar::{Algorithm, DiffOp, capture_diff_slices};

use crate::doc::Doc;

/// A longer line is cut, if the caller did not ask for this line.
const MAX_LINE: usize = 1000;
// ponytail: 3 bytes for each token is a safe estimate for code, not a tokenizer.
const BYTES_PER_TOKEN: usize = 3;

/// Output with a token limit. It keeps the text that fits and lists the rest.
pub struct Out {
    pub text: String,
    max_bytes: usize,
    omitted: Vec<String>,
}

impl Out {
    pub fn new(budget: Option<usize>) -> Out {
        Out {
            text: String::new(),
            max_bytes: budget.unwrap_or(8000).saturating_mul(BYTES_PER_TOKEN),
            omitted: Vec::new(),
        }
    }

    /// The smallest budget for all these lines.
    pub fn budget_for(lines: &[String]) -> usize {
        let bytes: usize = lines.iter().map(|l| l.len() + 1).sum();
        bytes.div_ceil(BYTES_PER_TOKEN)
    }

    /// Adds a line if it fits.
    pub fn line(&mut self, line: &str) -> bool {
        self.lines(&[line])
    }

    /// Adds all these lines, or none.
    pub fn lines(&mut self, lines: &[&str]) -> bool {
        let bytes: usize = lines.iter().map(|l| l.len() + 1).sum();
        let fits = self.text.len() + bytes <= self.max_bytes;
        if fits {
            for line in lines {
                self.text.push_str(line);
                self.text.push('\n');
            }
        }
        fits
    }

    pub fn omit(&mut self, target: String) {
        self.omitted.push(target);
    }

    pub fn finish(mut self) -> String {
        if !self.omitted.is_empty() {
            let shown = self.omitted.len().min(20);
            let _ = write!(
                self.text,
                "omitted (budget): {}",
                self.omitted[..shown].join(" ")
            );
            if self.omitted.len() > shown {
                let _ = write!(self.text, " and {} more", self.omitted.len() - shown);
            }
        }
        self.text.trim_end().to_string()
    }
}

pub fn numbered(doc: &Doc, i: usize) -> String {
    format!("{}|{}", doc.anchor(i, i + 1), clip(doc.line(i)))
}

pub fn numbered_full(doc: &Doc, i: usize) -> String {
    format!("{}|{}", doc.anchor(i, i + 1), doc.line(i))
}

pub fn clip(line: &str) -> String {
    match hidden(line) {
        "" => line.to_string(),
        rest => format!(
            "{}[+{} bytes not shown: read `path:line`]",
            &line[..line.len() - rest.len()],
            rest.len()
        ),
    }
}

/// The part of a line that `clip` removes.
pub fn hidden(line: &str) -> &str {
    let cut = line.char_indices().nth(MAX_LINE);
    cut.map_or("", |(i, _)| &line[i..])
}

/// Changed lines only. `-` lines have old numbers. All other lines have new anchors.
/// Without `show_old`, removed lines are a range, because the reader has them, and new
/// lines are complete, because the reader gets a version that covers them.
pub fn diff_lines(old: &Doc, new: &Doc, show_old: bool) -> Vec<String> {
    let mut out = Vec::new();
    for op in capture_diff_slices(Algorithm::Myers, &old.hashes(), &new.hashes()) {
        let (o, n) = (op.old_range(), op.new_range());
        if matches!(op, DiffOp::Equal { .. }) {
            continue;
        }
        let same_size = o.len() == n.len();
        if show_old {
            out.extend(o.map(|i| format!("-{}|{}", i + 1, clip(old.line(i)))));
        } else if !o.is_empty() && !same_size {
            out.push(if o.len() == 1 {
                format!("-{}", o.end)
            } else {
                format!("-{}-{}", o.start + 1, o.end)
            });
        }
        let sign = if same_size && !show_old { '~' } else { '+' };
        out.extend(n.map(|i| match show_old {
            true => format!("{sign}{}", numbered(new, i)),
            false => format!("{sign}{}", numbered_full(new, i)),
        }));
    }
    out
}
