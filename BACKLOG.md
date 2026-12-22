# Backlog

This file records the planned work for `anchor-mcp`, and the completed work that is not in a release.
Section 3 of [`docs/PROTOCOLS.md`](docs/PROTOCOLS.md) gives the rules for this file.

**Next ID:** `BL-019`

## Active Items

| ID | Title | Status | Priority | Type |
| --- | --- | --- | --- | --- |
| BL-001 | Write the project documents and the skeleton | `READY` | `P0` | `DOCS` |
| BL-002 | Read lines with verified anchors | `READY` | `P0` | `FEAT` |
| BL-003 | Find symbols with tree-sitter | `READY` | `P0` | `FEAT` |
| BL-004 | Edit files with verified anchors | `READY` | `P0` | `FEAT` |
| BL-005 | Relocate moved anchors | `READY` | `P0` | `FEAT` |
| BL-006 | Search and verify with anchors | `READY` | `P1` | `FEAT` |
| BL-007 | Limit output and return deltas | `READY` | `P1` | `FEAT` |
| BL-008 | Show a semantic diff | `READY` | `P1` | `FEAT` |
| BL-009 | Serve MCP and a CLI | `READY` | `P0` | `FEAT` |
| BL-010 | Integrate with Codex | `READY` | `P1` | `DOCS` |
| BL-011 | Measure against Hashline and TrueLine | `READY` | `P1` | `TEST` |
| BL-012 | Run a shared daemon | `IDEA` | `P3` | `FEAT` |
| BL-013 | Run a formatter after an edit | `IDEA` | `P3` | `FEAT` |
| BL-014 | Add more languages | `IDEA` | `P2` | `FEAT` |
| BL-015 | Obey the deny rules of the client | `IDEA` | `P2` | `SECURITY` |
| BL-016 | Measure with live agents | `IDEA` | `P2` | `TEST` |
| BL-017 | Keep snapshots on the disk | `IDEA` | `P3` | `FEAT` |
| BL-018 | Select a license and publish | `IDEA` | `P2` | `CHORE` |

## Item Details

### BL-001: Write the project documents and the skeleton

- **ID:** BL-001
- **Title:** Write the project documents and the skeleton
- **Status:** `READY`
- **Priority:** `P0`
- **Type:** `DOCS`
- **Goal:** Give agents and persons one source for the protocol and the plan.
- **Scope:**
  - `docs/`, `BACKLOG.md`, `CHANGELOG.md`, `Makefile`, `Cargo.toml`.
- **Acceptance Criteria:**
  - When a person runs `make check`, all checks pass.
- **Approval:** The user approved the plan on 2026-12-22.

### BL-002: Read lines with verified anchors

- **ID:** BL-002
- **Title:** Read lines with verified anchors
- **Status:** `READY`
- **Priority:** `P0`
- **Type:** `FEAT`
- **Goal:** Let an agent read only the lines that it needs, with anchors for an edit.
- **Scope:**
  - `src/doc.rs`, `src/anchor.rs`, `src/store.rs`, `src/render.rs`.
- **Acceptance Criteria:**
  - When an agent reads a range, the server returns `line:tag|text`, the range checksum, and the file version.
  - When a path is outside the roots, the server rejects it.
- **Approval:** The user approved the plan on 2026-12-22.

### BL-003: Find symbols with tree-sitter

- **ID:** BL-003
- **Title:** Find symbols with tree-sitter
- **Status:** `READY`
- **Priority:** `P0`
- **Type:** `FEAT`
- **Goal:** Let an agent use names in place of line numbers.
- **Scope:**
  - `src/lang.rs`. Rust, Go, TypeScript, JavaScript, Python.
- **Acceptance Criteria:**
  - When an agent asks for an outline, the server returns signatures and line ranges for each language.
  - When a symbol name matches two symbols, the server rejects it and lists the two.
- **Approval:** The user approved the plan on 2026-12-22.

### BL-004: Edit files with verified anchors

- **ID:** BL-004
- **Title:** Edit files with verified anchors
- **Status:** `READY`
- **Priority:** `P0`
- **Type:** `FEAT`
- **Goal:** Change code without a repeat of the old text, and without damage to the file.
- **Scope:**
  - `src/edit.rs`, `src/store.rs`.
- **Acceptance Criteria:**
  - When one edit of a batch fails, the server writes nothing.
  - When an edit adds a syntax error, the server rejects it.
  - When a file has CRLF line ends or no last newline, the server keeps them.
- **Approval:** The user approved the plan on 2026-12-22.

### BL-005: Relocate moved anchors

- **ID:** BL-005
- **Title:** Relocate moved anchors
- **Status:** `READY`
- **Priority:** `P0`
- **Type:** `FEAT`
- **Goal:** Let parallel agents continue to work after a different agent moves the code.
- **Scope:**
  - `src/locate.rs`.
