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

### BL-029: Avoid a panic after writing an empty document

- **ID:** BL-029
- **Title:** Avoid a panic after writing an empty document
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `BUG`
- **Goal:** Return a reliable edit result when normalization removes all text.
- **Scope:**
  - `src/edit.rs` in `change`, `src/ops.rs` in `edit`, `src/doc.rs`, `tests/edit.rs`, `tests/tools.rs`.
- **Reproduction:**
  1. Create `p.txt` containing `last` without a final newline. Run `anchor read p.txt`.
  2. Pass the version and line anchor to `anchor edit` with `op: "replace"` and JSON `"text":"\n"`. At `4df89e4` the CLI exited 101 in `Doc::tag` after emptying the file.
  3. Repeat on v0.3.0 using the `files` array. The panic is fixed, but the replacement still empties the file and reports `empty file`. Check the normalized text against the empty-text rule.
- **Acceptance Criteria:**
  - When normalized replacement text is empty, the request follows the documented empty-text rule before any write. Rejected edits leave the original bytes intact.
  - When a valid delete empties a file, the CLI and MCP return a valid result without indexing a missing line. Dry runs and batches never panic during reporting.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `a_newline_is_not_a_text` tests `replace` and `replace_body` with empty text, dry runs, deletes that empty a file in a batch, and the next edit.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-032: Report behavior changes in semantic diffs

- **ID:** BL-032
- **Title:** Report behavior changes in semantic diffs
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `BUG`
- **Goal:** Avoid false assurances about attributes and whitespace inside literals.
- **Scope:**
  - `src/diff.rs` in `squash`, `items` and `outside`, `src/review.rs`, `tests/tools.rs`.
- **Reproduction:**
  1. In a temporary Git repository, commit `#[cfg(test)]\nfn only_test() {}\n` in `foo.rs` and `def spaces():\n    return "a b"\n` in `foo.py`.
  2. Remove the Rust attribute and put two spaces between a and b in the Python literal.
  3. Compare `anchor diff foo.rs foo.py` with `anchor diff --text foo.rs foo.py`. Only the text diff shows both changes. The summary calls them whitespace, comments or order.
- **Acceptance Criteria:**
  - When an attribute or literal changes, the summary identifies the affected symbol or explicitly requests a text review. It never labels an unclassified change harmless.
  - When ordinary formatting changes, the comparison preserves literal contents. Tests cover both fixtures and a formatting-only control.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `tests/review.rs` tests 18 changes of the behavior in Rust, Python, JavaScript, TypeScript, Go, and Ruby, and 6 changes of the format. Limit: a different sequence of symbols, and changed comments above a symbol, are still called harmless.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-033: Detect empty Python suites and new errors in broken files

- **ID:** BL-033
- **Title:** Detect empty Python suites and new errors in broken files
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `BUG`
- **Goal:** Report new syntax problems even if a different error disappears.
- **Scope:**
  - `src/lang.rs` in `syntax_errors`, `src/ops.rs` in `syntax`, `tests/edit.rs`, tool descriptions and documentation.
- **Reproduction:**
  1. Delete the only `pass` from `def f():\n    pass\n` in `test.py`. Anchor accepts the edit and verify reports no errors. Compare with `python3 -m py_compile test.py`.
  2. In a separate Rust file replace line 1 of `fn a() { let x = ; }\nfn b() {}\n` with `fn a() {}\nfn another() { let y = ; }`. Anchor accepts the new error because the count stays equal.
- **Acceptance Criteria:**
  - When the last statement is removed from a Python suite, the default edit rejects it. Verify reports the same problem in an existing file.
  - When a new error replaces an old one elsewhere, the default edit fails. An unchanged error shifted by unrelated lines does not block an otherwise valid edit.
  - When users opt into syntax errors, tests cover the override. Documentation states the limits of parser checks.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `a_python_block_must_have_code` and `a_new_error_does_not_take_the_place_of_an_old_one`. A manual check of 900 files of the Python standard library found no false error for empty blocks. An edit of a Python file of 100 KB takes about 3 ms more. Limit: if a large part of a file is one syntax error, a new error in this part is accepted while the number of errors stays equal.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-041: Keep file headers with their budgeted output

