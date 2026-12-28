# T-22 verification, attempt 2

**Fail → Build** on `fbf828ad76627b7fc9ce9761c79ef5cfd57cf3ae`. Risk **high** because the decision controls which code reaches the base without human approval.

## v2 · Major · Open · A nested wrapper loses the caller's working directory

[W · Probe](evidence/verify-cwd.py) · [Command, merge responses and remote contents](evidence/verify-cwd.log)

Both disposable projects run a wrapper containing only `sh tests.sh` from the working directory `ci`. Both low-risk tickets change only `ci/tests.sh` and ticket notes. Under automatic merging, both must ask about that file.

| Base check | Merge exit | Remote main after the attempt |
|---|---|---|
| `cd ci && sh run` | 3, check-file, ci/tests.sh | echo base-check |
| `cd ci && sh scripts/run` | 0, merged | echo changed-check |

The second wrapper lives under `ci/scripts`, but the shell still executes `ci/tests.sh`. The changed check actually landed without approval in merge `69ee7a2801928f1a73b23626b5b838a57a4f0b88`. A [second independent run](evidence/verify-cwd-repeat.log) reproduced both outcomes after Cargo finished. The Python probe exits zero when both observations finish.

At `src/checkfiles.rs:610,626-634`, following the wrapper keeps its own folder and deduplicates by path and language. The next lookup at line 296 loses the caller's directory. Consequently `src/merging.rs:617-630` sees no check-file case. Build should carry possible working directories across script calls, revisit scripts reached from new directories, and ask when unresolved. Add this pair to regression coverage.

## v1 · Closed · Extensionless wrapper

[Original failure](evidence/verify-chain.log) · [First rerun](evidence/recheck-chain.log) · [Paired retry](evidence/recheck-chain-retry.log)

The original extensionless wrapper now returns 3 and names the changed file. The first control with the .sh suffix stopped at a Git fetch error. After Cargo finished, both checks returned 3, named ci/tests.sh and left main unchanged.

## Browser retry

The [first run](evidence/recheck-page.log) failed A10 after approval. The second merge returned 1 and the ticket stayed open. The [diagnostic rerun](evidence/verify-page-retry.py) adds merge output to the same browser assertions. All 66 passed, including one approval, one question, closure and the approver's name. The first failure's cause remains undetermined. The independent approval probe also merged successfully.

## Criteria

All 311 Rust tests passed. The two independent W runs demonstrate the gap in the suite.

[G](evidence/recheck-gate.log) contains the exact Cargo commands, test names and results. [P](evidence/recheck-page-retry.log) covers headless Chrome against fixtures and two real hub flows. [D](evidence/recheck-guidance.log) covers the guidance and design. [C](evidence/recheck-chain-retry.log) and [T](evidence/recheck-tries.log) use separate temporary hubs and Git remotes via the adjacent Python probes. Run from the repository root after building. The Rust and browser fixtures isolate project state. No live forge merge or installation of an update was attempted.

| ID | Verdict | Evidence and observation |
|---|---|---|
| A1 | Pass | P real hub, low risk through closure, zero questions, proof and Home link |
| A2 | Pass | P Projects, three choices, source, timestamp, warnings and locked view |
| A3 | Pass | G merging_follows_the_file_until_a_person_chooses, P fallback reason |
| A4 | Pass | G merging_is_chosen_by_a_person_only, file precedence and event checks, unlock_is_the_only_action_without_the_key |
| A5 | Pass | G merging_always_asks_for_the_factorys_own_repository and update tests |
| A6 | Fail | W v2. G isolated cases pass but the check-file case misses this change |
| A7 | Fail | W v2 despite G checkfiles tests |
| A8 | Pass | G merging_keeps_every_risk_a_finished_phase_pushed and merging_never_forgets_a_risk_a_later_phase_lowers |
| A9 | Pass | P both card locations, G merging_waits_for_a_persons_approval_and_takes_no_other checks repeated ticks and disclosure |
| A10 | Pass on retry | P real approval through closure and text submission, G merging_takes_an_answer_in_words_for_no_approval |
| A11 | Pass | G merging_approval_covers_the_same_code_and_clean_merges_of_the_base, P changed-code warning |
| A12 | Pass | G approval refusals and record comparisons, unlock_is_the_only_action_without_the_key |
| A13 | Pass | T two ship runs with limit two across approval, G merging_asks_when_the_tries_were_used_up |
| A14 | Fail | W v2 ran the merge command while approval was required. G merging_step tests cover command limits and normal refusals |
| A15 | Pass | G merging_choice_waits_for_a_merge_under_way and merging_choice_stops_a_command_nobody_waits_for, P waiting message |
| A16 | Pass | G merging_choice_counts_for_tickets_that_wait and merging_choice_leaves_other_reasons_to_wait_alone |
| A17 | Pass | G merging_step_keeps_to_custody_answers_and_questions checks the command never ran |
| A18 | Pass | G merging_step_that_died_is_settled_from_the_base and merging_step_merges_in_every_way_a_forge_does including error after push and retry |
| A19 | Pass | P approved and unapproved marks and proof, G merging_a_proven_low_risk_ticket_asks_nobody |
| A20 | Pass | P eight rows then all ten, link and order, real Home listing |
| A21 | Pass | G merging_by_hand_is_marked_as_outside and unjudged_code_cannot_close_even_when_it_was_merged, P outside mark |
| A22 | Pass | G merging_leaves_tickets_of_the_earlier_version_unmarked |
| A23 | Pass | D risk instructions, lead and ship roles, merge command and approval rules, G preview and P exit 3 then approval |
| A24 | Pass | G formatting, Clippy, locked tests and preview, D design. Required test categories exist. The v1 pair is now covered |
