#!/usr/bin/env python3
"""Check BACKLOG.md, docs/backlog/*.md, and CHANGELOG.md against the app-keeper protocols."""
import argparse
import re
import sys
import tempfile
from pathlib import Path

STATUS = {"IDEA", "READY", "IN_PROGRESS", "BLOCKED", "DONE", "DROPPED"}
PRIORITY = {"P0", "P1", "P2", "P3"}
TYPE = {"FEAT", "BUG", "PERF", "SECURITY", "REFACTOR", "TEST", "DOCS", "CHORE"}
REQUIRED = ["ID", "Title", "Status", "Priority", "Type", "Goal", "Scope", "Acceptance Criteria"]
CATEGORIES = {"Added", "Changed", "Fixed", "Removed", "Deprecated", "Security"}
MAX_AGENT_LINES = 200  # Claude Code loads these files in each session.
SLOT = re.compile(r"\{\{[A-Z0-9_]+\}\}")


def sections(text):
    """Split markdown into {"## heading": body} for level-2 headings."""
    out, name = {}, None
    for line in text.splitlines():
        if line.startswith("## "):
            name = line[3:].strip()
            out[name] = []
        elif name:
            out[name].append(line)
    return {k: "\n".join(v) for k, v in out.items()}


def unquote(value):
    """Remove the backticks of a value that is one code span, for example `DONE`."""
    value = value.strip()
    return value[1:-1] if re.fullmatch(r"`[^`]*`", value) else value


def items(text, prefix):
    """Return [(id, title, fields)] for each '### PREFIX-NNN: title' heading."""
    found = []
    parts = re.split(rf"^### ({prefix}-\d+): (.*)$", text, flags=re.M)
    for i in range(1, len(parts), 3):
        fields = dict(re.findall(r"^- \*\*(.+?):\*\*\s*(.*)$", parts[i + 2], flags=re.M))
        found.append((parts[i], parts[i + 1].strip(), {k: unquote(v) for k, v in fields.items()}))
    return found


def allowed_values(root):
    """Read the Status, Priority, and Type values from the repo docs/PROTOCOLS.md, because the repo copy has priority."""
    allowed = {"Status": STATUS, "Priority": PRIORITY, "Type": TYPE}
    path = Path(root) / "docs" / "PROTOCOLS.md"
    text = path.read_text() if path.exists() else ""
    for name in allowed:
        row = re.search(rf"^\| {name} \| (.*) \|$", text, flags=re.M)
        if row:
            allowed[name] = set(re.findall(r"`([A-Z0-9_]+)`", row.group(1)))
    return allowed


def check_item(iid, title, f, where, errors, allowed):
    for name in REQUIRED:
        if name not in f:
            errors.append(f"{where}: {iid} has no field `{name}`")
    if f.get("ID") not in (None, iid):
        errors.append(f"{where}: {iid} has the field ID `{f['ID']}`")
    if f.get("Title") not in (None, title):
        errors.append(f"{where}: {iid} heading title differs from the field Title")
    for name, values in allowed.items():
        if name in f and f[name] not in values:
            errors.append(f"{where}: {iid} has the bad {name} `{f[name]}`")


