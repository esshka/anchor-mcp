# anchor-mcp Protocols

This document defines seven protocols. All agents and all persons in this repository must obey them.

## 1. Style Protocol

### 1.1 Scope

Obey this protocol in all documentation files, changelog entries, backlog items, commit messages, and pull request texts.
Code blocks, code names in backticks, file paths, URLs, and command lines are not prose.

### 1.2 Rules

1. Write short, plain sentences. Use the active voice.
2. Use the imperative for instructions, rules, commit subjects, and changelog entries.
3. Use one word for one meaning. Use the terms of the glossary in `docs/ARCHITECTURE.md`.
4. Do not use filler words: `just`, `simply`, `basically`, `really`, `very`.
5. Write numbers and names exactly. Put code names in backticks.

## 2. Changelog Protocol

1. Base `CHANGELOG.md` on the Keep a Changelog format.
2. Use Semantic Versioning in the form `MAJOR.MINOR.PATCH`.
3. Keep an `[Unreleased]` section at the top of the file.
4. Use only these categories: `Added`, `Changed`, `Fixed`, `Removed`, `Deprecated`, `Security`.
5. Start each entry with a verb in the imperative.
6. Put a backlog ID at the end of each entry.
7. Update `[Unreleased]` in the same pull request that changes what a user sees.
8. Write only notable changes: new, changed, removed, or fixed behavior, screens, API endpoints, configuration, and data formats.
9. Do not write bookkeeping entries: backlog edits, test counts, refactors with no visible effect, and the version change of a release. The git log records them.
10. Write each change that breaks a client, an API contract, a configuration, or stored data. Say what the user or the operator must do.
11. Keep each entry to one or two sentences. Put the details in the backlog item or in the pull request.
12. On release, move the `[Unreleased]` entries to a new version section with the date in the form `YYYY-MM-DD`.
13. If the repository has a web remote, add a compare link for each version at the end of the file, for example `[0.2.0]: <url>/compare/v0.1.0...v0.2.0`.

Example entry:

```markdown
- Add password reset by email. [BL-014]
```

Example title of a version section:

```markdown
## [0.2.0] - 2027-01-15
```

Exception: a `[0.1.0]` section can have the label `Baseline` and no release date, if the repository had no backlog before it.
Its entries use the tag `[BASELINE]`. Do not use the tag `[BASELINE]` in a new entry.

## 3. Backlog Protocol

### 3.1 IDs

1. Give each backlog item a sequential ID: `BL-001`, `BL-002`, and so on.
2. Never use an ID again. This rule also applies to dropped items.
3. The line `Next ID` at the top of `BACKLOG.md` gives the ID for the next new item.
4. When you add an item, increase `Next ID` by one in the same change.
5. If two branches take the same ID, the branch that merges second takes a new ID.

### 3.2 Allowed Values

| Field | Allowed values |
| --- | --- |
| Status | `IDEA`, `READY`, `IN_PROGRESS`, `BLOCKED`, `DONE`, `DROPPED` |
| Priority | `P0` (critical), `P1` (high), `P2` (medium), `P3` (low) |
| Type | `FEAT`, `BUG`, `PERF`, `SECURITY`, `REFACTOR`, `TEST`, `DOCS`, `CHORE` |

To use a new value, first add it to this table in the same change. `scripts/check_project.py` reads this table.

### 3.3 Required Fields

| Field | Content |
| --- | --- |
| `ID` | The sequential ID. |
| `Title` | One short line in the imperative. |
| `Status` | One allowed status. |
| `Priority` | One allowed priority. |
| `Type` | One allowed type. |
| `Goal` | The result for the user, and why it is necessary. |
| `Scope` | The files, modules, screens, and endpoints that the item can change, and what must not change. |
| `Acceptance Criteria` | Checks that a reviewer can run or read. For behavior, use the form `When <event>, the app <response>.` |

Add these fields when they apply:

| Field | Content |
| --- | --- |
| `Approval` | Who approved the item, and the date. |
| `Result` | The evidence for each criterion, the pull request, the limits, and the differences from the item text. |
| `Completed` | The completion date in the form `YYYY-MM-DD`. |
| `Version` | The release version, or `Unreleased`. |

Keep this field order: the required fields, then `Approval`, `Result`, `Completed`, and `Version`.

### 3.4 Status Rules

| From | To | Who can make the change |
| --- | --- | --- |
| `IDEA` | `READY` | The user. An agent can make this change only if a plan that the user approved contains the item. |
| `READY` | `IN_PROGRESS` | The implementer, at the start of the work. |
| `IN_PROGRESS` | `BLOCKED` | The implementer. Write the cause in the item. |
| `BLOCKED` | `IN_PROGRESS` | The implementer, after the cause is gone. |
| `IN_PROGRESS` | `DONE` | The implementer, after all acceptance criteria pass. |
| Any status except `DONE` | `DROPPED` | The user. |

