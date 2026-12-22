use similar::{Algorithm, DiffOp, capture_diff_slices};

use crate::doc::Doc;

/// A longer line is cut, if the caller did not ask for this line.
const MAX_LINE: usize = 1000;
// ponytail: 3 bytes for each token is a safe estimate for code, not a tokenizer.
const BYTES_PER_TOKEN: usize = 3;

pub const DEFAULT_BUDGET: usize = 8000;
/// An answer can always have this size, so that a tiny budget still tells what is missing.
const MIN_BYTES: usize = 300;
/// The largest part of an answer for the list of omitted targets and errors.
const MAX_REST: usize = 900;

/// Output with a token limit. It keeps the text that fits and lists the rest.
pub struct Out {
    text: String,
    max_bytes: usize,
    omitted: Vec<String>,
    errors: Vec<String>,
}

/// The lines for one file, and its names in the list of omitted targets.
pub struct Block {
    /// Empty if there was no space for them.
    pub rows: Vec<String>,
    /// For a file that is shown in part.
    pub part: String,
    pub all: String,
}

impl Out {
    /// Makes the answer with `fill`. If it is too large, makes it again with space for the
    /// list of the rest. Gives `Err` if there are only errors.
    pub fn render(budget: Option<usize>, mut fill: impl FnMut(&mut Out)) -> Result<String, String> {
        let (content, total) = (content_bytes(budget), answer_bytes(budget));
        let mut run = |max_bytes| {
            let mut out = Out {
                text: String::new(),
                max_bytes,
                omitted: Vec::new(),
                errors: Vec::new(),
            };
            fill(&mut out);
            out
        };
        let out = run(content);
        let text = out.complete();
        if text.len() <= total {
            return if out.is_failure() {
                Err(text)
            } else {
                Ok(text)
            };
        }
        let rest = (total / 4).clamp(MIN_BYTES / 2, MAX_REST);
        let out = run(content.min(total - rest));
        let text = out.cut(total);
        if out.is_failure() {
            Err(text)
        } else {
            Ok(text)
        }
    }

    pub fn blocks(budget: Option<usize>, blocks: &[Block]) -> Result<String, String> {
        Out::render(budget, |out| {
            let mut full = false;
            for b in blocks {
                if full || b.rows.is_empty() {
                    out.omit(b.all.clone());
                } else if !b.rows.iter().all(|r| out.line(r)) {
                    full = true;
                    out.omit(b.part.clone());
                }
            }
        })
    }

    /// The smallest budget for all these lines.
    pub fn budget_for(lines: &[String]) -> usize {
        let bytes: usize = lines.iter().map(|l| l.len() + 1).sum();
        bytes.div_ceil(BYTES_PER_TOKEN)
    }

    /// Like `budget_for`, but more text follows and does not fit.
    pub fn budget_with_rest(lines: &[String]) -> usize {
        Out::budget_for(lines) + MAX_REST.div_ceil(BYTES_PER_TOKEN)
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

    pub fn error(&mut self, error: String) {
        self.errors.push(error);
    }

    fn is_failure(&self) -> bool {
        self.text.is_empty() && self.omitted.is_empty() && !self.errors.is_empty()
    }

    fn error_lines(&self) -> Vec<String> {
        let mark = if self.is_failure() { "" } else { "ERROR " };
        self.errors.iter().map(|e| format!("{mark}{e}")).collect()
    }

    /// The answer with all targets and errors.
    fn complete(&self) -> String {
        let mut parts = vec![self.text.trim_end().to_string()];
        if !self.omitted.is_empty() {
            parts.push(format!("{OMITTED}{}", self.omitted.join(" ")));
        }
        parts.extend(self.error_lines());
        parts.retain(|p| !p.is_empty());
        parts.join("\n")
    }

    /// The answer in `total` bytes. It says how many targets and errors are not in it.
    fn cut(&self, total: usize) -> String {
        let text = self.text.trim_end();
        let space = total - text.len() - 2;
        let errors = self.error_lines();
        let wanted: usize = errors.iter().map(|e| e.len() + 1).sum();
        let mut parts = vec![text.to_string()];
        if !self.omitted.is_empty() {
            let space = space.saturating_sub(wanted).max(space / 2) - OMITTED.len();
            let (list, left) = first(&self.omitted, " ", space, " and 0000000 more".len());
            parts.push(match (list.is_empty(), left) {
                (true, n) => format!("{OMITTED}{n} targets"),
                (false, 0) => format!("{OMITTED}{list}"),
                (false, n) => format!("{OMITTED}{list} and {n} more"),
            });
        }
        if !errors.is_empty() {
            let used: usize = parts[1..].iter().map(|p| p.len() + 1).sum();
            let more = |n: usize| format!("ERROR {n} more, not shown (budget)");
            let (list, left) = first(&errors, "\n", space - used, more(1_000_000).len() + 1);
            parts.push(list);
            if left > 0 {
                parts.push(more(left));
            }
        }
        parts.retain(|p| !p.is_empty());
        parts.join("\n")
    }
}

const OMITTED: &str = "omitted (budget): ";

/// The size of the content.
pub fn content_bytes(budget: Option<usize>) -> usize {
    let tokens = budget.unwrap_or(DEFAULT_BUDGET);
    tokens.saturating_mul(BYTES_PER_TOKEN)
}

/// The size of the full answer.
pub fn answer_bytes(budget: Option<usize>) -> usize {
    content_bytes(budget).max(MIN_BYTES)
}

/// The first items that fit in the space, and the number of the others. If there are others,
/// `more` bytes stay free.
fn first(items: &[String], separator: &str, space: usize, more: usize) -> (String, usize) {
    let all = items.join(separator);
    if all.len() <= space {
        return (all, 0);
    }
    let mut size = 0;
    let fits = |i: &&String| {
        size += i.len() + separator.len();
        size + more <= space
    };
    let shown = items.iter().take_while(fits).count();
    (items[..shown].join(separator), items.len() - shown)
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
