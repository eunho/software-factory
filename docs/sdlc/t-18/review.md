# T-18 independent review

**Fail → Build.** In two disposable cycles the factory assigned Review to
the same harness that built the change. Both times it recorded the pass and
queued Ship. I simulated a lost build record (r5) and an empty harness
name (r6) with stand-in programs. Both violate AC6, S3 and
[answer 2](answers.md). Both are major because they weaken authorization
for Ship, even though the storage faults are unusual.

## Candidate

Run `q-0226-r1` reviewed the full diff from base
`979e77388a87b084df16f4a14e604d2e780f6416` through the pushed head
`5dd2a984f0558f372ade5bb9f2571afe28d308b4` and both operator answers.
The factory's Verify receipt names this head and run `q-0225-r1`. Verify
started at Build's `b0aac1540b09766061f8f0f02e3063326aa2f518`, which passed
the factory's lint and test gate under that base policy. At Review claim
`2d91d32`, `git diff --exit-code b0aac15 HEAD -- . ':!docs/sdlc/t-18'`
exited 0. The previous review is in `8c62774`.

## New findings

### r5 — Major, open — A missing build file lets the builder judge its work

At `src/runs.rs:140-158,373-393`, the queue is consulted only for files
that directory enumeration found but could not read. With the third run
missing, only the first two failed launches remain. The lookup returns
`Ok(None)` even though the router's Build item records a third claim and
completion. The judge then uses its main harness (`src/runs.rs:283-312`).
The default arm of `src/proof.rs:1062-1070` accepts its pass. The settings
check also skips the ticket at `src/team.rs:347-349`.

The lost file is mentioned in `docs/DESIGN.md:2106-2108`. The queue still
identifies the completed run. Answer 2 requires a hold when the builder
cannot be determined. The documented limit allows a same-harness verdict
to count in precisely that situation.

Compare the expected build claims in the current and archived queue with
the run records before deciding that there was no build or relying on an
older one. The claim ordinal determines the ID (`src/runs.rs:113-122`).
If a missing claim could be the latest builder, use the existing unknown
builder outcome. Preserve the cases with no build claims or only confirmed
failed starts. Test loss before launch and after launch, plus recovery.

### r6 — Major, open — An empty harness name counts as a different harness

`src/runs.rs:392-400` accepts every `Some(String)` as an identified builder.
An empty name matches neither harness at `src/runs.rs:301-312`, so Review
starts on its main harness. At `src/proof.rs:1064-1070`, a present but
invalid value in either record compares unequal to the other harness.
A blank builder produced a Review receipt and a queued Ship item. With
the actual build record restored, a blank judge alone also yielded the
Ship route in a read-only check.

Validate both identities against the supported harnesses before comparing
them. Use one interpretation for selection, settings and verdicts. Report
an unknown identity for blank or unsupported names. Test both fields and
retain the current behavior for a missing legacy field.

## Independent reproduction

I compiled a temporary test outside the worktree using the cycle helpers
and the [Verify probe's compilation method](evidence/verify-q-0225-history.sh).
Each cycle used the candidate CLI, an isolated home, a local bare remote,
private tmux and two stand-in programs.

1. Follow `tests/cycle.rs:2350-2365`. Let Claude Code fail twice, age only
   the failed starts, and let the dispatcher launch Build on Codex. Restore
   the Claude Code executable. Tick and call
   `finish_run(VERIFY, "verify", "pass", "review")`.
2. Before the next tick, move only `runs/q-0004-r3.json` outside the runs
   directory for r5. In a fresh cycle for r6 use
   `set_runtime("q-0004-r3", "")` instead. Leave the queue unchanged.
3. Tick, inspect `started_with` and the run records, then call
   `finish_run(REVIEW, "review", "pass", "ship")`. Compare
   `factory route T-1` before and after restoring the original build record.
   Reapply the single change and run `factory serve --once --json`.

Both cycles recorded `q-0004-r3` on `fake-codex`, `q-0005-r1` on
`fake-harness` (Claude Code) and `q-0006-r1` on `fake-codex`. The build
item was `done` with three claims. The first two ended `launch-failed`.

| Build record at the decision | Observed result |
| --- | --- |
| Invalid JSON or omitted `runtime` before Review | Verify pass refused, human route naming `q-0004-r3` |
| Missing file, r5 | `["queued:review"]`, then `["queued:ship"]` with Review receipt for `q-0006-r1` at `cb45617` |
| Empty `runtime`, r6 | `["queued:review"]`, then `["queued:ship"]` with Review receipt for `q-0006-r1` at `7322f48` |
| Unsupported `runtime` of `unknown` | Read-only routes to Review before the run and Ship after the pass |
| Original builder restored after the same Review pass | Both cycles returned `human: the review pass of q-0006-r1 does not count: it ran on the same model family as the build (codex)` |

The short commit IDs above belong to the disposable repositories. Both
Ship items remained unclaimed. Neither cycle requested merge clearance.

## Earlier findings

- **r1, major, closed for the original read error.** Malformed JSON now
  stops the route. [Verify's permission test](evidence/verify-q-0225-history.log)
  also found one question and zero Review starts over three ticks.
- **r2, minor, closed.** Omitting `runtime` produced `names no harness`
  in my probe. Verify also saw the Review pass refused until repair.
- **r3, minor, open.** File loading still skips the model check applied to
  new settings (`src/team.rs:71-76,127-139,392-400,511-521`).
- **r4, minor, open.** The update test still waits for a stage or child
  exit without its own deadline (`tests/cycle.rs:4425-4431`).
- **v1 and v2, minor, open.** Non-ticket retries continue after six failed
  starts and the agent list can show that seat as idle while its detail
  view shows the fallback. [Verify's browser log](evidence/verify-q-0225-browser.log)
  covers both. The four open minor limits are documented per answers 1
  and 2 in `docs/DESIGN.md:2098-2115`.

## Review axes

- **Correctness fails.** Retry selection spans replacement items and resets
  on rework. The selected run supplies the launch arguments. Incomplete
  evidence still permits a barred judge in r5 and r6.
- **Scope passes.** Answer 1 covers the merged dashboard and the retained
  hub and update fixes. The shared port helper changes tests only. The
  starter team, bundled skills and dependencies match the base.
- **Security fails.** Both new findings authorize a same-family verdict.
  Launch still uses the existing quoting, policy and isolation wrapper.
  The page renders the new values as text.
- **Tests have gaps.** `tests/cycle.rs:2499-2525` covers a parse error
  and an omitted field. Add the two cases above and assert both the
  absence of a launch and the absence of a receipt on a late fault.
- **Simplicity passes.** The shared builder lookup and setup at reservation
  keep the launch and the record together. Use that shared lookup for the
  missing evidence checks.

## Checks and limits

At the Review claim, `cargo test --locked` exited 0 with 303 passing
tests (156 library, 12 CLI flow, 117 cycle and 18 machines), zero failures
and none ignored. The two disposable probes ran separately.
`cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings`
both exited 0.
`cargo run --locked -- specs preview sdlc-factory` printed `Validation: ok`.
`node docs/sdlc/t-18/evidence/page.mjs src/web` printed `all passed`.
The browser check used fixture data. I reviewed Verify's live hub evidence.
I did not test real providers, credit exhaustion or interactive dialogs.

Return to Build for r5 and r6, then run the factory gate and Verify again.
