//! The names of a symbol, and its place in the file.

use std::ops::Range;

#[derive(Debug)]
pub struct Symbol {
    pub name: String,
    /// Enclosing names. Each entry lists the accepted spellings, the main one first.
    pub scope: Vec<Vec<String>>,
    /// 0-based lines `start..end`, with the attached comments and attributes.
    pub start: usize,
    pub end: usize,
    pub signature: String,
    pub node: Range<usize>,
    pub body: Option<Range<usize>>,
    /// Set if the declaration has more than one name, for example `let a = 1, b = 2`.
    pub shared: Option<Shared>,
}

/// The bytes of a declaration that belong to one name only. All other bytes belong to all names.
#[derive(Debug, Clone)]
pub struct Shared {
    pub own: Vec<Range<usize>>,
    pub others: Vec<Range<usize>>,
}

impl Shared {
    /// The first of the parts is the symbol. `None` if there is only one part.
    pub fn new(parts: Vec<Vec<Range<usize>>>) -> Option<Shared> {
        let mut parts = parts.into_iter();
        let own = parts.next()?;
        let others: Vec<_> = parts.flatten().collect();
        (!others.is_empty()).then_some(Shared { own, others })
    }
}

impl Symbol {
    pub fn full_name(&self) -> String {
        let mut parts: Vec<&str> = self.scope.iter().map(|s| s[0].as_str()).collect();
        parts.push(&self.name);
        parts.join("::")
    }

    /// False for a name that can also mean a different implementation, such as `S::f`
    /// for a method in `impl S<u8>` or in `impl Trait for S`.
    pub fn is_full_name(&self, query: &str) -> bool {
        let mut names = self.scope.iter().map(|s| s[0].as_str());
        let mut part = self.name.as_str();
        let mut rest = query;
        while let Some(outer) = names.next_back() {
            let Some(r) = strip_part(rest, part) else {
                return false;
            };
            (rest, part) = (r, outer);
        }
        rest == part
    }

    /// `Some(true)` for the full path, `Some(false)` for a shorter suffix of it.
    pub fn matches(&self, query: &str) -> Option<bool> {
        if query == self.name {
            return Some(self.scope.is_empty());
        }
        matches_scope(strip_part(query, &self.name)?, &self.scope)
    }
}

fn strip_part<'a>(query: &'a str, part: &str) -> Option<&'a str> {
    let rest = query.strip_suffix(part)?;
    rest.strip_suffix("::")
        .or_else(|| rest.strip_suffix(['.', '#']))
}

fn matches_scope(query: &str, scope: &[Vec<String>]) -> Option<bool> {
    let (last, outer) = scope.split_last()?;
    last.iter()
        .filter_map(|name| {
            if query == name {
                Some(outer.is_empty())
            } else {
                matches_scope(strip_part(query, name)?, outer)
            }
        })
        .max()
}
