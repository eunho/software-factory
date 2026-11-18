# Review: gh-3 at 84b46e3 (attempt 1)

## Summary

**Verdict: fail; next: build.** Required repairs: r1, r3, r8 and r9. Minors are
follow-ups and do not fail the phase. No human decision is needed.

| Axis | Blockers | Majors | Minors | Worst finding in this axis |
|---|---:|---:|---:|---|
| Spec | 1 | 0 | 2 | r1: project updates corrupt unrelated config integers |
| Standards | 1 | 0 | 3 | r3: Python interoperability failures are silently suppressed |
| Correctness | 0 | 0 | 3 | Minor follow-ups: invalid-name exits, rotation interleaving, failed-write cleanup |
| Security | 2 | 0 | 0 | r8/r9: config credentials become readable or reach stderr |
| Simplicity | 0 | 0 | 1 | r11: redundant CLI invocation in one test |

All five axes ran in separate fresh subreview contexts, with only their own briefs.
The parent read every report and reproduction receipt and assigned the canonical
ids used below and in status.json. Axis-local ids are mapped in each section.

Pinned base: `3cdc6b52ff9ee49b46b088f5c054d6b8618025a6`
(`origin/main`). Pinned head: `84b46e3`. Product head: `e93a678`.

Captured `git diff <base>...84b46e3` once and `git log <base>..84b46e3 --oneline`;
the latter is retained in `evidence/review/commits.txt`. The full diff is reproducible
from those immutable commits. It is nonempty: 284 files, +15723/-6 including SDLC
evidence; excluding `docs/sdlc`, 33 files, +2884/-6.

Read spec, plan, build, verify, answers, decisions, AGENTS/CLAUDE, DESIGN and ADRs
0001-0003. No separate coding-standard, contributing, or linter config was found.

`git diff e93a678..84b46e3 -- . ':!docs/sdlc'` printed nothing. Verify's head is
older because its later commits hold evidence and status; its product verdict
still covers this diff. The existing acceptance matrix was not repeated. The
new focused probes below cover gaps beyond those recorded fixtures.

Mandatory final-change gate, using Windows Git Bash:

```text
"C:/Program Files/Git/bin/bash.exe" -c "bash scripts/test.sh"
tests 108; suites 18; pass 106; fail 0; skipped 2; exit 0
Python suite skipped: python3 is missing or cannot import fcntl (it runs on macOS and Linux)
```

The prior Linux gate remains covered by `evidence/r3/gate-linux.txt`: Node passes,
Python 213 tests, OK (skipped=1). No product file has changed in this review.

The push guard was installed in the repository's own git directories. The native
git simulated main-push probe was refused with exit 1. An initial bare `bash`
attempt selected WSL and could not resolve the Windows worktree git pointer; the
native git probe above is the successful check, and no push to main was attempted.

## Spec

Independent report: one blocker and one minor in `evidence/review/spec.md`
(spec-r1/2 map to r1/r2). The parent adds the minor evidence-pointer gap r10.

- **r1, blocker, `src/pyjson.js:27`:** `project add` silently changes unrelated
  integers above the safe-integer range. The public CLI probe shows both a global
  `external_id` and an existing project's `keep_id` change from `9007199254740993`
  to `9007199254740992`, while Python preserves them. AC11, spec lines 123-126,
  requires unchanged other keys and the same saved values. Fix: keep exact integer
  values through config read/modify/write and test the public update/readback seam.
  Evidence: `evidence/review/correctness-probe.json`, final case.
- **r2, minor follow-up, `src/out.js:27`:** non-UTF-8 multibyte Windows ACPs fall
  back to UTF-8, beyond the approved parity exceptions. This alternate locale was
  not run; current cp1252 proof remains accepted. Fix/check: compare native Python
  and Node under ACP 932/949 before adapting that encoder path. See the axis report
  for the spec quote and exact static trace.
- **r10, minor follow-up, `docs/sdlc/gh-3/decisions.tsv:21`:** the glob decision
  cites `probe in this run (scratchpad nt/)`, which does not resolve on the branch.
  The working gate has independent evidence, so this is a provenance gap. Fix:
  append a superseding decision row citing the existing runnable gate and its
  recorded output. Review requires each decision's evidence pointer to resolve.

