# Benchmark Results

Date: 2026-12-22. Computer: Apple silicon, macOS. `anchor-mcp` 0.3.0 for sections 1 and 2.

## 1. Latency and relocation

`cargo run --release --example bench`

```text
file: 92 KB
read symbol, warm, p95: 0.11 ms
read 100 lines, warm, p95: 0.11 ms
edit with syntax check, p95: 1.76 ms
full parse, p95: 8.99 ms
relocated, valid code after the change: 4520 of 4539 (99.6%), wrong: 0
relocated, broken code after the change: 3513 of 4539 (77.4%), wrong: 0
```

A relocation target is each line and each block of 3 and 10 lines of `src/lang.rs`. The other agent adds 7 lines at a different place. In the broken case, the lines are from random places and it deletes 1 or 2, so the file has syntax errors and Anchor rejects more.
`tests/audit.rs` makes functions with almost equal lines and changes them at random. A long run had 143,605 relocations, and no edit went to a different function. In 0.8%, an equal line in the same function had a different origin.
`tests/rebase.rs` has a harder test with 20,000 random files, with copies and deletions. For lines of real code, it found no wrong position.

## 2. Tokens

`bench/tokens.py`, tokenizer `o200k_base`, the same tasks in each tool. Each cell is input tokens / output tokens / calls.
Hashline is commit `fae5fca`. TrueLine is commit `fc94560`. The fixture is the source of this project at commit `160f3a2`.

| in / out / calls | native-full | native-grep | hashline | trueline | anchor |
| --- | --- | --- | --- | --- | --- |
| replace a body | 4144 / 691 / 2 | 589 / 728 / 3 | 1032 / 127 / 3 | 680 / 137 / 3 | 545 / 108 / 2 |
| change one line | 1644 / 67 / 2 | 50 / 104 / 3 | 79 / 67 / 2 | 55 / 85 / 2 | 54 / 78 / 2 |
| delete a function | 4144 / 231 / 2 | 197 / 268 / 3 | 395 / 79 / 3 | 323 / 88 / 3 | 213 / 53 / 2 |
| body, file moved | 4144 / 691 / 2 | 589 / 728 / 3 | 1905 / 254 / 6 | 1386 / 274 / 6 | 597 / 108 / 2 |
| structure | 4116 / 11 / 1 | 591 / 46 / 1 | 6016 / 10 / 1 | 701 / 13 / 1 | 639 / 8 / 1 |
| see new changes | 4121 / 11 / 1 | 4121 / 11 / 1 | 6022 / 10 / 1 | 4598 / 13 / 1 | 70 / 18 / 1 |
| total | 22313 / 1702 / 10 | 6137 / 1885 / 14 | 15449 / 547 / 16 | 7743 / 610 / 16 | 2118 / 373 / 10 |
| tool definitions | built in | built in | 3549 | 1856 | 1836 |

- `native-full`: the agent always reads the full file, then replaces a string.
- `native-grep`: the agent uses `grep` and reads only the correct lines, then replaces a string.

## 3. Goals

| Goal | Result |
| --- | --- |
| Input tokens, 60% less than full reads | 91% less |
| Output tokens, 40% less than string replacement | 78% less |
| Warm read p95, 100 KB: less than 5 ms | Obeyed, section 1 |
| Edit p95: less than 10 ms | Obeyed, section 1 |
| Relocation of moved code: 95% or more | Obeyed, section 1 |
| Wrong relocations: 0 | 0 in the tests with real code. Version 0.1.0 had errors that these tests did not find: `CHANGELOG.md` |
| MCP tools: 6 or fewer | 6 |

## 4. How to read these numbers

- This is a script with an ideal agent, not a test with a model. It has no wrong calls. Section 6 is the live test.
- Against an agent that uses `grep` well, the input for simple edits is almost equal. The gain is in the output, in moved files, and in deltas.
- The tool definitions cost 1836 tokens in each session. In a session with only some small edits, this can be more than the gain.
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
  Codex reads with shell commands and changes many files with one patch: 4.6 calls for a session, against 9.0 with Anchor. Section 7 has the result of a change.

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

## 7. Edits of many files, and `substitute`

Date: 2026-12-22. The logs of section 6 showed two causes of the extra work in Codex: `anchor_edit` changed only one file in a call, and the instructions made the agent send full functions for small changes.
Now one call changes many files, `substitute` changes only some words, and the instructions are new.

The code was the one before `v0.2.0`. The test is the same as in section 6: 60 new sessions, with and without Anchor, in a mixed sequence, after one round to fill the prompt cache. `bench/live-results-files.jsonl` has each session. All 60 results are correct.

Anchor compared with the built-in tools (sums of the medians):

| | Claude Code, before | Claude Code, now | Codex, before | Codex, now |
| --- | ---: | ---: | ---: | ---: |
| Cost | -20% | -15% | not known | not known |
| Output tokens | -40% | -49% | +29% | -10% |
| New input tokens | -15% | +1% | +22% | +9% |
| Cached input tokens | -13% | +4% | +51% | +17% |
| Time | -29% | -38% | +24% | -5% |
| Calls in a session | 6.0 and 12.1 | 4.4 and 11.9 | 9.0 and 4.6 | 4.2 and 4.9 |

- **Codex:** Anchor is now about equal to the built-in tools. It writes less and is not slower, but it still reads more. The goal of `BL-024` is not fully reached.
- **Claude Code:** the rename costs 45% less than with the built-in tools (25% before). The task with many edits costs 13% more (25% less before): in two of three sessions, the agent searched with much context and then read the full file too.
- The difference between 20% and 15% can be chance. Three sessions for each cell cannot show it.

