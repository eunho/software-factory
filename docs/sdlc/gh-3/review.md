# Review: gh-3 at 7c507188d5b97c0c99add93c5c2615dd881001aa (attempt 1 after human reset; second review run)

## Summary

**Verdict: pass; next: ship.** Earlier blockers r1/r3/r8/r9 and cleanup follow-up
r13 are resolved in 93ca941. Eight existing minors remain; one new minor, r14,
concerns observation in a new test. No blocker or major remains open.

| Axis | Blockers | Majors | Minors | Worst finding in this axis |
|---|---:|---:|---:|---|
| Spec | 0 | 0 | 2 | Existing ACP coverage and evidence-pointer follow-ups r2/r10 |
| Standards | 0 | 0 | 4 | Minor test-observation/oracle follow-ups r4/r5/r6/r14 |
| Correctness | 0 | 0 | 2 | Existing usage-exit and narrow rotation follow-ups r7/r12 |
| Security | 0 | 0 | 0 | None; r8/r9 resolved |
| Simplicity | 0 | 0 | 1 | Existing redundant invocation r11 |

The parent completed all five axes sequentially, then dispatched fresh scoped
subreviews for each axis. Their reports are reconciled before closure; the
subreviewers change only their assigned reports, with no product edits. Read spec, plan, build, verify, decisions, answers,
DESIGN, AGENTS/CLAUDE, GLOSSARY and ADRs 0001-0003. No separate coding standards,
contributing guide or linter config was found. Reviewed every new product hunk;
unchanged code retains its earlier review, with no new minors raised on it.

Pinned base: `3cdc6b52ff9ee49b46b088f5c054d6b8618025a6` (main and origin/main).
Pinned incoming head: `7c507188d5b97c0c99add93c5c2615dd881001aa`.
Product head: `93ca941ca71214825413d9171694ff30430d6aa3`.
The full three-dot diff and commit list were captured once; the latter is in
`evidence/review-r2/commits.txt`, and the full diff is reproducible from the refs.
Cumulative non-SDLC diff: 33 files, +2932/-6. New product/test changes since the
previous pinned review: 3 files, +55/-7, all in 93ca941.

Verify's headline SHA is older (81cb56b), but its product SHA is 93ca941.
`git diff 93ca941..7c50718 -- . ':!docs/sdlc'` printed nothing. Its 16 VERIFIED
criteria and fix controls still cover this product and were inspected rather
than re-proved. The required final-change gate ran through native Git Bash:

```text
"C:/Program Files/Git/bin/bash.exe" -c "bash scripts/test.sh"
tests 111; suites 19; pass 108; fail 0; skipped 3; exit 0
Python suite skipped: python3 is missing or cannot import fcntl (it runs on macOS and Linux)
```

Receipt: `evidence/review-r2/gate-win32.txt` and `gate-exit.txt`. Exclusions are
POSIX modes, the symlink entry point and mixed Python writers. Verify's unchanged-
product Linux gate passes Node and 213 Python tests (one Python skip) in
`evidence/r4/gate-linux.txt`. No new Linux/macOS run or Windows ACL claim is made.
The native git simulated main-push guard probe was refused with exit 1; no
main push was attempted.

## Spec

Full axis: `evidence/review-r2/spec.md`. r1 is resolved: unsafe JSON integers
retain every digit through merge/update/serialization. AC11 requires: "Every
other key of the file and of an existing app entry is kept." Independent Python
readback covers signed/nested/81-digit values in `evidence/r4/regressions-*.json`.
Source-free JSON errors fit AC2's parser-detail exception. No new feature,
dependency, Python product change or unapproved scope was found.

- **r2, minor, `src/out.js:27`:** unexecuted multibyte Windows ACPs still fall
  back to UTF-8, outside the approved parity exceptions. Current cp1252 proof
  remains accepted. Fix/check: compare native Python/Node under ACP 932/949
  before adapting it. Evidence: `evidence/review/spec.md`.
- **r10, minor, `docs/sdlc/gh-3/decisions.tsv:22`:** the old glob decision still
  cites a missing scratchpad. The gate has independent proof, but the decision's
  evidence does not resolve. Fix: append a superseding row citing the runnable
  gate and output. Standard: review requires resolvable decision evidence.

## Standards

Full axis: `evidence/review-r2/standards.md`. r3 is resolved: availability is
checked separately, then the available Python's actual import/read must exit 0
and print True. Independent positive/import-failure controls return 0/1 in
`evidence/r4/pause-control-linux.json`. No existing test was weakened and no new
failure suppression or unimplemented stub was introduced. Runtime stays standard-
library ES modules, with offline node:test and no dependency.

- **r4, minor, `tests/node/events.test.js:78`:** returning false for every string
  command still passes. Fix: observe a launch-specific effect/diagnostic.
- **r5, minor, `tests/node/events.test.js:105`:** fixture and expectation derive
  from the production threshold, so a wrong threshold still passes. Fix: assert
  independent 5,000,000/5,000,001-byte boundaries.
- **r6, minor, `tests/node/events.test.js:139`:** the timeout test observes return
  and warning, but not stopped-child liveness. Fix: observe liveness/delayed effect
  with a positive control.

These unchanged findings cite sdlc-tdd's observable-behavior/independent-oracle
rules; full evidence is `evidence/review/standards.md`.