- **Acceptance Criteria:**
  - When lines move and do not change, the server applies the edit at the new position.
  - When the target changes or is ambiguous, the server rejects the edit.
  - When the random test runs, no anchor goes to a wrong line.
- **Approval:** The user approved the plan on 2026-12-22.

### BL-006: Search and verify with anchors

- **ID:** BL-006
- **Title:** Search and verify with anchors
- **Status:** `READY`
- **Priority:** `P1`
- **Type:** `FEAT`
- **Goal:** Go from a pattern to an edit without a read.
- **Scope:**
  - `src/ops.rs`.
- **Acceptance Criteria:**
  - When a pattern matches, the server returns anchors and the enclosing symbol.
  - When an anchor moved, `anchor_verify` returns the new anchor.
- **Approval:** The user approved the plan on 2026-12-22.

### BL-007: Limit output and return deltas

- **ID:** BL-007
- **Title:** Limit output and return deltas
- **Status:** `READY`
- **Priority:** `P1`
- **Type:** `FEAT`
- **Goal:** Do not send again what the agent has.
- **Scope:**
  - `src/ops.rs`, `src/render.rs`.
- **Acceptance Criteria:**
  - When the output is larger than the budget, the server lists the targets that did not fit.
  - When an agent gives `since`, the server returns only the changed lines.
  - When an agent gives `restore`, the server writes the old version back.
- **Approval:** The user approved the plan on 2026-12-22.

### BL-008: Show a semantic diff

- **ID:** BL-008
- **Title:** Show a semantic diff
- **Status:** `READY`
- **Priority:** `P1`
- **Type:** `FEAT`
- **Goal:** Review a change by symbols, not by lines.
- **Scope:**
  - `src/diff.rs`.
- **Acceptance Criteria:**
  - When a symbol is added, removed, renamed, or changed, `anchor_diff` reports it.
- **Approval:** The user approved the plan on 2026-12-22.

### BL-009: Serve MCP and a CLI

- **ID:** BL-009
- **Title:** Serve MCP and a CLI
- **Status:** `READY`
- **Priority:** `P0`
- **Type:** `FEAT`
- **Goal:** Use one core from agents and from a shell.
- **Scope:**
  - `src/mcp.rs`, `src/main.rs`.
- **Acceptance Criteria:**
  - When a client calls `tools/list`, the server returns six tools.
  - When an agent runs `anchor edit` with JSON on stdin, the result is the same as in MCP.
- **Approval:** The user approved the plan on 2026-12-22.

### BL-010: Integrate with Codex

- **ID:** BL-010
- **Title:** Integrate with Codex
- **Status:** `READY`
- **Priority:** `P1`
- **Type:** `DOCS`
- **Goal:** Let Codex use the server with one command.
- **Scope:**
  - `README.md`, `integrations/`.
- **Acceptance Criteria:**
  - When a user runs `codex mcp add`, `codex mcp list` shows the server.
- **Approval:** The user approved the plan on 2026-12-22.

### BL-011: Measure against Hashline and TrueLine

- **ID:** BL-011
- **Title:** Measure against Hashline and TrueLine
- **Status:** `READY`
- **Priority:** `P1`
- **Type:** `TEST`
- **Goal:** Know if the project obeys its goals.
- **Scope:**
  - `bench/`, `examples/bench.rs`.
- **Acceptance Criteria:**
  - When the benchmark runs, it reports latency, rebase results, and tokens for the same tasks in each tool.
- **Approval:** The user approved the plan on 2026-12-22.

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

### BL-015: Obey the deny rules of the client

- **ID:** BL-015
- **Title:** Obey the deny rules of the client
- **Status:** `IDEA`
- **Priority:** `P2`
- **Type:** `SECURITY`
- **Goal:** Do not show files that the user blocked, for example `.env`.
- **Scope:**
  - `src/store.rs`.
- **Acceptance Criteria:**
  - When `.claude/settings.json` denies a file, the server rejects it.

### BL-016: Measure with live agents

- **ID:** BL-016
- **Title:** Measure with live agents
- **Status:** `IDEA`
- **Priority:** `P2`
- **Type:** `TEST`
- **Goal:** Know the real token cost, retries included.
- **Scope:**
  - `bench/`. It costs API money.
- **Acceptance Criteria:**
  - When the test runs, it compares full Codex sessions with each tool.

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

### BL-018: Select a license and publish

- **ID:** BL-018
- **Title:** Select a license and publish
- **Status:** `IDEA`
- **Priority:** `P2`
- **Type:** `CHORE`
- **Goal:** Let other persons use the project.
- **Scope:**
  - `LICENSE`, `Cargo.toml`, CI.
- **Acceptance Criteria:**
  - When a user runs `cargo install`, the binary is installed.

## Completed (Unreleased)

## Archive Index

| Version | Date | Items | IDs | File |
| --- | --- | --- | --- | --- |
