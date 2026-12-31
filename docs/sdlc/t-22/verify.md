# T-22 verification · q-0342-r1

**Pass → Review.** All 24 criteria passed on `6d67c1d48f1ec0228aceac777fe1cd40bac5a823`, including main `f42352a`. The claim changed ticket records only. Risk remains high because the merge step writes to the base. Answers 8 and 9 authorize this verification and the following review.

## Findings

No new findings. The [full rerun](evidence/q342-retry.log) confirms all four repairs in the candidate binary and library.

- **r2 closed.** `merging_step_starts_only_a_command_for_the_checked_commit` refused a stale fast-forward, branch and HEAD, left main unchanged, then pushed the checked commit. `merging_commands_must_name_the_checked_commit` covered forge arguments.
- **r3 closed.** `merging_never_reaches_a_hidden_change_of_a_protected_submodule` stopped the protected gitlink at Build despite ignore=all. `merging_sees_a_submodule_the_repository_hides` checked the comparisons and case.
- **r4 closed.** `merging_approval_leaves_a_later_question_of_ship_open` kept the separate Ship question pending across four orderings.
- **r5 closed.** `merging_asks_again_when_the_code_changed_after_an_approval` required a new approval on changed code after tries reset. Main stayed put until approval.
- r1 remains resolved. Answer 5 retired tracing for v1–v4. R and C below confirm v5–v7.

## Known limits

**r6 open, minor.** The merge process helpers are available only on macOS and Linux, as documented in DESIGN under Known limits and accepted in answer 8.

## Proof record

Commands and output are in the linked logs. Tests used isolated homes, hubs and bare remotes. Temporary path prefixes are abbreviated. No live forge merge or self-update was attempted. The command checks cover arguments. They cannot establish what an arbitrary wrapper does internally.

- [B · build and preview](evidence/q342-tests.log) passed. The first test run failed at src/limits.rs:1150 in a_refused_request_is_a_stop. The cause is undetermined.
- [G · isolated retry and complete cargo test --locked](evidence/q342-retry.log) passed without changes, including 187 library, 12 CLI, 219 cycle and 18 machine tests.
- [P · Chrome, formatting and Clippy](evidence/q342-page.log) passed all 68 browser checks and both lint commands.
- [R · CLI probes](evidence/q342-probes.log) reproduced the unread answer and mid-proof question setups. Both refused with exit 1 and unchanged main. S and T below denote the paired script and tries probes in this log.
- [C · cancellation retry](evidence/q342-cancel.log) returned exit 3 after reopening despite the earlier HTTP 200 approval. The first cancellation run in R stopped at a fetch error and was inconclusive.
- [D · guidance and ancestry](evidence/q342-guide.log) records the relevant instructions and main ancestry check.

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
| A11 | Pass | C cancellation and G r5 and G merging_approval_covers_the_same_code_and_clean_merges_of_the_base, P changed-code warning |
| A12 | Pass | G approval refusals and record comparisons, unlock_is_the_only_action_without_the_key |
| A13 | Pass | T two ship runs with limit two across approval, G merging_asks_when_the_tries_were_used_up |
| A14 | Pass | G stale push refused, R unread answer and open question refused. S actual remote update, P exit 3 before approval, G merging_step tests for proof, refusals, input, timeout and base inspection |
| A15 | Pass | G merging_choice_waits_for_a_merge_under_way and merging_choice_stops_a_command_nobody_waits_for, P waiting message |
| A16 | Pass | G merging_choice_counts_for_tickets_that_wait and merging_choice_leaves_other_reasons_to_wait_alone |
| A17 | Pass | R confirms both guards at the earlier failure points. G merging_step_keeps_to_custody_answers_and_questions confirms refusal for already counted answers and pre-existing questions |
| A18 | Pass | G merging_step_that_died_is_settled_from_the_base and merging_step_merges_in_every_way_a_forge_does including error after push and retry |
| A19 | Pass | P approved and unapproved marks and proof, G merging_a_proven_low_risk_ticket_asks_nobody |
| A20 | Pass | P eight rows then all ten, link and order, real Home listing |
| A21 | Pass | G merging_by_hand_is_marked_as_outside and unjudged_code_cannot_close_even_when_it_was_merged, P outside mark |
| A22 | Pass | G merging_leaves_tickets_of_the_earlier_version_unmarked |
| A23 | Pass | D risk instructions, lead and ship roles, merge command and approval rules, B preview and P exit 3 then approval |
| A24 | Pass | G all 436 tests passed. P formatting and Clippy passed. B preview passed. D documents cases, approvals, records and marks |
