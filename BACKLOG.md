# Backlog

This file records the planned work for `anchor-mcp`, and the completed work that is not in a release.
Section 3 of [`docs/PROTOCOLS.md`](docs/PROTOCOLS.md) gives the rules for this file.

**Next ID:** `BL-071`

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

### BL-070: Add Clojure symbols

- **ID:** BL-070
- **Title:** Add Clojure symbols
- **Status:** `DONE`
- **Priority:** `P2`
- **Type:** `FEAT`
- **Goal:** Use symbols and the syntax check in Clojure, because line anchors alone need more reads and do not find broken code.
- **Scope:**
  - `src/clojure.rs`, `src/lang.rs`, `src/edit.rs`, `Cargo.toml`, the tests, and the documents. The tools and their parameters do not change.
  - Only these words make a symbol: `def`, `defn`, `defn-`, `defmacro`, `defmulti`, `defmethod`, `defprotocol`, `defrecord`, `deftype`, `deftest`.
- **Acceptance Criteria:**
  - When a file is Clojure, the outline shows the definitions with these words.
  - When an edit uses `replace_body` on a function, the head and the last `)` stay.
  - When an edit breaks the brackets of a Clojure file, the server rejects it.
  - When `substitute` gets `user`, it does not change `user-id` or `user?`.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `tests/clojure.rs` has a test for each criterion. A manual check read 3456 Clojure files from local libraries. In the 3420 files that the `edamame` reader accepts, all 71044 names agree with that reader. It also made 10557 `replace_body` edits, and all of them are correct. The parser is `tree-sitter-clojure-orchard`, because it is newer than `tree-sitter-clojure`. Limits: `defonce` and custom words are not symbols. The methods in a protocol, a record, or a type are not symbols. A form that ends on the line of an outer `)` accepts `substitute` and line anchors only. `s/defn` with a return type has no body. A function with the name `*` needs line anchors, because `*` is the full file
- **Completed:** 2026-12-22
- **Version:** Unreleased

## Archive Index

| Version | Date | Items | IDs | File |
| --- | --- | --- | --- | --- |
| 0.4.0 | 2026-12-22 | 7 | BL-035, BL-053 to BL-056, BL-068 to BL-069 | [`docs/backlog/v0.4.md`](docs/backlog/v0.4.md) |
| 0.3.0 | 2026-12-22 | 4 | BL-030, BL-034, BL-051 to BL-052 | [`docs/backlog/v0.3.md`](docs/backlog/v0.3.md) |
| 0.2.0 | 2026-12-22 | 7 | BL-016, BL-025 to BL-028, BL-049 to BL-050 | [`docs/backlog/v0.2.md`](docs/backlog/v0.2.md) |
| 0.1.0 | 2026-12-22 | 18 | BL-001 to BL-011, BL-015, BL-018 to BL-023 | [`docs/backlog/v0.1.md`](docs/backlog/v0.1.md) |
