# Verify: gh-3 at 6bd405020d269fc4edea35d3a910a549fc158ccf (attempt 2)

Verified branch head: `6bd405020d269fc4edea35d3a910a549fc158ccf`; product fix commit: `9467c85`.
Claim `62c9f5a` changes status only. Windows gate starts with a clean worktree;
Linux runs a clean LF archive of the claim, not the Windows working files.
Harness: codex, model gpt-6.1-sol, run verify-gh3-d3c27b1d.
The independent scratch consumer is `evidence/verify-driver.mjs`, inspected and rerun here.
New evidence is under `evidence/r2/`; prior evidence remains under `evidence/`.

## Gate

Configured: `bash scripts/test.sh`. No typecheck, lint or build command is configured.
Windows Git Bash: 107 tests, 105 passed, 2 skipped, fail 0, exit 0;
Python skipped because it cannot import fcntl (`evidence/r2/gate-win32.json`).
Linux: 107 Node tests, 106 passed, 1 Windows-only skip, fail 0; Python ran 213 tests,
OK (skipped=1); exit 0 (`evidence/r2/gate-linux.txt`).
Push guard: simulated main push rejected, exit 1, no push attempted.

## Criteria

| Criterion | Verdict | Surface | Evidence and observation |
|---|---|---|---|
| AC1 | VERIFIED | CLI | `evidence/r2/ac1-win32.jsonl`, `evidence/r2/ac1-linux.jsonl`: 96 flag/config combinations match native Python on each platform. |
| AC2 | VERIFIED | CLI | `evidence/r2/ac2-win32.jsonl`, `evidence/r2/ac2-linux.jsonl`: native reference errors, JSON prefix and one-line shape errors pass. |
| AC3 | VERIFIED | CLI/library | `evidence/r2/ac3-win32.jsonl`, `evidence/r2/ac3-linux.jsonl`, console JSON: family errors and ordering match Python; warn mode logs all three problems; steps keeps exit 0. |
| AC4 | VERIFIED | CLI/library | `evidence/r2/ac4-win32.jsonl`, `evidence/r2/ac4-linux.jsonl`: ledger forms match for malformed input, missing fields, ties, float text, escaped Unicode and two UTC days. |
| AC5 | VERIFIED | Public library + Python | `evidence/r2/ac5-win32.jsonl`, `evidence/r2/ac5-linux.jsonl`: Node writes are read by Python, Linux Python writes are read by Node, host precedence and refusal without a project pass. |
| AC6 | VERIFIED | Concurrent public writers | `evidence/r2/ac6-win32.jsonl`, `evidence/r2/ac6-linux.jsonl`: four Node writers on each platform and mixed Node/Python writers on Linux leave exactly 200 whole records, each over 2,000 bytes. |
| AC7 | NOT VERIFIED | CLI | `evidence/r2/ac7-win32.jsonl`, `evidence/r2/ac7-linux.jsonl`, `evidence/r2/boundaries-win32.json`, `evidence/r2/boundaries-linux.json`, `evidence/r2/extra-win32.json`: ordinary reads, accented-e bytes and both rotation schedules pass, but v1 remains for unencodable text. |
| AC8 | VERIFIED | Public library + Python | `evidence/r2/ac8-win32.jsonl`, `evidence/r2/ac8-linux.jsonl`, console JSON: all nine events match Python, literal messages and size boundary pass; file write failure is logged without rejecting emit. |
| AC9 | VERIFIED | Public notify API + process | `evidence/r2/ac9-win32.jsonl`, `evidence/r2/ac9-linux.jsonl`, console JSON: argv, string form, placeholders, selection and reminder pass; stdin is EOF, shell text stays literal; missing, failing and timed-out commands log and return, with the sleeper stopped. |
| AC10 | VERIFIED | CLI + Python daemon | `evidence/r2/ac10-win32.jsonl`, `evidence/r2/ac10-linux.jsonl`: Python observes Node pause; Node clears a Python breaker; resume output and remaining files match for none, valid, corrupt and both states. |
| AC11 | NOT VERIFIED | CLI | `evidence/r2/ac11-win32.jsonl`, `evidence/r2/ac11-linux.jsonl`, `evidence/r2/extra-win32.json`, `evidence/r2/extra-linux.json`: named path and invalid-argument cases pass; v3 persists because __proto__ disappears after config reload. |
| AC12 | VERIFIED | CLI | `evidence/r2/ac12-win32.jsonl`, `evidence/r2/ac12-linux.jsonl`: cwd independence, Linux symlink, version, usage exits, unsupported commands, verbosity and closed-pipe behavior pass. |
| AC13 | VERIFIED | CLI/public library | `evidence/r2/ac13-win32.jsonl`, `evidence/r2/ac13-linux.jsonl`: timestamps written by ledger, events and pause use UTC seconds; offsets, naive dates and invalid dates match Python with TZ=Asia/Seoul. |
| AC14 | VERIFIED | Python suite/source | `evidence/r2/ac14-source-audit.json`, `evidence/r2/gate-linux.txt`: no Python product file changes; clean Linux gate runs 213 tests, OK with one skip. |
| AC15 | NOT VERIFIED | Gate command | `evidence/r2/ac15-config.json`, `evidence/r2/ac15-reduced-win32.json`, `evidence/r2/ac15-reduced-linux.json`, `evidence/r2/ac15-node-fail-win32.json`, `evidence/r2/ac15-node-fail-linux.json`, `evidence/r2/ac15-python-fail-linux.json`: approved config preserved and injected failures return 1; Linux reduced PATH passes; Windows reduced PATH fails with v4. |
| AC16 | VERIFIED | Docs/package | `evidence/r2/ac16-win32.jsonl`, `evidence/r2/ac16-linux.jsonl`, `evidence/r2/ac16-dependencies.json`, `evidence/r2/ac16-lock.json`: exact approved rule, docs/defaults match, empty runtime dependencies and tracked lock confirmed. |

