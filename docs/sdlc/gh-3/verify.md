# Verify: gh-3 at 2e649c57dbc86b34e24c46f98d12625598395c01 (attempt 3)

Verified product head: `e93a678` (claim `2e649c57dbc86b34e24c46f98d12625598395c01` changes SDLC artifacts only).
Harness: codex, model gpt-6.1-sol, run verify-gh3-a3-t65.

## Gate

Config contains only `test: bash scripts/test.sh`; typecheck, lint and build are absent.
Gate executed independently with `bash -c 'bash scripts/test.sh'` at claim
`2e649c57dbc86b34e24c46f98d12625598395c01` (product `e93a678`).
Windows uses the clean product tree in this worktree; WSL uses a clean LF archive of that exact claim.

- Windows Git Bash, Node 24.20.0: 108 tests, 106 passed, 0 failed, 2 expected platform skips;
  Python suite skipped because native Python lacks fcntl. Exit 0. `evidence/r3/gate-win32.json`.
- WSL Ubuntu, Node 24.21.0 and Python 3.14.4: Node 108 tests, 105 passed, 0 failed,
  3 expected Windows-only skips; Python `Ran 213 tests in 47.552s`, `OK (skipped=1)`. Exit 0.
  `evidence/r3/gate-linux.txt`.
- Push guard probe refused a simulated main push, exit 1, without making a push.
  `evidence/r3/push-guard.json`.

Reduced-PATH gates also exit 0 on both platforms. On Windows the Node suite has
105 passes and 3 expected skips (Python absent from PATH, plus platform skips);
Linux still runs both suites. The scripts verify that claude, codex, gh and hc
cannot be found. In disposable scratch copies, an injected Node failure makes
the gate exit 1 on both platforms, and an injected Python failure makes it exit
1 on Linux. See the AC15 row for full commands, stdout, stderr and exit codes.

## Criteria

| Criterion | Verdict | Surface | Evidence |
|---|---|---|---|
| AC1 | VERIFIED | CLI | `evidence/r3/ac1-win32.jsonl`, `evidence/r3/ac1-linux.jsonl`: 96 step combinations per platform, identical bytes and exits. |
| AC2 | VERIFIED | CLI | `evidence/r3/ac2-win32.jsonl`, `evidence/r3/ac2-linux.jsonl`: all config errors; exact stderr except approved parser/shape details. |
| AC3 | VERIFIED | library + CLI | `evidence/r3/ac3-win32.jsonl`, `evidence/r3/ac3-linux.jsonl`: family split messages, ordering, warn logs; broken-split steps preserves Python behavior. |
| AC4 | VERIFIED | CLI | `evidence/r3/ac4-win32.jsonl`, `evidence/r3/ac4-linux.jsonl`: all ledger forms; malformed line, missing fields, half-even cost, float source and UTC sums. |
| AC5 | VERIFIED | library + Python | `evidence/r3/ac5-win32.jsonl`, `evidence/r3/ac5-linux.jsonl`: public append/read interoperability; host fallbacks, absent project refused without writing. |
| AC6 | VERIFIED | multiprocess library | `evidence/r3/ac6-win32.jsonl`, `evidence/r3/ac6-linux.jsonl`: 4 Node x 50 whole records per platform; Linux 2 Node + 2 Python x 50 whole records. |
| AC7 | VERIFIED | CLI | `evidence/r3/ac7-win32.jsonl`, `evidence/r3/ac7-linux.jsonl`: CLI byte parity; real Node/Python emitters and follower within 2 s; native Windows text encoding. Also `evidence/r3/extra-win32.json` and `evidence/r3/follow-deadline-win32.json`. |
| AC8 | VERIFIED | library + Python | `evidence/r3/ac8-win32.jsonl`, `evidence/r3/ac8-linux.jsonl`: all event kinds match Python; literal messages, rotation boundary and failure containment. |
| AC9 | VERIFIED | notify subprocesses | `evidence/r3/ac9-win32.jsonl`, `evidence/r3/ac9-linux.jsonl`: argv/string hooks, placeholders, stdin EOF, no shell, selection/reminder; missing/failed/timed-out child. |
| AC10 | VERIFIED | CLI | `evidence/r3/ac10-win32.jsonl`, `evidence/r3/ac10-linux.jsonl`: pause read by Python; Python breaker cleared by Node; corrupt/no/both state resume parity. |
| AC11 | VERIFIED | CLI | `evidence/r3/ac11-win32.jsonl`, `evidence/r3/ac11-linux.jsonl`: project add/list, config preservation and readback, tilde/noncheckout/symlink, invalid flags. Also `evidence/r3/extra-win32.json`. |
| AC12 | VERIFIED | CLI | `evidence/r3/ac12-win32.jsonl`, `evidence/r3/ac12-linux.jsonl`: version from foreign cwd, Linux symlink, usage/errors, unported command, verbosity, EPIPE. |
| AC13 | VERIFIED | CLI + library | `evidence/r3/ac13-win32.jsonl`, `evidence/r3/ac13-linux.jsonl`: UTC day parsing under Asia/Seoul; invalid time ignored; every write timestamp format. |
| AC14 | VERIFIED | Python regression suite + source diff | `evidence/r3/ac14-source-audit.json`, `evidence/r3/gate-linux.txt`: no Python product changes; 213 tests, OK (skipped=1), exit 0. |
| AC15 | VERIFIED | Gate command + failure controls | `evidence/r3/ac15-config.json`, `evidence/r3/ac15-reduced-win32.json`, `evidence/r3/ac15-reduced-linux.json`, `evidence/r3/ac15-node-fail-win32.json`, `evidence/r3/ac15-node-fail-linux.json`, `evidence/r3/ac15-python-fail-linux.json`: approved settings preserved; reduced PATH exits 0; injected failures exit 1. |
| AC16 | VERIFIED | docs + package | `evidence/r3/ac16-win32.jsonl`, `evidence/r3/ac16-linux.jsonl`: exact approved rule; docs/default JSON parity; package and lock contain no dependency. Also `evidence/r3/ac16-dependencies.json`, `evidence/r3/ac16-lock.json`. |

