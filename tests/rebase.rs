mod common;
use anchor_mcp::locate::{aligned, relocate};
use common::Bed;
use serde_json::json;

const RS: &str =
    "fn a() {\n    one();\n}\n\nfn b() {\n    two();\n}\n\nfn c() {\n    three();\n}\n";

#[test]
fn an_edit_follows_moved_code() {
    let b = Bed::new(&[("a.rs", RS)]);
    let v = b.version("a.rs");
    let (l6, l7) = (b.at("a.rs", 6), b.at("a.rs", 7));
    b.write("a.rs", &format!("// 1\n// 2\n{RS}"));
    let out = b
        .edit(json!({"path": "a.rs", "version": v, "edits": [
            {"op": "replace", "at": l6, "text": "    2;"}, {"op": "insert_after", "at": l7, "text": "// end b"}]}))
        .unwrap();
    assert!(out.contains("(moved 6 -> 8)"), "{out}");
    assert!(
        b.text("a.rs")
            .contains("fn b() {\n    2;\n}\n// end b\n\nfn c")
    );
}

#[test]
fn a_different_line_at_the_old_position_is_rejected() {
    let b = Bed::new(&[("a.rs", RS)]);
    let v = b.version("a.rs");
    let l7 = b.at("a.rs", 7);
    // `fn b` is gone. Line 7 is now the brace of `fn c`, with an equal tag.
    let text = "fn a() {\n    one();\n}\n\nfn c() {\n    three();\n}\n";
    b.write("a.rs", text);
    let e = b
        .edit(json!({"path": "a.rs", "version": v, "edits": [{"op": "insert_after", "at": l7, "text": "// b"}]}))
        .unwrap_err();
    assert!(e.contains("stale"), "{e}");
    assert_eq!(b.text("a.rs"), text);
}

#[test]
fn symbols_follow_by_name_and_content() {
    let b = Bed::new(&[("a.rs", RS)]);
    let v = b.version("a.rs");
    let del = |s: &str| json!({"path": "a.rs", "version": v, "edits": [{"op": "delete", "at": s}]});
    b.write("a.rs", &format!("// x\n{}", RS.replace("three", "four")));
    assert!(b.edit(del("c")).unwrap_err().contains("changed"));
    b.edit(del("b")).unwrap();
    assert!(!b.text("a.rs").contains("fn b"));
}

#[test]
fn range_checksum_without_version() {
    let b = Bed::new(&[("a.txt", "a\nb\nc\n}\nd\n}\n")]);
    let shown = b.read(json!(["a.txt:2-3"]));
    let at = shown
        .lines()
        .nth(1)
        .unwrap()
        .trim_start_matches("# ")
        .to_string();
    let edit = json!({"path": "a.txt", "edits": [{"op": "replace", "at": at, "text": "B"}]});
    b.write("a.txt", "0\na\nb\nc\n}\nd\n}\n");
    // Also if the server has the old version: it cannot know which read the caller means.
    assert!(b.edit(edit.clone()).unwrap_err().contains("Send `version`"));
    // A new server has no snapshots: only the old position is valid.
    let fresh = Bed::new(&[("a.txt", "0\na\nb\nc\n")]);
    assert!(fresh.edit(edit.clone()).unwrap_err().contains("stale"));
    let fresh = Bed::new(&[("a.txt", "a\nb\nc\n")]);
    fresh.edit(edit).unwrap();
}

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// Each line has an identity, and a copy keeps it. A relocation is correct if it finds the same identities.
/// `wrong[0]` is for files with 6 different lines. There, equal text with equal context on the two sides
/// can have a different origin, and no text can show it. `wrong[1]` is for lines of real code.
#[test]
fn random_changes_never_give_a_wrong_position() {
    let source = include_str!("../src/lang.rs");
    let words: Vec<&str> = source.lines().collect();
    let mut rng = Rng(0x9e3779b97f4a7c15);
    let (mut found, mut intact, mut wrong) = (0, 0, [0, 0]);
    for round in 0..20_000 {
        // Half of the files have few different lines, to force repeated text.
        let vocabulary = if round % 2 == 0 { 6 } else { words.len() };
        let mut id = 0;
        let mut line = |rng: &mut Rng| {
            id += 1;
            (id, words[rng.below(vocabulary)])
        };
        let old: Vec<(i32, &str)> = (0..40).map(|_| line(&mut rng)).collect();
        let mut new = old.clone();
        for _ in 0..1 + rng.below(6) {
            let at = rng.below(new.len());
            let size = 1 + rng.below(8);
            let end = (at + size).min(new.len());
            match rng.below(4) {
                0 => drop(new.splice(
                    at..at,
                    (0..size).map(|_| line(&mut rng)).collect::<Vec<_>>(),
                )),
                1 if new.len() > 20 => drop(new.drain(at..end)),
                2 => {
                    let changed = line(&mut rng);
                    if changed.1 != new[at].1 {
                        new[at] = changed;
                    }
                }
                _ => {
                    let copy = new[at..end].to_vec();
                    let to = rng.below(new.len());
                    new.splice(to..to, copy);
                }
            }
        }
        let start = rng.below(old.len());
        let end = (start + 1 + rng.below(6)).min(old.len());
        let hash = |v: &[(i32, &str)]| -> Vec<u64> {
            let one = |l: &(i32, &str)| xxhash_rust::xxh3::xxh3_64(l.1.as_bytes());
            v.iter().map(one).collect()
        };
        let solid = |i: usize| old[i].1.contains(char::is_alphanumeric);
        let is_intact = new.windows(end - start).any(|w| *w == old[start..end]);
        intact += usize::from(is_intact);
        let kept = aligned(&hash(&old), start, end, &hash(&new));
        let found_at = relocate(&hash(&old), start, end, &hash(&new), solid).ok();
        if let Some(at) = found_at.filter(|at| kept == Some(*at)) {
            wrong[round % 2] += usize::from(new[at..at + end - start] != old[start..end]);
            found += 1;
        }
    }
    println!("relocated {found} of {intact} intact targets, wrong {wrong:?}");
    assert_eq!(wrong[1], 0);
    assert!(wrong[0] * 100 < found && found > 10_000);
}