## Blast radius

In progress: cross-language files, rotation timing, and prototype-name project readback.

## Findings

v1 (blocker, reopened): Windows events substitutes `?` and exits 0 for Korean and Chinese
text outside cp1252; native Python exits 1 with empty stdout. The accented-e case is fixed.
Repro: `node docs/sdlc/gh-3/evidence/r2/extra-boundaries.mjs . docs/sdlc/gh-3/evidence/r2`.
Evidence: `evidence/r2/extra-win32.json`.

v2 (closed): larger replacement files are read after rotation on both platforms.
Evidence: `evidence/r2/boundaries-win32.json`, `evidence/r2/boundaries-linux.json`.

v3 (blocker, reopened): `project add __proto__` now writes the key, but config reload drops
it: `project list` prints no projects and `steps --project __proto__` exits 1. Python reads
it and exits 0. Same repro as v1; `evidence/r2/extra-win32.json`, `evidence/r2/extra-linux.json`.

v4 (blocker, AC15): the reduced-PATH Windows gate exits 1 with two Node test failures.
Repro: `C:/Program Files/Git/bin/bash.exe docs/sdlc/gh-3/evidence/verify-reduced-path.sh`.
The new encoding logic cannot resolve `reg` (`spawnSync reg ENOENT`) and falls back to
UTF-8: the same public event changes from `e9` to `c3a9` for accented e.
Minimal repro: `node docs/sdlc/gh-3/evidence/r2/reduced-encoding.mjs . docs/sdlc/gh-3/evidence/r2`.
Evidence: `evidence/r2/ac15-reduced-win32.json`, `evidence/r2/ac15-reduced-encoding-win32.json`.

## Assumptions

macOS is unexecuted, as accepted in the approved spec. Windows and WSL Linux are exercised.
Windows uses native Python without an encoding override; Linux uses the actual Python modules
with fcntl. Every run uses a temporary FACTORY_HOME and FACTORY_HOST=verifyhost.
Failure injection for the gate uses disposable scratch copies only.
