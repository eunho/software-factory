# T-22 verification · q-0292-r1

**Pass → Review.** No open findings. Candidate `6c49146c41f4da16c12140ff07110c4de39d95bb`. The claim changed only status. Risk **high** because this command can put code on the base branch without a person.

## Answer 5 and findings

The same low-risk ticket changed `ci/tests.sh` through a wrapper in two disposable repositories. Both policies included the retired `check_files` field. The tracked blobs and check output matched. With no protected path, the merge returned 0 and remote main printed `echo changed-check` for the file. With `ci/` protected, the router queued a human item after Build and main retained `echo base-check`. An initial driver timed out waiting for Verify on the protected ticket. The retained [driver](evidence/q292-script.py) observes the earlier lane decision directly. The Rust judgment test separately exercises the protected case at merge time.

Answer 5 supersedes the tracing requirement behind v1–v4. All four stay closed. A project that needs approval for a changed script must protect its path. The design records this limit.

## Proofs

Commands and output are relative to the repository root. [S](evidence/q292-script.log) records the paired script probe, [T](evidence/q292-tries.log) the approval boundary, [P](evidence/q292-page.log) 66 headless Chrome checks including two live hub flows, [D](evidence/q292-guidance.log) the guidance and design checks, and [G](evidence/q292-gate.log) the Cargo commands with local checkout paths removed. Each row identifies the observation or test used. Tests used temporary homes and bare remotes. No live forge merge or operator self-update was attempted.

| ID | Verdict | Evidence and observation |
|---|---|---|
| A1 | Pass | P real hub, low risk through closure, zero questions, proof and Home link |
| A2 | Pass | P Projects, three choices, source, timestamp, warnings and locked view |
| A3 | Pass | G merging_follows_the_file_until_a_person_chooses, P fallback reason |
| A4 | Pass | G merging_is_chosen_by_a_person_only, file precedence and event checks, unlock_is_the_only_action_without_the_key |
| A5 | Pass | G merging_always_asks_for_the_factorys_own_repository and update tests |
| A6 | Pass | G isolated every-merge, risk, absent or invalid risk, protected path, policy, tries and unreadable records. S confirms the earlier lane rule still applies |
| A7 | Pass | S matched scripts with and without protection, G merging_asks_about_a_check_script_only_when_its_path_is_protected, D known limit and removal search |
| A8 | Pass | G merging_keeps_every_risk_a_finished_phase_pushed and merging_never_forgets_a_risk_a_later_phase_lowers |
| A9 | Pass | P both card locations, G merging_waits_for_a_persons_approval_and_takes_no_other checks repeated ticks and disclosure |
| A10 | Pass | P real approval through closure and text submission, G merging_takes_an_answer_in_words_for_no_approval |
| A11 | Pass | G merging_approval_covers_the_same_code_and_clean_merges_of_the_base, P changed-code warning |
| A12 | Pass | G approval refusals and record comparisons, unlock_is_the_only_action_without_the_key |
| A13 | Pass | T two ship runs with limit two across approval, G merging_asks_when_the_tries_were_used_up |
| A14 | Pass | S actual remote update, P exit 3 before approval, G merging_step tests for proof, refusals, input, timeout and base inspection |
| A15 | Pass | G merging_choice_waits_for_a_merge_under_way and merging_choice_stops_a_command_nobody_waits_for, P waiting message |
| A16 | Pass | G merging_choice_counts_for_tickets_that_wait and merging_choice_leaves_other_reasons_to_wait_alone |
| A17 | Pass | G merging_step_keeps_to_custody_answers_and_questions checks the command never ran |
| A18 | Pass | G merging_step_that_died_is_settled_from_the_base and merging_step_merges_in_every_way_a_forge_does including error after push and retry |
| A19 | Pass | P approved and unapproved marks and proof, G merging_a_proven_low_risk_ticket_asks_nobody |
| A20 | Pass | P eight rows then all ten, link and order, real Home listing |
| A21 | Pass | G merging_by_hand_is_marked_as_outside and unjudged_code_cannot_close_even_when_it_was_merged, P outside mark |
| A22 | Pass | G merging_leaves_tickets_of_the_earlier_version_unmarked |
| A23 | Pass | D risk instructions, lead and ship roles, merge command and approval rules, G preview and P exit 3 then approval |
| A24 | Pass | G all 301 tests, formatting, Clippy and preview passed. D documents cases, approvals, records and marks |