- **ID:** BL-041
- **Title:** Keep file headers with their budgeted output
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `BUG`
- **Goal:** Prevent lines from appearing under another file's version.
- **Scope:**
  - `src/ops.rs` in `read` and `delta`, `src/render.rs`, `tests/tools.rs`.
- **Reproduction:**
  1. Create `a.txt` with `ok\n` and `a_longer_path.txt` with `xx\n`. Use these relative paths.
  2. Run `anchor read a.txt a_longer_path.txt --budget 11`. The second line appears under the first file's header because the longer header does not fit.
- **Acceptance Criteria:**
  - When a required header cannot fit, its rows are omitted and the response gives a continuation target. Every returned row belongs to the visible file and version.
  - When a budget cuts through a range, symbol or delta header, the response keeps the required context. Tests include compact output and repeated paths.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `each_line_is_below_its_own_file` tests each budget from 0 to 79 with repeated paths, ranges, symbols, and compact output. Deltas show all or nothing since BL-056.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-043: Protect unseen text on clipped lines

- **ID:** BL-043
- **Title:** Protect unseen text on clipped lines
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `BUG`
- **Goal:** Prevent accidental loss of the hidden suffix of a long line.
- **Scope:**
  - `src/render.rs` in `clip`, `src/ops.rs`, `src/edit.rs`, `tests/tools.rs`, `tests/edit.rs`.
- **Reproduction:**
  1. Create one line with 1,100 characters and a distinctive final word. Read or search the line. The output stops at 1,000 characters and includes a full-line anchor.
  2. Preview replacement using only the visible prefix and current version. Inspect how the proposed replacement treats the hidden suffix.
- **Acceptance Criteria:**
  - When a line is clipped, the response clearly identifies missing content and provides a way to retrieve it.
  - When an edit would discard unseen text, it requires a complete read or explicit acknowledgment. Tests cover read, search, compact output, multibyte characters and a normal short line.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `hidden_text_is_not_lost` tests read, compact output, search, multibyte characters, ranges, symbols, and a line that is larger than the budget. The acknowledgment is the checksum of the anchor, so that it also works in the CLI. Difference: after a read with `since`, an edit of a long line needs the checksum too. Limit: `remove` does not check long lines.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-059: Validate renamed files with the destination grammar

- **ID:** BL-059
- **Title:** Validate renamed files with the destination grammar
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `BUG`
- **Goal:** Check the syntax of the final content under its new extension.
- **Scope:**
  - `src/batch.rs` in `prepare` and `syntax`, `src/lang.rs`, `tests/files.rs`.
- **Reproduction:**
  1. Write `fn broken( {\n` to `old.txt`. Read its version and rename it to `new.rs` without enabling syntax errors.
  2. Run `anchor_verify` on `new.rs`. The rename succeeded even though verify immediately reports a Rust syntax error.
- **Acceptance Criteria:**
  - When the destination grammar differs, validate the final bytes with that grammar before committing. Invalid results fail preview and commit, with the whole batch unchanged.
  - When edits make the destination valid, the move succeeds and verify agrees. Cover plain text to Rust, JavaScript to TypeScript, TypeScript to TSX and the explicit syntax override.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `a_renamed_file_obeys_its_new_language` tests text to Rust and Python, JavaScript to TypeScript, TypeScript to TSX and to JavaScript, batches, dry runs, and the override.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-031: Distinguish undo from restoring a snapshot

- **ID:** BL-031
- **Title:** Distinguish undo from restoring a snapshot
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `BUG`
- **Goal:** Prevent an ordinary undo from removing another writer's changes.
- **Scope:**
  - `src/ops.rs` in `restore`, `tests/edit.rs` in `dry_run_and_restore`, `plugin/skills/`, `docs/DESIGN.md`.
- **Reproduction:**
  1. Read `initial\n` in a text file as V1. Replace it with `our change` to produce V2.
  2. Append `other change\n` externally and read the new version V3.
  3. Send `anchor_edit` with `version` V3 and `restore` V1. The file reverts to V1 and loses both changes.
