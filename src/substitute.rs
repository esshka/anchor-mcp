//! The operation `substitute`, and the characters of a name in each language.

use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use crate::clojure;
use crate::doc::Doc;
use crate::edit::{Change, Edit, Found};
use crate::lang::{Lang, Splice};

/// One change for each time that `find` occurs. A part of a longer name is not a match.
pub fn substitute(cur: &Doc, edit: &Edit, at: &Found, index: usize) -> Result<Vec<Change>, String> {
    let eol = cur.eol();
    let lines = |t: &str| t.replace("\r\n", "\n").replace('\n', eol);
    let find = edit.find.as_deref().filter(|f| !f.is_empty());
    let find = lines(find.ok_or("`substitute` needs `find`")?);
    let text = lines(edit.text.as_deref().ok_or("`substitute` needs `text`")?);
    let mut scope = match (cur.lines.get(at.start), at.end.checked_sub(1)) {
        (Some(first), Some(last)) => first.start..cur.lines[last].end,
        _ => 0..0,
    };
    if let Some(s) = at.symbol {
        // Other code can be on its first and last line.
        if cur.line_at(s.node.start) == s.start {
            scope.start = s.node.start;
        }
        scope.end = scope.end.min(s.node.end);
    }
    let first = find
        .chars()
        .next()
        .is_some_and(|c| starts_name(c, cur.lang));
    let last = continues_name(
        &find[find.char_indices().next_back().map_or(0, |(i, _)| i)..],
        cur.lang,
    );
    let mut spans: Vec<Range<usize>> = cur.text[scope.clone()]
        .match_indices(&find)
        .map(|(i, _)| scope.start + i..scope.start + i + find.len())
        .filter(|s| {
            let before = cur.text[..s.start].chars().next_back();
            !(first && before.is_some_and(|c| starts_name(c, cur.lang)))
        })
        .filter(|s| !(last && continues_name(&cur.text[s.end..], cur.lang)))
        .collect();
    if let Some(shared) = at.symbol.and_then(|s| s.shared.as_ref()) {
        let is_in = |parts: &[Range<usize>], s: &Range<usize>| {
            parts.iter().any(|p| p.start <= s.start && s.end <= p.end)
        };
        let found = !spans.is_empty();
        spans.retain(|s| !is_in(&shared.others, s));
        if found && (spans.is_empty() || !spans.iter().all(|s| is_in(&shared.own, s))) {
            return Err(
                "`find` also belongs to a different name in this declaration: use a line anchor"
                    .into(),
            );
        }
    }
    let changes: Vec<Change> = spans
        .into_iter()
        .map(|span| Change {
            splice: Splice {
                span,
                text: text.clone(),
            },
            insert: false,
            index,
            op: edit.op,
            moved: at.moved_from.map(|old| (old, at.start + 1)),
        })
        .collect();
    if changes.is_empty() {
        return Err("`find` does not occur there as a whole word".into());
    }
    Ok(changes)
}

/// `\w` also has the marks and joiners that a name can have after its first letter.
fn in_name(c: char) -> bool {
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\w").expect("a valid pattern"));
    c.is_alphanumeric() || c == '_' || !c.is_ascii() && WORD.is_match(c.encode_utf8(&mut [0; 4]))
}

fn is_script(lang: Option<Lang>) -> bool {
    matches!(lang, Some(Lang::Js | Lang::Ts | Lang::Tsx))
}

/// True if this character before a word makes it a different name: `$foo`, `#foo`, `@foo`.
fn starts_name(c: char, lang: Option<Lang>) -> bool {
    in_name(c)
        || is_script(lang) && matches!(c, '$' | '#')
        || lang == Some(Lang::Ruby) && matches!(c, '$' | '@')
        || lang == Some(Lang::Clojure) && clojure::is_word(c)
}

/// True if this text after a word makes it a different name: `foo$bar`, or in Ruby `foo!`.
fn continues_name(rest: &str, lang: Option<Lang>) -> bool {
    let mut chars = rest.chars();
    let Some(c) = chars.next() else { return false };
    in_name(c)
        || is_script(lang) && c == '$'
        || lang == Some(Lang::Clojure) && clojure::is_word_after(c)
        || lang == Some(Lang::Ruby) && (c == '?' || c == '!' && chars.next() != Some('='))
}
