# Review: gh-3 at 7ea2f6b389bcd9fbe36f9a5c644f36aba35ef8d7 (attempt 1)

## Summary

**Verdict: pass. Next phase is ship.** The operator moved r16 to #11 and chose
to ship M1. The finding is closed on gh-3 and retains its blocker severity and
evidence. Ten open minors go to ship as follow-ups. [Operator answer](answers.md#eunho-at-2026-11-19t024951z),
[issue comment](https://github.com/eunho/software-factory/issues/3#issuecomment-6998164156),
and [issue #11](https://github.com/eunho/software-factory/issues/11).

| Axis | Open blockers | Open majors | Open minors | Highest severity open in this axis |
|---|---:|---:|---:|---|
| Spec | 0 | 0 | 2 | Existing ACP coverage and evidence-pointer follow-ups r2/r10 |
| Standards | 0 | 0 | 4 | Minor test-observation/oracle follow-ups r4/r5/r6/r14 |
| Correctness | 0 | 0 | 2 | Existing usage-exit and narrow rotation follow-ups r7/r12 |
| Security | 0 | 0 | 0 | None. Windows config ACL inheritance (r16) moved to #11. |
| Simplicity | 0 | 0 | 2 | Redundant CLI invocations (r11/r15) |

The rerun captured `git diff origin/main...HEAD` and
`git log origin/main..HEAD --oneline` at the claimed head. The base resolved to
`3cdc6b52ff9ee49b46b088f5c054d6b8618025a6`. Commit `5cd8dc0` adds the answer
and routes back to review. The claim updates the phase state. Git confirmed the
scope of the changes:

```text
git diff --stat f4ca586 5cd8dc0
 docs/sdlc/gh-3/answers.md  | 8 ++++++++
 docs/sdlc/gh-3/status.json | 2 +-
 2 files changed, 9 insertions(+), 1 deletion(-)
git diff --exit-code 93ca941 7ea2f6b -- . ':!docs/sdlc/gh-3'
exit 0, empty output
```

The product remains identical to `93ca941`, the product commit covered by all
16 criteria in [verify.md](verify.md), whose heading names the older claim
`81cb56b`. All 20 prior findings were checked by comparing the relevant source,
test, and evidence blobs at `f4ca586` and `7ea2f6b`. The five prior axis reports
still apply. The rerun reused them because the product diff is empty and read
the builder's disposition in [build.md](build.md#attempt-4-findings-addressed-93ca941).

The required gate ran in native Git Bash:

```text
bash scripts/test.sh
tests 111; suites 19; pass 108; fail 0; skipped 3; exit 0
Python suite skipped: python3 is missing or cannot import fcntl (it runs on macOS and Linux)
```

The Windows gate skipped the POSIX-mode, symlink entry-point and mixed Python
writer tests. The existing Linux gate on the same product covers Node and 213
Python tests with one Python skip. [Linux gate](evidence/r4/gate-linux.txt).

The native Git push guard refused the simulated main-push probe with exit 1.

## Spec

The fresh Spec report agrees that r1 is resolved and r2/r10 remain minor.
[Initial report](evidence/review-r2/spec.md) and [fresh report](evidence/review-r2/fresh-spec.md).

r1 is resolved: unsafe JSON integers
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

The fresh Standards report agrees that r3 is resolved and r4/r5/r6 remain minor.
Its new finding, `fresh-standards-1`, matches r14 by location and behavior.
[Initial report](evidence/review-r2/standards.md) and [fresh report](evidence/review-r2/fresh-standards.md).

r3 is resolved: availability is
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

The fresh Correctness report agrees that r13 is resolved and r7/r12 remain minor.
Its partial-write and descriptor-close checks supplement the earlier controls.
[Initial report](evidence/review-r2/correctness.md) and [fresh report](evidence/review-r2/fresh-correctness.md).

Traced new integer handling through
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

The prior Security reports confirm r8 on POSIX and r9 on both tested platforms.
They identify the Windows ACL finding, recorded as r16.
[Initial report](evidence/review-r2/security.md) and [fresh report](evidence/review-r2/fresh-security.md).

- **r16, blocker, `src/config.js:112`:** The newly supported Windows
  `project add` path creates a sibling temporary file before replacing
  `config.json`. Windows inherits the parent directory's ACL at creation.
  Node's `0o600` does not establish a private ACL, and rename installs the
  temporary file's security descriptor. When the parent grants broader
  inherited access than the original file, a routine rewrite can expose
  existing hub or peer tokens to additional local principals. This follows
  from the pinned source and Windows API semantics. The Python reference
  shares the behavior through the Windows test shim; M1 introduces the
  supported native Windows writer. The Windows gate did not measure ACLs.
  Fix: restrict access to the temporary file before writing credentials
  and preserve the destination's access restrictions after replacement.
  Verify with a synthetic Windows config and an ACL regression check.
  [Node file modes](https://nodejs.org/download/release/v24.20.0/docs/api/fs.html#fsopenpath-flags-mode-callback),
  [Node Windows filesystem implementation](https://github.com/nodejs/node/blob/v24.20.0/deps/uv/src/win/fs.c),
  and [Windows file security](https://learn.microsoft.com/en-us/windows/win32/fileio/file-security-and-access-rights).

  **Disposition for gh-3:** closed by operator decision and moved to #11,
  which GitHub lists as blocked by #3. The source-based evidence still applies
  at this head. Windows ACL verification is tracked in #11.
  [Operator answer](answers.md#eunho-at-2026-11-19t024951z) and
  [issue #11](https://github.com/eunho/software-factory/issues/11).

On Linux, exclusive 0600 creation precedes credential writes. The source-free
config error omits parser excerpts and the source-bearing cause. The existing
checks cover both fixes. [Windows receipt](evidence/r4/regressions-win32.json)
and [Linux receipt](evidence/r4/regressions-linux.json).

The review covered CLI/config/environment, local overwrite/removal, JSON
consumers, notify subprocesses, diagnostics, and the empty dependency manifest.
The interrupted run scanned the changed blobs since its prior review pin:

```text
node docs/sdlc/gh-3/evidence/review-r2/security-scan.mjs
exit 0; changedBlobsScanned: 112; candidates: []
```

The fresh scan found zero signature candidates or read errors across 404 added
or modified blobs at the cumulative takeover pin.
[Initial scan receipt](evidence/review-r2/security-scan.json) and
[fresh scan scope](evidence/review-r2/fresh-security.md#other-boundaries-checked).

## Simplicity

The fresh Simplicity report agrees on r11 and adds `simplicity-new-1` as r15.
Non-docs growth from +2720/-2 to +2768/-2 is 17 net runtime lines and 31 net
test lines. The new redaction test can share the existing config-error test.
[Initial report](evidence/review-r2/simplicity.md) and [fresh report](evidence/review-r2/fresh-simplicity.md).

- **r11, minor, `tests/node/cli-ledger.test.js:24`:** the unchanged empty-ledger
  assertion runs the same CLI twice, using the second result in its expectation.
  Fix: one call and independent code/stdout/stderr literals. Evidence:
  `evidence/review/simplicity.md`; simplicity/independent-oracle rules.
- **r15, minor, `tests/node/cli-state.test.js:40`:** The new redaction test
  repeats setup and CLI startup for the malformed-config loader and error
  handler already exercised by `tests/node/cli.test.js:84`. Fix: move the
  synthetic token and absence assertion into the existing AC2 test while
  retaining its exit, stdout, diagnostic prefix and one-line checks.
  [Fresh simplicity report](evidence/review-r2/fresh-simplicity.md).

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
| r8 | Resolved in 93ca941; private POSIX replacement confirmed on Linux. The Windows ACL case is r16. |
| r9 | Resolved in 93ca941; source withheld from normal/verbose errors and stack. |
| r10 | Still open, minor; old missing decision evidence pointer unchanged. |
| r11 | Still open, minor; redundant CLI invocation unchanged. |
| r12 | Still open, minor; stat/open rotation interleaving unchanged. |
| r13 | Resolved in 93ca941; actual failed rename leaves no temp file. |
| r14 | Still open, minor; permission test observation gap found in the interrupted run. |
| r15 | Still open, minor; duplicate malformed-config test setup and CLI call unchanged. |
| r16 | Closed for gh-3 by the operator's 2026-11-19 answer and moved to [#11](https://github.com/eunho/software-factory/issues/11). The blocker severity and evidence are retained. |

## Follow-ups for ship

- Spec: r2 and r10.
- Standards: r4, r5, r6 and r14.
- Correctness: r7 and r12.
- Simplicity: r11 and r15.

## Assumptions and limits

The operator-approved WSL evidence and macOS execution limits still apply.
The Windows ACL conclusion is based on source and API behavior and assumes a
parent directory with broader inheritable access than the original config.
The 2026-11-19T02:49:51Z operator answer is newer than the prior review, so this
rerun reset the review counter before claiming attempt 1.

## Closure checks

- All five prior axis reports apply to the unchanged product. All 20 findings are accounted for above.
- The Windows gate passed. Ten open minors go to ship as follow-ups.
- The push guard refused the base-branch probe. The run changed only review artifacts under `docs/sdlc/gh-3`.
- [Phase state](status.json).
