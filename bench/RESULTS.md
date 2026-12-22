# Benchmark Results

Date: 2026-12-22. Computer: Apple silicon, macOS. `anchor-mcp` 0.1.0.

## 1. Latency and relocation

`cargo run --release --example bench`

```text
file: 99 KB
read symbol, warm, p95: 0.05 ms
read 100 lines, warm, p95: 0.15 ms
edit with syntax check, p95: 1.17 ms
full parse, p95: 9.65 ms
relocated: 4360 of 4377 (99.6%), wrong: 0
```

A relocation target is each line and each block of 3 and 10 lines of `src/lang.rs`. The other agent adds 7 lines, and sometimes deletes 1 or 2, at a different place.
`tests/rebase.rs` has a harder test with 20,000 random files, with copies and deletions. For lines of real code, it found no wrong position.

## 2. Tokens

`bench/tokens.py`, tokenizer `o200k_base`, the same tasks in each tool. Each cell is input tokens / output tokens / calls.
Hashline is commit `fae5fca`. TrueLine is commit `fc94560`. The fixture is the source of this project at commit `160f3a2`.

| in / out / calls | native-full | native-grep | hashline | trueline | anchor |
| --- | --- | --- | --- | --- | --- |
| replace a body | 4144 / 691 / 2 | 589 / 728 / 3 | 1032 / 127 / 3 | 680 / 137 / 3 | 545 / 104 / 2 |
| change one line | 1644 / 67 / 2 | 50 / 104 / 3 | 79 / 67 / 2 | 55 / 85 / 2 | 54 / 74 / 2 |
| delete a function | 4144 / 231 / 2 | 197 / 268 / 3 | 395 / 79 / 3 | 323 / 88 / 3 | 213 / 49 / 2 |
| body, file moved | 4144 / 691 / 2 | 589 / 728 / 3 | 1905 / 254 / 6 | 1386 / 274 / 6 | 549 / 104 / 2 |
| structure | 4116 / 11 / 1 | 591 / 46 / 1 | 6016 / 10 / 1 | 701 / 13 / 1 | 639 / 8 / 1 |
| see new changes | 4121 / 11 / 1 | 4121 / 11 / 1 | 6022 / 10 / 1 | 4598 / 13 / 1 | 70 / 18 / 1 |
| total | 22313 / 1702 / 10 | 6137 / 1885 / 14 | 15449 / 547 / 16 | 7743 / 610 / 16 | 2070 / 357 / 10 |
| tool definitions | built in | built in | 3549 | 1856 | 1518 |

- `native-full`: the agent always reads the full file, then replaces a string.
- `native-grep`: the agent uses `grep` and reads only the correct lines, then replaces a string.

## 3. Goals

| Goal | Result |
| --- | --- |
| Input tokens, 60% less than full reads | 91% less |
| Output tokens, 40% less than string replacement | 79% less |
| Warm read p95, 100 KB: less than 5 ms | Obeyed, section 1 |
| Edit p95: less than 10 ms | Obeyed, section 1 |
| Relocation of moved code: 95% or more | Obeyed, section 1 |
| Wrong relocations: 0 | 0 in the two tests with real code |
| MCP tools: 6 or fewer | 6 |

## 4. How to read these numbers

- This is a script with an ideal agent, not a test with a model. It has no wrong calls. `BL-016` is the live test.
- Against an agent that uses `grep` well, the input for simple edits is almost equal. The gain is in the output, in moved files, and in deltas.
- The tool definitions cost 1518 tokens in each session. In a session with only some small edits, this can be more than the gain.
- The tasks are few, and the author of this project selected them.

## 5. Live test of the plugin

Date: 2026-12-22. Claude Code 2.1.354 with Sonnet, warm prompt cache, one measured run for each cell. The prompts did not mention anchor.
Each cell is the cost / output tokens / turns. All results were correct.

| Task | Built-in tools | Plugin |
| --- | --- | --- |
| Rename in 3 files and change a function | $0.114 / 2176 / 12 | $0.074 / 1528 / 8 |
| Change one small Python file | $0.045 / 433 / 3 | $0.057 / 842 / 4 |
| Explain the changes since the last commit | $0.052 / 863 / 3 | $0.064 / 1102 / 5 |

- With only the server, or with the server and the skill, the agent did not use anchor for edits. With the session reminder and `alwaysLoad`, it used anchor in all tasks.
- The plugin costs more for small tasks and less for the task with many edits.
- One run is not sufficient for a firm conclusion. `BL-016` is the full test.
