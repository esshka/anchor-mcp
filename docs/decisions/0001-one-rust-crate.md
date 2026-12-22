# 0001: Use one Rust crate with few dependencies

- **Status:** `ACCEPTED`
- **Date:** 2026-12-22
- **Backlog item:** BL-001

## Context

The first plan has 9 crates and 14 main dependencies. The project has one binary and one library user.

## Options

1. A workspace with 9 crates: clear borders. More manifests, slower builds, and public APIs between parts that always change together.
2. One crate with modules: less code. The borders are only modules.

## Decision

Option 2. `docs/RESEARCH.md` section 4 gives the reason for each dependency that was removed.

## Consequences

The code is easy to change. If a second program needs only the core, move the modules to a crate then.
