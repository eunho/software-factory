# T-18 verification

**Pass to Review.** The four judge repairs held in the independent cycles. Four accepted minor findings remain open.

Run `q-0243-r1` checked pushed candidate
`173ff73c9c6bbe830a9a0c7814037a16811bc358` against base `979e773` under
[all three operator answers](answers.md). The previous report is in `5dd2a98`.

## Review repairs

The [independent CLI probe](evidence/verify-q-0243-history.sh) uses the existing
cycle helpers in a temporary test binary. Its [output](evidence/verify-q-0243-history.log)
covers AC6 through AC8 and S3. The harness executables are stand-ins.

- **r1 confirmed fixed.** After Verify passed, I removed read permission from
  the completed build record and checked that reading it failed. Three ticks
  produced one question naming the record and no Review run. Restoring access
  and answering allowed Review on Codex for a Claude Code build.
- **r2 confirmed fixed.** After Review finished, I removed only the builder's
  `runtime`. The next tick refused the verdict and wrote no Review receipt.
  Restoring that field allowed the verdict to count and queued Ship.
- **r5 and r6 confirmed fixed.** I repeated the Review setup with two failed
  Claude Code starts and a successful Codex Build on the third claim. Verify
  ran on Claude Code. I then removed the third record, restored it and tried
  an empty runtime instead. Both ticks requested a human answer and neither
  started Review. With the record restored, Review ran on Claude Code.
  Repeating each fault before counting its pass produced the human route and
  no Review receipt. Restoring the original record allowed Ship to queue.
  In the transcript, `missing=false` means the file exists with an empty runtime.
