# Backlog

This file records the planned work for `anchor-mcp`, and the completed work that is not in a release.
Section 3 of [`docs/PROTOCOLS.md`](docs/PROTOCOLS.md) gives the rules for this file.

**Next ID:** `BL-023`

## Active Items

| ID | Title | Status | Priority | Type |
| --- | --- | --- | --- | --- |
| BL-012 | Run a shared daemon | `IDEA` | `P3` | `FEAT` |
| BL-013 | Run a formatter after an edit | `IDEA` | `P3` | `FEAT` |
| BL-014 | Add more languages | `IDEA` | `P2` | `FEAT` |
| BL-016 | Measure with live agents | `IDEA` | `P2` | `TEST` |
| BL-017 | Keep snapshots on the disk | `IDEA` | `P3` | `FEAT` |
| BL-022 | Run the checks on GitHub | `IN_PROGRESS` | `P1` | `CHORE` |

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
  - When the test runs, it compares full Codex and Claude Code sessions with each tool.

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

### BL-022: Run the checks on GitHub

- **ID:** BL-022
- **Title:** Run the checks on GitHub
- **Status:** `IN_PROGRESS`
- **Priority:** `P1`
- **Type:** `CHORE`
- **Goal:** Find errors on Linux and macOS after each push.
- **Scope:**
  - `.github/workflows/`. Corrections of the code, if a system needs them.
- **Acceptance Criteria:**
  - When a person pushes to `main` or opens a pull request, `make check` runs on Linux and macOS, and the oldest supported Rust version builds the project.
- **Approval:** The user approved this item on 2026-12-22.

## Completed (Unreleased)

### BL-001: Write the project documents and the skeleton

- **ID:** BL-001
- **Title:** Write the project documents and the skeleton
- **Status:** `DONE`
- **Priority:** `P0`
- **Type:** `DOCS`
- **Goal:** Give agents and persons one source for the protocol and the plan.
- **Scope:**
  - `docs/`, `BACKLOG.md`, `CHANGELOG.md`, `Makefile`, `Cargo.toml`.
- **Acceptance Criteria:**
  - When a person runs `make check`, all checks pass.
- **Approval:** The user approved the plan on 2026-12-22.
- **Result:** `make check` passes. Differences from the first plan: `docs/RESEARCH.md` sections 2 and 4.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-002: Read lines with verified anchors

- **ID:** BL-002
- **Title:** Read lines with verified anchors
- **Status:** `DONE`
- **Priority:** `P0`
- **Type:** `FEAT`
- **Goal:** Let an agent read only the lines that it needs, with anchors for an edit.
- **Scope:**
  - `src/doc.rs`, `src/anchor.rs`, `src/store.rs`, `src/render.rs`.
- **Acceptance Criteria:**
  - When an agent reads a range, the server returns `line:tag|text`, the range checksum, and the file version.
  - When a path is outside the roots, the server rejects it.
- **Approval:** The user approved the plan on 2026-12-22.
- **Result:** Tests: `parses_anchors_and_targets`, `splits_lines_and_ignores_line_endings_in_hashes`, `paths_outside_the_roots_are_rejected`.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-003: Find symbols with tree-sitter

- **ID:** BL-003
- **Title:** Find symbols with tree-sitter
- **Status:** `DONE`
- **Priority:** `P0`
- **Type:** `FEAT`
- **Goal:** Let an agent use names in place of line numbers.
- **Scope:**
  - `src/lang.rs`. Rust, Go, TypeScript, JavaScript, Python.
- **Acceptance Criteria:**
  - When an agent asks for an outline, the server returns signatures and line ranges for each language.
  - When a symbol name matches two symbols, the server rejects it and lists the two.
- **Approval:** The user approved the plan on 2026-12-22.
- **Result:** Tests: `outline_of_each_language`, `an_ambiguous_symbol_lists_the_candidates`.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-004: Edit files with verified anchors

- **ID:** BL-004
- **Title:** Edit files with verified anchors
- **Status:** `DONE`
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
- **Result:** Tests: `one_bad_edit_rejects_all`, `syntax_check`, `keeps_line_endings_and_the_missing_last_newline`, `parallel_edits_do_not_lose_work`, `incremental_parse_is_equal_to_a_full_parse`.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-005: Relocate moved anchors

- **ID:** BL-005
- **Title:** Relocate moved anchors
- **Status:** `DONE`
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
- **Result:** Tests: all of `tests/rebase.rs`. The first version accepted context on one side and gave wrong positions. Now the two sides must agree.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-006: Search and verify with anchors

- **ID:** BL-006
- **Title:** Search and verify with anchors
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `FEAT`
- **Goal:** Go from a pattern to an edit without a read.
- **Scope:**
  - `src/ops.rs`.
- **Acceptance Criteria:**
  - When a pattern matches, the server returns anchors and the enclosing symbol.
  - When an anchor moved, `anchor_verify` returns the new anchor.
- **Approval:** The user approved the plan on 2026-12-22.
- **Result:** Tests: `search_gives_anchors_for_an_edit`, `verify_reports_each_state`.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-007: Limit output and return deltas

- **ID:** BL-007
- **Title:** Limit output and return deltas
- **Status:** `DONE`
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
- **Result:** Tests: `budget_gives_targets_to_continue`, `delta_shows_only_changes`, `dry_run_and_restore`. Limit: `since` and `restore` need the MCP server.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-008: Show a semantic diff

- **ID:** BL-008
- **Title:** Show a semantic diff
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `FEAT`
- **Goal:** Review a change by symbols, not by lines.
- **Scope:**
  - `src/diff.rs`.
- **Acceptance Criteria:**
  - When a symbol is added, removed, renamed, or changed, `anchor_diff` reports it.
