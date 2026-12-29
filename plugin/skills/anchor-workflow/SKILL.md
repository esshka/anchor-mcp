---
name: anchor-workflow
description: How to read, search, edit, and review source files with the anchor tools (anchor_outline, anchor_read, anchor_search, anchor_edit, anchor_diff, anchor_verify) in place of Read, Grep, Edit, and git diff. Use this skill before you change existing code when these tools are available - to fix a bug, refactor, rename, rewrite or delete a function, edit many places, explore a large file, continue after a different agent or the user changed files, undo an edit, or review changed code - even if the user does not mention anchor. Use it also when an anchor edit was rejected or is stale.
---

# Anchor workflow

The anchor tools save tokens in two ways: you read only the code that you need, and you never repeat old code to replace it. The server checks each edit against the file, and rejects an edit if it is not certain that the code is the code that you saw.

If the tools are deferred, load them in one call: `ToolSearch("+anchor edit read search outline diff verify")`.

## Select the shortest path

| You know | Do |
| --- | --- |
| The symbol name | `anchor_read` `file::Symbol`, then `anchor_edit`. With `compact: true` there are no line anchors, so use it only to understand code or to replace all of a symbol |
| Some text in the line | `anchor_search`, then `anchor_edit` with `substitute` or a line anchor. No read is necessary |
| The file only | `anchor_outline`, then read the symbols that matter |
| The directory only | `anchor_outline` with `map: true`, or `anchor_search` |

Put all targets in one `anchor_read` call: `["a.rs::Foo::bar", "b.py:10-40"]`. For a small file, read the path without a range.

Use the built-in tools for files that are not text. Do not use the built-in Edit on a file that you edit with anchor: it needs its own Read first, so you pay twice.

## The version

A read, an outline, a search, and an edit show `path @version`. Send that `version` in `anchor_edit`. It proves that you saw the current file.

An edit returns the new version and the new anchors:

```text
src/auth.rs @9c01d2e4 (was @5b1f09aa)
1 43:kd-45:pw
```

Use `9c01d2e4` for the next edit of that file. A new read gives you nothing that you do not have, with one exception:

```text
src/auth.rs @1f77b0c2 (was @5b1f09aa)
1 43:kd-45:pw (moved 43 -> 58)
changed after your version: UserService::logout. Read this with `since` before you edit there
```

Somebody else changed the file. The version `1f77b0c2` is what you saw plus your edit, so you can continue with the code that you know. An edit in `logout` is rejected until you read it: `anchor_read` with `since: "1f77b0c2"`.

## Edit

```json
{"files": [
  {"path": "src/auth.rs", "version": "5b1f09aa", "edits": [
    {"op": "substitute", "at": "UserService::login", "find": "is_active", "text": "is_verified"},
    {"op": "replace", "at": "12:qe", "text": "const LIMIT: u32 = 10;"},
    {"op": "insert_after", "at": "UserService::logout", "text": "\n    fn reset(&mut self) {\n        self.count = 0;\n    }"}
  ]},
  {"path": "src/main.rs", "version": "0c77d1e2", "edits": [
    {"op": "replace_body", "at": "check", "text": "service.login(user)"}
  ]}
]}
```

Put all changes of the task in one call, for all files. They all apply, or none. All anchors refer to the files before the call, so line numbers do not shift.

Select the operation that needs the least text. Each line that you send again costs output tokens and can get an accidental change.

| Change | `op` and `at` |
| --- | --- |
| Some words | `substitute` with `find` and `text`, at a symbol, lines, or `*` for the full file |
| Some lines | `replace` with `42:ab` or `42:ab-48:fx` |
| Most of the logic, same signature | `replace_body` with a symbol. Send only the code inside the braces |
| All of a symbol | `replace` with a symbol |
| New code near a symbol | `insert_before` or `insert_after` with a symbol |
| Remove code | `delete`. An empty `text` is an error |
| First line, or an empty file | `insert_after` with `at: "0"` |

### Create, rename, and remove files

An entry in `files` can have one of these in place of `edits`. Put them in the same call as the edits that need them, for example a new module and the line that loads it.

| Change | Entry |
| --- | --- |
| New file | `{"path": "src/token.rs", "create": "full content"}`. Missing directories are made. The path must not exist |
| Rename or move | `{"path": "a.rs", "version": "…", "rename_to": "b/c.rs"}`. It can have `edits` too: they apply first |
| Remove | `{"path": "old.rs", "version": "…", "remove": true}` |

`rename_to` and `remove` need the current version, because they affect code that you possibly did not see. To get a removed file back, use `restore` with its old version and no `version`.

Details that cause errors:

- **`substitute` changes each occurrence in `at`, also in comments and strings.** It matches whole words only: `line` does not match `newline`, and in JavaScript or Ruby `foo` does not match `$foo` or `@foo`: they need their own edit. Use a longer `find` or a smaller `at` to change only one.
- **A symbol includes the comments, attributes, and decorators directly above it.** `replace` replaces them too, so send them again if they must stay. `replace_body` does not touch them.
- **In Python, the docstring is part of the body.** Include it in `replace_body`.
- **In Ruby, the `rescue` and `ensure` parts are in the body.** Send them again if they must stay. A method with `=` in place of `end` has no body: use `replace`.
- **In Clojure, the body is the code after the parameters, or all arities.** Do not send the last `)` of the form. The symbols are `def`, `defn`, `defn-`, `defmacro`, `defmulti`, `defmethod`, `defprotocol`, `defrecord`, `deftype`, and `deftest`. The name of a method has its dispatch value: `area :circle`. For other forms, such as `defroutes`, use line anchors.
- **In Clojure, `-`, `?`, `!`, `*`, `>`, and similar characters are part of a word.** To rename `User`, also change `->User` and `map->User`.
- **In Dart, a setter has the name `size=`.** A named constructor `P.named` has the path `P::named`.
- **In Swift and Kotlin, `V.f` finds `f` in an `extension V` and in the companion of `V` too.** Enum cases are not symbols. In Kotlin, `init` blocks, accessors, and secondary constructors have no body: use `replace`.
- **In C++, overloads have one name, and so do a declaration and its definition in one file.** The error gives an anchor for each: use it. If correct code gets a false syntax error, such as `void((a = 1, b))`, send `allow_syntax_errors`.
- **Only `replace_body` corrects the indentation.** For the other operations, send the exact indentation.
- **`insert_after` adds no empty line.** Start `text` with `\n` if you want one.
- **Copy anchors from an output.** The two letters are a hash. You cannot calculate them.
- `text` is code only, without the `42:ab|` prefixes.

Symbols work in Rust, Go, TypeScript, JavaScript, Python, Ruby, Clojure, Dart, Swift, Kotlin, and C++. In other files, use line anchors.

## If an edit is rejected

Nothing was written, so the file is safe. Read the reason:

| Reason | Do |
| --- | --- |
| `stale` | The code changed after you saw it. Read the changes with `since` and your version, then decide again with the new version. Do not send the old text without a check: it can remove the work of a different agent |
| `does not show` | The line is longer than 1000 characters, and you saw only its start. Read it as `path:line` or `path::symbol`, then send its anchor with the `@checksum` |
| `is ambiguous` | Use one of the full names or anchors in the error |
| `new syntax error` | Correct your code. Use `allow_syntax_errors` only if the grammar is wrong and the code is correct |
| `needs a known version` | Send the version from the latest output, or read the target again |
| `needs the current version` | `remove`, `rename_to`, `restore`, and `at: "*"` need it. Read the changes with `since`, then decide again |
| `blocked by a deny rule` | The user does not want you to see or change this file. Do not try a different tool. Tell the user if you need it |
| `already exists` | A new path never replaces a file. Read the file and edit it, or select a different path |
| `does not change Git data or Claude settings` | Tell the user. Do not use a different tool for it |
| `outside the allowed roots` | Use the built-in tools for that file, and tell the user about `--root` |

`(moved 43 -> 58)` in a result is not an error. A different agent moved the code, and the edit followed it.

## Files that changed

- To see what changed since your last output: `anchor_read` with `since: "<your version>"`. It returns only the changed lines, not the file. If the answer says `incomplete`, you have not seen the changes: repeat the call with the `budget` that it gives.
- An answer with `(budget)` is not complete. Send the targets after `omitted (budget):` in the next call.
- To check old anchors: `anchor_verify`.
- To undo your last edit: `anchor_edit` with the current `version` and `restore: "<was version>"`. It works while the server runs. To undo more edits, go back one edit in each call. If others changed the file after your edit, it is rejected, because it would remove their work: correct your code with `edits`.

## Rename a symbol

1. `anchor_search` with `regex: true` and `\bname\b` for the full project. Look for matches that are a different thing with the same name.
2. One `anchor_edit` with one entry for each file: `{"op": "substitute", "at": "*", "find": "name", "text": "new_name"}`. If a file has a different thing with this name, use symbols or lines in `at`.

The new name does not need a second search: `substitute` changes all of them, and it fails if there is nothing to change.

## Before you finish

Run `anchor_diff`. It lists the symbols that you added, removed, renamed, or changed. This finds accidental changes with few tokens. For the exact lines, use `text: true`. Then run the tests of the project: the syntax check does not check types or behavior.