def check(root, prefix="BL"):
    root, errors = Path(root), []
    allowed = allowed_values(root)
    backlog_path = root / "BACKLOG.md"
    if not backlog_path.exists():
        return [f"{backlog_path} does not exist"]
    backlog = backlog_path.read_text()
    sec = sections(backlog)
    for name in ("Active Items", "Item Details", "Completed (Unreleased)", "Archive Index"):
        if name not in sec:
            errors.append(f"BACKLOG.md has no section `## {name}`")
    headings = {}  # id -> list of files

    active = items(sec.get("Item Details", ""), prefix)
    for iid, title, f in active:
        check_item(iid, title, f, "BACKLOG.md", errors, allowed)
        headings.setdefault(iid, []).append("BACKLOG.md")
        if f.get("Status") in ("DONE", "DROPPED"):
            errors.append(f"BACKLOG.md: {iid} is {f['Status']} but is in Item Details")
        if f.get("Status") in ("READY", "IN_PROGRESS", "BLOCKED") and "Approval" not in f:
            errors.append(f"BACKLOG.md: {iid} is {f['Status']} but has no field `Approval`")
    rows = re.findall(rf"^\| ({prefix}-\d+) \| (.*?) \| `?(\w+)`? \|", sec.get("Active Items", ""), flags=re.M)
    table = {r[0]: r[2] for r in rows}
    details = {iid: f.get("Status") for iid, _, f in active}
    if set(table) != set(details):
        errors.append(f"BACKLOG.md: summary table IDs {sorted(table)} differ from Item Details IDs {sorted(details)}")
    for iid in set(table) & set(details):
        if table[iid] != details[iid]:
            errors.append(f"BACKLOG.md: {iid} status is `{table[iid]}` in the table and `{details[iid]}` in the details")

    for iid, title, f in items(sec.get("Completed (Unreleased)", ""), prefix):
        check_item(iid, title, f, "BACKLOG.md", errors, allowed)
        headings.setdefault(iid, []).append("BACKLOG.md")
        if f.get("Status") not in ("DONE", "DROPPED"):
            errors.append(f"BACKLOG.md: {iid} in Completed (Unreleased) has the status `{f.get('Status')}`")
        if f.get("Status") == "DONE" and not re.fullmatch(r"\d{4}-\d{2}-\d{2}", f.get("Completed", "")):
            errors.append(f"BACKLOG.md: {iid} has no Completed date YYYY-MM-DD")
        if f.get("Status") == "DONE" and "Approval" not in f:
            errors.append(f"BACKLOG.md: {iid} in Completed (Unreleased) has no field `Approval`")
        if f.get("Version") != "Unreleased":
            errors.append(f"BACKLOG.md: {iid} must have `Version: Unreleased`, not `{f.get('Version')}`")

    index_rows = [ln for ln in sec.get("Archive Index", "").splitlines() if ln.startswith("|")][2:]
    for line in index_rows:
        row = re.match(r"^\| (\d+\.\d+\.\d+) \| \d{4}-\d{2}-\d{2} \| (\d+) \| .*?\| \[`(.+?)`\]", line)
        if not row:
            errors.append(f"Archive Index: bad row form: {line}")
            continue
        version, count, rel = row.groups()
        path = root / rel
        if not path.exists():
            errors.append(f"Archive Index: {rel} does not exist")
            continue
        archived = items(path.read_text(), prefix)
        if len(archived) != int(count):
            errors.append(f"Archive Index: {rel} has {len(archived)} items, the row says {count}")
        for iid, title, f in archived:
            check_item(iid, title, f, rel, errors, allowed)
            headings.setdefault(iid, []).append(rel)
            if f.get("Version") != version:
                errors.append(f"{rel}: {iid} has the version `{f.get('Version')}`, not `{version}`")
    for path in sorted((root / "docs" / "backlog").glob("*.md")):
        rel = str(path.relative_to(root))
        if rel not in sec.get("Archive Index", ""):
            errors.append(f"Archive Index has no row for {rel}")

    for iid, files in headings.items():
        if len(files) > 1:
            errors.append(f"{iid} has {len(files)} item headings: {files}")
    m = re.search(rf"\*\*Next ID:\*\*\s*`{prefix}-(\d+)`", backlog)
    if not m:
        errors.append("BACKLOG.md has no line `**Next ID:** `BL-NNN``")
    else:
        used = [int(i.split("-")[1]) for i in headings]
        if used and int(m.group(1)) <= max(used):
            errors.append(f"Next ID {prefix}-{m.group(1)} is not larger than the largest ID {prefix}-{max(used):03d}")

    log_path = root / "CHANGELOG.md"
    if not log_path.exists():
        errors.append("CHANGELOG.md does not exist")
    else:
        log = log_path.read_text()
        heads = re.findall(r"^## \[(.+?)\](.*)$", log, flags=re.M)
        if not heads or heads[0][0] != "Unreleased":
            errors.append("CHANGELOG.md: the first version section must be `## [Unreleased]`")
        versions = []
        for name, rest in heads[1:]:
            if not re.fullmatch(r"\d+\.\d+\.\d+", name):
                errors.append(f"CHANGELOG.md: bad version `{name}`")
                continue
            if not re.fullmatch(r" - (\d{4}-\d{2}-\d{2}|Baseline)", rest):
                errors.append(f"CHANGELOG.md: `[{name}]` must have ` - YYYY-MM-DD`")
            versions.append(tuple(map(int, name.split("."))))
        if versions != sorted(versions, reverse=True):
            errors.append("CHANGELOG.md: the version sections are not newest first")
        for cat in re.findall(r"^### (.+)$", log, flags=re.M):
            if cat not in CATEGORIES:
                errors.append(f"CHANGELOG.md: bad category `{cat}`")
        for line in re.findall(r"^- .*$", log, flags=re.M):
            if not re.search(rf"\[({prefix}-\d+|BASELINE)\]\.?$", line.rstrip()):
                errors.append(f"CHANGELOG.md: entry has no ID tag at the end: {line[:70]}")
        for iid in sorted(set(re.findall(rf"\[({prefix}-\d+)\]", log))):
            if iid not in headings:
                errors.append(f"CHANGELOG.md: tag [{iid}] has no backlog item")

    for name in ("AGENTS.md", "CLAUDE.md"):
        p = root / name
        if p.exists() and len(p.read_text().splitlines()) > MAX_AGENT_LINES:
            errors.append(f"{name} has more than {MAX_AGENT_LINES} lines")
    for name in ("AGENTS.md", "CLAUDE.md", "BACKLOG.md", "CHANGELOG.md", "README.md", "docs/PROTOCOLS.md",
                 "docs/ARCHITECTURE.md", "Makefile", ".github/workflows/check.yml", ".env.example"):
        p = root / name
        slot = SLOT.search(p.read_text()) if p.exists() else None
        if slot:
            errors.append(f"{name} still has a slot {slot.group(0)}")
    return errors


