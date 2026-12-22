"""Tokens for the same tasks in each tool, with an ideal agent. No model is called.

HASHLINE=<binary> TRUELINE=<src/server.ts> uvx --with tiktoken python bench/tokens.py

Each tool gets its shortest documented workflow. After each task, the file must be
equal to the expected file. `in` = tool results, `out` = tool arguments.
"""
import json, os, re, shutil, subprocess, tempfile
import tiktoken

ENC = tiktoken.get_encoding("o200k_base")
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PIN = "160f3a2"  # The fixture is the source of this commit.
FILES = {f: subprocess.check_output(["git", "-C", ROOT, "show", f"{PIN}:src/{f}"], text=True)
         for f in ["edit.rs", "lang.rs", "store.rs"]}
count = lambda s: len(ENC.encode(s))
HOME = "/Users/me/app"  # Counted in place of the long temporary path.


def rows_of(text):
    """TrueLine adds context lines, so find its anchors by line number."""
    return {int(re.search(r"\d+", r).group()): r.split("\t")[0].lstrip("->") for r in text.split("\n") if "\t" in r}


class Tool:
    def __init__(self, cmd, cwd):
        env = {**os.environ, "CLAUDE_PROJECT_DIR": cwd, "HASHLINE_NO_UPDATE_CHECK": "1"}
        self.proc = subprocess.Popen(cmd, cwd=cwd, env=env, text=True, stdin=subprocess.PIPE,
                                     stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        self.id, self.cwd = 0, cwd
        hello = {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "b", "version": "1"}}
        info = self.rpc("initialize", hello)
        self.write({"jsonrpc": "2.0", "method": "notifications/initialized"})
        tools = [{k: t.get(k) for k in ("name", "description", "inputSchema")} for t in self.rpc("tools/list", {})["tools"]]
        self.fixed = count(json.dumps(tools)) + count(info.get("instructions") or "")
        self.reset()

    def write(self, msg):
        self.proc.stdin.write(json.dumps(msg) + "\n")
        self.proc.stdin.flush()

    def rpc(self, method, params):
        self.id += 1
        self.write({"jsonrpc": "2.0", "id": self.id, "method": method, "params": params})
        while True:
            answer = json.loads(self.proc.stdout.readline())
            if answer.get("id") == self.id:
                return answer["result"]

    def reset(self):
        self.inp = self.out = self.calls = 0

    def call(self, name, may_fail=False, **args):
        result = self.rpc("tools/call", {"name": name, "arguments": args})
        text = "".join(c["text"] for c in result["content"])
        self.add(args, text)
        if result.get("isError") and not may_fail:
            raise SystemExit(f"{name} {args}: {text}")
        return None if result.get("isError") else text

    def add(self, args, result):
        self.inp += count(result.replace(self.cwd, HOME))
        self.out += count(json.dumps(args, ensure_ascii=False).replace(self.cwd, HOME))
        self.calls += 1

    def path(self, f):
        return os.path.join(self.cwd, f)


class Native(Tool):
    """Read with line numbers, Grep, and an exact string replacement. `full`: always read full files."""
    def __init__(self, cwd, full):
        self.cwd, self.full, self.fixed = cwd, full, 0
        self.reset()

    def read(self, f, start=1, end=10**9):
        rows = open(self.path(f)).read().split("\n")
        end = min(end, len(rows))
        args = {"file_path": self.path(f)}
        if start > 1:
            args |= {"offset": start, "limit": end - start + 1}
        self.add(args, "\n".join(f"{i}\t{rows[i - 1]}" for i in range(start, end + 1)))

    def grep(self, f, text):
        rows = open(self.path(f)).read().split("\n")
        hits = [f"{i}:{r}" for i, r in enumerate(rows, 1) if re.search(text, r)]
        self.add({"pattern": text, "path": self.path(f), "output_mode": "content"}, "\n".join(hits))
        return int(hits[0].split(":")[0])

    def edit(self, f, old, new):
        text = open(self.path(f)).read()
        assert text.count(old) == 1
        open(self.path(f), "w").write(text.replace(old, new))
        self.add({"file_path": self.path(f), "old_string": old, "new_string": new},
                 f"The file {self.path(f)} has been updated successfully.")

    def look(self, f, find, size):
        if self.full:
            return self.read(f)
        line = self.grep(f, find.replace("(", r"\("))
        self.read(f, line, line + size - 1)


def function(text, head):
    start = text.index(head)
    end = text.index("\n}\n", start) + 3
    return text[start:end]


