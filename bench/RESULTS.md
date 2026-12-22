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

- This is a script with an ideal agent, not a test with a model. It has no wrong calls. Section 6 is the live test.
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
- One run is not sufficient for a firm conclusion. Section 6 has more runs.

## 6. Live test with 90 sessions

Date: 2026-12-22. `bench/live.py` has the tasks and the graders. `bench/live-results.jsonl` has each session.

- 5 tasks in the source of `v0.1.0`, 3 sessions for each task and setup.
- Claude Code 2.1.354 with Sonnet 5.6. Codex 0.179.0 with its default model and medium effort.
- Anchor and TrueLine have their plugin. Hashline has its server and the instruction that its README gives. In Codex, Anchor has the server and `integrations/instructions.md`.
- The clients are clean: no user settings, plugins, skills, or hooks, only what comes with the client. `python3 bench/live.py probe` shows what Codex sees.
- A hidden test and the existing tests grade each result.

### Conclusions

- **All 90 results are correct.** These tasks do not show a difference in quality.
- **Claude Code: Anchor costs 20% less than the built-in tools**, writes 40% fewer tokens, and needs 29% less time (sums of the medians).
  The gain is in tasks with many edits: 25% to 34% less cost. The two tasks with one small edit cost about 5% more, and their ranges overlap.
- **Claude Code, other tools:** TrueLine costs 4% less than the built-in tools. Hashline costs 11% more.
- **Codex: Anchor is worse than the built-in tools.** It uses 22% more new input tokens, 51% more cached input tokens, 29% more output tokens, and 24% more time.
  Codex reads with shell commands and changes many files with one patch: 4.6 calls for a session, against 9.0 with Anchor. `BL-024` is the work on this.

### Limits

- Three sessions for each cell are few. The code base is small, and it is the source of this project.
- No other program changed the files during a session. The safety of Anchor has no effect on these numbers.
- The first 30 Codex sessions were not clean. They loaded the skills and the remote plugins of the user, and 6 of them used a skill. They are replaced. The conclusion was the same.
- The first grades had 19 false failures. All sessions used one Cargo build directory, and Cargo used old builds. The script now prevents this, and all saved results were graded again.

### Tables

| Correct results | claude-native | claude-anchor | claude-hashline | claude-trueline | codex-native | codex-anchor |
| --- | --- | --- | --- | --- | --- | --- |
| rename | 3 of 3 | 3 of 3 | 3 of 3 | 3 of 3 | 3 of 3 | 3 of 3 |
| change one function | 3 of 3 | 3 of 3 | 3 of 3 | 3 of 3 | 3 of 3 | 3 of 3 |
| find a bug | 3 of 3 | 3 of 3 | 3 of 3 | 3 of 3 | 3 of 3 | 3 of 3 |
| add a feature | 3 of 3 | 3 of 3 | 3 of 3 | 3 of 3 | 3 of 3 | 3 of 3 |
| many edits | 3 of 3 | 3 of 3 | 3 of 3 | 3 of 3 | 3 of 3 | 3 of 3 |

| Cost in USD, median | claude-native | claude-anchor | claude-hashline | claude-trueline |
| --- | --- | --- | --- | --- |
| rename | 0.091 (0.090 to 0.097) | 0.068 (0.067 to 0.072) | 0.081 (0.075 to 0.081) | 0.090 (0.088 to 0.094) |
| change one function | 0.073 (0.070 to 0.091) | 0.077 (0.076 to 0.085) | 0.090 (0.089 to 0.092) | 0.091 (0.088 to 0.093) |
| find a bug | 0.077 (0.064 to 0.077) | 0.081 (0.075 to 0.090) | 0.092 (0.077 to 0.105) | 0.093 (0.082 to 0.093) |
| add a feature | 0.209 (0.200 to 0.228) | 0.137 (0.135 to 0.171) | 0.263 (0.200 to 0.266) | 0.177 (0.172 to 0.201) |
| many edits | 0.158 (0.142 to 0.172) | 0.119 (0.118 to 0.125) | 0.149 (0.149 to 0.154) | 0.134 (0.128 to 0.165) |
| sum of medians | 0.607 | 0.483 | 0.675 | 0.585 |

| New input tokens, median | claude-native | claude-anchor | claude-hashline | claude-trueline | codex-native | codex-anchor |
| --- | --- | --- | --- | --- | --- | --- |
| rename | 13,564 (13,123 to 13,566) | 11,227 (10,842 to 11,371) | 12,660 (12,204 to 12,664) | 12,926 (12,792 to 13,032) | 3,310 (2,971 to 3,341) | 6,063 (5,948 to 6,130) |
| change one function | 12,715 (12,321 to 13,976) | 13,620 (13,259 to 15,062) | 18,379 (18,276 to 18,559) | 14,322 (14,146 to 14,862) | 5,272 (4,492 to 5,401) | 5,551 (4,083 to 6,127) |
| find a bug | 13,115 (11,881 to 13,244) | 13,340 (12,782 to 13,915) | 18,484 (13,359 to 19,777) | 15,063 (13,557 to 15,100) | 5,378 (4,713 to 5,743) | 6,241 (6,120 to 6,359) |
| add a feature | 31,855 (28,228 to 34,254) | 22,417 (22,270 to 24,509) | 46,316 (33,504 to 48,071) | 27,500 (26,915 to 29,987) | 9,232 (9,115 to 18,357) | 9,128 (8,660 to 9,200) |
| many edits | 25,776 (24,644 to 29,205) | 22,169 (22,090 to 24,200) | 29,720 (29,430 to 30,354) | 25,174 (23,686 to 31,221) | 6,938 (6,824 to 7,074) | 9,887 (8,737 to 9,910) |
| sum of medians | 97,025 | 82,773 | 125,559 | 94,985 | 30,130 | 36,870 |

