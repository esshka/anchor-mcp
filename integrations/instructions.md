<!-- Codex: copy to AGENTS.md or ~/.codex/AGENTS.md. Claude Code: copy to CLAUDE.md or ~/.claude/CLAUDE.md. Not necessary with the plugin. -->
## File access

- Find code with `anchor_search` or `anchor_outline`. The matches have anchors: if they show sufficient code, edit now and do not read.
- Read only what you must understand: `anchor_read` with all targets in one call, for example `["a.rs::Type::method", "b.rs:10-40"]`.
- Change existing files with one `anchor_edit` for the full task: all files in `files`, each with its `@version` from the latest output.
- Send as little text as possible. For some words, use `substitute` with `find` and `text`. For some lines, use `replace` with line anchors. Use `replace_body` or `replace` with a symbol only if most of it changes.
- To rename: one `anchor_search`, then one `anchor_edit` with a `substitute` at `*` for each file.
- An edit that succeeds is complete. Do not read the file again. The output has the new version.
- If an edit is rejected, nothing is written. The error shows the reason and, for lines, the current code.
- Use shell commands for all other work, and to create files.
