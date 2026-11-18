# Verify: gh-3 at 81cb56bdced653e64c6c7f30f11c3db4f7ee1deb (attempt 1 after human reset; fourth verify run)

Verified product commit: `93ca941ca71214825413d9171694ff30430d6aa3`.
Claimed head: `81cb56bdced653e64c6c7f30f11c3db4f7ee1deb`. Harness codex; model gpt-6.1-sol; run verify-gh3-08576ba9.

## Gate

Config defines only `test: bash scripts/test.sh`. No typecheck, lint or build command is configured.
Both gates ran independently from the clean claimed head before criterion probes.

- Windows Git Bash: `bash -c "bash scripts/test.sh"`, Node 111 tests, 108 passed, 0 failed, 3 expected platform skips. Python skip line printed; exit 0. `evidence/r4/gate-win32.json`.
- WSL Ubuntu clean LF archive of the same SHA: `bash -c 'bash scripts/test.sh'`. Python 213 tests in 46.462 s, OK (skipped=1); exit 0. Full Node and Python output: `evidence/r4/gate-linux.txt`.
- Push guard installed in common/worktree git dirs; simulated main push refused with exit 1. No remote push was attempted by the probe. `evidence/r4/push-guard.json`.

## Criteria

| Criterion | Verdict | Surface | Evidence |
|---|---|---|---|
| AC1 | VERIFIED | CLI | `evidence/r4/ac1-win32.jsonl`, `evidence/r4/ac1-linux.jsonl` |
| AC2 | VERIFIED | CLI | `evidence/r4/ac2-win32.jsonl`, `evidence/r4/ac2-linux.jsonl` |
| AC3 | VERIFIED | library + CLI | `evidence/r4/ac3-win32.jsonl`, `evidence/r4/ac3-linux.jsonl` |
| AC4 | VERIFIED | CLI | `evidence/r4/ac4-win32.jsonl`, `evidence/r4/ac4-linux.jsonl` |
| AC5 | VERIFIED | library + Python | `evidence/r4/ac5-win32.jsonl`, `evidence/r4/ac5-linux.jsonl` |
| AC6 | VERIFIED | multiprocess library | `evidence/r4/ac6-win32.jsonl`, `evidence/r4/ac6-linux.jsonl` |
| AC7 | VERIFIED | CLI | `evidence/r4/ac7-win32.jsonl`, `evidence/r4/ac7-linux.jsonl` |
| AC8 | VERIFIED | library + Python | `evidence/r4/ac8-win32.jsonl`, `evidence/r4/ac8-linux.jsonl` |
| AC9 | VERIFIED | notify subprocesses | `evidence/r4/ac9-win32.jsonl`, `evidence/r4/ac9-linux.jsonl` |
| AC10 | VERIFIED | CLI | `evidence/r4/ac10-win32.jsonl`, `evidence/r4/ac10-linux.jsonl` |
| AC11 | VERIFIED | CLI | `evidence/r4/ac11-win32.jsonl`, `evidence/r4/ac11-linux.jsonl` |
| AC12 | VERIFIED | CLI | `evidence/r4/ac12-win32.jsonl`, `evidence/r4/ac12-linux.jsonl` |
| AC13 | VERIFIED | CLI + library | `evidence/r4/ac13-win32.jsonl`, `evidence/r4/ac13-linux.jsonl` |
| AC16 | VERIFIED | docs + package | `evidence/r4/ac16-win32.jsonl`, `evidence/r4/ac16-linux.jsonl` |
| AC14 | VERIFIED | Python suite + source diff | `evidence/r4/ac14-source-audit.json`, `evidence/r4/gate-linux.txt`: 213 Python tests; unchanged Python product. |
