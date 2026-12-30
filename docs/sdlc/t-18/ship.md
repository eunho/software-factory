# T-18 · Per-run fallback and judge selection

Closes #19. A role can switch harnesses after repeated start failures or a
lost session. Verify and Review use the latest builder's recorded harness
to select an independent judge. Rework starts on the main harness. Settings
and run history show what was configured, what ran and why it switched.

## Evidence

- Claude Code built the change. Codex passed [Verify](verify.md) and
  [Review](review.md). [Answer 6](answers.md) retained prior judgments for
  unchanged code and limited the last round to documentation and records.
- AC1–9 and AC11 cover launch, shared limits, judge selection, run records
  and startup. AC12 and AC14–16 cover configuration, compatibility and
  regression checks. [Cargo results](evidence/verify-q-0287-cargo.log)
  include 317 passing tests. [Recovery probes](evidence/verify-q-0287-history.log)
  cover failed starts and verdicts.
- AC10, AC13 and AC15 include [Chrome checks](evidence/verify-q-0287-browser.log).
  The [criterion table](verify.md#acceptance-criteria) maps every AC to its
  checks. See [Review](review.md) for invariants and
  [the final documentation check](evidence/verify-q-0299.log) for AC16.
  Stand-ins did not exercise live provider credit exhaustion.
- The factory gate passed at `19cbef9`. Syncing reviewed head `3140691`
  with `main@837232b` added only two lines to AGENTS.md outside ticket records.

## Limits and follow-up

Five [minor limits](../../DESIGN.md#known-limits) remain. After a failed
queue write, manual claims before watchdog recovery can briefly let the
builder's harness judge its own work (r14, AC6–8 and S3). Recovery invalidates
that pass. Non-ticket work retries past six failures (v1) and can appear
idle in the agent list (v2). Hand edits bypass model validation (r3).
The update test lacks its own readiness timeout (r4).
T-25 proposes reporting repeated failures across tickets.

## Rollback

Remove configured fallbacks before downgrading so the old binary can load
agent settings. Revert the merge through a new PR, run the base gate and
check that agents start with the previous settings.

## Merge approval

[Answer 7](answers.md) authorizes Ship to merge [PR #29](https://github.com/eunho/software-factory/pull/29)
into `main` under the human merge gate. The previous clearance at `5cbc03b`
covered the same code. Ship must obtain fresh clearance before merging.
