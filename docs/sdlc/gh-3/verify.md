# Verify: gh-3 at 2e649c57dbc86b34e24c46f98d12625598395c01 (attempt 3)

Verified product head: `e93a678` (claim `2e649c57dbc86b34e24c46f98d12625598395c01` changes SDLC artifacts only).
Harness: codex, model gpt-6.1-sol, run verify-gh3-a3-t65.

## Gate

In progress. Config contains only `test: bash scripts/test.sh`; typecheck, lint and build are absent.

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
| AC16 | VERIFIED | docs + package | `evidence/r3/ac16-win32.jsonl`, `evidence/r3/ac16-linux.jsonl`: exact approved rule; docs/default JSON parity; package and lock contain no dependency. |

## Blast radius

In progress: mixed Python/Node homes and writers, Windows encoding under reduced PATH, rotation.

## Findings

v1-v4 are closed by build, pending fresh proof at this SHA.

## Assumptions

The approved spec accepts WSL Linux evidence and leaves macOS unexecuted. Native Windows Python uses no encoding override. All runtime probes use temporary factory homes.
