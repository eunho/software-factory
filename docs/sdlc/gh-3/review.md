# Review: gh-3 at 84b46e3 (attempt 1)

## Summary

Review in progress; no final verdict yet. Pinned base: `3cdc6b52ff9ee49b46b088f5c054d6b8618025a6`
(`origin/main`). Pinned head: `84b46e3`. Product head: `e93a678`.

Captured `git diff <base>...84b46e3` once and `git log <base>..84b46e3 --oneline`;
the latter is retained in `evidence/review/commits.txt`. The full diff is reproducible
from those immutable commits. It is nonempty: 284 files, +15723/-6 including SDLC
evidence; excluding `docs/sdlc`, 33 files, +2884/-6.

Read spec, plan, build, verify, answers, decisions, AGENTS/CLAUDE, DESIGN and ADRs
0001-0003. No separate coding-standard, contributing, or linter config was found.

`git diff e93a678..84b46e3 -- . ':!docs/sdlc'` printed nothing. Verify's head is
older because its later commits hold evidence and status; its product verdict
still covers this diff. Existing VERIFIED criteria were not rerun as review work.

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

Independent axis complete: one blocker and one minor in `evidence/review/spec.md`.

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

Boundary checks in progress. `node docs/sdlc/gh-3/evidence/review/correctness-probe.mjs .`
records results in `evidence/review/correctness-probe.json`: a Windows junction plus
`..` preserved Python parity; inherited command names reveal an exit-code mismatch.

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
