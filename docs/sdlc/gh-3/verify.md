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
Linux gate in progress (`evidence/r2/gate-linux.txt`).
Push guard: simulated main push rejected, exit 1, no push attempted.

## Criteria

| Criterion | Verdict | Surface | Evidence and observation |
|---|---|---|---|
| AC1 | VERIFIED | CLI | `evidence/r2/ac1-win32.jsonl`, `evidence/r2/ac1-linux.jsonl`: 96 flag/config combinations match native Python on each platform. |

## Blast radius

In progress: cross-language files, rotation timing, and prototype-name project readback.

## Findings

In progress: original v1-v3 are being re-proved rather than assumed fixed.

## Assumptions

macOS is unexecuted, as accepted in the approved spec. Windows and WSL Linux are exercised.
Windows uses native Python without an encoding override; Linux uses the actual Python modules
with fcntl. Every run uses a temporary FACTORY_HOME and FACTORY_HOST=verifyhost.
Failure injection for the gate uses disposable scratch copies only.
