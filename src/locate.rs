use similar::{Algorithm, DiffOp, capture_diff_slices};

const MAX_CONTEXT: usize = 8;

/// Marks the start and the end of a file, so that they are context too.
const EDGE: u64 = 0;

/// Finds the lines `start..end` of `old` in `new`, and returns their new start.
/// `solid` tells if an old line has enough text to be useful as context.
///
/// The context above and the context below must each find the place, and must agree.
/// One side is not sufficient: after the deletion of a function, the brace of the
/// function above it has the same lines below.
pub fn relocate(
    old: &[u64],
    start: usize,
    end: usize,
    new: &[u64],
    solid: impl Fn(usize) -> bool,
) -> Result<usize, &'static str> {
    let pad = |v: &[u64]| [&[EDGE], v, &[EDGE]].concat();
    let (padded, new) = (pad(old), pad(new));
    // Padding moves each line down by one.
    let (start, end) = (start + 1, end + 1);
    let useful = |i: usize| i == 0 || i == padded.len() - 1 || solid(i - 1);
    let place = |lo: usize, hi: usize| {
        only(&padded, &padded[lo..hi])?;
        Some(only(&new, &padded[lo..hi])? + start - lo)
    };
    let above = (1..=MAX_CONTEXT.min(start))
        .map(|k| start - k)
        .filter(|lo| (*lo..start).any(useful))
        .find_map(|lo| place(lo, end));
    let below = (1..=MAX_CONTEXT.min(padded.len() - end))
        .map(|k| end + k)
        .filter(|hi| (end..*hi).any(useful))
        .find_map(|hi| place(start, hi));
    match (above, below) {
        (Some(a), Some(b)) if a == b => Ok(a - 1),
        (Some(_), Some(_)) => Err("more than one place matches"),
        _ => Err("the lines or their context changed"),
    }
}

/// The new start of the lines `start..end`, if a comparison of the two texts keeps them.
/// The context alone can agree at a wrong place: two agents can exchange similar lines.
pub fn aligned(old: &[u64], start: usize, end: usize, new: &[u64]) -> Option<usize> {
    let kept = capture_diff_slices(Algorithm::Myers, old, new);
    kept.iter().find_map(|op| match *op {
        DiffOp::Equal {
            old_index,
            new_index,
            len,
        } if old_index <= start && end <= old_index + len => Some(new_index + start - old_index),
        _ => None,
    })
}

/// The position of `needle`, if it occurs exactly one time.
pub fn only(hay: &[u64], needle: &[u64]) -> Option<usize> {
    let mut hits = hay
        .windows(needle.len())
        .enumerate()
        .filter(|(_, w)| w[0] == needle[0] && *w == needle)
        .map(|(i, _)| i);
    let first = hits.next()?;
    hits.next().is_none().then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(old: &[u64], s: usize, e: usize, new: &[u64]) -> Result<usize, &'static str> {
        relocate(old, s, e, new, |_| true)
    }

    #[test]
    fn moves_only_with_unique_context() {
        assert_eq!(go(&[1, 2, 3], 1, 2, &[9, 9, 1, 2, 3]), Ok(3));
        // Line 9 is a repeated brace. The old position now has a different one.
        assert_eq!(go(&[1, 9, 2, 9, 3], 1, 2, &[2, 9, 5, 1, 9, 2, 9, 3]), Ok(4));
        // The target was deleted, and an equal line is still in the file.
        assert!(go(&[1, 9, 2, 3, 9, 4], 1, 2, &[1, 2, 3, 9, 4]).is_err());
        // The block was copied.
        assert!(go(&[1, 9, 2], 1, 2, &[1, 9, 2, 1, 9, 2]).is_err());
        assert!(go(&[1, 9, 2], 1, 2, &[1, 8, 2]).is_err());
    }
}
