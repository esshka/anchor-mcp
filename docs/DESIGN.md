# anchor-mcp Protocol

## 1. Purpose

Agents lose tokens when they read full files and when they repeat old text to replace it.
Agents damage files when they edit from an old view of the file.
`anchor-mcp` solves the two problems with anchors: short references to code that the server verifies before each write.

## 2. Anchors

| Level | Form | Example |
| --- | --- | --- |
| Line | `line:tag` | `43:kd` |
| Range | `line:tag-line:tag[@checksum]` | `42:ab-64:fx@8acd91ef` |
| Symbol | `path[@checksum]` | `UserService::authenticate@8acd91ef` |

- **Tag:** two letters from the `xxh3` hash of the line. Most letter pairs are one token.
- **Checksum:** 32 bits, 8 hex digits, of all the lines of the block.
- **Version:** 32 bits, 8 hex digits, of the bytes of the full file. A read, an outline, a search, and an edit show it as `path @version`.

Line endings are not part of a hash. All other characters are.
`::` and `.` are both valid between the parts of a symbol path. A short path is valid if only one symbol matches it.
A symbol includes the comments, attributes, and decorators directly above it. What `anchor_read` shows for a symbol is what `replace` changes.

## 3. Proof

An edit needs a 32-bit proof that the agent saw the current code. A tag is not a proof. It only finds a wrong line number.
The proof is one of these:

1. The `version` of the call is equal to the version of the file. All positions are then exact.
2. The `version` is old, but the server has the snapshot of it. The server then relocates the anchor (section 4).
3. The anchor has a checksum that agrees with the current code.

A line anchor has no checksum, so it always needs `version`.
If there is no proof, the server rejects the edit and writes nothing.

**What a version covers.** A version says that the caller knows the full file. After others changed a file, an edit or a check must not give the caller a version that covers these changes:

- After an edit from an old version, the server returns the version of a text that is not on the disk: the old version plus the edits of the caller. It is a snapshot as all others. An edit in code that others changed is then stale, also if the caller ignores the note `changed after your version`.
- The note is there too if others changed only empty lines or line endings, because the version is then different.
- `anchor_verify`, a dry run, and an error do not show the current version to a caller with an old one.
- An edit with a checksum only returns no version.
- `anchor_read` with `since` shows the difference and gives the current version. It does not cut long lines. If the difference is larger than the budget, the answer is `incomplete`: it shows no lines, keeps the old version, and gives the budget that is sufficient.

## 4. Smart rebase

The server keeps snapshots of the files that it showed or wrote. For an old version, it takes the exact target lines from the snapshot and finds them in the current file:

1. Take the target lines plus the context above: 1 to 8 lines, with a minimum of one line that has a letter or a digit.
   Use the shortest context that occurs exactly one time in the snapshot and one time in the current file.
2. Do the same with the context below. The start and the end of the file are context too.
3. The two results must give the same position. If one is missing, or they differ, reject.
4. The first and the last line must be in the same symbol as before, by its full name.
5. The conditions around the first and the last line must be the same: each `if`, `else`, `match`, `case`, loop, `try`, and their equivalents, with the text of the condition. In Swift, the `#if`, `#elseif`, and `#else` directives are conditions too. Without a grammar for the file, this step does not apply.
6. A line comparison of the old and the new text of that symbol must keep the target, at the same position.
   Without a symbol (a different language, or code outside symbols), the comparison is of the full files.

Steps 4 to 6 are necessary because the context can agree at a wrong place. If two agents exchange similar lines between two functions, steps 1 to 3 find the line in the wrong function. Version 0.1.0 had this error. Step 5 prevents the same error between two branches of one function.
Two branches with equal conditions, and two closures, are not different for step 5.
If the new file has syntax errors, its symbols are not reliable, and more edits are rejected.

One side is not sufficient. If an agent deletes a function, the `}` of the function above it gets the same lines below.
The random test in `tests/rebase.rs` found this error in the first version.

The old position is not evidence. The result line shows `moved 43 -> 58`.
If a line of the target changed, no window agrees, and the edit is rejected.

