<!-- Copy this section to the AGENTS.md of your project, or to ~/.codex/AGENTS.md. -->
## File access

- Use `anchor_outline` and `anchor_search` to find code. Use `anchor_read` with `path::Symbol` to read it. Do not read full files.
- Use `anchor_edit` for changes to existing files. Send the `@version` from the latest output.
- If you know the symbol name, use `replace_body`, `replace`, or `delete` with that name. Read it first with `compact: true`.
- After an edit, use the new version from its output. Do not read the file again.
- If an edit is rejected, read the current lines in the error, then send a corrected edit.
