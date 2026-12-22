# Backlog

This file records the planned work for `anchor-mcp`, and the completed work that is not in a release.
Section 3 of [`docs/PROTOCOLS.md`](docs/PROTOCOLS.md) gives the rules for this file.

**Next ID:** `BL-072`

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
- **Goal:** Use symbols in Java, C, C++, C#, and others.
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

### BL-042: Apply the output budget consistently

- **ID:** BL-042
- **Title:** Apply the output budget consistently
- **Status:** `DONE`
- **Priority:** `P2`
- **Type:** `BUG`
- **Goal:** Make the size estimate predictable and keep continuation information usable.
- **Scope:**
  - `src/render.rs` in `Out`, `src/ops.rs`, `src/edit.rs` in `nearby`, `src/review.rs`, tool descriptions.
- **Reproduction:**
  1. Request many valid and missing paths with a small budget. Compare the response byte count with three times the requested token count. Inspect omissions and errors added after rendering.
  2. Preview a large batch and reject a stale anchor on a long line. Check how much context each response returns and whether any size policy applies.
- **Acceptance Criteria:**
  - When a caller sets a budget, headers, errors, omitted targets and continuation text share the documented estimate. Tiny budgets have defined behavior and never imply an incomplete answer is complete.
  - When a preview or rejection is large, a documented bound limits its output and preserves enough information to retry. Tests include Unicode, long paths and more than 20 omitted targets.
  - When documentation describes three bytes per token, it identifies this as an estimate and explains how to continue.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `tests/budget.rs`: `each_answer_obeys_its_budget` tests read, outline, map, search, and diff with 12 budgets, long Unicode paths, 40 files, and 30 errors. `the_omitted_targets_lead_to_the_full_text` follows the omitted targets to the end. `previews_and_rejections_have_a_limit` tests `anchor_edit`. Limits: the report of a successful edit and `anchor_verify` have no limit. Their size depends on the request.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-063: Reject conflicting file and directory plans during dry run

- **ID:** BL-063
- **Title:** Reject conflicting file and directory plans during dry run
- **Status:** `DONE`
- **Priority:** `P2`
- **Type:** `BUG`
- **Goal:** Detect impossible path combinations before starting a batch.
- **Scope:**
  - `src/batch.rs` in `edit` and `source`, `tests/files.rs`.
- **Reproduction:**
  1. Start with no `dir`. Preview `{"files":[{"path":"dir","create":"1"},{"path":"dir/sub","create":"2"}],"dry_run":true}`.
  2. Repeat with `dry_run` false. Preview describes two successful creations but commit fails because `dir` cannot be both a file and a directory.
- **Acceptance Criteria:**
  - When one planned file must also be a directory, preview and commit reject both entry orders before the first write and identify both paths. Include rename destinations.
  - When two files share a new parent directory, preview succeeds without writing and commit creates both files.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `a_new_file_cannot_be_a_directory_too` tests both sequences, deeper paths, renames, dry runs, and new files in one new directory. Limit: names that differ only in the case are found during the write, and the call is undone.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-064: Preserve newline semantics in adjacent batch edits

- **ID:** BL-064
- **Title:** Preserve newline semantics in adjacent batch edits
- **Status:** `DONE`
- **Priority:** `P2`
- **Type:** `BUG`
- **Goal:** Avoid a spurious blank line when replacing the last line with two adjacent operations.
- **Scope:**
  - `src/edit.rs` in `change` and `apply`, `src/batch.rs` in `places`, `tests/edit.rs`.
- **Reproduction:**
  1. Write `one\ntwo` without a final newline. Read line 2 and submit `delete` followed by `insert_after` with text `three` at the same anchor in one batch.
  2. Inspect the bytes. The result is `one\n\nthree`. Repeat with `one\ntwo\n` and observe `one\nthree\n`.
- **Acceptance Criteria:**
  - When the input lacks a final newline, the first case yields exactly `one\nthree`. A terminated input keeps its final newline. Cover LF and CRLF.
  - When the batch succeeds, preview and committed content agree and the returned insertion anchor selects only the inserted text.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `edits_at_a_last_line_without_a_line_end` tests 11 combinations with LF and CRLF, the preview, and the anchor of the inserted text.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-065: Report whitespace-only external changes after rebase

- **ID:** BL-065
- **Title:** Report whitespace-only external changes after rebase
- **Status:** `DONE`
- **Priority:** `P2`
- **Type:** `BUG`
- **Goal:** Tell callers when the returned version differs from the file even if external changes contain only whitespace.
- **Scope:**
  - `src/batch.rs` in `unseen`, `src/ops.rs` in `delta`, `tests/unseen.rs`.
