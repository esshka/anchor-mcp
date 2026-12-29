# Architecture

Version: 0.6.0. `docs/DESIGN.md` gives the behavior. This file gives the code structure.

## 1. Modules

| Module | Content | I/O |
| --- | --- | --- |
| `doc.rs` | `Doc`: one immutable file version, its lines, hashes, tags, and lazy symbols | No |
| `anchor.rs` | The parser for anchors, versions, and targets | No |
| `substitute.rs` | The operation `substitute`, and the characters of a name in each language | No |
| `flow.rs` | The conditions, loops, and cases around a place, for relocation | No |
| `syntax.rs` | The syntax errors, and the check that an edit adds none | No |
| `tokens.rs` | The code without its format, for `anchor_diff` | No |
| `symbol.rs` | The names of a symbol, similar names, and the parts of a declaration with more names | No |
| `lang.rs` | `tree-sitter`: symbols for 11 languages | No |
| `clojure.rs` | The definitions and the name characters of Clojure | No |
| `cpp.rs` | The declarations of C++, and its false syntax errors | No |
| `mobile.rs` | The declarations of Dart, Swift, and Kotlin | No |
| `locate.rs` | The relocation of lines from an old version | No |
| `edit.rs` | Anchor resolution, the edit plan, and the new text | No |
| `diff.rs` | The semantic diff of two `Doc` values | No |
| `render.rs` | Lines, line diffs, and the token budget | No |
| `deny.rs` | The deny rules of Claude Code | Yes |
| `store.rs` | `Workspace`: roots, snapshots, locks, atomic writes | Yes |
| `ops.rs` | The operations read and verify | Yes |
| `batch.rs` | The operation edit: edits, new files, renames, and removals in one call | Yes |
| `review.rs` | The operations outline, search, diff. Uses the Git CLI | Yes |
| `mcp.rs`, `main.rs` | The MCP server and the CLI. No logic | Yes |

## 2. Data flow of an edit

`batch::edit` → `store.lock` for all paths → `prepare` for each file (`store.load` → `edit::plan` → `edit::apply` → `Doc::after` → syntax check) → `write_all` (`store.replace`, `create`, `rename`, or `remove`, with `undo` of the earlier files after an error).

## 3. Cache

`Workspace` keeps `Arc<Doc>` values, up to 64 MB of source text, the oldest use first out.
The key is the path and the version, so an entry is never stale. Each load reads the file and compares the bytes. A search keeps only the files that it shows.
The same list is the snapshot store for relocation, deltas, and restore. After an edit of an old version, it also has a text that was never on the disk: what the caller saw, plus its edits. Such a text is marked, and `restore` refuses it. Each result of an edit has the version before it, for an undo. Symbols are parsed one time for each version.

## 4. Add a language

1. Add the grammar crate to `Cargo.toml`.
2. Add a `Lang` value, the file extensions, the grammar, and the indentation in `lang.rs`.
3. Add a `classify` function: the node kinds, the name, the body, and the members.
4. Add the language to `outline_of_each_language` in `tests/tools.rs`.

## 5. Glossary

| Term | Meaning |
| --- | --- |
| Anchor | A reference to a line, a range, or a symbol |
| Tag | Two letters from the hash of a line |
| Checksum | 32 bits of the lines of a block |
| Version | 32 bits of a full file |
| Snapshot | An old version that the server has in memory |
| Proof | The version or the checksum that shows that the agent knows the current code |
| Relocation | The search for the new position of an anchor |
