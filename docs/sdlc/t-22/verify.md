# T-22 verification

**Fail → Build** on `7f0389f8b19a4d1b5a957730b945042ebd2bedbb`. Risk **high**. This code decides whether a change can reach the base without anyone approving it.

## v1 · Major · Open · A shell check can change without approval

[Reproducer](evidence/verify-chain.py) · [Observed merge and remote contents](evidence/verify-chain.log)

The base runs `sh ci/run`. That ordinary, non-executable file contains `sh ci/tests.sh`. The low-risk ticket changes only the latter script and its own notes. With automatic merging enabled, the merge step should return 3 and name the check file. Instead it returned 0 and the bare remote's main branch contained the changed check. The same flow with the wrapper named `ci/run.sh` returned 3, named `ci/tests.sh` and left main alone. The probe's own exit 0 means both observations completed.

At `src/checkfiles.rs:376-378`, the walker skips extensionless files without a shebang or executable bit even when explicitly passed to sh. That leaves the nested file out of the cases at `src/merging.rs:617-630`. Build should follow shell interpreter operands as scripts regardless of filename and mode, ask when unresolved, and retain this pair as a regression test. This is a shell script with a literal path, within A7's scope.

## Criteria

[G](evidence/verify-gate.log) contains the exact Cargo commands, test names and results. [P](evidence/verify-page.log) covers headless Chrome against fixtures and two real hub flows. [D](evidence/verify-guidance.log) covers the guidance and design. [C](evidence/verify-chain.log) and [T](evidence/verify-tries.log) use separate temporary hubs and Git remotes via the adjacent Python probes. Run from the repository root after building. The Rust and browser fixtures isolate project state. No live forge merge or installation of an update was attempted.

| ID | Verdict | Evidence and observation |
|---|---|---|
| A1 | Pass | P real hub, low risk through closure, zero questions, proof and Home link |
| A2 | Pass | P Projects, three choices, source, timestamp, warnings and locked view |
| A3 | Pass | G merging_follows_the_file_until_a_person_chooses, P fallback reason |
| A4 | Pass | G merging_is_chosen_by_a_person_only, file precedence and event checks, unlock_is_the_only_action_without_the_key |
| A5 | Pass | G merging_always_asks_for_the_factorys_own_repository and update tests |
| A6 | Fail | C v1. G isolated cases pass but the check-file case misses this change |
| A7 | Fail | C v1 despite G checkfiles tests |
| A8 | Pass | G merging_keeps_every_risk_a_finished_phase_pushed and merging_never_forgets_a_risk_a_later_phase_lowers |
| A9 | Pass | P both card locations, G merging_waits_for_a_persons_approval_and_takes_no_other checks repeated ticks and disclosure |
| A10 | Pass | P real approval through closure and text submission, G merging_takes_an_answer_in_words_for_no_approval |
| A11 | Pass | G merging_approval_covers_the_same_code_and_clean_merges_of_the_base, P changed-code warning |
| A12 | Pass | G approval refusals and record comparisons, unlock_is_the_only_action_without_the_key |
| A13 | Pass | T two ship runs with limit two across approval, G merging_asks_when_the_tries_were_used_up |
| A14 | Fail | C v1 ran the merge command while approval was required. G merging_step tests cover command limits and normal refusals |
| A15 | Pass | G merging_choice_waits_for_a_merge_under_way and merging_choice_stops_a_command_nobody_waits_for, P waiting message |
| A16 | Pass | G merging_choice_counts_for_tickets_that_wait and merging_choice_leaves_other_reasons_to_wait_alone |
| A17 | Pass | G merging_step_keeps_to_custody_answers_and_questions checks the command never ran |
| A18 | Pass | G merging_step_that_died_is_settled_from_the_base and merging_step_merges_in_every_way_a_forge_does including error after push and retry |
| A19 | Pass | P approved and unapproved marks and proof, G merging_a_proven_low_risk_ticket_asks_nobody |
| A20 | Pass | P eight rows then all ten, link and order, real Home listing |
| A21 | Pass | G merging_by_hand_is_marked_as_outside and unjudged_code_cannot_close_even_when_it_was_merged, P outside mark |
| A22 | Pass | G merging_leaves_tickets_of_the_earlier_version_unmarked |
| A23 | Pass | D risk instructions, lead and ship roles, merge command and approval rules, G preview and P exit 3 then approval |
| A24 | Pass | G formatting, Clippy, locked tests and preview, D design. Required test categories exist. The additional v1 case remains uncovered |

All 309 Rust tests and 66 browser checks passed. The independent paired probe exposed v1.
