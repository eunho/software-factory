# T-18 independent review

**Fail → Build.** Review run `q-0206-r1` found one major and three minor
issues. In a disposable CLI cycle a Review pass from the builder's own harness
queued Ship when the build record could not be read. Fix r1 and run the gate
and Verify again before returning to Review.

## Candidate and evidence

Reviewed the full change from `979e77388a87b084df16f4a14e604d2e780f6416`
to the routed head `d9c2b13428758dd2920a75e5e772834fc028b918`, including
the phase artifacts, decisions and [answer 1](answers.md). The base is an
ancestor. The factory's Verify verdict names that head and run `q-0205-r1`.
The retained lint and test gate passed at `f6e49b24010524c0a37ebbb6b164dbd7d10946df`
under that base policy. `git diff --exit-code f6e49b2 HEAD -- . ':!docs/sdlc/t-18'`
exited 0 at review claim `3c1bb7e`. Verify covered the product under review.

Fresh checks at the review claim: `cargo test --quiet` exited 0 with
154 library, 12 CLI flow, 116 cycle and 18 machines tests passing, none
ignored. `cargo run -- specs preview sdlc-factory` printed `Validation: ok`.
The two additional CLI probes below ran separately from that suite.

## Findings

### r1 — Major — Unreadable build history can authorize the builder's Review pass

**Open. AC7, S3.** `src/runs.rs:132-139,343-348` silently drops unreadable
records. With no visible builder, `src/runs.rs:263-294,352-364` applies
ordinary failure switching to a judge. At verdict time
`src/proof.rs:1061-1075` checks the family only if the lookup returned a
builder. The same loss of evidence also skips the settings check at
`src/team.rs:346-349`.

I ran an external test against the candidate CLI using the `tests/cycle.rs`
helpers, a local bare remote, private tmux and stand-ins. To reproduce:

1. Start with `with_judges`, call `to_build` and `build` with a source change.
   Build is on Claude Code. Allow Verify on Codex to finish with pass → review.
2. Before the next tick make just the completed build run file unreadable
   (mode 000 as an unprivileged user). Remove the fixture's `fake-codex`.
3. Tick twice to start and release Review, age the failed start with
   `skip_backoff`, use `fails_to_start` for the second attempt and tick again.
   Check the third run and the executable recorded by `started_with`.
4. Use `finish_run` for a Review pass → ship, tick and read the route.

Observed output:

```text
unreadable: build q-0004-r1, review q-0006-r3 "claude-code", actual fake-harness
unreadable: after pass ["queued:ship"] ship (review pass -> ship)
```

The read failure is unusual. It weakens the authorization check for Ship by
allowing a same-family verdict to count. The probe stopped at the queued
Ship item. The silent read behavior predates this change, but fallback now
selects the builder even with correctly separated mains and no settings change.

Use a fallible builder lookup for admission, reservation, settings and
verdict authorization. Distinguish incomplete history from a known absence
and defer the decision until the latest builder is established. Test both a
failed read before launch and one after launch but before counting a pass,
including recovery after access returns.

### r2 — Minor — Legacy build records allow a barred launch

**Open. AC7, S6.** A readable build record without `runtime` (the format
before `1b19d42`) drops out at `src/runs.rs:362-363`. Verdict authorization
instead consults the seat at `src/proof.rs:1061-1065`. In a second independent
cycle, omit only that field on a Claude Code build, keep the seat unchanged,
and fail Codex twice as above, this time for Verify. The third launch ran on
Claude Code. Its pass was caught later:

```text
legacy: build q-0004-r1, verify q-0005-r3 "claude-code", actual fake-harness
legacy: after pass ["human:answer"] human: the verify pass of q-0005-r3 does not count: it ran on the same model family as the build (claude-code)
```

A control at `runs::begin` with the runtime present selected Codex after the
same two failures. Use one legacy policy at all decision points and hold
when the builder cannot be reliably determined.

### r3 — Minor — Hand-edited settings bypass fallback model validation

**Open. AC12.** In a disposable home I set `defaults.build` in `agents.json`
to `{"harness":"claude-code","fallback":{"harness":"codex","model":"claude-opus"}}`.
`factory up sdlc-factory --dry-run` exited 0. Submitting the same role via
`factory api --do agents` exited 1 with `build: claude-opus does not run in codex`.
The dry run also accepted `bad name` and `--model`. Both paths rejected an
unknown or same harness. `src/team.rs:71-76,503-513` loads and overlays
settings without the model check used at lines 127-139 and 389-392.
Validate effective file settings before launch, retaining a way to repair
them. The normal settings action already checks new values.

### r4 — Minor — The update test lost its independent timeout

**Open. Tests.** `tests/cycle.rs:4343-4350` replaces the bounded
`eventually` at lines 3723-3732 with a loop that stops only on the expected
stage or child exit. A stuck child or an unreadable stage while the child
waits for the test's held item can stall the suite. Keep the child-exit
diagnostics and use a finite deadline allowing for the longer trial start.
This is a static finding. I did not induce a hung update.

## Review axes and remaining limits

- **Correctness — fail.** With intact records, launch uses the reservation's
  model and effort, retry history spans replacement items, and the judge rule
  takes priority over failure switching. See r1–r3 for incomplete inputs.
- **Scope — pass.** Answer 1 covers the merged dashboard, retained hub and
  update fixes, and the ticket-only cap. The shared port helper is test-only.
  The starter team, bundled skills and dependency files have no diff.
- **Security — fail.** r1 permits unauthorized evidence. The launch still
  uses the existing quoting, posture and isolation wrapper. Fallback event
  text uses harnesses and run references. The dashboard renders text through
  the existing element helper.
- **Tests — gaps.** Existing tests check actual arguments, caps, rework,
  barred claims and verdict refusal with complete records. Add the interrupted
  history and file-settings cases above. See r4 for timeout coverage.
- **Simplicity.** Selection is centralized in the run record. Resolving the
  builder once per decision would avoid separate reads in `no_judge` and
  `author_barred` and make the failure behavior consistent.

[Verify's browser evidence](evidence/verify-q-0205-browser.log) covers the
merged UI. I reviewed that evidence and its scripts. I did not retest live
providers, credit exhaustion or browser dialogs. Retain v1 and v2 as open
minor limits under answer 1. Non-ticket work keeps retrying and the Agents
list omits its active fallback run. Both are in [Known limits](../../DESIGN.md#known-limits).
