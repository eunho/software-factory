# T-18 verification

**Fail.** Candidate `8ced90f301b75ba8e238ca352dc844e8b138d1c4`. The six-start cap is bypassed for work without a ticket. Chrome also showed the configured main harness in the agent list while that same seat was working on its fallback.

## Acceptance criteria

The [Cargo transcript](evidence/verify-cargo-test.log) contains the exact command and named test results. The CLI cycle tests use private tmux servers, disposable Git repositories, and stand-in harness executables.

| Criterion | Verdict | Evidence |
| --- | --- | --- |
| AC1 | Pass | `fallback_after_two_failed_starts` checks two main starts, then a Codex launch with the fallback model and effort. The [independent CLI run](evidence/verify-adhoc.log) reproduced the transition. |
| AC2 | Pass | `fallback_after_a_run_was_taken_back` checks both reuse of the queue item and replacement after a pushed running claim. Each case asserts the fallback and the take-back reason. |
| AC3 | Pass | `the_harness_changes_when_it_cannot_run_the_work` covers a changed configuration, one failure, two failures and take-back in each direction. The [CLI run](evidence/verify-adhoc.log) observed Claude Code, Claude Code, Codex, Codex, Claude Code, Claude Code. |
| AC4 | **Fail, v1** | `fallback_and_main_both_failing_reach_a_person` checks ticket escalation at six failed starts and the shared phase attempt cap. The [CLI run](evidence/verify-adhoc.log) observed increasing backoff across harnesses, an empty human queue and a seventh launch for a queue item without a ticket. |
| AC5 | Pass | `other_work_starts_on_the_main` and `work_goes_on_over_items_and_work_without_a_phase_within_one` check the next item, completed and failed work, block/resume, handoff, another phase and a newer answer. `fallback_judge_is_not_used_again_after_rework_on_the_main` exercises the findings route in the CLI. |
| AC6 | Pass | `fallback_build_is_judged_on_the_other_harness_up_to_ship` drives a fallback build, first-try fallback Verify and Review verdicts and a queued Ship. The rework test checks a judge returning to its main harness. |
| AC7 | Pass | `fallback_judge_that_built_the_code_is_never_started` checks six retries on the allowed harness and the builder named in the hold. `a_judge_gets_the_harness_that_did_not_build` checks selection in both directions. |
| AC8 | Pass | `judge_without_a_harness_is_asked_about_before_it_starts` checks a per-run and a persistent judge, no starts, a repeated question after an unchanged answer, and repair followed by an answer. `judge_filed_by_hand_without_a_harness_is_held_once` and the rework test cover hand-filed work and manual claim refusal. |
| AC9 | Pass | `a_run_records_what_its_session_is_started_with`, `a_run_command_names_its_run_and_uses_what_is_on_its_record` and the failed-start cycle check records, launch flags, omitted defaults and the fallback event. The [CLI run](evidence/verify-adhoc.log) observes actual fallback arguments, saves new settings while startup is pending, and confirms the ready run kept the original harness, model and effort. |
| AC10 | **Partial, v2** | The [Chrome fixture](evidence/verify-browser.log) checks ticket history, older records, the fallback reason and the list/detail views for ticket work. Chrome against the [real hub](evidence/verify-adhoc.log) shows the correct fallback on the agent detail page for non-ticket work. The list shows the main harness and idle status for that active run. |
| AC11 | Pass | The real dispatch test checks the launch prompt. `the_startup_file_of_a_per_run_seat_names_no_harness` and `a_change_takes_the_harness_out_of_a_running_projects_startup_file` cover new and refreshed startup files. |
| AC12 | Pass | `odd_settings_are_refused`, `a_fallback_is_checked_in_the_team_spec` and `a_setting_replaces_the_role_and_the_project_wins` check validation, optional values, per-run restrictions and overrides. The [CLI run](evidence/verify-adhoc.log) also exercises the settings save against a running instance. |
| AC13 | Pass | The [Chrome fixture](evidence/verify-browser.log) checks the controls, Other…, harness switching, clearing the fallback model, the lead row and the exact save payload. |
| AC14 | Pass | `a_change_may_not_take_the_last_judge_from_built_work` and `a_ticket_nobody_could_judge_blocks_no_change` check both rejection and repair one judge at a time. |
| AC15 | Pass | The runtime tests check retry values on the main and fallback-only values on the alternate harness. The [Chrome fixture](evidence/verify-browser.log) checks preserving and removing legacy fields and clearing an incompatible retry model. |
| AC16 | Pass for named checks | The named tests cover the ticketed paths and the settings rules. The independent probe exposed a gap in the six-start test coverage for non-ticket items. `docs/DESIGN.md` describes fallback settings, selection, run records, judge admission, dashboard display, and its documented list limit. |

## Findings

- **v1, major. AC4 leaves work without a ticket retrying after six failed starts.** The [reproduction](evidence/verify-adhoc.log) queues supported non-ticket work through the CLI. Four Claude Code starts and two Codex starts fail. The item stays queued, the human queue is empty, and Codex starts on try seven. `src/runner.rs:289` exits its escalation path when there is no ticket ID. Apply the six-start hold to fallback-enabled non-ticket work and include the per-harness failure counts in the human handoff.
- **v2, minor. AC10 shows an active non-ticket fallback as idle on the agents list.** The [real-hub Chrome transcript](evidence/verify-adhoc.log) shows Claude Code and “Starts when needed” in the list while the detail page and terminal API show Codex, its model and effort. `src/web/app.js:91` fills the list from ticket work only. This is documented in `docs/DESIGN.md:2016` and limited to work without a ticket. Include open non-ticket runs in the list's active-run data.

## Checks and limits

- [Chrome](evidence/verify-browser.log) passed the ticket/settings fixture. [The independent reproduction](evidence/verify-adhoc.py) uses a real loopback hub, private tmux server, stand-in executables and Chrome. It ages only the recorded end timestamps to sample backoff without waiting through all six intervals.
- [Cargo test](evidence/verify-cargo-test.log) passed all 288 tests. [Repository lint](evidence/verify-lint.log) passed. The [starter spec preview](evidence/verify-spec-preview.log) reported `Validation: ok`. The bundled starter spec and skills match the base. The CLI checks exercised launch/outcome handling with stand-ins. Live provider billing, account state and provider-specific startup prompts were outside this proof.