| Correct results | claude-native | claude-anchor | codex-native | codex-anchor |
| --- | --- | --- | --- | --- |
| rename | 3 of 3 | 3 of 3 | 3 of 3 | 3 of 3 |
| change one function | 3 of 3 | 3 of 3 | 3 of 3 | 3 of 3 |
| find a bug | 3 of 3 | 3 of 3 | 3 of 3 | 3 of 3 |
| add a feature | 3 of 3 | 3 of 3 | 3 of 3 | 3 of 3 |
| many edits | 3 of 3 | 3 of 3 | 3 of 3 | 3 of 3 |

| Cost in USD, median | claude-native | claude-anchor |
| --- | --- | --- |
| rename | 0.096 (0.091 to 0.100) | 0.053 (0.053 to 0.058) |
| change one function | 0.074 (0.064 to 0.079) | 0.079 (0.074 to 0.085) |
| find a bug | 0.064 (0.064 to 0.076) | 0.068 (0.068 to 0.071) |
| add a feature | 0.210 (0.188 to 0.228) | 0.139 (0.130 to 0.174) |
| many edits | 0.140 (0.140 to 0.155) | 0.158 (0.118 to 0.171) |
| sum of medians | 0.585 | 0.496 |

| New input tokens, median | claude-native | claude-anchor | codex-native | codex-anchor |
| --- | --- | --- | --- | --- |
| rename | 13,754 (13,659 to 14,032) | 9,948 (9,940 to 10,135) | 4,075 (4,054 to 4,307) | 4,128 (4,126 to 4,135) |
| change one function | 12,469 (12,221 to 16,052) | 14,101 (13,692 to 14,368) | 5,059 (4,719 to 5,270) | 4,549 (4,136 to 4,867) |
| find a bug | 11,988 (11,811 to 13,315) | 12,271 (12,119 to 12,702) | 4,788 (4,421 to 5,602) | 5,878 (5,670 to 5,990) |
| add a feature | 28,807 (27,271 to 33,480) | 23,591 (20,406 to 24,639) | 7,719 (7,291 to 8,013) | 8,873 (8,373 to 9,324) |
| many edits | 24,662 (24,490 to 25,178) | 32,406 (22,688 to 35,072) | 7,116 (7,069 to 7,424) | 7,892 (7,879 to 8,164) |
| sum of medians | 91,680 | 92,317 | 28,757 | 31,320 |

| Cached input tokens, median | claude-native | claude-anchor | codex-native | codex-anchor |
| --- | --- | --- | --- | --- |
| rename | 125,949 (103,603 to 153,444) | 65,241 (65,240 to 90,496) | 46,357 (46,208 to 46,379) | 47,754 (47,753 to 47,765) |
| change one function | 86,351 (82,402 to 132,162) | 122,788 (95,272 to 151,038) | 59,349 (59,204 to 73,613) | 73,193 (60,720 to 73,891) |
| find a bug | 82,049 (81,911 to 108,104) | 118,889 (93,050 to 119,811) | 70,169 (59,303 to 73,931) | 75,902 (75,787 to 90,219) |
| add a feature | 208,975 (186,885 to 225,699) | 198,251 (137,068 to 326,780) | 107,817 (92,997 to 108,280) | 108,319 (100,963 to 119,331) |
| many edits | 102,040 (101,625 to 136,623) | 123,974 (113,201 to 126,590) | 49,350 (49,130 to 49,546) | 85,401 (68,944 to 101,500) |
| sum of medians | 605,364 | 629,143 | 333,042 | 390,569 |

| Output tokens, median | claude-native | claude-anchor | codex-native | codex-anchor |
| --- | --- | --- | --- | --- |
| rename | 2,831 (2,572 to 2,837) | 655 (654 to 796) | 302 (287 to 323) | 254 (253 to 263) |
| change one function | 663 (643 to 1,138) | 1,156 (701 to 1,332) | 497 (483 to 538) | 307 (295 to 347) |
| find a bug | 823 (817 to 1,240) | 872 (729 to 947) | 381 (365 to 407) | 412 (408 to 464) |
| add a feature | 7,150 (6,027 to 7,402) | 3,100 (2,842 to 4,317) | 1,215 (1,208 to 1,219) | 1,004 (1,002 to 1,079) |
| many edits | 3,146 (3,127 to 4,047) | 1,620 (1,588 to 1,829) | 611 (597 to 659) | 728 (711 to 764) |
| sum of medians | 14,613 | 7,403 | 3,006 | 2,705 |

| Seconds, median | claude-native | claude-anchor | codex-native | codex-anchor |
| --- | --- | --- | --- | --- |
| rename | 18 (16 to 18) | 6 (6 to 7) | 17 (15 to 18) | 15 (14 to 16) |
| change one function | 8 (7 to 11) | 11 (7 to 13) | 25 (22 to 27) | 21 (19 to 23) |
| find a bug | 8 (7 to 10) | 9 (7 to 9) | 24 (22 to 33) | 25 (24 to 39) |
| add a feature | 45 (37 to 45) | 23 (21 to 33) | 45 (45 to 46) | 38 (35 to 54) |
| many edits | 19 (18 to 24) | 12 (12 to 14) | 22 (22 to 24) | 28 (27 to 32) |
| sum of medians | 98 | 61 | 133 | 127 |
