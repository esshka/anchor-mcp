# Changelog

This file records all notable changes to `anchor-mcp`.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
The version numbers follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
Section 2 of [`docs/PROTOCOLS.md`](docs/PROTOCOLS.md) gives the rules for this file.

## [Unreleased]

## [0.7.0] - 2026-12-29

### Added

- Use symbols, `replace_body`, and the syntax check in C++ files (`.cpp`, `.cc`, `.cxx`, `.h`, `.hpp`, `.hh`, `.hxx`, `.inl`, `.ipp`). [BL-077]
- Show similar names if a symbol does not exist. [BL-079]

### Changed

- Start a `glob` with a `/` at the working directory in `anchor_search`, as in ripgrep, and not at the path of the call. With the path `src`, use `src/ops/*.rs` or `**/ops/*.rs` in place of `ops/*.rs`. [BL-078]
- Skip large and binary files in a search before a full read. A 2 GB file next to the code used 2 GB of memory. [BL-037]

### Fixed

- Do not say `no matches` for the path `src` and the glob `src/**/*.rs`. If no file agrees with the glob, say so. [BL-078]
- Find a pattern with `^` in the first line of a file with a byte order mark. [BL-037]

### Security

- Obey absolute deny rules on Windows. Before, Anchor ignored `Read(//c/...)`, and `Read(//**/.env)` and `Read` applied to one drive only. [BL-076]

## [0.6.0] - 2026-12-22

### Added

- Use symbols, `replace_body`, and the syntax check in Dart, Swift, and Kotlin files (`.dart`, `.swift`, `.kt`, `.kts`). `V.f` finds a method in an `extension V` of Swift and in the companion of a Kotlin class. [BL-073]

## [0.5.1] - 2026-12-22

### Changed

- `budget` is the limit for the full answer, with errors and the list of omitted targets. An answer can always have 300 bytes. Previews and errors of `anchor_edit` have a limit of 8000 tokens. [BL-042]
- `anchor_diff` with `text: true` shows the lines of a new file. [BL-066]

### Fixed

- Reject a call that makes a file and also a path below it, before the first write and in a dry run. [BL-063]
- Do not add an empty line if one call deletes the last line and inserts after it, in a file without a line end. [BL-064]
- Say that a file changed if others changed only empty lines or line endings. [BL-065]
- Do not restore a text from a call that failed. [BL-067]

## [0.5.0] - 2026-12-22

### Added

- Use symbols, `replace_body`, and the syntax check in Clojure files (`.clj`, `.cljs`, `.cljc`, `.bb`). A method of `defmethod` has its dispatch value in the name: `area :circle`. In these files, `substitute` knows that `user` is not a word in `user-id`. [BL-070]

### Changed

- `restore` undoes only the last edit of a file. To undo more edits, go back one edit in each call. [BL-031]
- `substitute` knows the names of each language: `foo` does not match `$foo` or `#foo` in JavaScript and TypeScript, or `foo!`, `foo?`, `@foo`, and `$foo` in Ruby. [BL-061]
- A read of a line, a range, or a symbol shows long lines completely. An edit that removes text that a full read or a search does not show needs the checksum. [BL-043]
- `anchor_diff` compares the code, not the spaces. It shows a changed attribute as `declaration`. [BL-032]

### Fixed

- Do not remove the work of others with `restore`. Before, a caller that had read the new version could erase it. [BL-031]
- Do not restore a text that was never on the disk. [BL-062]
- Give a removed file its permissions back if it returns after `restore` or after an error. [BL-057]
- Do not replace a symbolic link that points to the renamed file. [BL-058]
- Do not move a line edit to a different branch, for example from `if` to `else`, or to the same branch after its condition changed. [BL-060]
- Do not empty a line, a symbol, or a file if `text` is only a newline. [BL-029]
- Do not call a changed attribute, text literal, or Python indentation harmless in `anchor_diff`. [BL-032]
- Reject a Python block without code, and a new syntax error that takes the place of an old one. [BL-033]
- Do not show a line below the title of a different file if the budget is small. [BL-041]
- Check a renamed file with the grammar of its new language. [BL-059]

## [0.4.0] - 2026-12-22

### Added

- Use symbols, `replace_body`, and the syntax check in Ruby files (`.rb`, `.rake`, `.gemspec`, `.ru`, `.rbi`). Names such as `User#save` work too. [BL-068]

### Changed

- `anchor_read` with `since` does not cut long lines. If the changes are larger than the budget, the answer shows no lines and no new version. It gives the budget that is sufficient. [BL-056]
- The full name of a method in a generic Rust `impl` has the type arguments: `impl S<u8>::value`. `S::value` still works if only one method matches. [BL-053]

