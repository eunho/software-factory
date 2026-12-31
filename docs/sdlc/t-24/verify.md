# T-24 independent verification

**Pass. Route to Review.** All 398 tests passed with zero failures or ignored tests. Formatting and Clippy passed. No open findings.

Run `q-0324-r1` on Codex checked Claude's build at `c6a355ded6ccc287e70cdaf2bca2711d1b24f8e4` against `8ab47d1` under [answers 1 and 2](answers.md).

## Proofs

The [suite log](evidence/verify-suite.txt) records formatting, Clippy and the locked tests. Test names below refer to that log. Additional logs start with their reproduction commands. Run them from the repository root. The drivers use temporary copies of the pinned source and leave the ticket's product code unchanged.

| Check | Verdict | Observation and evidence |
| --- | --- | --- |
| AC1 | Pass | [Default poll](evidence/verify-live.txt) retired both sessions in under 17 seconds. The five-hour and weekly cycle tests check requeue and no retries. |
| AC2 | Pass | Both Claude durations in `limits_of_*` and both Codex durations in `a_codex_stop_has_the_time_and_kind_of_its_full_window`. |
| AC3 | Pass | `limits_wrap_up_*` and `a_turn_that_ends_*` distinguish a completed item, release and an unfinished item. |
| AC4 | Pass | `limits_codex_*` covers the later reset, missing windows and rejecting later runs. The Codex lead test includes work begun during its session. [Real file lookup](evidence/verify-lookup.txt) |
| AC5 | Pass | `the_wait_for_an_unknown_time_*`, reset validity, overlapping stops and `limits_unknown_*` cover 5 through 120 minutes, same-second retries and recovery. |
| AC6 | Pass | Quoted records, forks, resumed and already handled sessions in `limits_that_are_only_quoted_*` and the limits reader tests. |
| AC7 | Pass | Both `what_is_no_*usage_limit_is_no_stop` tests reject unsupported limits and other errors. |
| AC8 | Pass | `limits_of_*` preserves another project's busy session and holds new work. |
| AC9 | Pass | [Live replacement](evidence/verify-live.txt), `limits_noticed_after_*` and `limits_tries_*` cover the reset, late detection and pushed work. |
| AC10 | Pass | `limits_tries_*` runs three stops against a cap of two and compares actual take-backs. `limits_of_*` checks the retry model. |
| AC11 | Pass | `limits_lead_*` checks start, retained session, single notification, changed settings, repeated stops and Codex history. |
| AC12 | Pass | `limits_fallback_runs_*` and `limits_fallback_takes_*` check selection, reason and return to main. |
| AC13 | Pass | `limits_fallback_waits_*` holds a judge when only the builder is available and holds work without fallback. |
| AC14 | Pass | The same reservation test refuses a build that would leave no eligible reviewer. |
| AC15 | Pass | `limits_fallback_takes_*` keeps work queued across ticks without escalation. [Live restart](evidence/verify-live.txt) |
| AC16 | Pass | [Chrome](evidence/verify-live.txt) showed both pauses, the known reset and the unknown time with its next try. |
| AC17 | Pass | The same walkthrough showed matching waits on Home and the ticket, and the usage-limit outcome on Runs. `limits_page_*` checks zero attempts. |
| AC18 | Pass | Locked Home withheld the button. The unlocked click started a new Codex session. `limits_page_*` checks 403, agent refusal, old and new stops. |
| AC19 | Pass | Restart retained both pauses. [Update fixture](evidence/verify-update.txt) preserved the entire record including an ended pause and 20-minute delay. `limits_go_on_after_*` checks damaged state. |
| AC20 | Pass | Stand-ins, live browser, [suite](evidence/verify-suite.txt) and [DESIGN and merge checks](evidence/verify-merge.txt). |
| S1 | Pass | `limits_that_cannot_be_read_*` and watchdog take-back tests. |
| S2 | Pass | Existing fallback and judge tests with neither harness paused. |
| S3 | Pass | Builder selection, `limits_never_hide_what_the_stopped_run_pushed` and `reserving_a_retry_reads_nothing` check authorship, scope and answers. |
| S4 | Pass | Agent, YOLO, isolation and checkout tests plus the private tmux launches. |
| S5 | Pass | The stand-ins only wrote local records. The live retry launched queued work. The reader and dispatch diff adds no provider call. |
| S6 | Pass | [Lookup](evidence/verify-lookup.txt) loaded existing state and runs. Existing team, settings and specs tests cover configuration. |
| S7 | Pass | Live events and browser excluded the session marker. The pause, ticket and run checks also assert redaction. |
| S8 | Pass | [Project hold after harness resume](evidence/verify-update.txt) |
| S9 | Pass | [Empty skills and specs diff](evidence/verify-merge.txt) |

## Prior findings and limits of the proof

- **r1** stays closed. [The lookup driver](evidence/lookup.sh) forced discovery from the launch prompt for each completed Codex per-run record. All 134 matched distinct sessions. The reader found 30 stops, 22 with reset times. Only copied factory records received session IDs. The original session files were read only.
- **r2, r3, v1, v2, v3** stay closed on the repeated lead delay, changed harness, same-second delay, lead window and S3 regressions listed above.
- **v4** stays closed. [Merge reconstruction](evidence/verify-merge.txt) shows how 110243d resolved the five conflicts. Both parents' test names remain, including the T-20 card tests and T-24 limit tests. The base is an ancestor and only ticket artifacts changed after the merge.
- [Live driver](evidence/live.sh) used real tmux, the default polling interval, a private hub and [headless Chrome](evidence/browser.js). The new Claude run started 14 seconds after the recorded reset. The [update driver](evidence/persistence.sh) used the repository's substitute build command and isolated install. No installed factory was upgraded and no live provider limit was triggered.
