<!-- Codex: copy to AGENTS.md or ~/.codex/AGENTS.md. Claude Code: copy to CLAUDE.md or ~/.claude/CLAUDE.md. -->
## File access

- Use `anchor_outline` and `anchor_search` to find code. Use `anchor_read` with `path::Symbol` to read it. Do not read full files.
- Use `anchor_edit` for changes to existing files. Send the `@version` from the latest output.
- If you know the symbol name, use `replace_body`, `replace`, or `delete` with that name. Read it first with `compact: true`.
- After an edit, use the new version from its output. Do not read the file again.
- Do not mix `anchor_edit` with the built-in edit tool in one file. The built-in tool can then ask for a new read.
- Use the built-in tools to create files.
- If an edit is rejected, read the current lines in the error, then send a corrected edit.