- **Acceptance Criteria:**
  - When the current file still equals the recorded result V2, undo restores its immediate predecessor V1.
  - When the file has advanced to V3, ordinary undo refuses to erase the external change even after a fresh read. Any arbitrary snapshot restore requires a distinct, explicit request.
  - When a snapshot is unavailable or the caller requests a dry run, no write occurs. The skill and protocol describe the same behavior.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `tests/undo.rs`: `an_undo_goes_back_one_edit_at_a_time` and `an_undo_keeps_the_work_of_others`, also after a fresh read and in dry runs. Difference: there is no request for the restore of any older version. A caller can write the text with `edits`. After a rename, an undo of the edits in the same call is not possible, as before.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-057: Preserve file permissions during rollback and restore

- **ID:** BL-057
- **Title:** Preserve file permissions during rollback and restore
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `BUG`
- **Goal:** Keep executable and private file modes across removal and recovery.
- **Scope:**
  - `src/batch.rs` in `undo` and `prepare`, `src/store.rs`, `tests/files.rs`, `docs/DESIGN.md`. The current protocol documents default permissions on recreation.
- **Reproduction:**
  1. On Unix, create `run.sh` with mode `0755` under umask `022`. Read it and submit three ordered file entries to remove it, create a file `dir` and create `dir/sub`.
  2. After the third entry fails, inspect the script. Its contents return but its mode is `0644`.
  3. Separately set the mode to `0700`, remove the script and restore its saved version. The restored file also has mode `0644`.
- **Acceptance Criteria:**
  - When a later write fails after removal, rollback restores bytes and permission bits. Exercise a forced write failure even if BL-063 rejects the original plan earlier.
  - When a user restores a removed file, the original mode survives. Tests cover `0755`, `0700` and `0600`. New files still respect the umask. Update the documented behavior.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `a_file_that_comes_back_keeps_its_mode` tests `0755`, `0700`, and `0600`, after an error and after `restore`, and a new file at the same path. Limit: if a different program removed the file, `restore` gives the default permissions.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-058: Distinguish case-only renames from existing symbolic links

- **ID:** BL-058
- **Title:** Distinguish case-only renames from existing symbolic links
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `BUG`
- **Goal:** Preserve existing destination entries when both paths resolve to the same file.
- **Scope:**
  - `src/store.rs` in `resolve_new` and `rename`, `tests/files.rs`. Related to BL-051.
- **Reproduction:**
  1. In a temporary workspace create `orig.txt` containing `Hi` and a symbolic link `alias.txt` pointing to `orig.txt`.
  2. Read the source version and request `rename_to: "alias.txt"`. The original name disappears and a regular file replaces the link.
- **Acceptance Criteria:**
  - When the destination is a symbolic link, preview and commit reject the move. The source bytes, link type and link target stay intact.
  - When only the case of the name of one directory entry changes, the supported rename still works. Test both cases on applicable file systems.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `a_rename_does_not_replace_a_link` tests a symbolic link, a hard link, and a change of the case only.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-060: Verify control-flow context during line relocation

- **ID:** BL-060
- **Title:** Verify control-flow context during line relocation
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `BUG`
- **Goal:** Avoid silently transferring an edit to a branch that executes under the opposite condition.
- **Scope:**
  - `src/edit.rs` in `same_place`, `src/lang.rs`, `tests/audit.rs`. Related to BL-025 and BL-044.
- **Reproduction:**
  1. Write `fn go(test: bool) {\n    if test {\n        prepare();\n        submit();\n        finish();\n    } else {\n        save();\n    }\n}\n` to `branch.rs`. Save the line 4 anchor and version.
  2. Externally replace the three statements in the true branch with `validate();`. Put the original three lines in the else branch in place of `save();`.
  3. Replace the original line 4 with `        simulate();` using the old version. Anchor moves the edit to line 6 inside the else branch.
