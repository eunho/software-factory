# T-18 verification

**Pass to Review.** Run `q-0299-r1` checked `19cbef930bae050e8d05bca0c6999a199c70bc8c` against `56b1e2b` under [answer 6](answers.md). Five accepted minor findings remain open.

| Scope | Verdict | Evidence |
| --- | --- | --- |
| AC16 documentation | Pass | [Commands and output](evidence/verify-q-0299.log) show the six new lines under [Known limits](../../DESIGN.md#known-limits) and the prior Review observations. |
| AC1–15, S1–8 and remaining AC16 checks | Prior verdicts retained under answer 6 | The same log confirms no product or test changes since verified Build `cb88615`. The packet reports a green gate at `19cbef9`. |

**r14 remains open, minor by answer 6.** The entry at `docs/DESIGN.md:2141–2146` matches the [previous Review](review.md) at `56b1e2b`. A failed queue save can leave an open Build record naming the wrong harness. Before recovery, manual claims can let the actual builder's harness judge its work and receive credit. Successful orphan recovery invalidates that verdict. The dispatcher calls the watchdog before dispatch. This documents the exception to AC6–8 and S3. No fix was requested or demonstrated.

Only ticket records changed alongside that entry. The status retains the earlier findings and changes r14 to minor. No new findings. I did not repeat the runtime probes, browser checks or Cargo suite under the explicit scope restriction.

## Retained evidence from q-0287-r1

The following results apply to `cb88615` under answers 1–5, subject to the r14 exception above.

## Review repairs

Answer 5 classifies r11 and r12 as minor. Their fixes were on the pushed
candidate. I checked the fixes with four [supplemental CLI cycles](evidence/verify-q-0287-history.log).
The [probe](evidence/verify-q-0287.sh) compiles a temporary copy of the
cycle fixture and adds verdict checks. Cases 0–3 cover recovery, withdrawal
before recovery, forced shutdown, and a failed reservation event write.

- **r10, r11 and r12 confirmed fixed.** In all four cases the failed rework
  ended as `launch-failed`. Only one Build attempt counted. Both judges ran
  the Claude Code stand-in and identified Codex run `q-0004-r3` as builder.
  For each pass I changed the disposable judge record to Codex and checked
  that the router refused the verdict. After restoration both receipts existed
  and Ship queued. The shutdown fixture runs `down --force` and restores the
  instance file to simulate restart.
- **r13 confirmed fixed.** In `a_sixth_failed_start_reaches_a_person_after_its_record_was_lost`
  the sixth release could not update its run file. After writes resumed,
  recovery recorded four Claude Code failures and two Codex failures in one
  question. No seventh run appeared even with Codex available again.

- **r7 confirmed fixed (AC6–8, S3).** After two failed Claude Code starts,
  Codex completed Build on claim three. I changed only that third record's
  outcome to `launch-failed` while the queue still showed completion. The
  router requested an answer naming the contradiction. No Review started.
  After restoring the record, Claude Code ran Review. Repeating the mismatch
  before counting its pass produced the same hold and no Review receipt.
  Restoring the record allowed Ship to queue. The Cargo tests also exercise
  the orphan record, archive, misleading completion note and queued judge.
- **r8 confirmed fixed (AC6).** I replaced both released launch records with
  malformed JSON before Verify. Verify ran on Claude Code and the final Review
  pass counted with both files still damaged.
- **r9 confirmed fixed (AC10).** In [Chrome](evidence/verify-q-0287-browser.log),
  the terminal's Codex fallback, T-3 title and link to `#/work/shop/T-3`
  stayed together with T-4 listed either first or last.
- **r1, r2, r5 and r6 remain fixed.** An unreadable completed build caused
  one question across three ticks and no Review. Omitting its harness prevented
  a receipt. In the fallback cycle, deleting the third record or blanking its
  harness held both launch and verdict. Both cycles recovered after repair.

Simultaneous loss of queue evidence and a missing or stale record remains a
[documented limit](../../DESIGN.md#known-limits). I did not force a concurrent
release between the two queue reads.

## Acceptance criteria

The [Cargo transcript](evidence/verify-q-0287-cargo.log) records the named
results. The cycle tests drive the built CLI with disposable Git repositories,
private tmux servers, and stand-in harness executables. The [browser transcript](evidence/verify-q-0287-browser.log)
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
| AC16 | Pass | The named tests cover the specified launch, judge, and settings cases. Chrome exercised both dashboard criteria after the T-17 merge. The [design transcript](evidence/verify-q-0287-cargo.log) locates the selection, records, admission, settings, dashboard, and known-limit documentation. The [lint transcript](evidence/verify-q-0287-cargo.log) and Cargo transcript show successful exits. |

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
  readiness. Answer 2 accepts documentation here as well. See [Known limits](../../DESIGN.md#known-limits).

## Checks and limits

The logs above include the exact commands. Chrome used dashboard fixtures
for ticket runs and a disposable loopback hub for the independent non-ticket
probe. The latter advanced timestamps to check backoff. No live provider
credit conditions or interactive provider dialogs were tested.

`cargo test --locked` passed 317 tests (160 library, 12 CLI, 127 cycle,
18 machines). Formatting, Clippy and starter validation passed. All six
supplemental cycles passed, including the two [history checks](evidence/verify-q-0253-history.sh)
for r1, r2 and r5–r8.
