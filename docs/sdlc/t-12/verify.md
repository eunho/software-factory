# T-12 independent verification

Candidate `2f74c81b16e17e7b1f2e46263eb68b954ce0e5f7`, run `q-0132-r1`.
Tests used private factory homes and local bare remotes. The additional
probe extends a temporary copy of the cycle harness and drives the built CLI.
No product or repository test files changed.

| Criterion | Verdict | Observation and evidence under evidence/ |
|---|---|---|
| AC1 | Pass | probe.log, build exited 1 with the sentence, next, verify and human. ac10.log also covers control escaping. |
| AC2 | Pass | probe.log, unknown with human refused for all three phases with pass, fail and blocked listed. ac10.log covers empty status. |
| AC3 | Pass | probe.log, fail to done lists phase-specific alternatives. ac10.log covers skip, unknown word and triage fail with only human. |
| AC4 | Pass | ac10.log, the_completion_rule_accepts_what_the_router_follows exercises every table row, human and defaults. completion_is_as_before_for_everything_else drives case, whitespace and blocked through the CLI. |
| AC5 | Pass | probe.sh and probe.log, nine refusals with only FACTORY_RUN set. All non-lock factory files matched byte for byte before heartbeat, including queue, events and run records. Each heartbeat succeeded. |
| AC6 | Pass | probe.log, same-run correction and advance through gate and dispatcher to verify, then review and ship with zero human items. Both judge end_result values match independently computed corrected digests in check.log. |
| AC7 | Pass | ac10.log, completion_is_as_before_for_everything_else covers unreadable remote, missing and invalid content, other phase and ticket, running and stale custody. a_judge_still_needs_a_readable_branch retains the judge error. |
| AC8 | Pass | ac10.log, same cycle test covers operator with and without actor, manual item, fail, block and handoff. a_lead_answer_supersedes_a_blocked_item_and_closes_the_persons_item exercises internal closure. check.log shows the caller-only guard. |
| AC9 | Pass | check.log, both callers use finished_step at src/sdlc.rs lines 862 and 1012 with one table, status constant and default function. ac10.log includes rule and router tests. |
| AC10 | Pass | check.log locates both design sections. ac10.log includes the refusal/correction regression and full repository checks. |

## Reproduction from the ticket worktree

```sh
cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked
bash docs/sdlc/t-12/evidence/probe.sh
bash docs/sdlc/t-12/evidence/check.sh
```

The corresponding logs are ac10.log, probe.log and check.log.

## Findings and limits

No open findings. The probe used sequential pushes. It did not test a
concurrent push between the two branch reads during judge completion,
a known limit in the plan.
