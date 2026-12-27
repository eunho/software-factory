# T-12 independent review, round 2

**Pass to Ship with one minor.** Reviewed the change from 69d8d1d through
b5c21eb. Verify tested 8f2ea13. `git diff --exit-code 8f2ea13 9470348 -- . ':!docs/sdlc/t-12'`
exited 0, including the review claim. The first review remains at
`b5c21eb:docs/sdlc/t-12/review.md`.

## Correctness

**r1 · major · Fresh triage errors can close the run · open: false**

Confirmed fixed. At src/sdlc.rs:859–880 the exemption for ignored text
now requires evidence it was inherited. The helper at lines 320–335 checks
both contents and history. The two original failures now have cycle tests
for refusal, unchanged records, heartbeat and correction. The inherited
case still completes. Verify's evidence/triage.log also shows refusal when
a run restored the original invalid text after pushing running.

**r2 · minor · A transient read failure can let a judge close with an invalid transition · open: true**

At src/queue.rs:983–993 validation and judge recording fetch independently.
Missing raw text skips validation (src/sdlc.rs:859–860). The second read
can succeed and record a result that never passed validation
(src/sdlc.rs:1168–1214). No concurrent writer is necessary.

I used a temporary copy of tests/cycle.rs compiled as in evidence/probe.sh.
Drive a fresh Cycle through build and tick to verify, claim the verify item,
and push result("verify", "pass", "ship"). Normal completion refused ship
and listed review and human. Retry on the same run without changing the
branch. For that command alone prepend a git wrapper to PATH that counts
ls-remote calls for refs/heads/t-1, exits 1 on the first and delegates all
other calls to real git. Observed with --exact transient --nocapture

```
ExitStatus(unix_wait_status(0))  attempts 2 item done
digest "042d36ea73ac51dd"
```

The agent loses its correction opportunity. This requires a failure that
clears between reads. The router still rejects the skip, and AC7 expressly
allows fallback on unreadable input. Use one pushed snapshot for both
decisions and test a single failed read with a healthy retry. This would
also address the plan's concurrent-push risk, which I did not exercise.

## Other axes

- **Scope** — Intake triage matches AC3. The stored source remains local.
  Edits stay within queue closure, routing, intake, design, tests and T-12.
  The router's existing treatment of fresh triage requests for human help
  on ready tickets remains as documented in build.md.
- **Security** — Custody precedes disclosure and mutation at
  src/queue.rs:1023–1035. The diagnostic escapes and bounds the value.
  Branch reads reuse bounded prompt-free Git. No dependency changes.
- **Tests** — The original seat helper still claims, pushes and completes.
  Added CLI assertions cover unchanged records, control escaping, overrides,
  stale custody and recovery. Verify's round2-probe.log judge digests match
  round2-check.log. The unreadable-judge test covers a persistent outage.
- **Simplicity** — Both callers use finished_step and the existing table
  and defaults. Extracting held_at_start preserves the answer logic.
  Sharing the read in r2 would also avoid duplicate remote work.

Fresh `cargo test --quiet` exited 0 with 243 passed (126 + 12 + 91 + 14), zero failed.