- **Approval:** The user approved the plan on 2026-12-22.
- **Result:** Test: `semantic_diff_against_git`.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-009: Serve MCP and a CLI

- **ID:** BL-009
- **Title:** Serve MCP and a CLI
- **Status:** `DONE`
- **Priority:** `P0`
- **Type:** `FEAT`
- **Goal:** Use one core from agents and from a shell.
- **Scope:**
  - `src/mcp.rs`, `src/main.rs`.
- **Acceptance Criteria:**
  - When a client calls `tools/list`, the server returns six tools.
  - When an agent runs `anchor edit` with JSON on stdin, the result is the same as in MCP.
- **Approval:** The user approved the plan on 2026-12-22.
- **Result:** Tests: `mcp_session_over_stdio`, `cli_reads_and_edits`.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-010: Integrate with Codex

- **ID:** BL-010
- **Title:** Integrate with Codex
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `DOCS`
- **Goal:** Let Codex use the server with one command.
- **Scope:**
  - `README.md`, `integrations/`.
- **Acceptance Criteria:**
  - When a user runs `codex mcp add`, `codex mcp list` shows the server.
- **Approval:** The user approved the plan on 2026-12-22.
- **Result:** Manual check: `codex mcp add` and `codex mcp list` with Codex 0.179.0 in a temporary `CODEX_HOME`. The user configuration did not change. A session with a model is `BL-016`.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-011: Measure against Hashline and TrueLine

- **ID:** BL-011
- **Title:** Measure against Hashline and TrueLine
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `TEST`
- **Goal:** Know if the project obeys its goals.
- **Scope:**
  - `bench/`, `examples/bench.rs`.
- **Acceptance Criteria:**
  - When the benchmark runs, it reports latency, rebase results, and tokens for the same tasks in each tool.
- **Approval:** The user approved the plan on 2026-12-22.
- **Result:** `bench/RESULTS.md`. All final files were correct in each tool.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-019: Integrate with Claude Code

- **ID:** BL-019
- **Title:** Integrate with Claude Code
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `DOCS`
- **Goal:** Let Claude Code use the server with one command, as Codex does.
- **Scope:**
  - `README.md`, `integrations/`. The server does not change.
- **Acceptance Criteria:**
  - When a user runs `claude mcp add`, `claude mcp list` shows the server.
- **Approval:** The user asked for this item on 2026-12-22.
- **Result:** Manual check of `claude mcp add` and `claude mcp list` with Claude Code 2.1.354 in a temporary `CLAUDE_CONFIG_DIR`. The user configuration did not change. Limit: Claude Code did not do its connection check, because the folder was not trusted. `mcp_session_over_stdio` tests the protocol. A session with a model is `BL-016`.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-020: Add a plugin with a workflow skill

- **ID:** BL-020
- **Title:** Add a plugin with a workflow skill
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `FEAT`
- **Goal:** Install the server and the knowledge of its use in one step.
- **Scope:**
  - `plugin/`, `.claude-plugin/`, `README.md`. The server does not change.
- **Acceptance Criteria:**
  - When a user installs the plugin, the client starts the server and shows the skill.
  - When a user gives a normal code task, the agent uses the anchor tools.
- **Approval:** The user asked for this item on 2026-12-22.
- **Result:** `claude plugin validate` passes. Live runs: `bench/RESULTS.md` section 5. In Codex 0.179.0, the installation and the server entry were checked in a temporary home, without a model. The agent did not load the skill in the last runs, because the reminder was sufficient. The skill text for rejected edits has no live test.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-021: Add a landing page and a comparison

- **ID:** BL-021
- **Title:** Add a landing page and a comparison
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `DOCS`
- **Goal:** Let new users understand what Anchor does and how it differs from Hashline and TrueLine.
- **Scope:**
  - `README.md`, `docs/index.html`, `docs/RESEARCH.md`. The code does not change.
- **Acceptance Criteria:**
  - The README explains the function of Anchor and compares the three tools.
  - When GitHub Pages serves `docs/` from `main`, the landing page is shown.
- **Approval:** The user asked for this item on 2026-12-22.
- **Result:** Screenshots at 1360 px and 390 px. The comparison facts come from the source, and from calls to the Hashline server. The links use `github.com/esshka/anchor-mcp`, which does not exist yet, so the page was not checked on GitHub Pages.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-018: Select a license and publish

- **ID:** BL-018
- **Title:** Select a license and publish
- **Status:** `DONE`
- **Priority:** `P2`
- **Type:** `CHORE`
- **Goal:** Let other persons use the project.
- **Scope:**
  - `LICENSE`, `Cargo.toml`, CI.
- **Acceptance Criteria:**
  - When a user runs `cargo install`, the binary is installed.
- **Approval:** The user approved the MIT license, the public repository, and GitHub Pages on 2026-12-22.
- **Result:** The page answers at `https://esshka.github.io/anchor-mcp/`. `cargo install --git`, and the plugin installation from GitHub in Claude Code and Codex, work in temporary folders. Limit: there is no CI yet, and no release tag.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-015: Obey the deny rules of the client

- **ID:** BL-015
- **Title:** Obey the deny rules of the client
- **Status:** `DONE`
- **Priority:** `P2`
- **Type:** `SECURITY`
- **Goal:** Do not show files that the user blocked, for example `.env`.
- **Scope:**
  - `src/store.rs`.
- **Acceptance Criteria:**
  - When `.claude/settings.json` denies a file, the server rejects it.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** Tests: all of `tests/deny.rs`, with the examples of the Claude Code documentation. Not supported: `ask` rules, `--settings` files, and MDM rules.
- **Completed:** 2026-12-22
- **Version:** Unreleased

## Archive Index

| Version | Date | Items | IDs | File |
| --- | --- | --- | --- | --- |
