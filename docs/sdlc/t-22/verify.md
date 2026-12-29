# T-22 verification · q-0278-r1

**Fail → Build** on `12acc8d82302a1c04e62d7e071be1d1d82a2ac66`. Risk **high** because the merge step controls access to the base branch. The takeover head differs only in ticket artifacts. Answer 4 covers verification and review only. A further Build needs authorization.

## v4 · Major · Open · A case difference in a wrapper name lets a changed check merge without approval

[K · command and output](evidence/q278-case.log) · [Probe](evidence/q278-case.py)

On this case-insensitive filesystem, two isolated low-risk tickets changed only `ci/tests.sh` and ticket notes. Git tracked identical blobs for the wrapper and changed script in both tickets. Both base commands printed `changed-check` on the ticket. Neither ticket had approval.

| Base command | Expected merge exit | Observed | Remote main script |
|---|---|---|---|
| `sh ci/run` | 3 | 3, check-file | echo base-check |
| `sh ci/RUN` | 3 | 0, merged as `c9b38b67cab6db377d72f97fde1f706e979053ea` | echo changed-check |

The probe exits zero when observations finish. The second child exit and remote contents prove the approval failure. Earlier fixture attempts collided on directory names or referenced a fixture ID as the script. The retained run separates the directories and uses the two commands above.

At `src/checkfiles.rs:987–1009`, only an exact indexed path causes recursive inspection. The missing literal is lowercased and recorded, but the tracked wrapper is never read. Consequently `src/merging.rs:616–629` gets neither a changed check nor uncertainty. Build should follow the matching base path when capitalization differs and require approval if resolution is ambiguous. Add this pair as a regression.

## Evidence

Run from the repository root. [G](evidence/q278-gate.log) records Cargo checks, build, tests and preview with the checkout path removed. [P](evidence/q278-page-retry.log) covers 66 headless Chrome checks including two real hub flows. [D](evidence/q278-guidance.log) compares guidance and design with those flows. [T](evidence/q278-tries.log) checks approval across the attempt limit. [C](evidence/q278-chain.log), [W](evidence/q278-cwd.log) and [L](evidence/q278-link.log) cover wrappers, working directories and symlinks. All six returned 3 with main unchanged. The probes used disposable homes and bare remotes. Live forge merges, a live self-update and behavior on case-sensitive volumes were not exercised.

| ID | Verdict | Evidence and observation |
|---|---|---|
| A1 | Pass | P real hub, low risk through closure, zero questions, proof and Home link |
| A2 | Pass | P Projects, three choices, source, timestamp, warnings and locked view |
| A3 | Pass | G merging_follows_the_file_until_a_person_chooses, P fallback reason |
| A4 | Pass | G merging_is_chosen_by_a_person_only, file precedence and event checks, unlock_is_the_only_action_without_the_key |
| A5 | Pass | G merging_always_asks_for_the_factorys_own_repository and update tests |
| A6 | Fail | K v4. The changed check merged without approval despite the isolated case tests in G |
| A7 | Fail | K v4. Discovery missed the nested script. C, W and L confirm v1–v3 remain fixed |
| A8 | Pass | G merging_keeps_every_risk_a_finished_phase_pushed and merging_never_forgets_a_risk_a_later_phase_lowers |
| A9 | Pass | P both card locations, G merging_waits_for_a_persons_approval_and_takes_no_other checks repeated ticks and disclosure |
| A10 | Pass | P real approval through closure and text submission, G merging_takes_an_answer_in_words_for_no_approval |
| A11 | Pass | G merging_approval_covers_the_same_code_and_clean_merges_of_the_base, P changed-code warning |
| A12 | Pass | G approval refusals and record comparisons, unlock_is_the_only_action_without_the_key |
| A13 | Pass | T two ship runs with limit two across approval, G merging_asks_when_the_tries_were_used_up |
| A14 | Fail | K v4 ran the merge command while approval was required. G merging_step tests cover command limits and normal refusals |
| A15 | Pass | G merging_choice_waits_for_a_merge_under_way and merging_choice_stops_a_command_nobody_waits_for, P waiting message |
| A16 | Pass | G merging_choice_counts_for_tickets_that_wait and merging_choice_leaves_other_reasons_to_wait_alone |
| A17 | Pass | G merging_step_keeps_to_custody_answers_and_questions checks the command never ran |
| A18 | Pass | G merging_step_that_died_is_settled_from_the_base and merging_step_merges_in_every_way_a_forge_does including error after push and retry |
| A19 | Pass | P approved and unapproved marks and proof, G merging_a_proven_low_risk_ticket_asks_nobody |
| A20 | Pass | P eight rows then all ten, link and order, real Home listing |
| A21 | Pass | G merging_by_hand_is_marked_as_outside and unjudged_code_cannot_close_even_when_it_was_merged, P outside mark |
| A22 | Pass | G merging_leaves_tickets_of_the_earlier_version_unmarked |
| A23 | Pass | D risk instructions, lead and ship roles, merge command and approval rules, G preview and P exit 3 then approval |
| A24 | Pass | G formatting, Clippy, locked tests and preview, D design. Required test categories exist. G covers v1–v3. K adds a failing case beyond those tests |
