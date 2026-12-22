# AGENTS.md

This file is the primary contract for all agents in this repository.

## 1. Project Overview

`anchor-mcp` is an MCP server and a CLI that let coding agents read and edit source files with verified anchors.

Stack: Rust, `rmcp`, `tree-sitter`. `docs/decisions/` gives the reasons.

| File | Purpose |
| --- | --- |
| `src/` | The library and the `anchor` binary. |
| `tests/` | The integration tests. |
| `examples/bench.rs` | The latency and relocation benchmark. |
| `bench/` | The token script, the live test with real agents, and all results. |
| `plugin/` | The plugin for Claude Code and Codex: server, skill, session reminder. |
| `.claude-plugin/` | The marketplace file that points to `plugin/`. |
| `integrations/` | The instructions that users copy for Codex and Claude Code. |
| `docs/index.html` | The landing page for GitHub Pages. The demo has real server output. |
| `docs/DESIGN.md` | The protocol: anchors, proof, rebase, edits, output formats. |
| `docs/ARCHITECTURE.md` | The modules, the data flow, the cache, and the glossary. |
| `docs/RESEARCH.md` | The study of Hashline and TrueLine, and the changes to the first plan. |
| `docs/decisions/` | The decision records. |
| `docs/PROTOCOLS.md` | The style, changelog, backlog, git, release, and decision rules. |
| `BACKLOG.md` | The planned and the completed items. |
| `docs/backlog/` | The completed items of each release. |
| `CHANGELOG.md` | The changes that a user sees. |
| `scripts/check_project.py` | The check of the backlog and the changelog. |
| `.github/workflows/check.yml` | CI: `make check` on Linux and macOS, and a build with the oldest Rust version. |
| `Makefile` | The one check command `make check`. |
| `LICENSE` | The MIT license. |
| `README.md` | The quick start for persons. |

## 2. Workflow Rules

1. Read `BACKLOG.md` before you start work. Implement only items with the status `READY`.
2. Run `make check` before you say that the work is complete.
3. Move the completed item to `Completed (Unreleased)`. Update `CHANGELOG.md` if the user sees the change.
4. Obey `docs/PROTOCOLS.md`.

## 3. Rules That the Code Does Not Show

1. A line tag is an attention check, not a proof. Never accept an edit on a tag only. `docs/DESIGN.md` section 3 gives the reason.
2. A wrong relocation is worse than a rejected edit. If there is doubt, reject.
3. `anchor mcp` uses stdout for JSON-RPC. Do not print to stdout from the library.
4. The tool descriptions cost tokens in each session. Keep them short. Keep six tools or fewer.
5. A skill alone is not sufficient: in tests, agents ignored it and used their built-in tools. Keep the session reminder and `alwaysLoad` in `plugin/`.
6. If you change a tool or a parameter, change `plugin/skills/`, `integrations/instructions.md`, `README.md`, and `docs/index.html` too.
7. Keep each source file under 700 lines.

## 4. Verification Commands

| Check | Command |
| --- | --- |
| All checks | `make check` |
| One test | `cargo test <name>` |
| Latency and rebase benchmark | `cargo run --release --example bench` |
| Live test with agents. Costs money | `python3 bench/live.py` shows the commands |
| Start the server | `cargo run -- mcp` |

## 5. Definition of Done

- [ ] Each acceptance criterion has a test, or a written manual check in `Result`.
- [ ] `make check` passes, and no test is skipped.
- [ ] `docs/DESIGN.md` and `docs/ARCHITECTURE.md` agree with the code.
- [ ] `BACKLOG.md` and `CHANGELOG.md` are current.
