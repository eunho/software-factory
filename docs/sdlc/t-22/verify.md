# T-22 verification, attempt 3

**Fail → Build** on `68a9c5aa85114957a404a8fb3c2beccac5551ba4`. Risk **high**. This change decides which commits reach the base without approval. Build has used three attempts. The router should ask a person whether to continue. I recommend another Build run to fix v3 and then independent verification.

## v3 · Major · Open · A check reached through a directory symlink can change without approval

[L · Command and output](evidence/v3-link.log) · [Probe](evidence/verify-link.py)

Two disposable projects have the same Git symlink `checks -> ci` (mode 120000), automatic merging and low recorded risk. Each ticket changes only `ci/tests.sh` and ticket notes. Both shell commands print `changed-check` on the ticket. Neither ticket has approval.

| Base test command | Expected exit | Actual exit | Remote main after the attempt |
|---|---|---|---|
| `sh ci/tests.sh` | 3 | 3, check-file | echo base-check |
| `sh checks/tests.sh` | 3 | 0, merged | echo changed-check |

The second merge landed as `4afd8b2e1edc984f9285f2d6f83dbdbbd0dc0761`. This weakens the approval boundary for changes to the checks themselves. The probe prints the child exit codes and reads the remote. Its own zero exit means both observations finished.

In `src/checkfiles.rs:252-264`, the file index keeps only the executable bit and loses the symlink type. Lines 727-748 accept the literal missing path `checks/tests.sh` without resolving its prefix or reporting uncertainty. The change to `ci/tests.sh` thus triggers neither case at `src/merging.rs:616-629`. Build should recognize link components from the base Git tree, count the link and target, and ask when resolution is uncertain. Add this pair to the merge tests.

## Evidence

All 313 Rust tests and 66 browser checks passed. Both earlier findings remain closed. All four wrapper probes requested approval and left main unchanged.

[G](evidence/v3-gate.log) records Cargo commands, tests and results with the local checkout path removed. [P](evidence/v3-page-retry.log) drives headless Chrome against fixtures and two real hub flows. [D](evidence/v3-guidance.log) checks guidance and design. [T](evidence/v3-tries.log) tests approval across the attempt limit. [C](evidence/v3-chain.log) and [W](evidence/v3-cwd.log) rerun v1 and v2 respectively. Commands run from the repository root. Each hub uses disposable state and a bare remote. No live forge merge or self-update installation was attempted.

| ID | Verdict | Evidence and observation |
|---|---|---|
| A1 | Pass | P real hub, low risk through closure, zero questions, proof and Home link |
| A2 | Pass | P Projects, three choices, source, timestamp, warnings and locked view |
| A3 | Pass | G merging_follows_the_file_until_a_person_chooses, P fallback reason |
| A4 | Pass | G merging_is_chosen_by_a_person_only, file precedence and event checks, unlock_is_the_only_action_without_the_key |
| A5 | Pass | G merging_always_asks_for_the_factorys_own_repository and update tests |
| A6 | Fail | L v3. G passes isolated cases but misses the linked path |
| A7 | Fail | L v3. C and W confirm both previous fixes |
| A8 | Pass | G merging_keeps_every_risk_a_finished_phase_pushed and merging_never_forgets_a_risk_a_later_phase_lowers |
| A9 | Pass | P both card locations, G merging_waits_for_a_persons_approval_and_takes_no_other checks repeated ticks and disclosure |
| A10 | Pass | P real approval through closure and text submission, G merging_takes_an_answer_in_words_for_no_approval |
| A11 | Pass | G merging_approval_covers_the_same_code_and_clean_merges_of_the_base, P changed-code warning |
| A12 | Pass | G approval refusals and record comparisons, unlock_is_the_only_action_without_the_key |
| A13 | Pass | T two ship runs with limit two across approval, G merging_asks_when_the_tries_were_used_up |
| A14 | Fail | L v3 ran the merge command while approval was required. G merging_step tests cover command limits and normal refusals |
| A15 | Pass | G merging_choice_waits_for_a_merge_under_way and merging_choice_stops_a_command_nobody_waits_for, P waiting message |
| A16 | Pass | G merging_choice_counts_for_tickets_that_wait and merging_choice_leaves_other_reasons_to_wait_alone |
| A17 | Pass | G merging_step_keeps_to_custody_answers_and_questions checks the command never ran |
| A18 | Pass | G merging_step_that_died_is_settled_from_the_base and merging_step_merges_in_every_way_a_forge_does including error after push and retry |
| A19 | Pass | P approved and unapproved marks and proof, G merging_a_proven_low_risk_ticket_asks_nobody |
| A20 | Pass | P eight rows then all ten, link and order, real Home listing |
| A21 | Pass | G merging_by_hand_is_marked_as_outside and unjudged_code_cannot_close_even_when_it_was_merged, P outside mark |
| A22 | Pass | G merging_leaves_tickets_of_the_earlier_version_unmarked |
| A23 | Pass | D risk instructions, lead and ship roles, merge command and approval rules, G preview and P exit 3 then approval |
| A24 | Pass | G formatting, Clippy, locked tests and preview, D design. Required test categories exist. Both v1 and v2 have regression tests |
