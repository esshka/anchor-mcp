# Backlog

This file records the planned work for `anchor-mcp`, and the completed work that is not in a release.
Section 3 of [`docs/PROTOCOLS.md`](docs/PROTOCOLS.md) gives the rules for this file.

**Next ID:** `BL-081`

## Active Items

| ID | Title | Status | Priority | Type |
| --- | --- | --- | --- | --- |
| BL-012 | Run a shared daemon | `IDEA` | `P3` | `FEAT` |
| BL-013 | Run a formatter after an edit | `IDEA` | `P3` | `FEAT` |
| BL-014 | Add more languages | `IDEA` | `P2` | `FEAT` |
| BL-017 | Keep snapshots on the disk | `IDEA` | `P3` | `FEAT` |
| BL-024 | Use fewer calls and tokens in Codex | `IN_PROGRESS` | `P1` | `PERF` |
| BL-036 | Index snapshots and account for cache memory | `IDEA` | `P2` | `PERF` |
| BL-038 | Reuse one text diff across changed symbols | `IDEA` | `P1` | `PERF` |
| BL-039 | Reuse relocation data within stale edit batches | `IDEA` | `P2` | `PERF` |
| BL-040 | Measure MCP responsiveness under blocking work | `IDEA` | `P2` | `PERF` |
| BL-044 | Measure wrong relocations separately and test concurrent editing | `IDEA` | `P1` | `TEST` |
| BL-045 | Extend release checks to Windows and retain the Rust minimum | `IDEA` | `P1` | `TEST` |
| BL-046 | Check dependency advisories in CI | `IDEA` | `P1` | `SECURITY` |
| BL-047 | Publish release binaries with checksums | `IDEA` | `P2` | `CHORE` |
| BL-048 | Check MCP protocol compatibility across versions | `IDEA` | `P2` | `TEST` |
| BL-080 | Say that a search skipped a named file | `IDEA` | `P2` | `BUG` |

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

**Audit notes for BL-025 through BL-048**

The audit used `4df89e4`. The backlog review used `bfc8cd0`. The steps describe the audited behavior or how to check a risk found by inspection.
Use disposable files and a fresh workspace for each scenario. Keep one `anchor mcp` session open across steps that need snapshots.
In file fixtures, expand `\n` to a newline. For CLI edits, pass the JSON on stdin. Copy versions and anchors from the indicated read.

### BL-036: Index snapshots and account for cache memory

- **ID:** BL-036
- **Title:** Index snapshots and account for cache memory
- **Status:** `IDEA`
- **Priority:** `P2`
- **Type:** `PERF`
- **Goal:** Bound cache growth and avoid scanning every entry on a load.
- **Scope:**
  - `src/store.rs` in `remember`, `snapshot` and `history`, `src/doc.rs`, `examples/bench.rs`.
- **Reproduction:**
  1. Inspect how each read scans the deque, collects matching history and sums source lengths. Line tables, paths, capacities and parsed trees do not count toward the text limit.
  2. Measure warm lookups, peak resident memory and eviction counts for 1,000 and 10,000 small files. Repeat with many versions of one file and with short lines and parsed symbols.
- **Acceptance Criteria:**
  - When unrelated entries grow, exact snapshot lookup and weight updates avoid a full cache scan. Record before and after timings.
  - When the configured cache limit is reached, eviction accounts for retained metadata and parse costs or enforces documented secondary limits. Empty files and per-file history stay bounded.
  - When an old snapshot is evicted, a stale request fails safely or follows the explicit checksum policy.

### BL-038: Reuse one text diff across changed symbols

- **ID:** BL-038
- **Title:** Reuse one text diff across changed symbols
- **Status:** `IDEA`
- **Priority:** `P1`
- **Type:** `PERF`
- **Goal:** Avoid repeating whole-file comparisons for each changed body.
- **Scope:**
  - `src/diff.rs` in `semantic` and `mini_diff`, `src/render.rs`, diff benchmarks.
- **Reproduction:**
  1. Commit a fixture with 100 named functions. Change one line in each body and run `anchor diff`.
  2. Count calls to `diff_lines` from `mini_diff` and inspect the repeated searches and removals in symbol pairing. Compare 1, 10 and 100 changed bodies.
