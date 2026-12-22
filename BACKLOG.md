# Backlog

This file records the planned work for `anchor-mcp`, and the completed work that is not in a release.
Section 3 of [`docs/PROTOCOLS.md`](docs/PROTOCOLS.md) gives the rules for this file.

**Next ID:** `BL-069`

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

### BL-068: Add Ruby symbols

- **ID:** BL-068
- **Title:** Add Ruby symbols
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `FEAT`
- **Goal:** Use symbols and the syntax check in Ruby, because line anchors alone need more reads and do not find broken code.
- **Scope:**
  - `src/lang.rs`, `src/edit.rs`, `Cargo.toml`, the tests, and the documents. The tools and their parameters do not change.
- **Acceptance Criteria:**
  - When a file is Ruby, the outline shows its modules, classes, methods, and constants.
  - When an edit uses `replace_body` on a method with `end`, the head and the `end` stay.
  - When a symbol has a heredoc, an edit of the symbol includes the heredoc text.
  - When an edit breaks the syntax of a Ruby file, the server rejects it.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `tests/ruby.rs` has a test for each criterion. A manual check made 3247 random edits in the standard library of Ruby 3.2 and in gems. The parser of Ruby found no broken file and no wrong method. Limits: methods in an `if` or in a different method, `attr_accessor`, `scope`, and RSpec blocks are not symbols. The outline did not show 80 of 3399 methods in a part of the standard library. The grammar reported a false syntax error in 1 gem file.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-035: Validate edited documents before committing them

- **ID:** BL-035
- **Title:** Validate edited documents before committing them
- **Status:** `DONE`
- **Priority:** `P0`
- **Type:** `BUG`
- **Goal:** Keep every successful edit readable by Anchor.
- **Scope:**
  - `src/store.rs` in `read` and `replace`, `src/ops.rs`, `tests/edit.rs`.
- **Reproduction:**
  1. Read `a\n` from a text file. Replace the first line using JSON `"text":"a\u0000b"` and the current version.
  2. Read the file or restore the saved version. Anchor reports a binary file after accepting the write.
  3. Review the same write path for the 10 MiB input limit. Test a fixture just below the limit with an insertion that crosses it.
- **Acceptance Criteria:**
  - When a result contains a NUL byte or exceeds the byte limit including BOM and line endings, preview and commit reject it. Disk contents and the current version remain unchanged.
  - When a valid result reaches exactly the limit, the next read succeeds. Tests cover a failing edit in a batch and a subsequent valid edit.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `a_result_that_anchor_cannot_read_is_not_written` tests a NUL byte, the limit with a byte order mark and `\r\n`, a result of exactly 10 MiB, dry runs, and an edit after the errors.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-053: Preserve generic type identity during symbol relocation

- **ID:** BL-053
- **Title:** Preserve generic type identity during symbol relocation
- **Status:** `DONE`
- **Priority:** `P0`
- **Type:** `BUG`
- **Goal:** Keep a stale Rust method edit in its original implementation even if a different type has an identical method.
- **Scope:**
  - `src/lang.rs` in `rust`, `src/edit.rs` in `symbol` and `same_place`, `tests/audit.rs`. Related to BL-026.
- **Reproduction:**
  1. Write `struct S<T>(T);\nimpl S<u8> {\n    fn value(&self) -> u32 { 1 }\n}\n` to `generic.rs`. Read `generic.rs::S::value` and save the version and checksum.
  2. Change the return value to 2 externally. Append a copy of the original implementation with `S<u16>` as its type and 1 as the return value.
  3. Verify `S::value` with the old version. Anchor reports `ok`. Use that version to run `replace_body` with `3`. Anchor edits the method on `S<u16>`.
- **Acceptance Criteria:**
  - When the original specialization changes, verify and edit reject the stale method with or without a checksum. Both implementations remain unchanged.
  - When the original method moves intact, its full identity still resolves. Tests distinguish type arguments, trait implementations and enclosing modules.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `a_method_does_not_move_to_a_different_implementation` tests type arguments, traits, `#[cfg]` blocks, and modules, with a symbol, a checksum, a line, and no version. `an_exact_name_selects_one_implementation` tests the new full names. Difference: the full name of a generic method is now `impl S<u8>::value`. Limit: if two `#[cfg]` blocks exchange their code, the edit follows the code.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-054: Restrict substitute to the selected declarator

- **ID:** BL-054
- **Title:** Restrict substitute to the selected declarator
- **Status:** `DONE`
- **Priority:** `P0`
- **Type:** `BUG`
- **Goal:** Prevent a substitution on one symbol from changing a sibling in the same declaration.
- **Scope:**
  - `src/lang.rs` in `script` and `go`, `src/edit.rs` in `substitute`, `tests/audit.rs`. Related to BL-028.