A symbol is found by its full path. Its checksum in the snapshot and in the current file must be equal. The snapshot tells which symbol a short name means, also if the call has a checksum.
In Rust, the full path of a method has the type arguments and the trait of its `impl`: `impl S<u8>::value`, `impl Clone for S::clone`. `S::value` is a short name for them. A method of `impl S` without type arguments has the full path `S::value`.
In Swift, the full path has the protocols and the `where` clause of the extension: `extension S: P::value`. In Kotlin, a member of a companion has the full path `S::Companion::make`. `S::value` and `S.make` are short names for them.
In C++, a definition outside its class has the name `A::f`, and an anonymous namespace has no name. A declaration and its definition in one file have the same name, so the server rejects it and gives the anchor of each.
If the file now has more or fewer symbols with this full path, and more than one, the edit is rejected: two blocks with `#[cfg]` can have equal names.

If the call has no version, or a version that the server does not know:

- A range with a checksum is accepted only at its old position, and only if its text is unique in the file.
- A symbol with a checksum is accepted only with its full name.

The server does not look for an older snapshot that agrees, because the caller can mean a newer read of the same text.

A symbol edit, with the exception of `substitute`, is rejected if other code is on its first or last line, or if its declaration has more names (`let a = 1, b = 2`).
In such a declaration, `substitute` at `a` changes only the name and the value of `a`. If `find` occurs only in the part of `b`, or in a part that belongs to all names, such as the type or the value of `a, b = f()`, the edit is rejected.

## 5. Edits

One call edits one or more files: `files: [{path, version, edits}]`. All edits in all files apply, or none.
An agent pays for each call with a new request to the model, so one call for a full task is important.

| `op` | Line or range | Symbol |
| --- | --- | --- |
| `replace` | Replaces the lines | Replaces the full symbol |
| `delete` | Deletes the lines | Deletes the full symbol |
| `insert_before`, `insert_after` | Inserts lines | Inserts lines |
| `replace_body` | Not valid | Replaces the text between the braces, the Python block, the Ruby code before `end`, or the Clojure code after the parameters |
| `substitute` | Changes `find` to `text` in the lines | Changes `find` to `text` in the symbol |

- All anchors refer to the file before the call. Overlapping edits are rejected.
- `text` has no line prefixes. One newline at the end is optional. An empty `text` is an error: use `delete`. For `replace` and `replace_body`, one newline is empty too. For an insert, it is an empty line.
- A read of a full file, a search, and a diff cut a line after 1000 characters and say so. A read of a line, a range, or a symbol shows all. An edit that removes the hidden part needs an anchor with the checksum of such a read, or a `text` that contains the hidden part.
- `replace_body` corrects the indentation if the first line does not have the indentation of the body. If it does, the text is used as it is.
- `substitute` changes each place where `find` occurs as a whole word: `line` does not match `newline`. In JavaScript and TypeScript, `foo` does not match `$foo`, `foo$bar`, or `#foo`. In Ruby, `save` does not match `save!`, `save?`, `@save`, or `$save`, but it matches `save` in `save=`. In Clojure, `user` does not match `user-id`, `user?`, or `->user`. `at: "*"` is the full file, and it needs the current version. If there is no match, the edit is rejected.
- `insert_after` at `0` inserts at the start of the file. It is the only anchor for an empty file.

Sequence: lock all files in path order, then for each file: load, find anchors, apply in memory, check syntax. If all files are correct, write them one after the other: write a temporary file, compare the target with the disk again, rename.

**More than one file.** A file system cannot change many files in one step. If one step fails, the server undoes the earlier ones. If a program reads the files between two renames, it can see a mix. If the server stops there, some files are new and some are old.

**Syntax check.** If the file had no syntax errors, a new one rejects the edit. If the file had errors, each error of the result must be an old one: at the same place in the code that did not change, or in a larger part that already had an error. The number of errors must not increase. A Python block without code is an error too, although the grammar accepts it. `allow_syntax_errors` disables the check, because a grammar can be older than the language.

**Create, rename, remove.** An entry of `files` can have `create`, `rename_to`, or `remove`.

| Field | Rule |
| --- | --- |
| `create` | The path must not exist, and no other new path of the call can be below it. Missing directories are made. A new syntax error rejects it |
| `rename_to` | Needs the current version. The new path must not exist. `edits` of the entry apply first. The permissions stay. If the new name has a different language, all the text must be correct in it |
| `remove` | Needs the current version. The snapshot stays, so `restore` can write the file again |

The existence of a path is checked again by the system during the write, so a file of a different program is never replaced. After an error, empty directories that the server made can stay. A file that Anchor removed gets its permissions back with its text.

**Restore.** `restore: "<version>"` undoes the last edit of the file. `version` must be the current version, it must be the result of an edit by this server, and `restore` must be the version on the disk directly before that edit. Thus an undo cannot remove the work of others. To undo more edits, go back one edit in each call. If the edit started from an old version, the error gives the correct version for `restore`.
If the file does not exist, no `version` is necessary, and each version that was on the disk is valid.
A text that was never on the disk (section 3) cannot be restored.