- **Acceptance Criteria:**
  - When many bodies change, each file pair needs at most one whole-file text diff. Each mini-diff shows only its relevant rows.
  - When names repeat or symbols move, tests preserve correct pairing and the mini-diff size limit. Record timings and pairing costs for each fixture.

### BL-039: Reuse relocation data within stale edit batches

- **ID:** BL-039
- **Title:** Reuse relocation data within stale edit batches
- **Status:** `IDEA`
- **Priority:** `P2`
- **Type:** `PERF`
- **Goal:** Avoid rebuilding both documents' line arrays for every anchor.
- **Scope:**
  - `src/edit.rs` in `lines` and `plan`, `src/locate.rs`, `tests/rebase.rs`, `examples/bench.rs`.
- **Reproduction:**
  1. Read a large file with distinct targets. Insert a header externally and send a batch with the old version. Compare 1, 50 and 500 disjoint edits.
  2. Count calls to `Doc::hashes` and allocations of padded arrays. The resolver currently creates them inside each relocation.
- **Acceptance Criteria:**
  - When edits share a snapshot pair, the resolver builds each reusable hash array and context index at most once per batch.
  - When one target is stale or ambiguous, the entire batch fails. Compare latency and allocation counts with the baseline and check every output position.

### BL-040: Measure MCP responsiveness under blocking work

- **ID:** BL-040
- **Title:** Measure MCP responsiveness under blocking work
- **Status:** `IDEA`
- **Priority:** `P2`
- **Type:** `PERF`
- **Goal:** Keep independent MCP requests responsive during Git operations, searches and file locks.
- **Scope:**
  - `src/mcp.rs`, `src/review.rs`, `src/store.rs`, MCP integration tests and benchmarks.
- **Reproduction:**
  1. Inspect synchronous tool handlers and trace filesystem reads, Git subprocesses and file locks. Runtime starvation was not observed in the audit.
  2. Measure small reads alone and alongside concurrent large searches, diffs and a delayed edit on an unrelated file. Record worker count, concurrency and p95 latency.
- **Acceptance Criteria:**
  - When a slow operation waits for a lock, independent reads can finish before the lock is released. A bounded test detects stalls.
  - When concurrent calls increase, the benchmark reports throughput and p95 latency. Any offloaded work stays bounded and preserves per-file serialization.

### BL-044: Measure wrong relocations separately and test concurrent editing

- **ID:** BL-044
- **Title:** Measure wrong relocations separately and test concurrent editing
- **Status:** `IDEA`
- **Priority:** `P1`
- **Type:** `TEST`
- **Goal:** Detect wrong targets even when the operation succeeds and the result parses.
- **Scope:**
  - `tests/rebase.rs`, `tests/edit.rs`, `tests/tools.rs`, `examples/bench.rs`, `bench/RESULTS.md`.
- **Reproduction:**
  1. Run `cargo test random_changes_never_give_a_wrong_position -- --nocapture`. At the audit revision it printed `relocated 11776 of 14925 intact targets, wrong [29, 0]` and passed.
  2. Inspect the last assertion. The repetitive cohort uses the successful relocations from both cohorts as its denominator. Compare with the structured Rust fixture in BL-025.
- **Acceptance Criteria:**
  - When the seeded suite runs, it reports correct, wrong and rejected targets separately per cohort, with matching denominators. Any wrong edit in the regression suite fails the check. Record ambiguous cases separately.
  - When generated edits overlap, move, copy or delete code, property tests check target identity, batch atomicity and unchanged bytes outside intended spans. Keep failing seeds.
  - When two independent MCP processes edit the same file, disjoint changes survive and conflicting changes fail safely. Include repeated bodies, shadowed names, overloads, cold starts and retries in the benchmark report.

### BL-045: Extend release checks to Windows and retain the Rust minimum

- **ID:** BL-045
- **Title:** Extend release checks to Windows and retain the Rust minimum
- **Status:** `IDEA`
- **Priority:** `P1`
- **Type:** `TEST`
- **Goal:** Keep the published minimum Rust version accurate on each release and cover platform-specific file behavior.
- **Scope:**
  - `Cargo.toml`, `Cargo.lock`, `README.md`, `.github/workflows/check.yml`, platform tests.
