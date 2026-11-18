# Simplicity axis: GH-3 at 84b46e3

Pinned diff: `git diff 3cdc6b52ff9ee49b46b088f5c054d6b8618025a6...84b46e37f15401dbf81111eaa760ec6ee22a8e7e`.
Commit list: `docs/sdlc/gh-3/evidence/review/commits.txt`.

## What was checked

- Read `AGENTS.md` and `docs/DESIGN.md` first, then the ticket's spec, plan, build log, decisions and current verification report, plus ADRs 0001–0003.
- Inspected every added runtime module, the entry point, package and gate scaffolding, and all Node tests/helpers/fixtures at the pinned commit. Checked for unnecessary dispatch layers, one-user abstractions, wider-lived state, dead/debug code, redundant guards/tests and opportunities to delete code.
- Traced the config, ledger, events and pause/breaker seams against the planned Python ports. The command registry/parser has multiple command users; logging and output are shared. The state module uses the existing files rather than adding another ticket state store. The ledger summary exports are explicitly planned foundation APIs.
- Assessed `PyFloat`, Python truthiness/serialization/rounding, path handling, console encoding, replacement-file identity and own-key handling against the parity requirements. Removing those mechanisms would discard required behavior; they are not scope findings. Examined both fix commits in full for additions beyond v1–v4.
- Review method was static source and git-history inspection. No tests or verified behavior were rerun.

## Fix-round size comparison

Counts below are cumulative three-dot diffs from the pinned base, obtained from git numstat. Runtime means `src/` plus `bin/factory.js`; tests means `tests/node/`; evidence means the ticket's `evidence/` tree, including its consumer scripts. Other ticket artifacts are separated from those categories. Repository docs, package files and gate scaffolding stay at 12 files, +328/-6 throughout these snapshots.

| Snapshot | Full diff (files, additions/deletions) | Runtime lines | Test lines | Evidence lines | Other ticket artifact lines |
|---|---|---:|---:|---:|---:|
| Before fix round 2, `2be91ab` | 128, +7299/-6 | 1285 | 1178 | 3379 | 1129 |
| After fix round 2 and build log, `6bd4050` | 128, +7385/-6 | 1316 | 1222 | 3379 | 1140 |
| Before fix round 3, `72ec30f` | 205, +11553/-6 | 1316 | 1222 | 7533 | 1154 |
| Fix round 3 code commit, `405f980` | 205, +11581/-6 | 1331 | 1235 | 7533 | 1154 |
| After round 3 build log, `e93a678` | 205, +11595/-6 | 1331 | 1235 | 7533 | 1168 |
| Pinned review head, `84b46e3` | 284, +15723/-6 | 1331 | 1235 | 11657 | 1172 |

`build.md:81` records round 2's before figure correctly but leaves its after figure as “see below.” `build.md:92` repeats that older before figure for round 3; its +11581 after figure matches `405f980`. The actual round-3 starting point is `72ec30f`, as shown above, so the apparent multi-thousand-line fix growth must not be attributed to product code.

- `9467c85`: 5 files, +89/-14; net +31 runtime and +44 test lines. These implement Windows redirected-output encoding, replacement-file rotation, and ordinary storage of prototype-named projects, with corresponding regressions.
- `405f980`: 4 files, +31/-3; net +15 runtime and +13 test lines. These implement unencodable-output behavior, absolute registry executable lookup, and preservation of special keys during merge/readback, with corresponding regressions.
- From the recorded round-2 baseline to the pinned head, the +8424 increase consists of +46 runtime, +57 tests, +8278 evidence and +43 other ticket artifact lines. The fix commits introduce no new module, dependency or configuration setting. No excess product growth finding is supported by this comparison.

## Findings

### simp-1 — minor — redundant CLI invocation in the empty-ledger test

- **Location:** `tests/node/cli-ledger.test.js:24`.
- **Issue:** The assertion calls `runCli(['ledger'], { home })` twice with identical arguments and unchanged files. The second invocation only supplies fields spread into the expected result; it exercises no additional scenario.
- **Impact:** Every offline gate starts an unnecessary CLI process, and the assertion takes more work to read than the empty-ledger requirement needs.
- **Rule/evidence:** Simplicity requires removing redundant code and unnecessary test work. Spec AC4 requires the empty-ledger output; a single invocation can assert its exit code, stdout and stderr. The separate `--json` invocation on the following line covers a different behavior and should remain.
- **Fix direction:** Call `runCli` once and compare its `[code, out, err]` with `[0, 'no ledger records\n', '']`.

No blocker or major simplicity findings.
