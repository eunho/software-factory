# T-12 independent review

**Fail → Build → Verify → Review.** Reviewed the full change from base
`69d8d1d` through `9331a73`. Verify tested `2f74c81`.
`git diff --name-only 2f74c81 9331a73` listed only T-12 artifacts.
The retained probe covers build and both judges. It misses fresh triage
results on approved proposals.

## r1 · major · Fresh triage errors can close the run

open: true

**Correctness (AC2, AC3, AC5).** At `src/sdlc.rs:852`, completion accepts
anything classified by `void_status` before checking the fields. That
router helper infers which text to ignore from ticket history and state.
At lines 1112–1118 an approved proposal has no qualifying run during
triage because `valid_phase` excludes triage (lines 20, 739–741).
Even a new result pushed by the claimant is treated as foreign. Lines
1103–1107 and 1118 also treat any triage result with next human as a
settled request once ready-for-agent, including an unknown status.

I ran a temporary copy of the cycle harness using the compilation commands
in `evidence/probe.sh` with `--exact fresh_triage --nocapture`. Each case
started with a fresh Cycle and no previous ticket branch. For the first,
add as delivery-build, approve via the ticket action and tick as in
`a_status_the_router_set_aside_does_not_hold_a_triage_run`. For the
second, add as operator. In each, claim as intake-triage, set the ticket
ready-for-agent with that run, then use push_ticket to write the indicated
triage result for t-1. Run queue complete as the claimant with --run,
inspect item_status and tick. Observed output follows.

```
source="sdlc-router" pass ship exit status: 0 done
["queued:define"]
source="local" unknown human exit status: 0 done
["queued:define"]
```

The first should refuse next and list define and human. The second should
refuse status and list pass, fail and blocked. Both lost custody in a
normal triage flow. Distinguish text inherited at admission from fresh
output when applying the completion exemption. Preserve the router and
the existing stale-text case. Add both regressions with unchanged records,
heartbeat and same-run correction.

## Other axes and residual risk

- **Scope** — The intake source constant preserves its stored value.
  Checking triage matches AC3. Changes stay within routing, queue closure,
  tests, design and ticket evidence.
- **Security** — The diagnostic truncates and escapes agent text on stderr.
  The caller check excludes factory closure. Custody precedes disclosure
  and mutation at `src/queue.rs:1023–1035`. No new dependency.
- **Tests** — Existing assertions remain. The new triage tests cover a
  local invalid transition and pre-existing proposal text separately.
  Neither distinguishes fresh proposal output from inherited text.
- **Simplicity** — Both callers share finished_step, defaults and table.
  As noted in the plan, judge completion fetches twice
  (`src/queue.rs:983–993`). A concurrent push can change which text is
  recorded after validation. This race was not exercised. A shared
  snapshot would remove it.

Fresh `cargo test --quiet` exited 0 with 242 passed (126 + 12 + 90 + 14), zero failed. The separate probe above exposed r1.
