# T-22 verification · q-0363-r1

[Answer 11](answers.md) limits this judgment to r8, r9 and their effects. Candidate `8800180aac5fb12f8a36dd6f13a0180d4b7bc373` includes fix `cb963e9`. Claim `b674d78` changed only status. Since the prior verified candidate, product changes are confined to merge command checks, landing and closure proof, cycle tests and DESIGN.

[Independent probe](evidence/q363-probe.sh) and [output](evidence/q363-probe.log) use the candidate CLI and an isolated bare remote. The script appends a case to a temporary copy of the cycle harness. [Rust suite](evidence/q363-tests.log) records `cargo test`. Logs abbreviate local paths.

| Scope | Verdict | Observation |
|---|---|---|
| A14 · r8 | Pass | The probe recorded no launch for env, inline alias or split-word shell pushes. The direct atomic push started the recorder. All four returned 1, so the marker distinguishes them. `merging_step_never_starts_a_push_that_could_force` covers the original continued option, quiet control, direct refusals and allowed launch. `merging_step_starts_only_a_command_for_the_checked_commit` also checks a real direct update. |
| A14, A18, A19 · r9 | Pass | The probe changed a permanent file after a matching first commit. The CLI returned 1, wrote no merge mark and refused closure on the first match, queuing a human question. `merging_step_takes_a_rebase_that_cleaned_up_after_itself` checks all three temporary-file orders, altered ends, retry, the recorded commit, later independent edits and closure. |
| A21 · r9 | Pass | `merging_outside_the_step_closes_only_on_the_end_of_the_replay` accepts the cleanup commit and sends the earlier matching commit to a person. |
| A24 · changed coverage | Pass | 188 library, 12 CLI, 235 cycle and 18 machine tests passed with none ignored. DESIGN covers direct push restrictions and replay completion. |

**Pass → Review.** Confirm r8 and r9 closed. No new findings. r6 remains an open minor for non-Unix builds. Script internals and a live forge were outside these proofs. Unrelated changes on the same paths before observation can still require a person.

## Earlier verdicts retained for unchanged behavior

## T-22 verification · q-0357-r1

Candidate `2f49eb2d42186c03887429344c949d08e5eed7f1` includes main at `b706f98`. Claim `504e3b5` changed only status. Risk remains high. [Answer 10](answers.md) confines fresh judgment to r7, r8, integration and their effects.

## Integration

[Commands and results](evidence/q357-integration.log) show that the first parent of `8258505` matches the previously verified product at `6d67c1d`. Its second parent is fetched main. Git reproduced the recorded merge tree exactly. The candidate retains main's supervisor byte for byte. After integration, the product diff is confined to branch history, merge command validation, landing and closure proof, their tests and DESIGN. The new cycle tests add coverage without removing existing tests.

## Fresh verdicts

[T · cargo test --locked](evidence/q357-tests.log) drives the candidate CLI against isolated local repositories. [I · integration and checks](evidence/q357-integration.log) includes formatting, Clippy and the spec preview. Both logs abbreviate the checkout path to `.`.

| Criterion | Verdict | Proof |
|---|---|---|
| A14 · r8 | Pass | T `merging_step_never_starts_a_push_that_could_force` used a recorder. All eight disallowed argument lists returned 1 without starting it. The permitted quiet push started it despite also returning 1. `merging_commands_must_name_the_checked_commit` and `merging_step_starts_only_a_command_for_the_checked_commit` passed. |
| A14, A18, A19 · r7 | Pass | T `merging_step_takes_a_rebase_that_cleaned_up_after_itself` accepted temporary files added before or with the feature and removed later. Success and exit 7 after push produced a mark, stable retry and closure. Adding an extra file or retaining the temporary file failed without a mark. No retry launched a second command. The dead-step and forge-method cases also passed. |
| A21 · closure | Pass | T `merging_by_hand_is_marked_as_outside` and `a_squash_that_adds_unjudged_code_closes_nothing` passed. |
| T-26 integration | Pass | I confirms both parents. T passed all 13 `late_stop_` cases, including dispatcher races, an already absent session, a surviving session and an inconclusive tmux check. |
| A24 | Pass | T exited 0 with 188 library, 12 CLI, 234 cycle and 18 machine tests passed. I exited 0 with preview validation ok. DESIGN describes restored paths and the direct push option limits. |

**Pass → Review.** r7 and r8 remain closed. No new findings. r6 remains open as an accepted minor for non-Unix process support. The existing limits in Build still apply, including unrelated edits to temporary paths and the contents of external scripts. No live forge merge, forced update or new browser run was performed.

## Retained proof

Under answer 10, the following prior results cover unchanged behavior. Fresh verdicts above govern the affected portions.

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
