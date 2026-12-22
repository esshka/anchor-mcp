"""Full agent sessions with different edit tools. This costs money or quota.

python3 bench/live.py check                     the unchanged fixture must fail each task
python3 bench/live.py probe                     show what a clean Codex sees
python3 bench/live.py run OUT REPS [ARM ...]    run and append to OUT/results.jsonl
python3 bench/live.py regrade OUT               grade the saved results again
python3 bench/live.py report OUT                print the tables

Set HASHLINE=<binary> and TRUELINE=<clone with node_modules> for these arms.
The agent works in a copy of the release v0.1.0. It cannot run cargo. A hidden test grades the result.
"""
import concurrent.futures as cf
import json, os, queue, random, re, shutil, statistics, subprocess, sys, tempfile, time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TAG = "v0.1.0"
ANCHOR = [ROOT + "/target/release/anchor", "mcp"]
END = " Do not run cargo; I will run the tests myself."
HIDDEN = """mod common;
use common::Bed;
use serde_json::json;
#[test]
fn hidden() {
    %s
}
"""

# name: (prompt, hidden test body, extra check of the source text)
TASKS = {
    "rename": (
        "Rename the method `Doc::line_at` to `row_of` everywhere in this crate." + END,
        'let b = Bed::new(&[("a.txt", "a\\nb\\n")]); let d = b.ws.load(&b.ws.resolve("a.txt").unwrap()).unwrap(); assert_eq!(d.row_of(2), 1);',
        lambda src: "line_at" not in src,
    ),
    "change one function": (
        "`replace_body` of anchor_edit empties lines that have only whitespace when it corrects the indentation. "
        "It must keep such lines exactly as the caller sent them. Fix it." + END,
        'let b = Bed::new(&[("a.rs", "fn a() {\\n    1\\n}\\n")]); let v = b.version("a.rs");'
        ' b.edit(json!({"path": "a.rs", "version": v, "edits": [{"op": "replace_body", "at": "a", "text": "x();\\n  \\ny()"}]})).unwrap();'
        ' assert_eq!(b.text("a.rs"), "fn a() {\\n    x();\\n  \\n    y()\\n}\\n");',
        lambda src: True,
    ),
    "find a bug": (
        "When I call anchor_read with `since` and the other agent removed exactly one line, the output shows the wrong "
        "number for the removed line: it is one too low. Find the cause and fix it." + END,
        'let b = Bed::new(&[("a.txt", "1\\n2\\n3\\n4\\n")]); let v = b.version("a.txt"); b.write("a.txt", "1\\n2\\n4\\n");'
        ' let out = anchor_mcp::ops::read(&b.ws, &common::from(json!({"targets": ["a.txt"], "since": v}))).unwrap();'
        ' assert!(out.lines().any(|l| l == "-3"), "{out}");',
        lambda src: True,
    ),
    "add a feature": (
        "Add an optional parameter `max` to anchor_search: the maximum number of matching lines in the full output, over all files. "
        "Also add it to the CLI as `--max`. No limit if it is not given." + END,
        'let b = Bed::new(&[("a.txt", "k1\\nk2\\nk3\\n"), ("b.txt", "k4\\nk5\\n")]);'
        ' let run = |p| anchor_mcp::review::search(&b.ws, &common::from(p)).unwrap().lines().filter(|l| l.contains("|k")).count();'
        ' assert_eq!(run(json!({"pattern": "k"})), 5); assert_eq!(run(json!({"pattern": "k", "max": 2})), 2); assert_eq!(run(json!({"pattern": "k", "max": 4})), 4);'
        ' let out = std::process::Command::new(env!("CARGO_BIN_EXE_anchor")).args(["search", "k", "--max", "1"]).current_dir(b.dir.path()).output().unwrap();'
        ' assert_eq!(String::from_utf8_lossy(&out.stdout).matches("|k").count(), 1);',
        lambda src: True,
    ),
    "many edits": (
        "In src/lang.rs, replace the fields `line` and `column` of `SyntaxError` with one field `at: (usize, usize)` "
        "and update all code that uses them. Also give each `pub fn` and each `pub struct` in src/lang.rs that has no doc comment a doc comment of one line." + END,
        'let b = Bed::new(&[("a.rs", "fn a( {\\n")]); let d = b.ws.load(&b.ws.resolve("a.rs").unwrap()).unwrap(); let p = d.parsed().unwrap(); assert_eq!(p.errors[0].at.0, 1);',
        lambda src: documented(src),
    ),
}


