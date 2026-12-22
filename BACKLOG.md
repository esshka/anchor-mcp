# Backlog

This file records the planned work for `anchor-mcp`, and the completed work that is not in a release.
Section 3 of [`docs/PROTOCOLS.md`](docs/PROTOCOLS.md) gives the rules for this file.

**Next ID:** `BL-075`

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

### BL-074: Keep a line in its `#if` branch in Swift

- **ID:** BL-074
- **Title:** Keep a line in its `#if` branch in Swift
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `BUG`
- **Goal:** Do not move an edit from `#if DEBUG` to `#else` after a different agent changed the file.
- **Scope:**
  - `src/flow.rs`, `tests/flow.rs`, and `docs/DESIGN.md`.
- **Acceptance Criteria:**
  - When a line is now in a different branch of `#if`, `#elseif`, or `#else`, or out of the block, the edit is rejected.
  - When the condition of the `#if` changed, the edit is rejected.
  - When the line moved in the same branch, the edit still finds it.
- **Approval:** The maintainer approved this item on 2026-12-22.
- **Result:** Four new cases and one new condition in `tests/flow.rs` test the criteria. The Swift grammar puts a directive next to its code, not around it, so `src/flow.rs` now reads the directives before the line.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-073: Add Dart, Swift, and Kotlin symbols

- **ID:** BL-073
- **Title:** Add Dart, Swift, and Kotlin symbols
- **Status:** `DONE`
- **Priority:** `P2`
- **Type:** `FEAT`
- **Goal:** Use symbols and the syntax check in mobile applications.
- **Scope:**
  - `src/mobile.rs`, `src/lang.rs`, `src/flow.rs`, `src/tokens.rs`, `Cargo.toml`, the tests, and the documents. The tools and their parameters do not change.
- **Acceptance Criteria:**
  - When a file is Dart, Swift, or Kotlin, the outline shows the declarations and their members.
  - When an edit uses `replace_body` on a function or on a Swift computed property, the signature does not change.
  - When an edit adds a syntax error, the server rejects it.
  - When a line is now in a different branch of `if`, `switch`, `when`, or `try`, the edit is rejected.
  - When a declaration has more than one name, an edit of the first name does not change the others.
- **Approval:** The maintainer invited this change on 2026-12-22.
- **Result:** `tests/mobile.rs` and the new cases in `tests/flow.rs` have a test for each criterion. A manual check read private applications: a false syntax error in 0 of 3580 Dart files, 5 of 762 Swift files, and 1 of 822 Kotlin files. It also made 2621 `replace_body` edits with the same body in 636 files: no code changed, and 2 edits in one Swift file were rejected because of a false syntax error. `src/flow.rs` now reads the nodes between two blocks, because the grammars of Swift and Dart have no name for the `else` and the `on E` parts. `tree-sitter-kotlin` comes from a fixed Git commit, because its release 0.3.8 needs `tree-sitter` before 0.23. `tree-sitter-kotlin-ng` 1.1.0 had a false syntax error in 39 of the 822 files. Limits: enum cases, SwiftUI `#Preview` blocks, and Kotlin constructor parameters are not symbols. `replace_body` does not work for Kotlin `init` blocks, accessors, and secondary constructors. A Swift property with the name `open` can give a false syntax error.
- **Completed:** 2026-12-22
- **Version:** Unreleased

## Archive Index

| Version | Date | Items | IDs | File |
| --- | --- | --- | --- | --- |
| 0.5.1 | 2026-12-22 | 7 | BL-042, BL-063 to BL-067, BL-072 | [`docs/backlog/v0.5.1.md`](docs/backlog/v0.5.1.md) |
| 0.5.0 | 2026-12-22 | 14 | BL-029, BL-031 to BL-033, BL-041, BL-043, BL-057 to BL-062, BL-070 to BL-071 | [`docs/backlog/v0.5.md`](docs/backlog/v0.5.md) |
| 0.4.0 | 2026-12-22 | 7 | BL-035, BL-053 to BL-056, BL-068 to BL-069 | [`docs/backlog/v0.4.md`](docs/backlog/v0.4.md) |
| 0.3.0 | 2026-12-22 | 4 | BL-030, BL-034, BL-051 to BL-052 | [`docs/backlog/v0.3.md`](docs/backlog/v0.3.md) |
| 0.2.0 | 2026-12-22 | 7 | BL-016, BL-025 to BL-028, BL-049 to BL-050 | [`docs/backlog/v0.2.md`](docs/backlog/v0.2.md) |
| 0.1.0 | 2026-12-22 | 18 | BL-001 to BL-011, BL-015, BL-018 to BL-023 | [`docs/backlog/v0.1.md`](docs/backlog/v0.1.md) |