- **Reproduction:**
  1. Create `b.ts` with `export const a = old(), b = old();\n` and `c.go` with `package p\nvar a, b = old(), old()\n`.
  2. Read each file. In each one apply `{"op":"substitute","at":"a","find":"old","text":"next"}` with its current version. Both calls to `old()` change.
- **Acceptance Criteria:**
  - When the AST identifies the exact span belonging to a, only that span changes. If ownership is ambiguous, reject the whole batch without writing.
  - When a match belongs only to b, a substitution scoped to a reports no match or ambiguity. Test JavaScript, TypeScript and Go, including matches on separate lines.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `substitute_keeps_the_other_names_of_a_declaration` tests TypeScript, JavaScript, and Go, on one line and on more lines, and rejected batches. Python `a = b = x` is rejected too. Limit: a Go group `var ( ... )` has no symbols, as before.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-055: Recover partial rename failures and report actual disk state

- **ID:** BL-055
- **Title:** Recover partial rename failures and report actual disk state
- **Status:** `DONE`
- **Priority:** `P0`
- **Type:** `BUG`
- **Goal:** Make the result describe the state of both the failed move and all earlier operations in the batch.
- **Scope:**
  - `src/batch.rs` in `write`, `write_all` and `undo`, `src/store.rs`, `tests/files.rs`. Related to BL-035.
- **Reproduction:**
  1. Create `a.txt` with `important\n`, leave `after.txt` absent and read the version.
  2. Send one file entry with `rename_to: "after.txt"` and `edits: [{"op":"insert_after","at":"0","text":"oops\u0000"}]`.
  3. Inspect both paths. Anchor reports `REJECTED: nothing written`, but the original now begins with `oops`, a NUL and a newline. The destination is absent.
- **Acceptance Criteria:**
  - When validation fails, neither source nor destination changes. A test also forces the move to fail after a valid replacement so that input validation alone cannot mask the rollback defect.
  - When a move fails after writing, rollback restores that entry and all prior entries. When recovery itself fails, the response identifies the affected paths and never claims that nothing changed.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `a_failed_move_gives_the_old_text_back` forces a move to fail after a good replacement. The unit test `a_failed_undo_names_the_files` forces the undo to fail.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-056: Prevent incomplete deltas from granting a current version

- **ID:** BL-056
- **Title:** Prevent incomplete deltas from granting a current version
- **Status:** `DONE`
- **Priority:** `P0`
- **Type:** `BUG`
- **Goal:** Keep an agent from overwriting changes omitted from a delta response.
- **Scope:**
  - `src/ops.rs` in `delta` and `proof`, `src/render.rs`, `tests/unseen.rs`, `docs/DESIGN.md`. Related to BL-030, BL-042 and BL-043.
- **Reproduction:**
  1. Read `again.rs` containing `fn first() {}\nfn second() { old(); }\n`. Externally replace `old();` with twelve consecutive `other_agent();` calls on that line.
  2. Replace the body of `first` with `new();` using the original version. Check that editing `second` with the returned version fails.
  3. Call `anchor_read` on `again.rs` with `since` set to the returned version and `budget: 30`. The response omits the changed line but gives the current version.
  4. Use that version to replace the body of `second`. The edit succeeds and removes the unseen calls.
- **Acceptance Criteria:**
  - When the budget omits any changed row or clipping hides part of it, the response marks the delta incomplete. It provides a way to continue without authorizing unseen changes.
  - When the caller retries from an incomplete response, the unseen target remains protected. After a complete refresh the same edit succeeds. Test empty, partial, clipped and complete output.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `an_incomplete_delta_does_not_give_the_current_version` tests an empty, a small, a cut, and a complete output. Difference: an incomplete answer shows no changed lines, because their anchors belong to the new version.
- **Completed:** 2026-12-22
- **Version:** Unreleased

## Archive Index

| Version | Date | Items | IDs | File |
| --- | --- | --- | --- | --- |
| 0.3.0 | 2026-12-22 | 4 | BL-030, BL-034, BL-051 to BL-052 | [`docs/backlog/v0.3.md`](docs/backlog/v0.3.md) |
| 0.2.0 | 2026-12-22 | 7 | BL-016, BL-025 to BL-028, BL-049 to BL-050 | [`docs/backlog/v0.2.md`](docs/backlog/v0.2.md) |
| 0.1.0 | 2026-12-22 | 18 | BL-001 to BL-011, BL-015, BL-018 to BL-023 | [`docs/backlog/v0.1.md`](docs/backlog/v0.1.md) |
