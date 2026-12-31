# T-22 verification · q-0325-r1

**Fail → Build.** High risk. Three open major findings let code reach the base while a person's intervention should prevent it. The timing in v5 and v6 is unusual, but the effect is a bypass of the merge authorization checks. The spec explains why this matters at lines 3–5. All three probes changed only disposable remotes.

Answer 6 covers this takeover of q-0323-r1. Tested the entire integrated product at e074b22d12948757c0041f2ef784179cbc77b292 with main 8ab47d1 included. Only ticket metadata changed through the claim at 02502ff. r1 stays closed. Answer 5 supersedes v1–v4. The paired script test below confirms both sides of the revised rule.

## Findings

Each log starts with the command to run from the repository root after building the debug binary. The Python probes reuse page.mjs to create isolated homes, real hubs, ship claims and bare remotes.

- **v5 · major · open · An unread answer saved just before a crash does not stop Ship.** [Driver](evidence/q325-answer.py) and [output](evidence/q325-answer.log). Simulate the state between writing 001.md and saving the ticket count (src/tickets.rs:898–925). The next merge should refuse. It exited 0 and remote main changed from 1e7673e to ba34e89. src/sdlc.rs:3050–3074 checks the saved count. Reconcile the inbox under the ticket lock before deciding, as advance does at src/sdlc.rs:1754. Refuse on a recovery error or unread answer.
- **v6 · major · open · A question opened during proof does not stop the merge.** [Driver](evidence/q325-question.py) and [output](evidence/q325-question.log). A Git wrapper synchronously runs the real queue create command at the first ancestry check (log line 52), then forwards Git unchanged. The push follows at line 94. q-0008 was still queued after the merge returned 0. src/merging.rs:1015 checks before proof. The queue lock at 1107 checks custody only. Repeat the question check under that lock and keep creation serialized through command release.
- **v7 · major · open · Cancelling and reopening preserves merge authority.** [Driver](evidence/q325-cancel.py) and [output](evidence/q325-cancel.log). Under Ask me first, approve once (HTTP 200), set wontfix, reopen through needs-triage and ready-for-agent, advance and run Ship again. Expected a fresh approval per spec.md:197. The merge exited 0 and landed 4c32982. src/merging.rs:529–539 matches old approvals by code without a cancellation boundary. Bind approvals to the ticket's decline count or equivalent durable history, preserving the audit record. Test reopening with unchanged code.

## Proofs

[G](evidence/q325-gate.log) contains the Rust suite, lint and preview. [P](evidence/q325-verify-page-retry.log) contains 68 Chrome checks including two live hub flows. [S](evidence/q325-q292-script.log) compares identical script changes with and without path protection. [T](evidence/q325-verify-tries.log) checks the attempt limit across approval. [D](evidence/q325-guide.log) checks guidance and design. Local paths are abbreviated. Merge methods were exercised on local remotes. No live forge or operator self-update was used.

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
| A11 | Fail | v7 overrides the positive coverage in G merging_approval_covers_the_same_code_and_clean_merges_of_the_base, P changed-code warning |
| A12 | Pass | G approval refusals and record comparisons, unlock_is_the_only_action_without_the_key |
| A13 | Pass | T two ship runs with limit two across approval, G merging_asks_when_the_tries_were_used_up |
| A14 | Fail | v5–v7 allow a command that should be held. S actual remote update, P exit 3 before approval, G merging_step tests for proof, refusals, input, timeout and base inspection |
| A15 | Pass | G merging_choice_waits_for_a_merge_under_way and merging_choice_stops_a_command_nobody_waits_for, P waiting message |
| A16 | Pass | G merging_choice_counts_for_tickets_that_wait and merging_choice_leaves_other_reasons_to_wait_alone |
| A17 | Fail | v5 and v6 bypass both guards. G merging_step_keeps_to_custody_answers_and_questions confirms refusal for already counted answers and pre-existing questions |
| A18 | Pass | G merging_step_that_died_is_settled_from_the_base and merging_step_merges_in_every_way_a_forge_does including error after push and retry |
| A19 | Pass | P approved and unapproved marks and proof, G merging_a_proven_low_risk_ticket_asks_nobody |
| A20 | Pass | P eight rows then all ten, link and order, real Home listing |
| A21 | Pass | G merging_by_hand_is_marked_as_outside and unjudged_code_cannot_close_even_when_it_was_merged, P outside mark |
| A22 | Pass | G merging_leaves_tickets_of_the_earlier_version_unmarked |
| A23 | Pass | D risk instructions, lead and ship roles, merge command and approval rules, G preview and P exit 3 then approval |
| A24 | Pass | G all 392 tests, formatting, Clippy and preview passed. D documents cases, approvals, records and marks |
