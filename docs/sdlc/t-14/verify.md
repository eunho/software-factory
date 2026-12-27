# Verify T-14

**Pass. Route to Review.** Run `q-0158-r1` judged the pushed candidate
`9038a22207fe23f81a22d71dfa009c9b75de1e4a`. The task packet recorded a
green factory gate at that commit. The checks used the candidate CLI, bare
local Git remotes, isolated factory homes, and scripted seats.

| Criterion | Verdict | Evidence |
| --- | --- | --- |
| AC1, AC2 | Pass | `fresh_ask_reaches_a_person` exercises all three forms of ask on plain tickets and approved proposals. It varies the order of the readiness change and push, and checks there is exactly one human item. The replay also checks reuse of the same question when a tick opened it before readiness was set. |
| AC3 | Pass | `fresh_result_starts_define_once` proves the define item stays unique over three further ticks, its packet has no `Factory route:` override, and define can claim it. Both readiness paths are covered. |
| AC4 | Pass | `fresh_result_the_router_cannot_follow_goes_to_a_person` checks identical routes and reasons on both ticket kinds, including failure without a next step, unknown status, and malformed JSON. |
| AC5 | Pass | The ask, pass, and invalid-result cycles cover a tick before completion and saved digests. The real upgrade replay preserves the queue and ticket records the base wrote, then verifies the stale triage item is refused before the first candidate tick and withdrawn on the tick. |
| AC6 | Pass | `fresh_ask_can_be_corrected_while_its_run_is_open` checks that ticks leave triage as the sole open item. The correction dispatches claimable define without creating a human item. |
| AC7 | Pass | `fresh_ask_after_a_reply_is_a_new_question` and the independent replay check that the reply goes to a claimable triage item with `001.md` in the packet. A renewed ask opens a different human item, and a pass opens claimable define. |
| AC8 | Pass | `fresh_result_does_not_hide_what_a_proposals_branch_changed_before` exercises preexisting code, a protected path, and another ticket's artifacts. An answer accepts the head and permits a define claim. |
| AC9 | Pass | The cycle dispatch assertions and CLI replay compare `factory route` with the queue. The replay claims define after a clean pass and after the upgrade retires the old retry. |
| AC10 | Pass | The repository checks pass. The diff adds 707 cycle-test lines and preserves existing tests. The intake and router sections of the design document describe status ownership, the lane check, and the routing rules. |

The [test and lint transcript](evidence/q-0158-checks.log) records 261 passing tests
(126 library, 12 CLI, 108 cycle, and 15 machines) from `cargo test --locked`.
It also records a clean `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`. The [scope transcript](evidence/q-0158-scope.log)
checks test preservation and shows the design diff. The [CLI replay](evidence/q-0158-review-replay.log)
records the three Review findings, including the upgrade from a binary built
with `cargo build --offline --locked --bin factory` from a temporary archive of
`1ddbd95`. The [inherited status replay](evidence/q-0158-router.log) rechecks S1
and the path from an answer to a define claim.

The passing cycles also cover S2–S4 and S6–S8. The upgrade replay loads records
written before the optional history field was added (S9). The S5 cycles check
send-back with and without a prior decline, with the send-back later than run
completion. The [timestamp replay](evidence/q-0158-send-back.log) covers the
boundary at the same second.

## Findings

- **v1 closed.** The inherited blocked status permits triage on approval, and
  define can claim after triage makes the proposal ready without writing a new
  status. Its packet says define is due.
- **r1 closed.** For both ticket kinds and all three forms of ask, reusing the
  human item after readiness still sends its reply to triage. The second run
  can publish either a fresh ask or a pass to define.
- **r2 closed.** The base queued a retry and saved a digest. After switching
  binaries on the same records, the retry claim was refused before the first
  tick. The tick retired it and dispatched one claimable define item. The
  cycle suite also confirms a retry that already started retains custody.
- **r3 closed.** A proposal's unfinished run routes back to claimable triage
  both after setting readiness and after receiving a reply. The replacement
  run can publish a pass and start define.
- **v2 open, minor.** A send-back in the same UTC second as triage completion
  reused the old define route. A later send-back queued triage. The candidate
  still compares the whole-second timestamps with strict ordering.

The replays exercised sequential dispatch and claim. Concurrent production
dispatch was outside the evidence collected for this run.
