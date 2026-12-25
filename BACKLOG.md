# Backlog

This file records the planned work for `anchor-mcp`, and the completed work that is not in a release.
Section 3 of [`docs/PROTOCOLS.md`](docs/PROTOCOLS.md) gives the rules for this file.

**Next ID:** `BL-078`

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
- **Goal:** Use symbols in Java, C, C#, and others.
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

### BL-077: Add C++ symbols

- **ID:** BL-077
- **Title:** Add C++ symbols
- **Status:** `DONE`
- **Priority:** `P2`
- **Type:** `FEAT`
- **Goal:** Use symbols and the syntax check in C++, because line anchors alone need more reads and do not find broken code.
- **Scope:**
  - `src/cpp.rs`, `src/lang.rs`, `src/syntax.rs`, `src/flow.rs`, `Cargo.toml`, the tests, and the documents. The tools and their parameters do not change.
- **Acceptance Criteria:**
  - When a file is C++, the outline shows its types, functions, variables, aliases, and macros with their scope.
  - When an edit deletes a type, its `;` goes too.
  - When an edit adds `= {}` as a default value, the server accepts it. When an edit breaks the brackets, the server rejects it.
  - When a line moves to a different branch of an `#ifdef`, its anchor is stale.
- **Approval:** The user approved this item on 2026-12-25.
- **Result:** `tests/cpp.rs` and `tests/flow.rs` have a test for each criterion. A manual check compared 192 files of a C++20 game with `clangd`: 3622 of its 3625 functions and types have the same name and the same last line. The other 3 are next to a macro that contains a function head. Limits: the grammar has false errors for some correct code, such as `return void((a = 1, b))` and `float A::*x` in a class. If an edit adds such code, it needs `allow_syntax_errors`. A declaration and its definition in one file, and overloads, have one name: the error gives the anchor of each. A type with a variable, such as `enum K { A } k;`, accepts `substitute` and line anchors only. `.c` files have no symbols
- **Completed:** 2026-12-25
- **Version:** Unreleased

### BL-076: Obey absolute deny rules on Windows

- **ID:** BL-076
- **Title:** Obey absolute deny rules on Windows
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `SECURITY`
- **Goal:** Anchor must not open a file that a deny rule of Claude Code blocks. On Windows, it ignored rules such as `Read(//c/Users/me/key.txt)`.
- **Scope:**
  - `src/deny.rs`, `docs/DESIGN.md` section 8, `tests/deny.rs`.
  - Tests that fail on Windows only because of the test: `tests/edit.rs`, `tests/files.rs`.
- **Acceptance Criteria:**
  - When a deny rule has the form `//c/path`, the app blocks that path on the drive `C:` and no other drive.
  - When a deny rule is `//**/.env` or `Read`, the app applies it to all drives and network shares.
  - When `cargo test` runs on Windows, all tests pass.
- **Approval:** The user approved this item on 2026-12-23.
- **Result:** `tests/deny.rs`: `absolute_rules_match_windows_paths` tests both forms of a path, other drives, and network shares, and fails without the change. `rules_match_as_in_claude_code` uses the POSIX form. All tests pass on Windows 11. Limits: `make lint` fails on Windows because of unused imports in `tests/unseen.rs` and an unused `mut` in `tests/files.rs`. CI does not run on Windows.
- **Completed:** 2026-12-23
- **Version:** Unreleased

## Archive Index

| Version | Date | Items | IDs | File |
| --- | --- | --- | --- | --- |
| 0.6.0 | 2026-12-22 | 3 | BL-073 to BL-075 | [`docs/backlog/v0.6.md`](docs/backlog/v0.6.md) |
| 0.5.1 | 2026-12-22 | 7 | BL-042, BL-063 to BL-067, BL-072 | [`docs/backlog/v0.5.1.md`](docs/backlog/v0.5.1.md) |
| 0.5.0 | 2026-12-22 | 14 | BL-029, BL-031 to BL-033, BL-041, BL-043, BL-057 to BL-062, BL-070 to BL-071 | [`docs/backlog/v0.5.md`](docs/backlog/v0.5.md) |
| 0.4.0 | 2026-12-22 | 7 | BL-035, BL-053 to BL-056, BL-068 to BL-069 | [`docs/backlog/v0.4.md`](docs/backlog/v0.4.md) |
| 0.3.0 | 2026-12-22 | 4 | BL-030, BL-034, BL-051 to BL-052 | [`docs/backlog/v0.3.md`](docs/backlog/v0.3.md) |
| 0.2.0 | 2026-12-22 | 7 | BL-016, BL-025 to BL-028, BL-049 to BL-050 | [`docs/backlog/v0.2.md`](docs/backlog/v0.2.md) |
| 0.1.0 | 2026-12-22 | 18 | BL-001 to BL-011, BL-015, BL-018 to BL-023 | [`docs/backlog/v0.1.md`](docs/backlog/v0.1.md) |