### Fixed

- Do not let an edit of a Rust method reach an equal method of a different `impl`, for example `S<u16>` in place of `S<u8>`. Without a known version, a checksum needs the full name with the `impl`. [BL-053]
- Do not change `b` with a `substitute` at `a` in `const a = old(), b = old()`. [BL-054]
- Give the file its old text back if its rename fails after an edit. If this is not possible, name the files that keep the new state. Before, the answer was `nothing written`. [BL-055]
- Do not give the current version if `since` does not show all changes. Before, the caller could overwrite changes that it did not see. [BL-056]
- Reject an edit that makes a file binary or larger than 10 MB. Before, Anchor could not read its own result. [BL-035]

## [0.3.0] - 2026-12-22

### Added

- Create, rename, and remove files with `anchor_edit`: `create`, `rename_to`, and `remove`. They go in one call with edits, and all of them happen, or none. `restore` brings a removed file back. [BL-051]

### Changed

- After an edit of a file that others changed, the returned version covers only what the caller saw and its own edits. The answer names the other changes. Read them with `since` before you edit there. [BL-030]
- `anchor_verify`, dry runs, and errors do not show the current version to a caller with an old one. An edit with a checksum only returns no version. [BL-030]
- An entry of `files` without `edits` or a different change is an error. [BL-051]

### Fixed

- Do not overwrite the work of others after an edit of an old version. Before, the returned version accepted an edit in code that the caller did not see. [BL-030]

### Security

- Do not follow symbolic links in an automatic `anchor_diff`. Before, a link in the repository could show a file outside the roots, or a file with a deny rule. [BL-034]
- Do not write in `.git` or in `.claude/settings*`. [BL-051]

## [0.2.0] - 2026-12-22

### Added

- Edit many files with one `anchor_edit` call. All edits in all files apply, or none. [BL-049]
- Add the operation `substitute`, which changes only some words in a symbol, in lines, or in a file. [BL-049]

### Changed

- **Breaking:** `anchor_edit` and `anchor edit` take `files: [{path, version, edits, restore}]`. Before, `path`, `version`, `edits`, and `restore` were at the top level. Update the plugin and the binary together. [BL-049]

### Fixed

- Do not move a line or range edit to a different function that has similar lines. [BL-025]
- Do not let a short symbol name with a checksum select a different symbol. Without a known version, a symbol checksum needs the full name. [BL-026]
- Do not use an older snapshot to place a range that has a checksum but no version. Send `version` if the range moved. [BL-027]
- Reject `replace` and `delete` of a symbol that shares a line or a declaration with other code. Before, the other code was deleted. [BL-028]

## [0.1.0] - 2026-12-22

### Added

- Add `anchor_read` with line, range, and symbol targets, and the roots of the server. [BL-002]
- Add `anchor_outline` and symbol anchors for Rust, Go, TypeScript, JavaScript, and Python. [BL-003]
- Add `anchor_edit`: atomic batches, five operations, a syntax check, and a dry run. [BL-004]
- Relocate anchors when a different program moves the code. Reject them when the code changed. [BL-005]
- Add `anchor_search` and `anchor_verify`. [BL-006]
- Add token budgets, `since` for deltas, and `restore` to undo an edit. [BL-007]
- Add `anchor_diff` for changed symbols against a Git revision. [BL-008]
- Add the MCP server `anchor mcp` and the CLI commands. [BL-009]
- Add the setup and the agent instructions for Codex. [BL-010]
- Add the setup and the agent instructions for Claude Code. [BL-019]
- Add a plugin for Claude Code and Codex with the server, a workflow skill, and a session reminder. [BL-020]
- Obey the `Read` and `Edit` deny rules of Claude Code in all tools and in the CLI. If a settings file is damaged, all calls fail. [BL-015]
- Publish the project with the MIT license. Install it from `github.com/esshka/anchor-mcp`. [BL-018]
- Require Rust 1.90 or later, because `tree-sitter` needs it. The documents said 1.89. [BL-022]

[0.7.0]: https://github.com/esshka/anchor-mcp/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/esshka/anchor-mcp/compare/v0.5.1...v0.6.0
[0.5.1]: https://github.com/esshka/anchor-mcp/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/esshka/anchor-mcp/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/esshka/anchor-mcp/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/esshka/anchor-mcp/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/esshka/anchor-mcp/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/esshka/anchor-mcp/releases/tag/v0.1.0