- **Reproduction:**
  1. Compare `cargo metadata --locked --format-version 1` with the advertised minimum. At `4df89e4`, Tree-sitter and its language crate required 1.90 while Anchor advertised 1.89.
  2. Review archived BL-022. It corrected the manifest and README to 1.90 and added a locked build plus Linux and macOS checks. The CI matrix at `bfc8cd0` lacks Windows.
- **Acceptance Criteria:**
  - When dependencies change, CI builds the locked graph on the documented minimum. The manifest and installation instructions agree.
  - When the platform matrix runs, Windows, Linux and macOS exercise CLI and MCP behavior, including line endings, path handling, locks and atomic replacement. Document any platform-specific exclusions.

### BL-046: Check dependency advisories in CI

- **ID:** BL-046
- **Title:** Check dependency advisories in CI
- **Status:** `IDEA`
- **Priority:** `P1`
- **Type:** `SECURITY`
- **Goal:** Make dependency review repeatable before releases.
- **Scope:**
  - `Cargo.lock`, `.github/workflows/`, release documentation.
- **Reproduction:**
  1. Review the checks in `.github/workflows/check.yml` and the release procedure. Identify where the locked dependencies are checked against a maintained advisory database.
  2. Run the proposed check on a clean checkout and review its report. This audit identified a coverage gap and made no finding about a specific dependency.
- **Acceptance Criteria:**
  - When CI checks the lockfile, it reports affected package versions and advisory identifiers. A test fixture verifies the failure policy and any documented exceptions.
  - When the advisory source is unavailable, the check reports that it could not complete.

### BL-047: Publish release binaries with checksums

- **ID:** BL-047
- **Title:** Publish release binaries with checksums
- **Status:** `IDEA`
- **Priority:** `P2`
- **Type:** `CHORE`
- **Goal:** Let users verify a downloaded binary for their platform.
- **Scope:**
  - Release workflow, installation guide and release checklist. BL-018 already covers the MIT license.
- **Reproduction:**
  1. Review the release procedure and installation instructions for v0.1.0. Check whether the repository defines a repeatable build and checksum step for each advertised target.
  2. Use a local dry run to compare the packaged binary version with the tag and verify the checksum manifest.
- **Acceptance Criteria:**
  - When a release is prepared, each supported binary has an unambiguous target name, the expected version and a matching checksum. A modified test artifact fails verification.
  - When the release workflow runs in dry-run mode, it can validate the packages without publishing them.

### BL-048: Check MCP protocol compatibility across versions

- **ID:** BL-048
- **Title:** Check MCP protocol compatibility across versions
- **Status:** `IDEA`
- **Priority:** `P2`
- **Type:** `TEST`
- **Goal:** Detect incompatible tool and transport changes before release.
- **Scope:**
  - `src/mcp.rs`, `tests/tools.rs`, protocol fixtures and integration documentation.
- **Reproduction:**
  1. Inspect `mcp_session_over_stdio` and list the protocol versions and tool contracts it exercises. Compare them with the versions Anchor intends to support.
  2. Replay initialization, tool discovery, a read, a rejected edit and a successful edit for each supported version in disposable workspaces.
- **Acceptance Criteria:**
  - When a supported client connects, tests verify negotiation, the six tools, required parameters, error flags and clean JSON-RPC output.
  - When a client requests an unsupported version, the test verifies documented negotiation behavior. Intentional schema changes update the fixtures and integration notes.

### BL-080: Say that a search skipped a named file

- **ID:** BL-080
- **Title:** Say that a search skipped a named file
- **Status:** `IDEA`
- **Priority:** `P2`
- **Type:** `BUG`
- **Goal:** Do not say `no matches` for a file that the search did not read.
- **Scope:**
  - `src/review.rs` in `search`, and `tests/search.rs`.
- **Reproduction:**
  1. Make a text file of 12 MB that contains `hit`. Run `anchor search hit notes.txt`. The answer is `no matches`.
  2. Compare with `anchor outline notes.txt`, which gives the error `larger than 10 MB`.
- **Acceptance Criteria:**
  - When the call names a file that is too large, binary, or not UTF-8, the answer gives the reason.
  - When a directory contains such a file, the answer does not change.

**Audit notes for BL-053 through BL-067**

