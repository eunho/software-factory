# Verify T-14

**Verification failed.** Return to Build for v1. The judged candidate is
`46f1f815d6aabadf1b7b2fb5b841eaf90e3cb61e`. Proofs drove the candidate
`factory` binary with local bare Git remotes, isolated factory state, and real
CLI commands. The proof transcripts are
[repository checks](evidence/ac10-checks.txt),
[additional CLI cases](evidence/router-probe.log), and
[diff checks](evidence/ac10-diff.txt). `cargo test --locked` passed all 256
tests. Formatting and Clippy passed. The diff adds 491 lines to the cycle
tests and leaves the existing tests intact.

| Criterion | Verdict | Evidence and observation |
| --- | --- | --- |
| AC1 | Pass | `fresh_ask_reaches_a_person` exercises all three asks on plain tickets, with readiness recorded before and after the push. The sole open item goes to a person. |
| AC2 | Pass | The same cycle test repeats the ask and order matrix on approved proposals. |
| AC3 | Pass | `fresh_result_starts_define_once` checks with and without readiness, three further ticks, stable item ID, absence of a `Factory route:` line, and a successful define claim. |
| AC4 | Pass | `fresh_result_the_router_cannot_follow_goes_to_a_person` compares the human outcome and route reason for plain and proposal tickets, including the three specified malformed or invalid results. |
| AC5 | Pass | The ask, define, and invalid-result tests run pre-completion ticks and inject the older set-aside mark where applicable. The update case also checks the mark after the triage run ended. |
| AC6 | Pass | `fresh_ask_can_be_corrected_while_its_run_is_open` checks waiting and the triage item alone on repeated ticks, then one claimable define item and zero human items after correction. |
| AC7 | Pass | `fresh_ask_after_a_reply_is_a_new_question` checks the reply file, renewed asks, and the passing second triage run on both ticket kinds. The additional probe drives the latter through the define claim. |
| AC8 | Pass | `fresh_result_does_not_hide_what_a_proposals_branch_changed_before` routes preexisting code, a protected path, and another ticket's artifacts to a person before define, then answers and claims define. |
| AC9 | Pass | The cycle `dispatches` helper compares the displayed route to the tick's dispatch. Define claims are exercised by the cycle suite and by the separate second-run probe on both ticket kinds. |
| AC10 | Fail | The design describes inherited status being set aside, and the new S1 test covers three inherited non-ask statuses. The independent CLI case exposes an inherited ask that the suite misses. See v1 and the repository and diff checks. |

S2 through S9 are covered by the reply and readiness cycles, the proposal
send-back and interrupted-run tests, and the existing completion and record
tests. The S5 tests use separated event times. The build records a known
same-second limit and the existing behavior of keeping a superseded human item
open in some cases. These proofs used local remotes and scripted seats.

## v1 — Major — Inherited triage question intercepts proposal approval

On a new agent proposal, push `docs/sdlc/t-1/status.json` with
`phase: triage`, `status: blocked`, and `next: human` before approval.
Approve with `factory ticket state T-1 needs-triage` and run
`factory serve --once`. The only open item is `human@demo`, and
`factory route T-1` reports `human: triage is blocked`. No triage run has
started. S1 requires inherited text to be set aside so approval starts triage
and the resulting define packet identifies define as due. The stale question
instead interrupts the approved workflow and asks for another person action.

In [the router](../../../src/sdlc.rs#L1155), `foreign` excludes asks
even when there are no runs, and `aside` only catches an ask once the ticket
is ready. The base implementation contains the same exception. The new
[S1 cycle](../../../tests/cycle.rs#L5508) exercises inherited pass and running
statuses. Add an inherited ask at proposal approval and assert the initial
triage dispatch, the subsequent define directive and claim, and preservation of
the fresh-ask outcomes. Set aside the inherited question before routing.

Reproduction command and output are in the [CLI transcript](evidence/router-probe.log).
