# Changelog

This file records all notable changes to `anchor-mcp`.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
The version numbers follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
Section 2 of [`docs/PROTOCOLS.md`](docs/PROTOCOLS.md) gives the rules for this file.

## [Unreleased]

### Added

- Use symbols, `replace_body`, and the syntax check in Ruby files (`.rb`, `.rake`, `.gemspec`, `.ru`, `.rbi`). Names such as `User#save` work too. [BL-068]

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

[0.3.0]: https://github.com/esshka/anchor-mcp/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/esshka/anchor-mcp/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/esshka/anchor-mcp/releases/tag/v0.1.0
