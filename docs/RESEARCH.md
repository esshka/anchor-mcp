# Research: Hashline and TrueLine

Date: 2026-12-22. Source: Hashline 0.10.0 (`fae5fca`) and TrueLine 2.13.1 (`fc94560`).
The code was read, not copied.

## 1. What each project does

| Subject | Hashline | TrueLine |
| --- | --- | --- |
| Language | Rust | TypeScript |
| Line form | `42:a3f9\|text`, 4 hex digits | `ab.42<TAB>text`, 2 letters |
| Proof for an edit | Line hash, plus a file hash in the header | Checksum of the range that was read |
| Block edits | Counts braces or indentation. No AST. | None |
| Structure | None | `tree-sitter` outline and semantic diff |
| Moved lines | The MCP server rejects them. The library `Editor` has a 3-way merge. | Rejects. Tells the agent to read again. |
| Write | Direct by default. Atomic with `--safe`. | Atomic rename with an mtime check |
| MCP tools | 8 | 6 |

## 2. Corrections to the first plan

1. The plan says that no project recovers moved anchors. The Hashline library has code for it (`recovery.rs`, `merge.rs`), but its MCP server rejected a line that moved by 2 lines in a test.
   A comment in that code records that the merge can have no conflicts and be wrong, because it accepts ambiguity.
   `anchor-mcp` rejects ambiguity.
2. The plan uses 2-character line hashes as the proof for a line edit. Hashline changed from 2 to 4 characters.
   A 2-character tag accepts a changed line about one time in 676.
   `anchor-mcp` keeps the short tag, because it is cheap, and adds a 32-bit proof for each edit.
3. The plan accepts a line that still matches at its old position. This is not safe.
   After a shift, a different `}` can be at the same line number. `anchor-mcp` compares the context too.
4. The plan makes one "previous read" for each file the base of a delta. Subagents share one server.
   Then agent A gets the delta of agent B. In `anchor-mcp` the caller names the base version.
5. A Hashline range `SWAP a:hash..b` checks the hash of the first line only.
   If a line inside the range changed, the edit is still accepted. `anchor-mcp` checks the full range.

## 3. What was taken

- From Hashline: `line:tag|text`, file version in the header, block operations, dry run.
- From TrueLine: single-token letter tags, range checksums, outline, semantic diff, path containment.

## 4. What was left out, and why

| Part of the plan | Decision |
| --- | --- |
| 9 crates | One crate. No part has a second user. |
| `ropey` | A file is at most 10 MB, and one edit call writes each file one time. A `String` is sufficient. |
| `moka`, `notify` | The cache key is the content hash. An entry cannot be stale, so there is nothing to watch. |
| `blake3` | The hash detects accidents, not attacks. `xxh3` is sufficient. |
| `gix` | The Git CLI does the few commands that are necessary. |
| Daemon | The MCP server is already a long process with a warm cache. `BL-012` keeps the idea. |
| Formatter | It changes lines that the agent did not send. `BL-013` keeps the idea. |