OLD_FN = function(FILES["edit.rs"], "fn body(")
NEW_BODY = "    let eol = cur.eol();\n    let span = s.body.clone().ok_or(\"no body\")?;\n    let text = reindent(text, \"    \", eol);\n    Ok((span, text))"
NEW_FN = OLD_FN[:OLD_FN.index("{\n") + 2] + NEW_BODY + "\n}\n"
BODY_LINES = OLD_FN.count("\n")
GONE = function(FILES["edit.rs"], "/// The current lines at a rejected")
CONST = "const MAX_CACHE: usize = 64 * 1024 * 1024;"
SHIFT = "".join(f"// license line {i}\n" for i in range(15))


def body(t, kind, shift=False):
    """Replace the body of a 60-line function. `shift`: a different agent adds 15 lines after the read."""
    f, find = "edit.rs", "fn body("
    def moved():
        if shift:
            text = open(t.path(f)).read()
            open(t.path(f), "w").write(SHIFT + text)
    if kind == "anchor":
        v = t.call("anchor_read", targets=["edit.rs::body"], compact=True).split(" @")[1][:8]
        moved()
        t.call("anchor_edit", files=[{"path": f, "version": v, "edits": [{"op": "replace_body", "at": "body", "text": NEW_BODY}]}])
    elif kind == "trueline":
        def look():
            hit = t.call("trueline_search", file_paths=[t.path(f)], pattern=find, context_lines=0)
            line = int(re.search(r"->[a-z]+(\d+)\t", hit).group(1))
            text = t.call("trueline_read", file_paths=[f"{t.path(f)}:{line}-{line + BODY_LINES - 1}"])
            rows = rows_of(text)
            return f"{rows[line + 1]}-{rows[line + BODY_LINES - 2]}", text.split("ref: ")[1].split()[0]
        rng, ref = look()
        moved()
        def edit(may_fail):
            return t.call("trueline_edit", may_fail, file_path=t.path(f), edits=[{"range": rng, "ref": ref, "content": NEW_BODY}])
        if edit(shift) is None:
            rng, ref = look()
            edit(False)
    elif kind == "hashline":
        def look():
            hit = t.call("search", file=t.path(f), pattern=find)
            block = t.call("find_block", file=t.path(f), anchor=hit.split("\n")[1].split("|")[0])
            rows = [r.split("|")[0] for r in block.split("\n")[1:] if "|" in r]
            return rows[1], int(rows[-2].split(":")[0])
        a, b = look()
        moved()
        lines = "\n".join("+" + l for l in NEW_BODY.split("\n"))
        def edit(may_fail):
            return t.call("patch", may_fail, file=t.path(f), patch=f"SWAP {a}..{b}:\n{lines}", return_updated_anchors=False)
        if edit(shift) is None:
            a, b = look()
            edit(False)
    else:
        t.look(f, find, BODY_LINES)
        moved()
        t.edit(f, OLD_FN, NEW_FN)
    return f, (SHIFT if shift else "") + FILES[f].replace(OLD_FN, NEW_FN)


def line(t, kind):
    """Change one line that a search finds."""
    f, new = "store.rs", CONST.replace("64", "32")
    if kind == "anchor":
        text = t.call("anchor_search", pattern="const MAX_CACHE", paths=[f])
        at = text.split("\n")[-1].split("|")[0]
        t.call("anchor_edit", files=[{"path": f, "version": text.split(" @")[1][:8], "edits": [{"op": "replace", "at": at, "text": new}]}])
    elif kind == "trueline":
        text = t.call("trueline_search", file_paths=[t.path(f)], pattern="const MAX_CACHE", context_lines=0)
        at = re.search(r"->([a-z]+\d+)\t", text).group(1)
        t.call("trueline_edit", file_path=t.path(f), edits=[{"range": at, "ref": text.split("ref: ")[1].split()[0], "content": new}])
    elif kind == "hashline":
        text = t.call("search", file=t.path(f), pattern="const MAX_CACHE")
        at = text.split("\n")[1].split("|")[0]
        t.call("patch", file=t.path(f), patch=f"SWAP {at}:\n+{new}", return_updated_anchors=False)
    else:
        t.look(f, "const MAX_CACHE", 1)
        t.edit(f, CONST, new)
    return f, FILES[f].replace(CONST, new)