## Standards

Independent axis complete: one blocker and three minors in
`evidence/review/standards.md` (axis-local r1-r4 map to canonical r3-r6).

- **r3, blocker, `tests/node/cli-state.test.js:34`:** the pause interoperability
  test silently accepts any failed Python subprocess. This is a new failure
  suppression, forbidden by sdlc-review's test bar, rather than the permitted
  explicit Python-availability skip. Fix: detect availability first, then require
  a successful process and `True` whenever Python is available.
- **r4, minor follow-up, `tests/node/events.test.js:78`:** returning false for all
  string notify commands would still pass the string-command test. Fix: observe a
  launch-specific effect or diagnostic instead of only the false return.
- **r5, minor follow-up, `tests/node/events.test.js:105`:** the rotation test
  derives both its fixture and expectation from the implementation's threshold;
  changing the threshold wrongly would preserve the test. Fix: pin the independent
  5,000,000/5,000,001-byte contract.
- **r6, minor follow-up, `tests/node/events.test.js:139`:** the timeout test checks
  prompt return and warning but does not observe that the child stopped. Fix:
  observe liveness or a delayed effect with a positive control.

Each minor cites sdlc-tdd's independent-oracle/observable-behavior rule; these are
coverage weaknesses, not claims that the current runtime effects fail. Full
locations, rule citations and fix directions are in the axis report.

## Correctness

Independent axis complete: no additional blocker or major. The full static
checks and focused run are in `evidence/review/correctness.md` (c1/c2 map to
r12/r13). The parent's existing usage-exit finding is r7; config data loss is
owned once by Spec r1.

- **r7, minor follow-up, `src/cli.js:343` and `src/cli.js:292`:** inherited names
  are treated as command descriptors. `toString` and `project toString` return
  exit 1 with an internal property-access error, while Python rejects them with
  exit 2. AC12's bad-argument behavior is the expected public result. This exotic
  invalid input is a minor alternate path under the review rule. Fix: check own
  keys or use a prototype-free registry before descriptor lookup. Evidence:
  `node docs/sdlc/gh-3/evidence/review/correctness-probe.mjs .`, cases 2-3 in
  `correctness-probe.json`.
- **r12, minor follow-up, `src/events.js:183`:** rotation between stat and open
  can throw ENOENT and permanently end the follower. A controlled real rename at
  that interleaving makes the iterator reject; after creating the replacement,
  its next result is `{ done: true }`. The normal and larger-replacement rotation
  paths remain verified. Fix: retry an absent pathname and reconcile identity
  with the opened descriptor before reading. Evidence: the first follow-up below.
- **r13, minor follow-up, `src/config.js:110`:** failed atomic writes leave their
  temporary file. Saving to an existing directory reproduces a real EPERM rename
  failure with one complete temporary file left and the destination untouched.
  Fix: remove only this invocation's temporary file on failure while preserving
  the original exception. This cleanup also appears in r8's fix direction;
  its exceptional-path maintenance effect is reported here separately.

```text
node docs/sdlc/gh-3/evidence/review/correctness-followups.mjs .
exit 0; stderr empty (the repro asserts the failures, not successful handling)
rotation: ENOENT; afterReplacement = { done: true }
failed rename: EPERM; destinationStillDirectory = true; leftovers.length = 1
```

Receipts: `evidence/review/correctness-followups-output.json`. The script controls
the race rather than measuring its natural frequency; both new paths are minor
follow-ups. An initial hc-exec transport timeout is retained in that receipt and
is not a product finding. The parent's junction-plus-parent hypothesis preserved
Python parity on Windows, so no path-resolution finding was raised.

Checks covered CLI/config errors, numeric and stored-file compatibility, UTC
handling, concurrent append ordering/descriptors, event rotation/follow, notify
exit/timeout cleanup and atomic state/config failure. No broader matrix ran.

## Security

Independent axis complete, applying sdlc-security: two blockers in
`evidence/review/security.md` (axis-local security-1/2 map to canonical r8/r9).