## Blast radius

1. Shared-home files still work across implementations. Real public append/read
   calls prove Node records read identically in Python and Python records read
   identically in Node (`evidence/r3/ac5-win32.jsonl`, `evidence/r3/ac5-linux.jsonl`).
   Four independent Node writers leave exactly 200 whole records on both
   platforms; two Node and two Python writers leave exactly 200 whole records
   on Linux, with each line over 2,000 characters (`evidence/r3/ac6-*.jsonl`).
   Config writes preserve unrelated fields and special project names reload
   through `project list` and `steps`; Python reads Node's pause file and Node
   clears Python's breaker (`evidence/r3/ac10-*.jsonl`, `ac11-*.jsonl`,
   `evidence/r3/extra-win32.json`, `evidence/r3/extra-linux.json`). These clear
   the compatibility assumptions on the local Windows and Linux filesystems.
2. The console change remains usable by every ported command and offline gate.
   The command comparisons cover steps, errors, ledger, events, state, projects
   and version. Native cp1252 output preserves accented e and euro; Korean and
   Chinese fail with exit 1 and empty stdout exactly as Python does. The
   reduced-PATH public event retains the same bytes even while resolving bare
   `reg` fails with ENOENT (`evidence/r3/extra-win32.json`,
   `evidence/r3/ac15-reduced-encoding-win32.json`). Both reduced-PATH gates pass,
   without an agent, GitHub CLI or Herdr available.

Beyond the specified happy paths, exploration was bounded to three special
project names, four Unicode strings, reduced PATH and a replacement event file
larger than the old read position. All comparisons pass. The replacement
arrives in 748 ms on Windows and 752 ms on Linux, below the 2-second deadline
(`evidence/r3/follow-deadline-win32.json`, `evidence/r3/follow-deadline-linux.json`).
Node 22.19.0 is refused with one diagnostic and exit 1
(`evidence/r3/old-node-runtime.json`). No new failure was reproduced.

## Findings

| Finding | Verdict at this SHA | Evidence |
|---|---|---|
| v1: Windows event encoding | Confirmed fixed: representable bytes and unrepresentable exit/stdout match native Python. | `evidence/r3/extra-win32.json`, `evidence/r3/ac7-win32.jsonl` |
| v2: larger replacement rotation | Confirmed fixed on Windows and Linux, within 2 seconds. | `evidence/r3/follow-deadline-win32.json`, `evidence/r3/follow-deadline-linux.json` |
| v3: saved __proto__ reload | Confirmed fixed: the persisted key is listed and steps resolves it on both platforms. | `evidence/r3/extra-win32.json`, `evidence/r3/extra-linux.json` |
| v4: reduced-PATH encoding/gate | Confirmed fixed: both gates exit 0 and the event's ANSI bytes stay unchanged. | `evidence/r3/ac15-reduced-win32.json`, `evidence/r3/ac15-reduced-linux.json`, `evidence/r3/ac15-reduced-encoding-win32.json` |

No open finding or question. All 16 criteria are VERIFIED. Verdict: **pass**;
next: **review**. This run changed no product code.

## Assumptions

The approved spec accepts WSL Linux evidence and leaves macOS unexecuted. Native Windows Python uses no encoding override. All runtime probes use temporary factory homes.

## Reproduction and audit

Windows consumer: `node docs/sdlc/gh-3/evidence/verify-driver.mjs . acN <output-dir>`
for N=1..13 or 16. Each invocation uses a temporary factory home and records
its exact argv, output bytes, stderr, exit status, action and resulting state.
Linux wrapper: `wsl.exe -d Ubuntu -- bash /mnt/d/code/software-factory.gh-3/docs/sdlc/gh-3/evidence/r3/linux.sh acN`.
Its setup archive was created with core.autocrlf=false from the recorded claim,
and uses the approved user-space Node installation. Gate failures were injected
only into disposable scratch copies; source files in this worktree were never edited.

Final audit: `python docs/sdlc/gh-3/evidence/r3/final-audit.py` checks all 16
verdicts, evidence files, gate controls, closed findings and the product diff
against e93a678. Its result is `evidence/r3/final-audit.json`.