1. Do not start work on an item with the status `IDEA`.
2. Give each item that is `READY` or later the field `Approval`, for example `The user approved this item on 2027-01-10.`
3. Move each `DONE` item to the section `Completed (Unreleased)` of `BACKLOG.md`, with the date and `Version: Unreleased`.
4. Move a `DROPPED` item to `Completed (Unreleased)`. Write the reason in `Result` and the date in `Completed`. A dropped item gets no changelog entry.
5. Keep the summary table in `BACKLOG.md` equal to the active items.
6. On each release, write the release version on each item of `Completed (Unreleased)`. In the same change, move these items to `docs/backlog/vX.Y.md`. Do not change their other text or their sequence. A patch release uses `docs/backlog/vX.Y.Z.md`.
7. Give each archive file the title `# Backlog Archive: vX.Y.Z` and one line with a link to `BACKLOG.md`.
8. On each release, add a row at the top of the section `Archive Index` of `BACKLOG.md`. Use this form:

    ```markdown
    | 0.2.0 | 2027-01-15 | 3 | BL-004, BL-006 to BL-007 | [`docs/backlog/v0.2.md`](docs/backlog/v0.2.md) |
    ```

9. Each ID must have one item heading: in `BACKLOG.md` or in one archive file.

## 4. Workflow Protocol

1. The user, or an agent, writes a new item with the status `IDEA`.
2. The user approves the scope and the priority, and sets `READY`.
3. The implementer creates a branch, sets `IN_PROGRESS`, and writes a short plan before the code.
4. The implementer changes only files in the scope, and adds tests for each acceptance criterion.
5. The implementer runs `make check` and checks each acceptance criterion.
6. The implementer updates `BACKLOG.md`, `CHANGELOG.md`, and the documents in the same branch.
7. The implementer opens a pull request. A reviewer, a person or a fresh agent, reads the diff against the item.
8. The user merges the pull request. An agent does not merge without a request from the user.

## 5. Branch, Commit, and Pull Request Protocol

1. Use one branch for each item: `bl-012-short-name`. Start it from the default branch.
2. The owner can ask for commits directly on `main`. All other persons use a branch and a pull request.
3. Write the commit subject in the imperative, with a capital first letter and no period, in 72 characters or fewer.
4. Put one empty line after the subject. Wrap the body at 72 characters. In the body, write what changed and why.
5. End the message with an empty line and the trailer `Refs: BL-NNN`. For more items, write `Refs: BL-NNN, BL-MMM`.
6. The first commit of a repository has no `Refs` trailer.
7. Give the pull request the subject of the main commit as its title. In the text, write the item, the change, and the evidence.
8. Merge with a squash merge. The squash commit keeps the title, the body of the main commit, and the `Refs` trailer. Delete the branch after the merge.
9. Do not commit, push, or merge without a request from the user. Ask for a confirmation before each push.

Example:

```text
Add password reset by email

Add the reset request form, the signed reset token, and the reset
endpoint. The token expires after 30 minutes and works one time.

Refs: BL-014
```

## 6. Release Protocol

Use this procedure only when the user asks for a release.

1. Make sure that each item in `Completed (Unreleased)` has the status `DONE` or `DROPPED`.
2. Run `make check` on the default branch. All checks must pass.
3. Select the version. Before `1.0.0`, increase `MINOR` for new features and for changes that break a client. Increase `PATCH` for fixes only. After `1.0.0`, a change that breaks a client increases `MAJOR`.
4. Write the release item. Take its ID from `Next ID`, and increase `Next ID` by one. It is a `CHORE` item with the title `Release version X.Y.Z` and the priority `P1`. Put it at the top of `Completed (Unreleased)`, not in the summary table. Give it `Approval`, the status `DONE`, the date, and `Version: Unreleased`.
5. In `CHANGELOG.md`, change `## [Unreleased]` to `## [X.Y.Z] - YYYY-MM-DD`. Add a new empty `## [Unreleased]` section above it. Add no entry for the release item.
6. Write the version `X.Y.Z` in the version field of the package manifest, for example `package.json`, `pyproject.toml`, or `Cargo.toml`, in `plugin/.claude-plugin/plugin.json`, in the first lines of `docs/ARCHITECTURE.md`, and in the comparison notes of `README.md` and `docs/index.html`. Do not keep a copy in the code.
7. Write the version on the completed items, move them to the archive file, and add the archive row.
8. Run `make check` again.
9. When the user asks, commit with the subject `Release version X.Y.Z` and the trailer `Refs: BL-NNN`.
10. When the user asks, add the annotated tag: `git tag -a vX.Y.Z -m "Release version X.Y.Z"`.
11. Push the commit and the tag only after the user confirms the push.

A released version does not change. To correct a release, make a new release.

## 7. Decision Record Protocol

1. Write a decision record for each decision that is hard to change: the framework, the database, the hosting, the authentication, the API style, and the data model.
2. Do not write a record for a small choice that is easy to change.
3. Give each record a file `docs/decisions/NNNN-title-with-dashes.md`. Use `docs/decisions/0000-template.md`.
4. Use these status values: `PROPOSED`, `ACCEPTED`, `SUPERSEDED`.
5. Do not change an accepted record. Write a new record, and set the old record to `SUPERSEDED` with a link to the new record.
6. Add a link to the record in the backlog item that made the decision.