def delete(t, kind):
    """Delete a function and its comment."""
    f, find = "edit.rs", "fn nearby("
    size = GONE.count("\n")
    if kind == "anchor":
        v = t.call("anchor_read", targets=["edit.rs::nearby"], compact=True).split(" @")[1][:8]
        t.call("anchor_edit", files=[{"path": f, "version": v, "edits": [{"op": "delete", "at": "nearby"}]}])
    elif kind == "trueline":
        hit = t.call("trueline_search", file_paths=[t.path(f)], pattern=find, context_lines=1)
        n = int(re.search(r"->[a-z]+(\d+)\t", hit).group(1)) - 1
        text = t.call("trueline_read", file_paths=[f"{t.path(f)}:{n}-{n + size - 1}"])
        rows = rows_of(text)
        t.call("trueline_edit", file_path=t.path(f), edits=[{"range": f"{rows[n]}-{rows[n + size - 1]}", "ref": text.split("ref: ")[1].split()[0], "content": ""}])
    elif kind == "hashline":
        hit = t.call("search", file=t.path(f), pattern="The current lines at a rejected|fn nearby", regex=True)
        rows = [r.split("|")[0] for r in hit.split("\n")[1:3]]
        block = t.call("find_block", file=t.path(f), anchor=rows[1])
        last = [r.split(":")[0] for r in block.split("\n") if "|" in r][-1]
        t.call("patch", file=t.path(f), patch=f"DEL {rows[0]}..{last}", return_updated_anchors=False)
    else:
        t.look(f, find, size)
        t.edit(f, GONE, "")
    return f, FILES[f].replace(GONE, "")


def structure(t, kind):
    """Learn the structure of a 580-line file."""
    f = "lang.rs"
    if kind == "anchor":
        t.call("anchor_outline", paths=[f])
    elif kind == "trueline":
        t.call("trueline_outline", file_paths=[t.path(f)])
    elif kind == "hashline":
        t.call("read", file=t.path(f))  # It has no outline.
    elif kind == "native-grep":
        t.grep(f, r"^\s*(pub )?(fn|struct|enum|impl|trait|const|type|mod)\b")
    else:
        t.read(f)
    return f, FILES[f]


def again(t, kind):
    """See the changes of a different agent in a file that was read. The first read is not counted."""
    f = "lang.rs"
    v = None
    if kind == "anchor":
        v = t.call("anchor_read", targets=[f + ":1"]).split(" @")[1][:8]
    t.reset()
    new = FILES[f].replace("const", "static", 1).replace("Lang::Go => \"\\t\"", "Lang::Go => \"  \"", 1) + "// end\n"
    open(t.path(f), "w").write(new)
    if kind == "anchor":
        t.call("anchor_read", targets=[f], since=v)
    elif kind == "trueline":
        t.call("trueline_read", file_paths=[t.path(f)])
    elif kind == "hashline":
        t.call("read", file=t.path(f))
    else:
        t.read(f)
    return f, new


TASKS = {"replace a body": body, "change one line": line, "delete a function": delete,
         "body, file moved": lambda t, k: body(t, k, True), "structure": structure, "see new changes": again}


def main():
    tools = {"native-full": None, "native-grep": None}
    if os.environ.get("HASHLINE"):
        tools["hashline"] = [os.environ["HASHLINE"], "mcp"]
    if os.environ.get("TRUELINE"):
        tools["trueline"] = ["bun", "run", os.environ["TRUELINE"]]
    tools["anchor"] = [os.path.join(ROOT, "target/release/anchor"), "mcp"]
    table = {}
    for kind, cmd in tools.items():
        cwd = os.path.realpath(tempfile.mkdtemp(prefix="anchor-bench-"))
        t = Tool(cmd, cwd) if cmd else Native(cwd, kind == "native-full")
        total = [0, 0, 0]
        for task, run in TASKS.items():
            for f, text in FILES.items():
                open(t.path(f), "w").write(text)
            t.reset()
            f, want = run(t, kind)
            ok = open(t.path(f)).read() == want
            table[task, kind] = f"{t.inp} / {t.out} / {t.calls}" + ("" if ok else " WRONG FILE")
            total = [a + b for a, b in zip(total, (t.inp, t.out, t.calls))]
        table["total", kind] = " / ".join(map(str, total))
        table["tool definitions", kind] = str(t.fixed) if cmd else "built in"
        if cmd:
            t.proc.stdin.close()
            t.proc.wait(5)
        shutil.rmtree(cwd)
    print("| in / out / calls | " + " | ".join(tools) + " |\n|" + " --- |" * (len(tools) + 1))
    for row in [*TASKS, "total", "tool definitions"]:
        print(f"| {row} | " + " | ".join(table[row, k] for k in tools) + " |")


main()
