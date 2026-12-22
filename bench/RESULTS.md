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
- A hidden test and the existing tests grade each result.

### Conclusions

- **All 90 results are correct.** These tasks do not show a difference in quality.
- **Claude Code: Anchor costs 20% less than the built-in tools**, writes 40% fewer tokens, and needs 29% less time (sums of the medians).
  The gain is in tasks with many edits: 25% to 34% less cost. The two tasks with one small edit cost about 5% more, and their ranges overlap.
- **Claude Code, other tools:** TrueLine costs 4% less than the built-in tools. Hashline costs 11% more.
- **Codex: Anchor is worse than the built-in tools.** It uses 11% more new input tokens, 79% more cached input tokens, 24% more output tokens, and 30% more time.
  Codex reads with shell commands and changes many files with one patch: 4.5 calls for a session, against 9.3 with Anchor. `BL-024` is the work on this.

### Limits

- Three sessions for each cell are few. The code base is small, and it is the source of this project.
- No other program changed the files during a session. The safety of Anchor has no effect on these numbers.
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
| rename | 13,564 (13,123 to 13,566) | 11,227 (10,842 to 11,371) | 12,660 (12,204 to 12,664) | 12,926 (12,792 to 13,032) | 8,108 (7,960 to 8,467) | 9,408 (9,262 to 9,732) |
| change one function | 12,715 (12,321 to 13,976) | 13,620 (13,259 to 15,062) | 18,379 (18,276 to 18,559) | 14,322 (14,146 to 14,862) | 8,914 (8,703 to 8,920) | 8,735 (8,016 to 9,931) |
| find a bug | 13,115 (11,881 to 13,244) | 13,340 (12,782 to 13,915) | 18,484 (13,359 to 19,777) | 15,063 (13,557 to 15,100) | 9,260 (8,938 to 9,614) | 9,585 (9,482 to 9,690) |
| add a feature | 31,855 (28,228 to 34,254) | 22,417 (22,270 to 24,509) | 46,316 (33,504 to 48,071) | 27,500 (26,915 to 29,987) | 11,253 (10,904 to 12,988) | 12,519 (12,413 to 12,752) |
| many edits | 25,776 (24,644 to 29,205) | 22,169 (22,090 to 24,200) | 29,720 (29,430 to 30,354) | 25,174 (23,686 to 31,221) | 10,560 (10,285 to 11,287) | 13,028 (12,952 to 13,281) |
| sum of medians | 97,025 | 82,773 | 125,559 | 94,985 | 48,095 | 53,275 |

| Cached input tokens, median | claude-native | claude-anchor | claude-hashline | claude-trueline | codex-native | codex-anchor |
| --- | --- | --- | --- | --- | --- | --- |
| rename | 129,038 (103,373 to 152,417) | 90,756 (89,476 to 115,889) | 131,801 (101,505 to 131,888) | 149,459 (149,034 to 175,695) | 58,192 (58,056 to 58,597) | 113,034 (98,207 to 130,443) |
| change one function | 107,673 (107,268 to 162,449) | 121,511 (121,049 to 122,845) | 109,342 (109,134 to 109,400) | 185,768 (159,615 to 214,824) | 76,059 (75,830 to 93,598) | 92,082 (77,280 to 153,408) |
| find a bug | 107,768 (81,899 to 107,817) | 145,941 (118,627 to 200,066) | 135,392 (109,545 to 146,721) | 157,341 (155,135 to 157,827) | 92,248 (74,470 to 111,358) | 166,174 (149,493 to 167,399) |
| add a feature | 213,353 (191,715 to 230,872) | 135,361 (100,335 to 285,527) | 277,870 (252,818 to 310,585) | 210,092 (205,507 to 215,792) | 94,792 (93,690 to 119,042) | 184,414 (144,041 to 199,880) |
| many edits | 136,837 (101,764 to 137,644) | 111,198 (78,032 to 111,324) | 129,929 (129,398 to 130,396) | 115,719 (110,005 to 130,461) | 60,487 (59,968 to 80,468) | 126,975 (126,712 to 164,734) |
| sum of medians | 694,669 | 604,767 | 784,334 | 818,379 | 381,778 | 682,679 |

| Output tokens, median | claude-native | claude-anchor | claude-hashline | claude-trueline | codex-native | codex-anchor |
| --- | --- | --- | --- | --- | --- | --- |
| rename | 2,545 (2,501 to 2,721) | 1,428 (1,421 to 1,535) | 1,716 (1,622 to 1,750) | 2,321 (2,205 to 2,429) | 328 (319 to 357) | 601 (576 to 780) |
| change one function | 1,109 (985 to 1,891) | 1,057 (999 to 1,285) | 544 (513 to 641) | 1,477 (1,271 to 1,509) | 499 (496 to 508) | 381 (353 to 540) |
| find a bug | 1,278 (879 to 1,367) | 1,329 (1,228 to 1,426) | 1,018 (751 to 1,171) | 1,707 (1,264 to 1,720) | 548 (345 to 570) | 779 (667 to 915) |
| add a feature | 6,532 (6,217 to 6,743) | 3,540 (3,450 to 4,456) | 4,634 (3,838 to 4,893) | 4,616 (4,417 to 5,959) | 1,385 (1,154 to 1,389) | 1,596 (1,342 to 1,755) |
| many edits | 4,139 (3,321 to 4,145) | 1,962 (1,866 to 2,012) | 1,881 (1,735 to 1,928) | 2,265 (2,201 to 2,733) | 660 (598 to 825) | 887 (879 to 1,015) |
| sum of medians | 15,603 | 9,316 | 9,793 | 12,386 | 3,420 | 4,244 |

| Seconds, median | claude-native | claude-anchor | claude-hashline | claude-trueline | codex-native | codex-anchor |
| --- | --- | --- | --- | --- | --- | --- |
| rename | 17 (16 to 18) | 10 (10 to 11) | 12 (11 to 12) | 16 (16 to 17) | 17 (17 to 19) | 30 (28 to 42) |
| change one function | 10 (10 to 15) | 10 (10 to 12) | 6 (6 to 7) | 13 (11 to 15) | 23 (22 to 29) | 21 (20 to 37) |
| find a bug | 10 (8 to 11) | 12 (12 to 14) | 10 (8 to 10) | 14 (12 to 14) | 26 (18 to 27) | 40 (32 to 45) |
| add a feature | 39 (38 to 42) | 25 (25 to 31) | 33 (29 to 34) | 32 (31 to 38) | 52 (38 to 57) | 60 (51 to 91) |
| many edits | 24 (20 to 25) | 14 (13 to 14) | 13 (13 to 14) | 15 (15 to 19) | 24 (24 to 43) | 34 (33 to 53) |
| sum of medians | 100 | 71 | 74 | 90 | 142 | 185 |