The second audit used v0.3.0 (`5700d13`). Run each scenario in a fresh temporary workspace. Keep one MCP session open throughout each scenario.
Expand `\n` in file fixtures to a newline. Keep JSON escapes in requests. Put file operations in the `files` array of `anchor_edit` and use the version from the indicated read.
For external changes, edit the fixture outside Anchor without refreshing its snapshot.

## Completed (Unreleased)

### BL-079: Show similar names for an unknown symbol

- **ID:** BL-079
- **Title:** Show similar names for an unknown symbol
- **Status:** `DONE`
- **Priority:** `P2`
- **Type:** `FEAT`
- **Goal:** Let an agent correct a wrong symbol name without an outline of the file.
- **Scope:**
  - `src/symbol.rs`, `src/edit.rs`, and `tests/search.rs`. A similar name is only a text in the error. Anchor never uses it for an edit.
- **Acceptance Criteria:**
  - When a symbol does not exist, the error of a read and of an edit gives at most 3 similar full names, the best first.
  - When the name is correct and the scope is wrong, the error gives the symbols with this name.
  - When no name is similar, the error does not change.
- **Approval:** The user approved this item on 2026-12-29.
- **Result:** `a_wrong_symbol_name_gives_similar_names` in `tests/search.rs` tests the criteria. The idea comes from `code-index-mcp` 2.17.2, which lists all symbols of the file. The comparison uses `similar`, which was a dependency before. In a file with 20,000 symbols, one wrong name takes 0.6 s more.
- **Completed:** 2026-12-29
- **Version:** Unreleased

### BL-078: Start a search glob at the working directory

- **ID:** BL-078
- **Title:** Start a search glob at the working directory
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `BUG`
- **Goal:** Do not say `no matches` for the path `src` and the glob `src/**/*.rs`, because an agent then thinks that the code does not exist.
- **Scope:**
  - `src/review.rs`, `tests/search.rs`, and `docs/DESIGN.md`. The parameters do not change.
- **Acceptance Criteria:**
  - When a glob has a `/`, it starts at the working directory, as in ripgrep.
  - When the path is outside the working directory, the glob starts at the path, as before.
  - When no file agrees with the glob, the answer says so.
- **Approval:** The user approved this item on 2026-12-29.
- **Result:** Three tests in `tests/search.rs` test the criteria. The third criterion is necessary because `ops/*.rs` with the path `src` found files before and does not now.
- **Completed:** 2026-12-29
- **Version:** Unreleased

### BL-037: Avoid redundant file reads and scans during search

- **ID:** BL-037
- **Title:** Avoid redundant file reads and scans during search
- **Status:** `DONE`
- **Priority:** `P2`
- **Type:** `PERF`
- **Goal:** Limit file work and preserve useful snapshots when output fills up.
- **Scope:**
  - `src/review.rs` in `files` and `search`, `src/store.rs`, `tests/tools.rs`, search benchmarks.
- **Reproduction:**
  1. Trace a matching file through `read_to_string` and `ws.load`. The first read precedes the storage size check and the regex runs twice on matching content.
  2. Search a temporary tree with matching files, nonmatches, a binary file and an oversized file. Repeat with a small budget and count reads, scans, parses and snapshot evictions.
- **Acceptance Criteria:**
  - When a file matches, search reads its contents once and reuses the matching rows. Oversized files are skipped before a full read.
  - When output is full, remaining files require no parsing or snapshot insertion for omitted matches. Results preserve ignore rules, deny rules, context and omission information.
- **Approval:** The user approved this item on 2026-12-29.
- **Result:** A search reads each file one time, and uses the matches of that read. It checks the size before the read, and it reads only the first 64 KB of a larger file that has a zero byte there. `a_search_keeps_only_the_files_that_it_shows` and `a_search_skips_large_and_binary_files` in `tests/search.rs` test the snapshots and the skipped files. Manual check against 0.6.0 with 35,963 source files (926 MB): 16 answers for 4 patterns and 4 budgets are equal. Time and memory: a pattern with too many matches for the answer 4.6 s and 1007 MB, now 3.8 s and 831 MB. No match: 1.65 s and 95 MB, now 1.73 s and 45 MB (medians of 10 runs), because of the size check. A 2 GB binary file: 0.9 s and 2004 MB, now less than 0.01 s and 5 MB. Difference: a pattern with `^` now finds the first line of a file with a byte order mark.
- **Completed:** 2026-12-29
- **Version:** Unreleased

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