- **r14, minor, `tests/node/cli-state.test.js:35`:** the new permission test ignores
  project add's result and never checks that the update happened. Its fixture is
  already 0600; a failed command that writes nothing leaves every assertion true.
  This limits test coverage; the independent Linux verify probe proves the runtime
  fix. Fix: assert exit 0 and read back the added project before mode/temp checks.
  Evidence: static path analysis in `evidence/review-r2/standards.md`; sdlc-tdd
  requires observing the result of a write. No runtime failure is alleged.

## Correctness

Full axis: `evidence/review-r2/correctness.md`. Traced new integer handling through
config/CLI/state and ledger/event consumers, plus writer ownership, descriptor
close, atomic rename and failure cleanup. r13 is resolved: verify's actual rename
failures preserve the destination and leave no temp file on Windows and Linux.
Two additional failure paths passed, without repeating VERIFIED criteria:

```text
node docs/sdlc/gh-3/evidence/review-r2/write-failures.mjs
exit 0; serialization failure cleans temp and preserves destination: PASS
exclusive-create collision preserves sentinel and destination: PASS
temporaryRootRemoved: true
```

Receipt: `evidence/review-r2/write-failures.json`.

- **r7, minor, `src/cli.js:343` and `:292`:** inherited invalid command names still
  exit 1 rather than Python's usage exit 2, expected by AC12. Current verify
  reconfirms it in `evidence/r4/regressions-*.json`. Fix: own-key registry lookups.
- **r12, minor, `src/events.js:183`:** rotation between stat and open can still
  terminate follow with ENOENT. The narrow interleaving is unchanged; the earlier
  controlled repro applies: `evidence/review/correctness-followups-output.json`.
  Fix: retry an absent path and reconcile opened descriptor identity/size.

## Security

Applied sdlc-security; threat/boundary table: `evidence/review-r2/security.md`.
r8/r9 are resolved: exclusive 0600 creation precedes credential writes, and
source-free errors retain neither parser excerpts nor a source-bearing cause.
Linux update/mode/token checks and normal/verbose/loader-stack negative checks
are in `evidence/r4/regressions-*.json`.

Reviewed CLI/config/environment, local overwrite/removal, JSON consumers, notify
argv/stdio/timeout, diagnostics and dependency/evidence boundaries. No new endpoint,
auth flow, lower-trust caller, external recipient or personal-data store exists.
Package/lock have no dependencies/install scripts, so dependency audit/install is
inapplicable. The scan of all new/modified pinned blobs returned no candidates:

```text
node docs/sdlc/gh-3/evidence/review-r2/security-scan.mjs
exit 0; changedBlobsScanned: 112; candidates: []
```

Receipt and limits: `evidence/review-r2/security-scan.json`. Reviewed probes use
synthetic markers. No real credential incident or new security finding was found.

## Simplicity

Full axis: `evidence/review-r2/simplicity.md`. Checked new layers, state, wrappers,
configuration, unused/debug code and redundant tests. Build-size figures match
git: non-docs growth from +2720/-2 to +2768/-2 is net 17 runtime and 31 test lines.
All growth serves the required repairs and r13's shared cleanup; no excess product
growth, abstraction, state or configuration was found.

- **r11, minor, `tests/node/cli-ledger.test.js:24`:** the unchanged empty-ledger
  assertion runs the same CLI twice, using the second result in its expectation.
  Fix: one call and independent code/stdout/stderr literals. Evidence:
  `evidence/review/simplicity.md`; simplicity/independent-oracle rules.

## Previously raised

| Id | Status |
|---|---|
| v1 | Remains resolved; native cp1252 encode/exit checks in evidence/r4. |
| v2 | Remains resolved; larger replacement arrives within 2 s on both platforms in evidence/r4. |
| v3 | Remains resolved; prototype-named projects reload in evidence/r4. |
| v4 | Remains resolved; current reduced-PATH gates and Windows bytes pass in evidence/r4. |
| r1 | Resolved in 93ca941; exact integer preservation confirmed. |
| r2 | Still open, minor; multibyte ACP follow-up unchanged. |
| r3 | Resolved in 93ca941; available Python failures fail the test. |
| r4 | Still open, minor; string notify observation unchanged. |
| r5 | Still open, minor; implementation-derived threshold oracle unchanged. |
| r6 | Still open, minor; timeout child-liveness observation unchanged. |
| r7 | Still open, minor; inherited invalid-name exit reconfirmed. |
| r8 | Resolved in 93ca941; private replacement confirmed on Linux. |
| r9 | Resolved in 93ca941; source withheld from normal/verbose errors and stack. |
| r10 | Still open, minor; old missing decision evidence pointer unchanged. |
| r11 | Still open, minor; redundant CLI invocation unchanged. |
| r12 | Still open, minor; stat/open rotation interleaving unchanged. |
| r13 | Resolved in 93ca941; actual failed rename leaves no temp file. |

r14 is new in this review and remains a minor follow-up.

## Assumptions and limits

No new product assumption or scope exception is approved. Existing operator-
approved Windows/WSL evidence and the unexecuted macOS assumption remain in effect.
The newer human continue answer resets the phase counter: attempt 1 after reset,
second review run overall. All runtime probes use disposable homes. No product
file changed; this run writes only under docs/sdlc/gh-3.

## Closure checks

- All five axes completed; none skipped. No blocker or major is open.
- Every earlier finding is resolved or retained above and in status.json.
- Nine minor follow-ups remain with stable ids and fix directions.
- Required gate passes; prior Linux VERIFIED evidence covers unchanged product.
- Push guard refused the probe; this run pushed only gh-3.
- Final audit: `evidence/review-r2/final-audit.json`.
