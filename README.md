# anchor-mcp

An MCP server and a CLI that let coding agents read less and edit safely.

- **Verified edits.** The agent sends a short anchor, not the old text. The server checks it against the file before each write.
- **Three anchor levels.** A line (`43:kd`), a range (`42:ab-64:fx`), or a symbol (`UserService::authenticate`).
- **Smart rebase.** If a different agent moved the code, the edit follows it. If the code changed, or the place is not certain, the edit is rejected.
- **Syntax check.** An edit that adds a syntax error does not reach the disk.
- **Less output.** Outlines, token budgets, and deltas that show only what changed.

Symbols work in Rust, Go, TypeScript, JavaScript, and Python. Line and range anchors work in all UTF-8 files.

## Install

You need Rust 1.89 or later.

```sh
cargo install --path .
```

This installs the binary `anchor`.

Then install the plugin. It has the MCP server, a skill, and a short reminder at the start of a session. The reminder blocks nothing.

**Claude Code:**

```sh
claude plugin marketplace add /path/to/anchor-mcp
claude plugin install anchor@anchor
```

**Codex:**

```sh
codex plugin marketplace add /path/to/anchor-mcp
codex plugin add anchor@anchor
```

**Without the plugin:** use `claude mcp add --scope user anchor -- anchor mcp` or `codex mcp add anchor -- anchor mcp`. Then copy [`integrations/instructions.md`](integrations/instructions.md) to your `CLAUDE.md` or `AGENTS.md`. Without instructions, agents usually continue to use their built-in tools. Do not use this together with the plugin.

**Other clients:** use the command `anchor` with the argument `mcp`.

The server opens files only below its start directory. To allow more, for example a Git worktree, use `anchor mcp --root . --root ../other`.

## Tools

| Tool | Purpose |
| --- | --- |
| `anchor_outline` | Symbols, signatures, and line ranges of files or directories |
| `anchor_read` | Lines, ranges, or symbols, with anchors |
| `anchor_search` | Matches with anchors, ready for an edit |
| `anchor_edit` | Edits in one file: all or none. Dry run and restore |
| `anchor_diff` | Symbols that changed since a Git revision |
| `anchor_verify` | Checks old anchors, and lists syntax errors |

## Example

```console
$ anchor read src/auth.rs::authenticate
src/auth.rs @5b1f09aa
# authenticate 42:ab-44:fx@8acd91ef
42:ab|fn authenticate(user: &User) -> bool {
43:kd|    user.is_active
44:fx|}

$ anchor edit <<'JSON'
{"path": "src/auth.rs", "version": "5b1f09aa",
 "edits": [{"op": "replace_body", "at": "authenticate", "text": "user.is_active && user.verified"}]}
JSON
```

The CLI has no memory between calls. Thus the rebase of line anchors, `since`, and `restore` work only in the MCP server.

## Measurements

[`bench/RESULTS.md`](bench/RESULTS.md) has the numbers, the method, and the limits.

## Documents

- [`docs/DESIGN.md`](docs/DESIGN.md): the protocol
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md): the code
- [`docs/RESEARCH.md`](docs/RESEARCH.md): the study of Hashline and TrueLine
- [`BACKLOG.md`](BACKLOG.md), [`CHANGELOG.md`](CHANGELOG.md)
