# T-12 independent verification

Candidate `8f2ea138304439de2449bb04f48d2ccecf824369`, run `q-0135-r1`.
Tests used private factory homes and local bare remotes. The additional
probe extends a temporary copy of the cycle harness and drives the built CLI.
No product or repository test files changed.

| Criterion | Verdict | Observation and evidence under evidence/ |
|---|---|---|
| AC1 | Pass | round2-probe.log, build exited 1 with the sentence, next, verify and human. round2.log also covers control escaping. |
| AC2 | Pass | round2-probe.log, unknown with human refused for all three phases with pass, fail and blocked listed. round2.log covers empty status. |
| AC3 | Pass | round2-probe.log, fail to done lists phase-specific alternatives. round2.log covers skip, unknown word and triage fail with only human. |
| AC4 | Pass | round2.log, the_completion_rule_accepts_what_the_router_follows exercises every table row, human and defaults. completion_is_as_before_for_everything_else drives case, whitespace and blocked through the CLI. |
| AC5 | Pass | probe.sh and round2-probe.log, nine refusals with only FACTORY_RUN set. All non-lock factory files matched byte for byte before heartbeat, including queue, events and run records. Each heartbeat succeeded. |
| AC6 | Pass | round2-probe.log, same-run correction and advance through gate and dispatcher to verify, then review and ship with zero human items. Both judge end_result values match independently computed corrected digests in round2-check.log. |
| AC7 | Pass | round2.log, completion_is_as_before_for_everything_else covers unreadable remote, missing and invalid content, other phase and ticket, running and stale custody. a_judge_still_needs_a_readable_branch retains the judge error. |
| AC8 | Pass | round2.log, same cycle test covers operator with and without actor, manual item, fail, block and handoff. a_lead_answer_supersedes_a_blocked_item_and_closes_the_persons_item exercises internal closure. round2-check.log shows the caller-only guard. |
| AC9 | Pass | round2-check.log, both callers use finished_step at src/sdlc.rs lines 888 and 1038 with one table, status constant and default function. round2.log includes rule and router tests. |
| AC10 | Pass | round2-check.log locates both design sections. round2.log includes the refusal/correction regression and full repository checks (243 tests passed, zero failed). |

## Reproduction from the ticket worktree

```sh
cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked && cargo build --locked
bash docs/sdlc/t-12/evidence/probe.sh
bash docs/sdlc/t-12/evidence/check.sh
bash docs/sdlc/t-12/evidence/triage.sh
```

The corresponding logs are round2.log, round2-probe.log, round2-check.log and triage.log.

## Findings and limits

**r1 confirmed fixed (AC2, AC3, AC5, AC6).** In round2.log,
`a_fresh_triage_result_is_checked_where_the_router_would_set_it_aside`
checks both Review reproductions through correction and routing to define.
`a_status_the_router_set_aside_does_not_hold_a_triage_run` checks that
unchanged inherited text still permits completion. The extra triage.sh
probe starts with an approved proposal carrying an invalid result, pushes
running, then restores the exact original result. In triage.log the CLI
refuses ship, lists define and human, leaves records unchanged and accepts
a heartbeat and correction on the same run. Define opens without human work.

No open findings. The probe used sequential pushes. It did not test a
concurrent push between the two branch reads during judge completion,
a known limit in the plan.
