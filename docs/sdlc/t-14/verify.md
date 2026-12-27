# Verify T-14

**Pass. Route to Review.** The judged candidate is
`e91d7531c88fbe78b1fe3c2a579e4202cd8d8c03`. Its pushed build result was
covered by the factory gate. Verification ran the repository checks on the
same code and drove the candidate CLI with local bare Git remotes, isolated
factory state, and scripted seats.

| Criterion | Verdict | Proof |
| --- | --- | --- |
| AC1, AC2 | Pass | `fresh_ask_reaches_a_person` covers all three forms of ask on both ticket kinds, with readiness set before and after the push. Each case leaves one human item. |
| AC3 | Pass | `fresh_result_starts_define_once` covers both readiness paths. Three further ticks preserve the one define item, the packet has no `Factory route:` line, and define can claim it. |
| AC4 | Pass | `fresh_result_the_router_cannot_follow_goes_to_a_person` compares the routes and reasons on both ticket kinds, including fail without a next phase, unknown status, and malformed JSON. |
| AC5 | Pass | Those ask, define, and invalid-result cycles tick before completion and exercise set-aside marks in the cases that the old router marked. The update cycle also checks a mark left after triage and preserves work already started. |
| AC6 | Pass | `fresh_ask_can_be_corrected_while_its_run_is_open` checks the waiting route and the sole triage item on repeated ticks. After the correction, define is claimable and the history contains no human item. |
| AC7 | Pass | `fresh_ask_after_a_reply_is_a_new_question` checks the reply packet, a renewed ask, and a clean result on the second run. The independent replay claims define after the clean result on both ticket kinds. |
| AC8 | Pass | `fresh_result_does_not_hide_what_a_proposals_branch_changed_before` checks preexisting code, a protected path, and another ticket's artifacts. The answer accepts the branch and define can claim. |
| AC9 | Pass | The cycle assertions compare `factory route` with the tick's queued step. Define claims are exercised in the cycles and the direct CLI replay. |
| AC10 | Pass | The cycle suite covers AC1–AC9 and S1–S9, with the S5 boundary below. The diff adds 537 lines to `tests/cycle.rs` without removing existing lines. Changes in the Rust modules precede their existing test modules. The design describes inherited and fresh status at intake, the lane check, and the router's standings. |

The [repository checks](evidence/q-0153-checks.log) record 258 passing tests, formatting,
and Clippy. The [diff checks](evidence/q-0153-diff.txt) record test preservation and
the design changes. The independent [CLI replay](evidence/q-0153-router.log)
reuses the first verification's fixture. Evidence paths in the command
transcripts use `$REPO` and `$TMPDIR` for the checkout and temporary roots.

## Findings

- **v1 — Closed.** An approved proposal with an inherited blocked triage
  question now queues triage on approval. After triage leaves the inherited
  text in place and makes the ticket ready, the define packet says define is
  due, and a define seat can claim it. The independent CLI replay proved that
  sequence. The cycle tests cover all three inherited ask forms and a fresh
  ask replacing inherited text. [Original failing replay](evidence/router-probe.log).
- **v2 — Minor — A same-second send-back reuses the old define route.** The
  operator command returned `needs-triage`, but the next tick and
  `factory route` both chose define when the send-back shared the prior
  run's end timestamp. A later timestamp queued triage. The limitation
  requires both actions within the same UTC second and was recorded in the
  plan and build notes. The router compares whole-second timestamps with
  strict ordering. A future change can use event ordering that
  distinguishes the two actions. [Send-back transcript](evidence/q-0153-send-back.log).
  [Timestamp comparison](../../../src/sdlc.rs#L1204).

The verification used local Git remotes and scripted seats. The build's
documented superseded-human-item behavior is outside the ticket scope.
