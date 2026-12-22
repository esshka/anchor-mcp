---
name: anchor-workflow
description: How to read, search, edit, and review source files with the anchor tools (anchor_outline, anchor_read, anchor_search, anchor_edit, anchor_diff, anchor_verify) in place of Read, Grep, Edit, and git diff. Use this skill before you change existing code when these tools are available - to fix a bug, refactor, rename, rewrite or delete a function, edit many places, explore a large file, continue after a different agent or the user changed files, undo an edit, or review changed code - even if the user does not mention anchor. Use it also when an anchor edit was rejected or is stale.
---

# Anchor workflow

The anchor tools save tokens in two ways: you read only the code that you need, and you never repeat old code to replace it. The server checks each edit against the file, so an edit cannot land on the wrong code.

If the tools are deferred, load them in one call: `ToolSearch("+anchor edit read search outline diff verify")`.

## Select the shortest path

| You know | Do |
| --- | --- |
| The symbol name | `anchor_read` `file::Symbol` with `compact: true`, then `anchor_edit` by name |
| Some text in the line | `anchor_search`, then `anchor_edit` with the line anchor. No read is necessary |
| The file only | `anchor_outline`, then read the symbols that matter |
| The directory only | `anchor_outline` with `map: true`, or `anchor_search` |

Put all targets in one `anchor_read` call: `["a.rs::Foo::bar", "b.py:10-40"]`. For a small file, read the path without a range.

Use the built-in tools to create files, and for files that are not text. Do not use the built-in Edit on a file that you edit with anchor: it needs its own Read first, so you pay twice.

## The version

Each output starts with `path @version`. Send that `version` in `anchor_edit`. It proves that you saw the current file.

An edit returns the new version and the new anchors:

```text
src/auth.rs @9c01d2e4 (was @5b1f09aa)
1 43:kd-45:pw
```

Use `9c01d2e4` for the next edit of that file. A new read gives you nothing that you do not have.

## Edit

```json
{"path": "src/auth.rs", "version": "5b1f09aa", "edits": [
  {"op": "replace_body", "at": "UserService::authenticate", "text": "user.is_active && user.verified"},
  {"op": "replace", "at": "12:qe", "text": "const LIMIT: u32 = 10;"},
  {"op": "insert_after", "at": "UserService::logout", "text": "\n    fn reset(&mut self) {\n        self.count = 0;\n    }"}
]}
```

Put all changes of one file in one call. They all apply, or none. All anchors refer to the file before the call, so line numbers do not shift between them.

| Change | `op` and `at` |
| --- | --- |
| New logic, same signature | `replace_body` with a symbol. Send only the code inside the braces |
| New signature, or a change of the comment or attributes | `replace` with a symbol |
| Some lines in a long function | `replace` with `42:ab` or `42:ab-48:fx` |
| New code near a symbol | `insert_before` or `insert_after` with a symbol |
| Remove code | `delete`. An empty `text` is an error |
| First line, or an empty file | `insert_after` with `at: "0"` |

Details that cause errors:

- **A symbol includes the comments, attributes, and decorators directly above it.** `replace` replaces them too, so send them again if they must stay. `replace_body` does not touch them.
- **In Python, the docstring is part of the body.** Include it in `replace_body`.
- **Only `replace_body` corrects the indentation.** For the other operations, send the exact indentation.
- **`insert_after` adds no empty line.** Start `text` with `\n` if you want one.
- **Copy anchors from an output.** The two letters are a hash. You cannot calculate them.
- `text` is code only, without the `42:ab|` prefixes.

Symbols work in Rust, Go, TypeScript, JavaScript, and Python. In other files, use line anchors.

## If an edit is rejected

Nothing was written, so the file is safe. Read the reason:

| Reason | Do |
| --- | --- |
| `stale` | The code changed after you saw it. The error shows the current lines and version. Look at the change, then decide again. Do not send the old text without a check: it can remove the work of a different agent |
| `is ambiguous` | Use one of the full names or anchors in the error |
| `new syntax error` | Correct your code. Use `allow_syntax_errors` only if the grammar is wrong and the code is correct |
| `needs a known version` | Send the version from the latest output, or read the target again |
| `blocked by a deny rule` | The user does not want you to see or change this file. Do not try a different tool. Tell the user if you need it |
| `outside the allowed roots` | Use the built-in tools for that file, and tell the user about `--root` |

`(moved 43 -> 58)` in a result is not an error. A different agent moved the code, and the edit followed it.

## Files that changed

- To see what changed since your last output: `anchor_read` with `since: "<your version>"`. It returns only the changed lines, not the file.
- To check old anchors: `anchor_verify`.
- To undo your last edit: `anchor_edit` with the current `version` and `restore: "<was version>"`. It works while the server runs, and only if nobody edited the file after you.

## Rename a symbol

There is no rename tool. Use `anchor_search` with `regex: true` and `\bname\b` for the full project. Then make one `anchor_edit` for each file, with one `replace` for each matching line. Search again to make sure that nothing remains.

## Before you finish

Run `anchor_diff`. It lists the symbols that you added, removed, renamed, or changed. This finds accidental changes with few tokens. For the exact lines, use `text: true`. Then run the tests of the project: the syntax check does not check types or behavior.
