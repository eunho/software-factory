# T-22 verification · q-0333-r1

**Pass → Review.** All 24 criteria passed under answer 7. Risk remains high because the change controls when Ship can write to the base. No open findings.

Tested pushed candidate `0f6fe6a72aeb0129f8952ceed0e5e39b0e14ae59` with main `f42352a` included. The claim changed only status.json. r1 remains resolved. Answer 5 retired the tracing requirement behind v1–v4.

## Regression results

[R — isolated CLI and hub probes](evidence/q333-probes.log) includes the original failure drivers and the paired script and tries runs. Each command is printed before its output.

- **v5 closed.** With the answer file present before the counter update, merge exited 1 for an unread answer. Remote main stayed at `8ae9476`.
- **v6 closed.** A queue command opened q-0008 during the ancestry check. The question remained queued, merge exited 1 and main stayed at `0f732a7`. The timing probe exercises creation during proof. Serialization from the final check through command release was checked by inspection in src/merging.rs.
- **v7 closed.** Approval returned HTTP 200. Cancelling and reopening with unchanged code produced exit 3 and required a person. The Rust regression also confirms that a new question and approval permit the merge and preserve both approvals.

## Evidence

- [G — Rust checks and preview](evidence/q333-gate.log) records formatting, Clippy, cargo test --locked and the bundled spec preview. All commands exited 0. The 430 tests include 215 cycle tests.
- [P — dashboard](evidence/q333-page.log) records 68 headless Chrome checks, including two complete ticket flows through isolated hubs.
- S and T refer to the q292-script.py and verify-tries.py sections of R. [D — guidance](evidence/q333-guide.log) records the document and role checks.
- Commands ran from the repository root. Local paths were abbreviated. The probes used temporary homes and bare remotes. No live forge merge or operator self-update was attempted.

| ID | Verdict | Evidence and observation |
|---|---|---|
| A1 | Pass | P real hub, low risk through closure, zero questions, proof and Home link |
| A2 | Pass | P Projects, three choices, source, timestamp, warnings and locked view |
| A3 | Pass | G merging_follows_the_file_until_a_person_chooses, P fallback reason |
| A4 | Pass | G merging_is_chosen_by_a_person_only, file precedence and event checks, unlock_is_the_only_action_without_the_key |
| A5 | Pass | G merging_always_asks_for_the_factorys_own_repository and update tests |
| A6 | Pass | G isolated every-merge, risk, absent or invalid risk, protected path, policy, tries and unreadable records. S confirms the earlier lane rule still applies |
| A7 | Pass | S matched scripts with and without protection, G merging_asks_about_a_check_script_only_when_its_path_is_protected, D known limit |
| A8 | Pass | G merging_keeps_every_risk_a_finished_phase_pushed and merging_never_forgets_a_risk_a_later_phase_lowers |
| A9 | Pass | P both card locations, G merging_waits_for_a_persons_approval_and_takes_no_other checks repeated ticks and disclosure |
| A10 | Pass | P real approval through closure and text submission, G merging_takes_an_answer_in_words_for_no_approval |
| A11 | Pass | v7 retest above and G merging_approval_covers_the_same_code_and_clean_merges_of_the_base, P changed-code warning |
| A12 | Pass | G approval refusals and record comparisons, unlock_is_the_only_action_without_the_key |
| A13 | Pass | T two ship runs with limit two across approval, G merging_asks_when_the_tries_were_used_up |
| A14 | Pass | All three refusals reproduced with corrected results in R. S actual remote update, P exit 3 before approval, G merging_step tests for proof, refusals, input, timeout and base inspection |
| A15 | Pass | G merging_choice_waits_for_a_merge_under_way and merging_choice_stops_a_command_nobody_waits_for, P waiting message |
| A16 | Pass | G merging_choice_counts_for_tickets_that_wait and merging_choice_leaves_other_reasons_to_wait_alone |
| A17 | Pass | R confirms both guards at the earlier failure points. G merging_step_keeps_to_custody_answers_and_questions confirms refusal for already counted answers and pre-existing questions |
| A18 | Pass | G merging_step_that_died_is_settled_from_the_base and merging_step_merges_in_every_way_a_forge_does including error after push and retry |
| A19 | Pass | P approved and unapproved marks and proof, G merging_a_proven_low_risk_ticket_asks_nobody |
| A20 | Pass | P eight rows then all ten, link and order, real Home listing |
| A21 | Pass | G merging_by_hand_is_marked_as_outside and unjudged_code_cannot_close_even_when_it_was_merged, P outside mark |
| A22 | Pass | G merging_leaves_tickets_of_the_earlier_version_unmarked |
| A23 | Pass | D risk instructions, lead and ship roles, merge command and approval rules, G preview and P exit 3 then approval |
| A24 | Pass | G all 430 tests, formatting, Clippy and preview passed. D documents cases, approvals, records and marks |
