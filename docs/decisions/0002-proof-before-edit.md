# 0002: Require a 32-bit proof for each edit

- **Status:** `ACCEPTED`
- **Date:** 2026-12-22
- **Backlog item:** BL-004

## Context

A line anchor must be short, because each line that is read has one. A short tag is a weak proof.
A wrong edit is worse than a rejected edit.

## Options

1. Longer tags, as Hashline: each line costs more tokens. A line still has no context, so it cannot move safely.
2. A checksum for each range, as TrueLine: safe. The agent must copy it for each edit, and a moved block needs a new read.
3. A file version for each call, with snapshots on the server: safe and short. A stale version needs the snapshot.

## Decision

Option 3, with option 2 for ranges and symbols that have no version. A tag stays as a check of the line number.

## Consequences

Moved anchors can be found from exact text and context. The server keeps snapshots in memory (64 MB).
After a restart, an old line anchor is rejected, and the agent must read again.