- The four `judges_wait_while_the_record_of_the_build_*` cycles also exercise
  a queued judge and blank or unsupported identities on Review's own record.
  `a_build_whose_record_is_missing_is_noticed` covers the queue archive and
  failed starts. Simultaneous loss of the run and its queue item remains a
  [documented limit](../../DESIGN.md#known-limits).

## Acceptance criteria

The [Cargo transcript](evidence/verify-q-0243-cargo.log) records the named
results. The cycle tests drive the built CLI with disposable Git repositories,
private tmux servers, and stand-in harness executables. The [browser transcript](evidence/verify-q-0243-browser.log)
records both the browser fixtures and the independent loopback-hub probe.

| Criterion | Verdict | Proof |
| --- | --- | --- |
| AC1 | Pass | `fallback_after_two_failed_starts` checks main after one failed start and actual fallback argv with the chosen model and effort after two. The independent CLI probe also observed the change on attempt three. |
| AC2 | Pass | `fallback_after_a_run_was_taken_back` checks the retry on the same item and the replacement item after a pushed running claim. Both use the fallback with the take-back reason. |
| AC3 | Pass | `the_harness_changes_when_it_cannot_run_the_work` checks one failure, two failures, take-back in each direction, and a formerly selected harness absent from the current pair. The CLI probe observed Claude Code twice, Codex twice, then Claude Code twice. |
| AC4 | Pass under answer 1 | `fallback_and_main_both_failing_reach_a_person` asserts one hold after six ticketed failures, four Claude Code and two Codex. It also asserts the shared attempt cap after three take-backs across both harnesses. The independent non-ticket probe sampled the growing delay across both harnesses, saw an empty human queue after six failures, and observed a seventh launch as required by the answer. |
| AC5 | Pass | `other_work_starts_on_the_main` starts on main after completion on fallback, failure, unblock, handoff, a phase change, and a new answer. `work_goes_on_over_items_and_work_without_a_phase_within_one` covers item boundaries. The whole-cycle test exercises the red-gate rebuild after a completed build, and `fallback_judge_is_not_used_again_after_rework_on_the_main` exercises findings and rework. |
| AC6 | Pass | `fallback_build_is_judged_on_the_other_harness_up_to_ship` checks first-try alternate Verify and Review after a fallback build and a queued Ship. The rework cycle checks the judge returning to main after the builder returns to main. |
| AC7 | Pass | `fallback_judge_that_built_the_code_is_never_started` retries the allowed harness six times and names the barred builder in the hold. `a_judge_gets_the_harness_that_did_not_build` checks both harness directions. |
| AC8 | Pass | `judge_without_a_harness_is_asked_about_before_it_starts` checks persistent and per-run judges, zero starts, renotification after an unchanged answer, and a successful start after repair and answer. The hand-filed and rework cases exercise the dispatcher hold and hand-claim refusal. |
| AC9 | Pass | `a_run_records_what_its_session_is_started_with`, `a_run_command_names_its_run_and_uses_what_is_on_its_record`, and the failed-start cycle check recorded values, actual arguments, omitted defaults, and the event. The live CLI probe changed settings during startup and confirmed the ready run kept its original Codex model and effort. |
| AC10 | Pass for ticket runs, known limit v2 | Chrome rendered harness, model, effort, the fallback reason, and older records. It showed the live ticket run's configuration on the agent list and the terminal run's configuration on the detail page. Against the real probe hub, the detail page showed the open non-ticket Codex run while the list showed the configured main harness and idle state. |
| AC11 | Pass | The failed-start cycle checks the actual launch prompt. `the_startup_file_of_a_per_run_seat_names_no_harness` and `a_change_takes_the_harness_out_of_a_running_projects_startup_file` check new and refreshed startup files. |
| AC12 | Pass through settings actions, known limit r3 | `odd_settings_are_refused`, `a_fallback_is_checked_in_the_team_spec`, and `a_setting_replaces_the_role_and_the_project_wins` check validation, optional values, the per-run restriction, and replacement of the spec settings. The live CLI probe saved an alternate model and effort for the next run. |
| AC13 | Pass | Chrome exercised the fallback control, Other…, main-harness changes, model clearing, the lead row, the locked settings view, and the exact save payload. |
| AC14 | Pass | `a_change_may_not_take_the_last_judge_from_built_work` checks the last eligible harness. `a_ticket_nobody_could_judge_blocks_no_change` checks that an existing hold allows unrelated changes and repairs. |
| AC15 | Pass | The reservation tests check legacy retry values on main and fallback-only values on the alternate. Chrome checked that editing another field preserves legacy values, adding a fallback removes them, and switching harness clears the old retry model. |
| AC16 | Pass | The named tests cover the specified launch, judge, and settings cases. Chrome exercised both dashboard criteria after the T-17 merge. The [design transcript](evidence/verify-q-0243-checks.log) locates the selection, records, admission, settings, dashboard, and known-limit documentation. The [lint transcript](evidence/verify-q-0243-checks.log) and Cargo transcript show successful exits. |

The suite also exercised refusal of a same-harness verdict, capacity and
reservation, failed starts that use no attempt, and legacy run records. The
starter spec preview validated and the bundled spec and skill trees match
`origin/main`.

## Findings

- **v1, minor. Work without a ticket continues after six failed starts.**
  Answer 1 scopes the cap to ticket work and keeps existing behavior for
  non-ticket work. The independent probe reproduced that boundary. The
  [Known limits](../../DESIGN.md#known-limits) describe continued retries and
  backoff.
- **v2, minor. The agents list displays the main harness and idle state for an
  active non-ticket fallback run.** The live browser probe reproduced it while
  the detail page showed the actual fallback. Answer 1 calls for documenting
  this limit, and Known limits describes both views.

- **r3, minor.** Hand-edited settings bypass model checks. Answer 2 accepts
  documentation for this case. AC12 covers the settings action and team spec.
- **r4, minor.** The update test has no separate deadline while waiting for
  readiness. Answer 2 accepts documentation here as well. Both entries are
  visible in the [design excerpt](evidence/verify-q-0243-checks.log).

## Checks and limits

The logs above include the exact commands. Chrome used dashboard fixtures
for ticket runs and a disposable loopback hub for the independent non-ticket
probe. The latter advanced timestamps to check backoff. No live provider
credit conditions or interactive provider dialogs were tested.

`cargo test --locked` passed 307 tests (157 library, 12 CLI, 120 cycle,
18 machines), with zero failures or ignored tests. Formatting, Clippy and
the starter preview passed. Both supplemental history probes passed separately.