def documented(src):
    text = src.split("//FILE src/lang.rs\n")[1].split("//FILE ")[0].split("\n")
    for i, line in enumerate(text):
        if re.match(r"\s*pub (fn|struct) ", line):
            above = i - 1
            while text[above].strip().startswith("#["):
                above -= 1
            if not text[above].strip().startswith("///"):
                return False
    return True


def fixture(d):
    os.makedirs(d)
    tar = subprocess.run(["git", "-C", ROOT, "archive", TAG, "src", "tests", "Cargo.toml", "Cargo.lock"], capture_output=True, check=True).stdout
    subprocess.run(["tar", "xf", "-", "-C", d], input=tar, check=True)
    path = d + "/src/render.rs"  # The bug for "find a bug".
    text = open(path).read()
    assert 'format!("-{}", o.end)' in text
    open(path, "w").write(text.replace('format!("-{}", o.end)', 'format!("-{}", o.start)'))
    git = ["git", "-C", d, "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]
    for args in (["init", "-q"], ["add", "."], ["commit", "-qm", "start"]):
        subprocess.run(git + args, check=True)


GRADERS = queue.Queue()
for n in range(3):
    GRADERS.put(os.path.join(tempfile.gettempdir(), f"anchor-live-target-{n}"))


def grade(d, task):
    _, test, check = TASKS[task]
    src = ""
    for base, _, files in sorted(os.walk(d + "/src")):
        for f in sorted(files):
            src += f"//FILE {os.path.relpath(os.path.join(base, f), d)}\n" + open(os.path.join(base, f)).read()
    if not check(src):
        return "text check"
    open(d + "/tests/hidden.rs", "w").write(HIDDEN % test)
    names = ["hidden", "edit"] + (["tools"] if task == "find a bug" else [])
    # The injected bug fails one test of `tools` in the other tasks.
    skip = [] if task == "find a bug" else ["--test", "tools", "--", "--skip", "delta_shows_only_changes"]
    cmd = ["cargo", "test", "--offline", "-q"] + [x for n in names for x in ("--test", n)] + skip
    # Cargo compares file times only. Without new times, it can use the build of a different run.
    for base, _, files in os.walk(d):
        if ".git" not in base:
            for f in files:
                os.utime(os.path.join(base, f))
    target = GRADERS.get()
    try:
        r = subprocess.run(cmd, cwd=d, capture_output=True, text=True, env={**os.environ, "CARGO_TARGET_DIR": target})
    finally:
        GRADERS.put(target)
    os.remove(d + "/tests/hidden.rs")
    if r.returncode == 0:
        return "ok"
    found = re.search(r"^error.*|panicked at.*", r.stdout + r.stderr, re.M)
    return found.group()[:150] if found else "tests"


def server(name, cmd):
    return {name: {"command": cmd[0], "args": cmd[1:], "alwaysLoad": True}}


def claude(arm, prompt):
    cmd = ["claude", "-p", prompt, "--model", "sonnet", "--setting-sources", "project", "--output-format", "stream-json", "--verbose",
           "--no-session-persistence", "--max-budget-usd", "1", "--permission-mode", "acceptEdits", "--strict-mcp-config",
           "--allowedTools", "mcp__*", "mcp__h", "mcp__plugin_anchor_anchor", "mcp__plugin_trueline-mcp_mcp", "Read", "Edit", "Write", "Grep", "Glob", "Skill",
           "Bash(git diff:*)", "Bash(git status:*)", "Bash(grep:*)", "Bash(rg:*)", "Bash(ls:*)", "Bash(cat:*)", "Bash(sed -n:*)", "Bash(wc:*)", "Bash(head:*)"]
    servers = {}
    if arm == "anchor":
        servers = server("plugin_anchor_anchor", ANCHOR)
        cmd += ["--plugin-dir", ROOT + "/plugin"]
    if arm == "trueline":
        clone = os.environ["TRUELINE"]
        servers = server("plugin_trueline-mcp_mcp", ["node", clone + "/scripts/resolve-binary.cjs", "server"])
        cmd += ["--plugin-dir", clone]
    if arm == "hashline":
        servers = server("h", [os.environ["HASHLINE"], "mcp"])
        cmd += ["--append-system-prompt", "Use Hashline for all file edits, not str_replace. Reuse the anchors each patch returns for the next edit — don't re-read the file."]
    return cmd + ["--mcp-config", json.dumps({"mcpServers": servers})]


def clean_codex():
    """`--ignore-user-config` keeps the skills in the home directory and the remote plugins, so turn them off too."""
    home = os.path.expanduser("~")
    found = [os.path.join(b, f) for top in (".codex/skills", ".agents/skills") for b, _, files in os.walk(os.path.join(home, top), followlinks=True)
             if "/.system" not in b for f in files if f == "SKILL.md"]
    paths = sorted({p for f in found for p in (f, os.path.realpath(f))})
    skills = ",".join("{path=%s,enabled=false}" % json.dumps(p) for p in paths)
    return ["--ignore-user-config", "--disable", "plugins", "--disable", "remote_plugin", "--disable", "apps", "--disable", "hooks", "-c", f"skills.config=[{skills}]"]


def codex(arm, prompt, d):
    cmd = ["codex", "exec", "--json", "--ephemeral", *clean_codex(), "--sandbox", "workspace-write", "-c", 'model_reasoning_effort="medium"']
    if os.environ.get("CODEX_MODEL"):
        cmd += ["-m", os.environ["CODEX_MODEL"]]
    if arm == "anchor":
        cmd += ["-c", f"mcp_servers.anchor.command={json.dumps(ANCHOR[0])}", "-c", f"mcp_servers.anchor.args={json.dumps(ANCHOR[1:])}",
                "-c", 'mcp_servers.anchor.default_tools_approval_mode="approve"']
        shutil.copy(ROOT + "/integrations/instructions.md", d + "/AGENTS.md")
    return cmd + [prompt]


def parse(client, out):
    r = {"in": 0, "cached": 0, "out": 0, "usd": None, "tools": [], "done": False}
    for line in out.splitlines():
        try:
            m = json.loads(line)
        except ValueError:
            continue
        if client == "claude":
            if m["type"] == "assistant":
                r["tools"] += [b["name"].split("__")[-1] for b in m["message"]["content"] if b["type"] == "tool_use"]
            if m["type"] == "result":
                u = m["usage"]
                r |= {"in": u["input_tokens"] + u["cache_creation_input_tokens"], "cached": u["cache_read_input_tokens"],
                      "out": u["output_tokens"], "usd": m["total_cost_usd"], "done": m["subtype"] == "success"}
        elif m["type"] == "turn.completed":
            u = m["usage"]
            r["in"] += u["input_tokens"] - u["cached_input_tokens"]
            r["cached"] += u["cached_input_tokens"]
            r["out"] += u["output_tokens"]
            r["done"] = True
        elif m["type"] == "item.completed":
            i = m["item"]
            if i["type"] in ("command_execution", "file_change", "mcp_tool_call"):
                r["tools"].append(i.get("tool") or i["type"])
    return r


def session(out, arm, task, rep):
    client, tool = arm.split("-")
    d = f"{out}/{task.replace(' ', '_')}-{arm}-{rep}"
    shutil.rmtree(d, ignore_errors=True)
    fixture(d)
    prompt = TASKS[task][0]
    cmd = claude(tool, prompt) if client == "claude" else codex(tool, prompt, d)
    start = time.time()
    try:
        p = subprocess.run(cmd, cwd=d, capture_output=True, text=True, timeout=420, stdin=subprocess.DEVNULL)
        log = p.stdout + p.stderr
    except subprocess.TimeoutExpired as e:
        log = (e.stdout or b"").decode()
    seconds = time.time() - start
    open(d + ".log", "w").write(log)
    return {"arm": arm, "task": task, "rep": rep, "sec": round(seconds), "grade": grade(d, task), **parse(client, log)}


def run(out, reps, arms):
    os.makedirs(out, exist_ok=True)
    path, done = out + "/results.jsonl", set()
    if os.path.exists(path):
        done = {(r["arm"], r["task"], r["rep"]) for r in map(json.loads, open(path))}
    jobs = [(a, t, n) for n in range(reps) for a in arms for t in TASKS if (a, t, n) not in done]
    random.Random(1).shuffle(jobs)
    with cf.ThreadPoolExecutor(6) as pool:
        for f in cf.as_completed([pool.submit(session, out, *j) for j in jobs]):
            r = f.result()
            open(path, "a").write(json.dumps(r) + "\n")
            print(r["arm"], "|", r["task"], r["rep"], r["grade"], f'{r["sec"]}s in={r["in"]} cached={r["cached"]} out={r["out"]} usd={r["usd"]}', " ".join(r["tools"]), flush=True)


def regrade(out):
    path = out + "/results.jsonl"
    rows = [json.loads(l) for l in open(path)]
    folder = lambda r: f"{out}/{r['task'].replace(' ', '_')}-{r['arm']}-{r['rep']}"
    with cf.ThreadPoolExecutor(3) as pool:
        grades = list(pool.map(lambda r: grade(folder(r), r["task"]), rows))
    for r, g in zip(rows, grades):
        if r["grade"] != g:
            print(r["arm"], r["task"], r["rep"], r["grade"], "=>", g)
        r["grade"] = g
    open(path, "w").write("".join(json.dumps(r) + "\n" for r in rows))


def report(out):
    rows = [json.loads(l) for l in open(out + "/results.jsonl")]
    arms = [a for a in ["claude-native", "claude-anchor", "claude-hashline", "claude-trueline", "codex-native", "codex-anchor"] if any(r["arm"] == a for r in rows)]
    pick = lambda a, t: [r for r in rows if r["arm"] == a and r["task"] == t]
    show = {"Cost in USD": ("usd", "{:.3f}", "claude"), "New input tokens": ("in", "{:,.0f}", ""), "Cached input tokens": ("cached", "{:,.0f}", ""),
            "Output tokens": ("out", "{:,.0f}", ""), "Seconds": ("sec", "{:.0f}", "")}
    print("| Correct results |", " | ".join(arms), "|\n|" + " --- |" * (len(arms) + 1))
    for t in TASKS:
        print(f"| {t} |", " | ".join(f'{sum(r["grade"] == "ok" for r in pick(a, t))} of {len(pick(a, t))}' for a in arms), "|")
    for title, (key, form, only) in show.items():
        use = [a for a in arms if a.startswith(only)]
        if not use:
            continue
        print(f"\n| {title}, median |", " | ".join(use), "|\n|" + " --- |" * (len(use) + 1))
        total = {a: 0 for a in use}
        for t in TASKS:
            cells = []
            for a in use:
                v = [r[key] for r in pick(a, t) if r[key] is not None]
                m = statistics.median(v) if v else 0
                total[a] += m
                cells.append(form.format(m) + (f" ({form.format(min(v))} to {form.format(max(v))})" if v else ""))
            print(f"| {t} |", " | ".join(cells), "|")
        print("| sum of medians |", " | ".join(form.format(total[a]) for a in use), "|")


def probe():
    """Asks Codex what it sees. Only skills that come with Codex are correct."""
    ask = "Do not run any command. List from your context the names of all skills, plugins, apps or connectors, and MCP servers, and any AGENTS.md text. Names only."
    cmd = codex("native", ask, "")
    out = subprocess.run(cmd + ["--skip-git-repo-check"], cwd=tempfile.mkdtemp(), capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=110)
    for line in out.stdout.splitlines():
        m = json.loads(line) if line.startswith("{") else {}
        if m.get("type") in ("turn.completed", "turn.failed", "error") or m.get("item", {}).get("type") == "agent_message":
            print(m.get("item", {}).get("text") or m)
    print(out.stderr[-600:] if out.returncode else "")


def check():
    for task in TASKS:
        d = tempfile.mkdtemp() + "/x"
        fixture(d)
        print(task, "->", grade(d, task))


if len(sys.argv) < 2:
    sys.exit(__doc__)
{"probe": lambda: probe(), "check": lambda: check(), "regrade": lambda: regrade(sys.argv[2]), "report": lambda: report(sys.argv[2]), "run": lambda: run(sys.argv[2], int(sys.argv[3]), sys.argv[4:])}[sys.argv[1]]()