- **Reproduction:**
  1. Read `file.js` containing `function one(){\n  foo();\n}\nfunction two(){\n  bar();\n}\n`. Append one extra newline externally.
  2. Replace the body of `one` with `z();` using the old version. The response gives a virtual version without the usual change notice.
  3. Preview a rename with the returned version. Anchor rejects it because the version differs from the disk.
- **Acceptance Criteria:**
  - When only blank lines or line endings differ, the response signals the external change and explains how to refresh. A complete delta identifies or describes the difference.
  - When the caller refreshes successfully, the returned disk version works for the rename. Ordinary edits without external changes produce no warning.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `a_change_of_spaces_only_is_reported` tests empty lines, CRLF, a missing last line end, and a byte order mark, and a rename after the refresh.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-066: Return textual changes for newly created files

- **ID:** BL-066
- **Title:** Return textual changes for newly created files
- **Status:** `DONE`
- **Priority:** `P2`
- **Type:** `BUG`
- **Goal:** Let users inspect added content from the text diff.
- **Scope:**
  - `src/review.rs` in `diff_file`, `src/render.rs`, `tests/tools.rs`.
- **Reproduction:**
  1. Create a temporary Git repository with a committed baseline. Add untracked `extra.txt` containing `visible new text\n`.
  2. Run `anchor diff --text extra.txt`. The result gives a line count and a new-file label without the added line. Repeat for a new source file.
- **Acceptance Criteria:**
  - When text mode compares a new file against the base, it shows added rows with current anchors. Explicit and automatic file selection agree for tracked additions and untracked files.
  - When the new file is empty, the output still identifies its creation. Large additions obey the output budget. Symbol mode retains its summary.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `a_new_file_shows_its_text` tests untracked, added, empty, and large files, with and without `paths`.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-067: Keep failed transaction snapshots out of committed history

- **ID:** BL-067
- **Title:** Keep failed transaction snapshots out of committed history
- **Status:** `DONE`
- **Priority:** `P2`
- **Type:** `BUG`
- **Goal:** Prevent a rolled-back intermediate file from becoming a valid restore target.
- **Scope:**
  - `src/store.rs` in `remember`, `create`, `remove` and `replace`, `src/batch.rs` in `write_all`, `tests/files.rs`.
- **Reproduction:**
  1. Read `sample.txt` containing `candidate\n` and save its content version V. Start with no `transient.txt` or `dir`.
  2. In one call create `transient.txt` with the same bytes, create the file `dir` and then create `dir/sub`. The last write fails. Confirm that rollback removed `transient.txt`.
  3. In the same MCP session send `{"files":[{"path":"transient.txt","restore":"<V>"}]}` with V from step 1. Anchor recreates the file from the failed transaction.
- **Acceptance Criteria:**
  - When rollback succeeds, a version unique to an intermediate state cannot be restored or used as a committed snapshot for that path. Prior valid snapshots remain available.
  - When preflight rejects the original fixture after BL-063, a test still forces a later write failure after an earlier create or replacement. Successful batches continue to publish restorable snapshots.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `a_failed_call_leaves_no_version_to_restore` forces the last write to fail after a create and an edit.
- **Completed:** 2026-12-22
- **Version:** Unreleased

## Archive Index

| Version | Date | Items | IDs | File |
| --- | --- | --- | --- | --- |
| 0.5.0 | 2026-12-22 | 14 | BL-029, BL-031 to BL-033, BL-041, BL-043, BL-057 to BL-062, BL-070 to BL-071 | [`docs/backlog/v0.5.md`](docs/backlog/v0.5.md) |
| 0.4.0 | 2026-12-22 | 7 | BL-035, BL-053 to BL-056, BL-068 to BL-069 | [`docs/backlog/v0.4.md`](docs/backlog/v0.4.md) |
| 0.3.0 | 2026-12-22 | 4 | BL-030, BL-034, BL-051 to BL-052 | [`docs/backlog/v0.3.md`](docs/backlog/v0.3.md) |
| 0.2.0 | 2026-12-22 | 7 | BL-016, BL-025 to BL-028, BL-049 to BL-050 | [`docs/backlog/v0.2.md`](docs/backlog/v0.2.md) |
| 0.1.0 | 2026-12-22 | 18 | BL-001 to BL-011, BL-015, BL-018 to BL-023 | [`docs/backlog/v0.1.md`](docs/backlog/v0.1.md) |
