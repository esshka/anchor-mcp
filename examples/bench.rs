//! Latency and relocation rates. Run: `cargo run --release --example bench`
use std::fs;
use std::time::Instant;

use anchor_mcp::doc::Doc;
use anchor_mcp::locate::relocate;
use anchor_mcp::ops::{self, EditParams, ReadParams};
use anchor_mcp::store::Workspace;

fn p95(mut run: impl FnMut(usize)) -> f64 {
    let mut times: Vec<f64> = (0..300)
        .map(|i| {
            let start = Instant::now();
            run(i);
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[times.len() * 95 / 100]
}

fn main() -> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let ws = Workspace::new(dir.path(), &[])?;
    let path = dir.path().join("big.rs");
    let source = include_str!("../src/lang.rs");
    let big = source.repeat(100 * 1024 / source.len() + 1);
    let big = &big[..big[..100 * 1024].rfind("\n}\n").unwrap_or(0) + 3];
    fs::write(&path, format!("fn target() -> u32 {{\n    0\n}}\n{big}"))
        .map_err(|e| e.to_string())?;

    let read = |target: &str| {
        let targets = vec![target.to_string()];
        ops::read(
            &ws,
            &ReadParams {
                targets,
                ..Default::default()
            },
        )
    };
    read("big.rs::target")?;
    println!("file: {} KB", big.len() / 1024);
    println!(
        "read symbol, warm, p95: {:.2} ms",
        p95(|_| drop(read("big.rs::target")))
    );
    println!(
        "read 100 lines, warm, p95: {:.2} ms",
        p95(|_| drop(read("big.rs:500-600")))
    );

    let mut version = read("big.rs:1")?
        .split_once(" @")
        .map(|(_, v)| v[..8].to_string())
        .unwrap_or_default();
    let edit = |version: &str, i: usize| -> Result<String, String> {
        let json = format!(
            r#"{{"files":[{{"path":"big.rs","version":"{version}","edits":[{{"op":"replace_body","at":"target","text":"{i}"}}]}}]}}"#
        );
        let p: EditParams = serde_json::from_str(&json).map_err(|e| e.to_string())?;
        let out = ops::edit(&ws, &p)?;
        Ok(out
            .split_once(" @")
            .map(|(_, v)| v[..8].to_string())
            .unwrap_or_default())
    };
    let mut failed = None;
    let time = p95(|i| match edit(&version, i + 1) {
        Ok(v) => version = v,
        Err(e) => failed = Some(e),
    });
    if let Some(e) = failed {
        return Err(e);
    }
    println!("edit with syntax check, p95: {time:.2} ms");
    let doc = Doc::new(fs::read_to_string(&path).map_err(|e| e.to_string())?, &path);
    println!(
        "full parse, p95: {:.2} ms",
        p95(|_| {
            Doc::new(doc.raw(), &path).parsed();
        })
    );

    // Each line of the source is a target. A different agent changes the file at two other places.
    let lines: Vec<&str> = source.lines().collect();
    let old = Doc::new(source.to_string(), &path);
    let (mut total, mut good, mut wrong) = (0, 0, 0);
    for size in [1, 3, 10] {
        for target in 0..lines.len() - size {
            for (at, remove) in [(target / 2, 0), (target / 3, 2), (target + size + 4, 1)] {
                let free = at + remove + 2 <= target || at >= target + size + 2;
                if !free || at + remove > lines.len() {
                    continue;
                }
                let mut ids: Vec<(usize, &str)> = lines.iter().copied().enumerate().collect();
                let added = (0..7).map(|i| (usize::MAX, lines[(at * 7 + i * 13) % lines.len()]));
                ids.splice(at..at + remove, added);
                let text: String = ids.iter().map(|(_, l)| format!("{l}\n")).collect();
                let new = Doc::new(text, &path);
                let solid = |i: usize| old.line(i).contains(char::is_alphanumeric);
                total += 1;
                if let Ok(p) = relocate(&old.hashes(), target, target + size, &new.hashes(), solid)
                {
                    let right = ids[p].0 == target && ids[p + size - 1].0 == target + size - 1;
                    good += usize::from(right);
                    wrong += usize::from(!right);
                }
            }
        }
    }
    println!(
        "relocated: {good} of {total} ({:.1}%), wrong: {wrong}",
        100.0 * good as f64 / total as f64
    );
    Ok(())
}