def self_test():
    item = lambda n, st, extra="": (  # noqa: E731
        f"### BL-{n:03d}: Do thing {n}\n\n- **ID:** BL-{n:03d}\n- **Title:** Do thing {n}\n- **Status:** `{st}`\n"
        f"- **Priority:** `P2`\n- **Type:** `FEAT`\n- **Goal:** G.\n- **Scope:**\n  - S.\n- **Acceptance Criteria:**\n  - A.\n{extra}\n")
    rel = "\n- **Completed:** 2027-01-02\n- **Version:** 0.2.0"
    good_backlog = ("# Backlog\n\n**Next ID:** `BL-004`\n\n## Active Items\n\n| ID | Title | Status | Priority | Type |\n"
                    "| --- | --- | --- | --- | --- |\n| BL-003 | Do thing 3 | `IDEA` | `P2` | `FEAT` |\n\n## Item Details\n\n"
                    + item(3, "IDEA") + "## Completed (Unreleased)\n\n"
                    + item(2, "DONE", "- **Approval:** The user approved it on 2027-01-01.\n- **Completed:** 2027-01-03\n- **Version:** Unreleased")
                    + "## Archive Index\n\n| Version | Date | Items | IDs | File |\n| --- | --- | --- | --- | --- |\n"
                    "| 0.2.0 | 2027-01-02 | 1 | BL-001 | [`docs/backlog/v0.2.md`](docs/backlog/v0.2.md) |\n")
    good_log = "# Changelog\n\n## [Unreleased]\n\n### Added\n\n- Add 2. [BL-002]\n\n## [0.2.0] - 2027-01-02\n\n### Fixed\n\n- Fix 1. [BL-001]\n"
    bad = {
        "Next ID": good_backlog.replace("BL-004`", "BL-003`"),
        "in the table": good_backlog.replace("| BL-003 | Do thing 3 | `IDEA`", "| BL-003 | Do thing 3 | `READY`"),
        "no Completed date": good_backlog.replace("Completed:** 2027-01-03", "Completed:** soon"),
        "bad Status": good_backlog.replace("`IDEA` |", "`TODO` |").replace("Status:** `IDEA`", "Status:** `TODO`"),
        "no field `Approval`": good_backlog.replace("`IDEA` |", "`READY` |").replace("Status:** `IDEA`", "Status:** `READY`"),
        "bad row form": good_backlog.replace("| 0.2.0 | 2027-01-02 |", "| v0.2.0 | 2027-01-02 |"),
        "item headings": good_backlog.replace("## Archive Index", item(1, "DONE", rel) + "## Archive Index"),
    }
    with tempfile.TemporaryDirectory() as d:
        root = Path(d)
        (root / "docs" / "backlog").mkdir(parents=True)
        (root / "docs" / "backlog" / "v0.2.md").write_text("# Backlog Archive: v0.2.0\n\n" + item(1, "DONE", rel))
        (root / "BACKLOG.md").write_text(good_backlog)
        (root / "CHANGELOG.md").write_text(good_log)
        assert check(root) == [], check(root)
        for expect, text in bad.items():
            (root / "BACKLOG.md").write_text(text)
            errs = check(root)
            assert any(expect in e for e in errs), (expect, errs)
        (root / "BACKLOG.md").write_text(good_backlog)
        for expect, text in {"no backlog item": good_log.replace("BL-002]", "BL-009]"),
                             "newest first": good_log.replace("## [Unreleased]", "## [Unreleased]\n\n## [0.1.0] - 2027-01-05"),
                             "bad category": good_log.replace("### Fixed", "### Misc"),
                             "no ID tag": good_log.replace("- Fix 1. [BL-001]", "- Fix 1.")}.items():
            (root / "CHANGELOG.md").write_text(text)
            errs = check(root)
            assert any(expect in e for e in errs), (expect, errs)
    print("self-test ok")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("repo", nargs="?", default=".")
    ap.add_argument("--prefix", default="BL", help="ID prefix, default BL")
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        self_test()
        sys.exit(0)
    errs = check(a.repo, a.prefix)
    for e in errs:
        print("ERROR:", e)
    print("ok" if not errs else f"{len(errs)} errors")
    sys.exit(1 if errs else 0)
