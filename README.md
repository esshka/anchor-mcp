# anchor-mcp

[Website](https://esshka.github.io/anchor-mcp/)

Anchor is an MCP server and a CLI that let coding agents, such as Claude Code and Codex, read less code and edit it safely.

## What Anchor does

Most agents change a file in this way: read all of it, copy the old text, and send the new text. This has two problems.

- **It costs tokens.** The agent reads code that it does not need, and writes old code again only to find it.
- **It can damage code.** If the user or a different agent changed the file after the read, the edit can land on old or wrong code.

Anchor gives the agent short references, called anchors. Each line that it reads has one:

```text
src/auth.rs @5b1f09aa
42:ab|fn authenticate(user: &User) -> bool {
43:kd|    user.is_active
44:fx|}
```

To change the function, the agent sends the name or the anchor, the file version, and only the new code:

```json
{"files": [{"path": "src/auth.rs", "version": "5b1f09aa", "edits": [
  {"op": "replace_body", "at": "authenticate", "text": "user.is_active && user.verified"}
]}]}
```

One call can change many files. To change only some words, for example in a rename, the agent sends the old and the new words, and not the code around them.

One call can also create, rename, and remove files:

```json
{"files": [
  {"path": "src/token.rs", "create": "pub struct Token;\n"},
  {"path": "src/auth.rs", "version": "5b1f09aa", "rename_to": "src/auth/login.rs"},
  {"path": "src/old_auth.rs", "version": "77e0c1d3", "remove": true}
]}
```

A new path never replaces a file, and a file is removed or renamed only if it did not change after the read. All changes of the call happen, or none.

Before the write, Anchor does these checks:

1. **Is the code the same as the agent saw?** If not, Anchor rejects the edit and writes nothing.
2. **Did other code in the file change?** Then the answer names it, and the agent cannot edit there before it reads the change.
3. **Did the code move?** Then the edit follows it, but only in the same function, and only if the place is certain.
4. **Does the edit add a syntax error?** Then Anchor rejects it.

Anchor can also show the outline of a file, only the lines that changed since the last read, and the symbols that changed since a Git revision.

Symbol names work in Rust, Go, TypeScript, JavaScript, Python, Ruby, Clojure, Dart, Swift, Kotlin, and C++. Line and range anchors work in all UTF-8 files.

## Comparison

| | Anchor | [Hashline](https://github.com/quangdang46/hashline) | [TrueLine](https://github.com/rjkaes/trueline-mcp) |
| --- | --- | --- | --- |
| Edit a function by name | Yes | No | No |
| Function boundaries | From the syntax tree | Estimated from braces or indentation | No block edits |
| What a range edit checks | Every line | The first line | Every line that was read |
| If the code moved | Follows it, if it is in the same function and the code around it agrees | Rejects, and asks for a new read | Rejects, and asks for a new read |
| New syntax errors | Rejected before the write | Not checked | Not checked |
| How it writes | Atomic, always with a lock | Directly, lock optional | Atomic, no lock |
| Undo an edit | Yes, one edit at a time, while the server runs | No | No |
| File outline | 11 languages | No | 19 languages |
| Diff by symbol | Yes | No | Yes |
| Read only what changed | Yes | No | No |
| Token limit for output | Yes | No | No |
| Obeys Claude deny rules | Yes | No | Yes |
| Create, rename, or remove files | Yes, together with edits: all or none | Yes, one file in each call | No |
| Tools | 6 | 8 | 6 |
| Written in | Rust | Rust | TypeScript |

This is for the MCP servers, from the source of Anchor 0.7.0 on 2026-12-29, and of Hashline 0.10.0 and TrueLine 2.13.1 on 2026-12-22.

Tokens for the same six tasks, made by a script:

| | Anchor | Hashline | TrueLine | Full reads, text replace | Grep, partial reads, text replace |
| --- | ---: | ---: | ---: | ---: | ---: |
| Tokens in | 2,118 | 15,449 | 7,743 | 22,313 | 6,137 |
| Tokens out | 373 | 547 | 610 | 1,702 | 1,885 |

The script is an ideal agent. Real sessions give smaller differences. These are graded sessions with 5 coding tasks, in clients without other plugins or skills, compared with the built-in tools:

| | Cost | Output tokens | Time |
| --- | ---: | ---: | ---: |
| Claude Code with Anchor | 15% less | 49% less | 38% less |
| Claude Code with TrueLine | 4% less | 21% less | 10% less |
| Claude Code with Hashline | 11% more | 37% less | 26% less |
| Codex with Anchor | not known | 10% less | 5% less |

All results were correct in each setup. The Anchor numbers are from a build before `v0.2.0`, which already had edits of many files. TrueLine and Hashline are from an earlier run of the same test. In Claude Code, Anchor saves most in a rename or a feature in many files, and small edits cost about the same. In Codex, Anchor is about equal to the built-in tools: it writes less, but it reads 9% more new and 17% more cached tokens.

[`bench/RESULTS.md`](bench/RESULTS.md) has the method, the limits, and all results.

## Install

You need Rust 1.90 or later, and Git for `anchor_diff`. Anchor is tested on Linux and macOS. It is not tested on Windows.

```sh
cargo install --git https://github.com/esshka/anchor-mcp
```

This installs the binary `anchor`. In a clone, use `cargo install --path .`.

Then install the plugin. It has the MCP server, a skill, and a short reminder at the start of a session. The reminder blocks nothing.

**Claude Code:**

```sh
claude plugin marketplace add esshka/anchor-mcp
claude plugin install anchor@anchor
```

**Codex:**

```sh
codex plugin marketplace add esshka/anchor-mcp
codex plugin add anchor@anchor
```

**Without the plugin:** use `claude mcp add --scope user anchor -- anchor mcp` or `codex mcp add anchor -- anchor mcp`. Then copy [`integrations/instructions.md`](integrations/instructions.md) to your `CLAUDE.md` or `AGENTS.md`. Without instructions, agents usually continue to use their built-in tools. Do not use this together with the plugin.

**Other clients:** use the command `anchor` with the argument `mcp`.

The server opens files only below its start directory. To allow more, for example a Git worktree, use `anchor mcp --root . --root ../other`.

**Update:** update the program and the plugin together, because the skill describes the tools of the same version. Then start a new session.

```sh
cargo install --git https://github.com/esshka/anchor-mcp --force
claude plugin marketplace update anchor && claude plugin update anchor@anchor
```

## Tools

| Tool | Purpose |
| --- | --- |
| `anchor_outline` | Symbols, signatures, and line ranges of files or directories |
| `anchor_read` | Lines, ranges, or symbols, with anchors |
| `anchor_search` | Matches with anchors, ready for an edit |
| `anchor_edit` | Edits, new files, renames, and removals in one call: all or none. Dry run and restore |
| `anchor_diff` | Symbols that changed since a Git revision |
| `anchor_verify` | Checks old anchors, and lists syntax errors |

## Command line

```sh
anchor outline src
anchor read src/auth.rs::authenticate
anchor search "is_active" src
anchor edit < edit.json
anchor diff
```

`anchor edit` reads the JSON of the examples above from stdin. The CLI has no memory between calls. Thus the rebase of line anchors, `since`, and `restore` work only in the MCP server.

## Block files

Anchor obeys the `Read` and `Edit` deny rules of Claude Code, also when you use it from Codex. To keep secrets away from it, add rules to `~/.claude/settings.json` or to `.claude/settings.json` of the project:

```json
{"permissions": {"deny": ["Read(.env)", "Read(.env.*)", "Read(secrets/**)"]}}
```

The rules apply immediately. [The Claude Code documentation](https://code.claude.com/docs/en/permissions) has the format.

## Limits

- Anchor can read files such as `.env` below its start directory, unless a rule blocks them. See [Block files](#block-files).
- It works with UTF-8 text files up to 10 MB. Use a shell command for binary files and for directories.
- It does not change files in `.git` or the Claude settings, which have the deny rules.
- `restore` undoes only the last edit of a file. If others changed the file after it, Anchor refuses, so their work stays.
- If an agent reads only a part of a file, Anchor cannot know that it did not see the rest.
- The syntax check does not check types or behavior.

[`docs/DESIGN.md`](docs/DESIGN.md) section 9 has the other limits.

## Documents

- [`docs/DESIGN.md`](docs/DESIGN.md): the protocol
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md): the code
- [`docs/RESEARCH.md`](docs/RESEARCH.md): the study of Hashline and TrueLine
- [`BACKLOG.md`](BACKLOG.md), [`CHANGELOG.md`](CHANGELOG.md)

## License

[MIT](LICENSE)