**Dry run.** `dry_run` does all steps except the write, and returns the diff.

**Size of a preview and an error.** Both obey the default budget of 8000 tokens. An error gives the reason of each edit first, and then the current lines at the first 5 rejected anchors. To see a preview that was cut, send its files in separate calls.

## 6. Output

```text
src/auth.rs @5b1f09aa
# UserService::authenticate 42:ab-44:fx@8acd91ef
42:ab|fn authenticate(user: &User) -> bool {
43:kd|    user.is_active
44:fx|}
```

| Mode of the plan | How to get it |
| --- | --- |
| `map` | `anchor_outline` with `map: true` |
| `outline` | `anchor_outline` |
| `compact` | `anchor_read` with `compact: true`: no line prefixes. Sufficient for symbol edits. |
| `full` | `anchor_read` with a path only |
| `delta` | `anchor_read` with `since: "<version>"`: only the changed lines |

`budget` is the maximum output in tokens, 8000 if the call does not give it. It is an estimate: the server does not count tokens, it takes 3 bytes for each one, which is higher than the usual count for code. The full answer obeys it: titles, code, errors, and the list of omitted targets. An answer can always have 300 bytes, so that a tiny budget still says what is missing.
The server stops at a full line and lists the targets that did not fit, in a form that the agent can send again. If the list is too long, it gives the number of the others. An answer with the text `(budget)` is not complete. A header and its first line go together, so a line is never below the title of a different file. If one long line is larger than the budget, the answer gives the budget that it needs.

## 7. Tools

`anchor_outline`, `anchor_read`, `anchor_search`, `anchor_edit`, `anchor_diff`, `anchor_verify`.
`anchor_diff` compares symbols with a Git revision: added, removed, renamed, signature, body.

The `glob` of `anchor_search` works as in ripgrep: `*.rs` agrees with a name in each directory, and `src/*.rs` starts at the working directory, also if the path of the call is `src`. For a path outside the working directory, it starts at that path. If no file agrees with the glob, the answer says so.
A search reads each file one time, and keeps a snapshot only of the files that it shows. Files that are too large, binary, or not UTF-8 are skipped.

If a symbol does not exist, the error gives at most 3 similar names. They are a help for the caller. The server never uses them as a target.

## 8. Security

- The MCP server opens files only below its roots: the start directory, or each `--root`. Symbolic links are resolved first. This matters because clients such as Codex do not put MCP servers in their sandbox.
- The CLI has no such limit. The user runs it directly.
- The server does not write in `.git`, because hooks and settings there can start programs, and it does not write `.claude/settings*`, because these files have the deny rules. New paths obey the roots and the deny rules in the same way as existing files.
- `anchor_diff` does not follow symbolic links. Git does not follow them, and the target can be a file that the caller must not see.
- Files larger than 10 MB, binary files, and files that are not UTF-8 are rejected. An edit with such a result is rejected before the first write, also in a dry run.
- The server and the CLI obey the `Read(...)` and `Edit(...)` deny rules of Claude Code, also when a different client starts them.
  They read the managed, user, project, and local settings again for each call. A blocked file is not in an outline, a search, or a diff.
  The rule applies to the path in the call and to the real file, so a symbolic link does not avoid it.
  On Windows, rules use the POSIX form of a path, as in Claude Code: `//c/a` is `C:\a`, and `//**/.env` applies to all drives.
  If a settings file is damaged, all calls fail, because the rules are not known.
- Without a deny rule, the server can read `.env` below a root. `ask` rules, `--settings` files, and rules that the system administrator sets with MDM are not read.

## 9. Limits

- A read of a part of a file gives the version of the full file. If others changed a different part, and the caller edits it by name, the server cannot know that the caller did not see it. `anchor_read` with `since` does not have this limit.
- If a different agent changes the line directly above or below a line target, the edit is rejected. Symbol anchors do not have this limit.
- If the same text with the same context on the two sides comes from a different place, a relocation accepts it. This needs very repetitive files.
- Between the last comparison and the rename there is a very short time in which a program that does not use the lock can write. That write is lost.
- A write replaces the inode. It keeps the permissions, but not hard links or extended attributes.
- `replace_body` can move the lines of a multi-line string when it corrects the indentation. Send correctly indented text to prevent this.