- **r8, blocker, `src/config.js:110`:** atomic config rewrites discard private
  permissions. The pinned-source Linux public-CLI probe changes `0600` to `0644`
  under umask `022` while retaining synthetic hub/peer tokens and traversable
  parents. Other local users gain credential read access; Python saves as `0600`.
  Fix: exclusively create the temporary file with mode `0600` before writing,
  close and rename it, cleaning up on failure. Evidence:
  `evidence/review/security-permissions-linux.json` and its reproducer.
- **r9, blocker, `src/config.js:92`:** raw Node JSON parser diagnostics can include
  a config source excerpt containing a complete token. A private malformed config
  with an unquoted synthetic hub token exits 1 and copies the complete value into
  stderr; Python reports location without the value. Captured/shared diagnostics
  can disclose that credential to readers without config access. Fix: use a
  source-free parse diagnostic; ensure verbose stacks also omit input snippets.
  Evidence: `evidence/review/security-diagnostics-linux.json` and its reproducer.

Threat review covered CLI/config/environment inputs, file reads/writes/removals,
special keys, notify argv/stdio/timeout, logs, dependencies and evidence. Trusted
operator-controlled paths/executables were assessed within the existing OS-user
boundary. No new endpoint, remote caller, model execution, dependency or personal
data store exists. All 284 changed blobs were scanned with no credential
candidates; reproductions use synthetic tokens only, so no real credential
incident or rotation question exists. Full threats, checks, exact commands and
platform limits are in `evidence/review/security.md` and `security-checks.json`.

## Simplicity

Independent axis complete: one minor, no blocker or major. Full comparison is in
`evidence/review/simplicity.md` (axis-local simp-1 maps to canonical r11).

- **r11, minor follow-up, `tests/node/cli-ledger.test.js:24`:** the empty-ledger
  assertion runs the identical CLI twice and uses the second result to build the
  expected value. This adds an unnecessary subprocess and obscures the assertion.
  Fix: run once and compare its code/stdout/stderr to the independent empty-ledger
  literals, retaining the separate JSON case.

Checked runtime layers, registries, shared helpers/state, formatting/path/encoding
parity machinery, dead/debug code and test/guard scope. The two repair commits
add net 46 runtime lines and 57 test lines. Most cumulative growth is verification
evidence (8,278 lines from the round-2 baseline), not product growth. The stale
before-size figure and absent after figure in build.md were checked against the
actual commits; the exact counts are retained in the axis report. No unnecessary
product abstraction or fix-growth finding was supported.

## Previously raised

| Id | Status |
|---|---|
| v1 | Confirmed resolved at e93a678 by verify attempt 3: native Windows encoding bytes and unencodable output exit match. |
| v2 | Confirmed resolved at e93a678 by verify attempt 3: larger replacement events arrive within 2 seconds on both platforms. |
| v3 | Confirmed resolved at e93a678 by verify attempt 3: prototype-named projects persist and reload. |
| v4 | Confirmed resolved at e93a678 by verify attempt 3: reduced-PATH gate and ANSI output pass. |

No earlier review findings exist. Evidence for all four resolutions is linked in
`verify.md` and `evidence/r3/final-audit.json` and resolves on this branch.

## Assumptions and limits

No new product assumption or scope exception is approved by this review. The
operator-approved Windows/WSL proof and unexecuted macOS assumption remain as
recorded in spec.md. POSIX permissions were exercised on Linux; no Windows ACL or
macOS execution claim is made. The multibyte Windows ACP path remains an unrun
minor follow-up. All probes used disposable factory homes and synthetic data.

## Closure checks

- All five independent axes completed; no axis was skipped.
- Every blocker cites a public repro or the documented no-suppression rule.
- v1-v4 remain closed; canonical r1-r13 are recorded in status.json.
- Product changes since the pinned head: none. This run changes only review
  artifacts, decision rows and status under `docs/sdlc/gh-3/`.
- Gate is green; its result does not resolve the four blocking review findings.
- Final audit receipt: `evidence/review/final-audit.json`.
