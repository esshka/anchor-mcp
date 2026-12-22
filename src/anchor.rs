#[derive(Debug, Clone, PartialEq)]
pub struct Pos {
    /// 1-based.
    pub line: usize,
    pub tag: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Place {
    Start,
    File,
    Lines(Pos, Pos),
    Symbol(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Anchor {
    pub place: Place,
    pub checksum: Option<u32>,
}

pub fn parse_version(s: &str) -> Result<u32, String> {
    let hex = s.trim().trim_start_matches('@');
    if hex.len() == 8
        && let Ok(v) = u32::from_str_radix(hex, 16)
    {
        return Ok(v);
    }
    Err(format!(
        "bad version `{s}`: copy the 8 hex digits after `@`"
    ))
}

pub fn parse_anchor(s: &str) -> Result<Anchor, String> {
    let s = s.trim();
    let (place, checksum) = match s.rsplit_once('@') {
        Some((p, sum)) => (p, Some(parse_version(sum)?)),
        None => (s, None),
    };
    if place == "0" {
        return Ok(Anchor {
            place: Place::Start,
            checksum,
        });
    }
    let place = if place == "*" {
        Place::File
    } else if place.starts_with(|c: char| c.is_ascii_digit()) {
        let (a, b) = place.split_once('-').unwrap_or((place, place));
        match (pos(a), pos(b)) {
            (Some(a), Some(b)) if a.line <= b.line => Place::Lines(a, b),
            _ => {
                return Err(format!(
                    "bad anchor `{s}`: use `42:ab`, `42:ab-64:fx`, or a symbol"
                ));
            }
        }
    } else if place.is_empty() {
        return Err("empty anchor".into());
    } else {
        Place::Symbol(place.to_string())
    };
    Ok(Anchor { place, checksum })
}

fn pos(s: &str) -> Option<Pos> {
    let (line, tag) = s.split_once(':')?;
    let line = line.parse().ok().filter(|n| *n > 0)?;
    let ok = tag.len() == 2 && tag.bytes().all(|b| b.is_ascii_lowercase());
    ok.then(|| Pos {
        line,
        tag: tag.to_string(),
    })
}

#[derive(Debug, Clone, PartialEq)]
pub enum Select {
    All,
    /// 1-based, inclusive.
    Lines(Vec<(usize, usize)>),
    Symbol(String),
}

/// `path`, `path:10-25,40`, `path:10-`, or `path::Symbol`.
pub fn parse_target(s: &str) -> (String, Select) {
    if let Some((path, symbol)) = s.split_once("::") {
        return (path.to_string(), Select::Symbol(symbol.to_string()));
    }
    if let Some((path, spec)) = s.rsplit_once(':') {
        let ranges: Option<Vec<_>> = spec.split(',').map(range).collect();
        if let Some(r) = ranges {
            return (path.to_string(), Select::Lines(r));
        }
    }
    (s.to_string(), Select::All)
}

fn range(s: &str) -> Option<(usize, usize)> {
    let (a, b) = s.trim().split_once('-').unwrap_or((s.trim(), s.trim()));
    let a = a.parse().ok().filter(|n| *n > 0)?;
    let b = if b.is_empty() {
        usize::MAX
    } else {
        b.parse().ok()?
    };
    (a <= b).then_some((a, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_anchors_and_targets() {
        let a = parse_anchor("42:ab-64:fx@8acd91ef").unwrap();
        assert_eq!(a.checksum, Some(0x8acd91ef));
        assert!(matches!(a.place, Place::Lines(a, b) if a.line == 42 && b.tag == "fx"));
        assert!(matches!(parse_anchor("A::b").unwrap().place, Place::Symbol(s) if s == "A::b"));
        for bad in ["42", "42:ab-3:ab", "0:ab", "42:ab@12", "42:ab|x", ""] {
            assert!(parse_anchor(bad).is_err(), "{bad}");
        }
        assert_eq!(
            parse_target("a.rs:1-5,9,20-").1,
            Select::Lines(vec![(1, 5), (9, 9), (20, usize::MAX)])
        );
        assert_eq!(parse_target("a.rs::T::f").1, Select::Symbol("T::f".into()));
        assert_eq!(parse_target("a.rs"), ("a.rs".into(), Select::All));
    }
}