- **Acceptance Criteria:**
  - When control-flow ownership changes, automatic verification and editing reject the stale target or require an explicit fresh selection. Include opposite branches and different match arms.
  - When only unrelated lines move and branch identity remains clear, a unique target still relocates. Record ambiguous cases separately in the relocation tests.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `tests/flow.rs` tests 20 cases in Rust, Go, TypeScript, JavaScript, Python, Ruby, and Clojure in both directions, the same cases with unrelated new lines, and changed conditions. The benchmark relocates 99.6% in valid code, as before, and finds no wrong place. Limits: two branches with equal conditions, and two closures, are not different.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-061: Respect language-specific identifier boundaries in substitute

- **ID:** BL-061
- **Title:** Respect language-specific identifier boundaries in substitute
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `BUG`
- **Goal:** Keep whole-word edits from rewriting other valid identifiers.
- **Scope:**
  - `src/edit.rs` in `substitute`, `src/lang.rs`, `tests/batch.rs`.
- **Reproduction:**
  1. Write `let foo = 1, $foo = 2, foo$bar = 3;\n` to `a.js` and read the version.
  2. Apply `{"op":"substitute","at":"*","find":"foo","text":"next"}`. The result contains `next`, `$next` and `next$bar`.
- **Acceptance Criteria:**
  - When the file is JavaScript or TypeScript, only the standalone `foo` changes. Cover leading and embedded dollar signs, underscores, digits and valid Unicode identifier continuations.
  - When the caller selects a file, a symbol or a line, the same identifier rules apply. Literal substitutions containing punctuation still work.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `substitute_knows_the_names_of_each_language` tests a full file and a line in JavaScript, TypeScript, Python, Ruby, and text. A symbol uses the same code. Limit: in Ruby, `save` matches in `save=`.
- **Completed:** 2026-12-22
- **Version:** Unreleased

### BL-062: Separate virtual snapshots from restorable file versions

- **ID:** BL-062
- **Title:** Separate virtual snapshots from restorable file versions
- **Status:** `DONE`
- **Priority:** `P1`
- **Type:** `BUG`
- **Goal:** Keep a caller's reconstructed view out of the history of actual disk states.
- **Scope:**
  - `src/batch.rs` in `prepare` and `known`, `src/store.rs`, `tests/unseen.rs`, `docs/DESIGN.md`. Related to BL-030 and BL-031.
- **Reproduction:**
  1. Read `x.rs` containing `fn first() {}\nfn second() { a(); }\n`. Change `a();` to `b();` externally.
  2. Replace the body of `first` with `hello();` using the old version. Save the returned virtual version V. Read the complete delta since V to obtain the disk version D.
  3. Send `version: D` and `restore: V` for this file. Anchor writes a combination that never existed on disk and discards `b();`.
- **Acceptance Criteria:**
  - When a version exists only as a virtual snapshot, ordinary restore rejects it for existing and missing files. Verification, rebase and delta reads can still use it.
  - When a snapshot represents a real observed or committed state, restoration follows the documented rules. Preserve that distinction if the same bytes also occur in a virtual snapshot.
- **Approval:** The user approved this item on 2026-12-22.
- **Result:** `a_text_that_was_never_on_the_disk_is_not_restored` tests an existing file, a missing file, a delta from such a text, and the same text on the disk later.
- **Completed:** 2026-12-22
- **Version:** Unreleased

## Archive Index

| Version | Date | Items | IDs | File |
| --- | --- | --- | --- | --- |
| 0.4.0 | 2026-12-22 | 7 | BL-035, BL-053 to BL-056, BL-068 to BL-069 | [`docs/backlog/v0.4.md`](docs/backlog/v0.4.md) |
| 0.3.0 | 2026-12-22 | 4 | BL-030, BL-034, BL-051 to BL-052 | [`docs/backlog/v0.3.md`](docs/backlog/v0.3.md) |
| 0.2.0 | 2026-12-22 | 7 | BL-016, BL-025 to BL-028, BL-049 to BL-050 | [`docs/backlog/v0.2.md`](docs/backlog/v0.2.md) |
| 0.1.0 | 2026-12-22 | 18 | BL-001 to BL-011, BL-015, BL-018 to BL-023 | [`docs/backlog/v0.1.md`](docs/backlog/v0.1.md) |