| Cached input tokens, median | claude-native | claude-anchor | claude-hashline | claude-trueline | codex-native | codex-anchor |
| --- | --- | --- | --- | --- | --- | --- |
| rename | 129,038 (103,373 to 152,417) | 90,756 (89,476 to 115,889) | 131,801 (101,505 to 131,888) | 149,459 (149,034 to 175,695) | 33,079 (33,003 to 33,100) | 79,837 (79,719 to 80,062) |
| change one function | 107,673 (107,268 to 162,449) | 121,511 (121,049 to 122,845) | 109,342 (109,134 to 109,400) | 185,768 (159,615 to 214,824) | 72,941 (72,225 to 87,658) | 73,063 (64,249 to 103,210) |
| find a bug | 107,768 (81,899 to 107,817) | 145,941 (118,627 to 200,066) | 135,392 (109,545 to 146,721) | 157,341 (155,135 to 157,827) | 73,581 (58,949 to 74,229) | 110,681 (80,537 to 120,049) |
| add a feature | 213,353 (191,715 to 230,872) | 135,361 (100,335 to 285,527) | 277,870 (252,818 to 310,585) | 210,092 (205,507 to 215,792) | 111,925 (51,866 to 113,011) | 145,597 (136,733 to 147,222) |
| many edits | 136,837 (101,764 to 137,644) | 111,198 (78,032 to 111,324) | 129,929 (129,398 to 130,396) | 115,719 (110,005 to 130,461) | 49,334 (49,274 to 65,433) | 106,885 (105,607 to 128,888) |
| sum of medians | 694,669 | 604,767 | 784,334 | 818,379 | 340,860 | 516,063 |

| Output tokens, median | claude-native | claude-anchor | claude-hashline | claude-trueline | codex-native | codex-anchor |
| --- | --- | --- | --- | --- | --- | --- |
| rename | 2,545 (2,501 to 2,721) | 1,428 (1,421 to 1,535) | 1,716 (1,622 to 1,750) | 2,321 (2,205 to 2,429) | 210 (203 to 214) | 528 (519 to 553) |
| change one function | 1,109 (985 to 1,891) | 1,057 (999 to 1,285) | 544 (513 to 641) | 1,477 (1,271 to 1,509) | 362 (327 to 529) | 532 (321 to 788) |
| find a bug | 1,278 (879 to 1,367) | 1,329 (1,228 to 1,426) | 1,018 (751 to 1,171) | 1,707 (1,264 to 1,720) | 490 (485 to 543) | 584 (450 to 901) |
| add a feature | 6,532 (6,217 to 6,743) | 3,540 (3,450 to 4,456) | 4,634 (3,838 to 4,893) | 4,616 (4,417 to 5,959) | 1,428 (1,095 to 1,584) | 1,453 (1,372 to 2,151) |
| many edits | 4,139 (3,321 to 4,145) | 1,962 (1,866 to 2,012) | 1,881 (1,735 to 1,928) | 2,265 (2,201 to 2,733) | 643 (619 to 869) | 956 (928 to 1,076) |
| sum of medians | 15,603 | 9,316 | 9,793 | 12,386 | 3,133 | 4,053 |

| Seconds, median | claude-native | claude-anchor | claude-hashline | claude-trueline | codex-native | codex-anchor |
| --- | --- | --- | --- | --- | --- | --- |
| rename | 17 (16 to 18) | 10 (10 to 11) | 12 (11 to 12) | 16 (16 to 17) | 12 (12 to 15) | 24 (24 to 26) |
| change one function | 10 (10 to 15) | 10 (10 to 12) | 6 (6 to 7) | 13 (11 to 15) | 22 (19 to 27) | 24 (18 to 36) |
| find a bug | 10 (8 to 11) | 12 (12 to 14) | 10 (8 to 10) | 14 (12 to 14) | 25 (24 to 34) | 27 (26 to 39) |
| add a feature | 39 (38 to 42) | 25 (25 to 31) | 33 (29 to 34) | 32 (31 to 38) | 50 (30 to 53) | 57 (52 to 69) |
| many edits | 24 (20 to 25) | 14 (13 to 14) | 13 (13 to 14) | 15 (15 to 19) | 26 (25 to 33) | 35 (34 to 40) |
| sum of medians | 100 | 71 | 74 | 90 | 135 | 167 |
