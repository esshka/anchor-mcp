# Backlog

This file records the planned work for `anchor-mcp`, and the completed work that is not in a release.
Section 3 of [`docs/PROTOCOLS.md`](docs/PROTOCOLS.md) gives the rules for this file.

**Next ID:** `BL-052`

## Active Items

| ID | Title | Status | Priority | Type |
| --- | --- | --- | --- | --- |
| BL-012 | Run a shared daemon | `IDEA` | `P3` | `FEAT` |
| BL-013 | Run a formatter after an edit | `IDEA` | `P3` | `FEAT` |
| BL-014 | Add more languages | `IDEA` | `P2` | `FEAT` |
| BL-017 | Keep snapshots on the disk | `IDEA` | `P3` | `FEAT` |
| BL-024 | Use fewer calls and tokens in Codex | `IN_PROGRESS` | `P1` | `PERF` |

## Item Details

### BL-012: Run a shared daemon

- **ID:** BL-012
- **Title:** Run a shared daemon
- **Status:** `IDEA`
- **Priority:** `P3`
- **Type:** `FEAT`
- **Goal:** Share one cache between CLI calls.
- **Scope:**
  - A new module. The MCP server does not change.
- **Acceptance Criteria:**
  - When a daemon runs, CLI calls use its snapshots.

### BL-013: Run a formatter after an edit

- **ID:** BL-013
- **Title:** Run a formatter after an edit
- **Status:** `IDEA`
- **Priority:** `P3`
- **Type:** `FEAT`
- **Goal:** Keep the code style without a second call.
- **Scope:**
  - `src/edit.rs`.
- **Acceptance Criteria:**
  - When a formatter is configured, the output shows the lines that it changed.

### BL-014: Add more languages

- **ID:** BL-014
- **Title:** Add more languages
- **Status:** `IDEA`
- **Priority:** `P2`
- **Type:** `FEAT`
- **Goal:** Use symbols in Java, C, C++, C#, Ruby, and others.
- **Scope:**
  - `src/lang.rs`.
- **Acceptance Criteria:**
  - When a file has a new language, the outline and the syntax check work.

### BL-017: Keep snapshots on the disk

- **ID:** BL-017
- **Title:** Keep snapshots on the disk
- **Status:** `IDEA`
- **Priority:** `P3`
- **Type:** `FEAT`
- **Goal:** Relocate line anchors after a restart and in the CLI.
- **Scope:**
  - `src/store.rs`.
- **Acceptance Criteria:**
  - When the server restarts, an old version is still known.

### BL-024: Use fewer calls and tokens in Codex

- **ID:** BL-024
- **Title:** Use fewer calls and tokens in Codex
- **Status:** `IN_PROGRESS`
- **Priority:** `P1`
- **Type:** `PERF`
- **Goal:** Anchor makes Codex slower and uses more tokens (`bench/RESULTS.md` section 6). It must not cost more than the built-in tools.
- **Scope:**
  - `integrations/`, `plugin/`, `src/`. Possible work: edits of many files in one call, and shorter instructions.
- **Acceptance Criteria:**
  - When `bench/live.py` runs in Codex, the tokens and the time with Anchor are not higher than with the built-in tools.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** After `BL-049`, the output tokens (-10%) and the time (-5%) obey the criterion. The new input tokens (+9%) and the cached input tokens (+17%) do not. `bench/RESULTS.md` section 7.

## Completed (Unreleased)

### BL-030: Preserve unseen changes after a successful rebase

- **ID:** BL-030
- **Title:** Preserve unseen changes after a successful rebase
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `BUG`
- **Goal:** Keep a new file version from authorizing an edit based on stale knowledge of another symbol.
- **Scope:**
  - `src/ops.rs`, `src/mcp.rs`, `integrations/instructions.md`, `plugin/`, `tests/rebase.rs`.
- **Reproduction:**
  1. Read `fn first() {}\nfn second() { old(); }\n` in a Rust file. Change `old()` to `other_agent()` externally.
  2. Use the original version to replace the body of `first` with `hello();`. Save the returned version.
  3. Follow the agent instructions and immediately replace the body of `second` with `world();` using that version. Anchor overwrites the unseen change.
- **Acceptance Criteria:**
  - When an edit rebases over external work, the response identifies the intervening change and tells the caller how to refresh affected targets.
  - When the caller follows the documented workflow, a stale follow-up cannot silently replace unseen external work. Test a stale retry, a refreshed retry and two consecutive edits without external changes.
  - When MCP and plugin instructions describe version reuse, they distinguish a clean edit from a rebase.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** The audit steps failed on the old code and pass now. After a rebase, the returned version is a snapshot of what the caller saw plus its edits, so a stale edit is rejected without help from the caller. Tests: `tests/unseen.rs`. Limit: a read of a part of a file gives the version of the full file (`docs/DESIGN.md` section 9).
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-034: Apply workspace access checks to automatic Git diffs

- **ID:** BL-034
- **Title:** Apply workspace access checks to automatic Git diffs
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `SECURITY`
- **Goal:** Keep access decisions consistent for explicit and Git-discovered paths.
- **Scope:**
  - `src/review.rs` in `diff` and `diff_file`, `src/store.rs`, `tests/deny.rs`.
- **Reproduction:**
  1. Review the automatic and explicit branches of `diff` side by side. Trace existing paths through `Workspace::open` and `Workspace::load`.
  2. The automatic branch checks the Git path lexically. Compare its checks with canonical root and deny checks in the explicit branch. This was a static finding. BL-015 added deny filtering after the audit.
- **Acceptance Criteria:**
  - When temporary fixtures cover allowed, denied and out-of-root destinations, explicit and automatic diffs enforce the same policy before reading existing files. Include symbolic links and both text and symbol output.
  - When a tracked file or its parent has been removed, the diff can still report an allowed deletion without reading a disallowed destination.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** The finding is confirmed: an automatic diff followed links to files outside the roots and to denied files. Test: `an_automatic_diff_does_not_follow_links`.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-051: Create, rename, and remove files

- **ID:** BL-051
- **Title:** Create, rename, and remove files
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `FEAT`
- **Goal:** Let an agent do a full refactor in one safe call, with new modules and moved files.
- **Scope:**
  - `src/batch.rs`, `src/store.rs`, `plugin/`, `integrations/`, `README.md`, `docs/`. The number of tools does not change.
- **Acceptance Criteria:**
  - When a new path exists, the server does not replace the file.
  - When a file changed after the read, the server does not rename or remove it.
  - When one change of a call fails, all files are as before.
  - When a new path is outside the roots or has a deny rule, the server rejects it.
- **Approval:** The user asked for this item on 2026-12-22.
- **Result:** Tests: all of `tests/files.rs`. One session in Claude Code and one in Codex moved code to a new file and renamed a file in one call, and the hidden test passed. Limit: empty directories can stay after an error during the writes.
- **Completed:** 2026-12-22
- **Version:** Unreleased

## Archive Index

| Version | Date | Items | IDs | File |
| --- | --- | --- | --- | --- |
| 0.2.0 | 2026-12-22 | 7 | BL-016, BL-025 to BL-028, BL-049 to BL-050 | [`docs/backlog/v0.2.md`](docs/backlog/v0.2.md) |
| 0.1.0 | 2026-12-22 | 18 | BL-001 to BL-011, BL-015, BL-018 to BL-023 | [`docs/backlog/v0.1.md`](docs/backlog/v0.1.md) |
