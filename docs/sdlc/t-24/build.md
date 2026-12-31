# T-24 Build

## Takeover

Run q-0312-r1 took over from q-0307-r1 at a1d2913. The pushed branch already
contained the base f47765e and all seven slices. There were no open findings,
answers or earlier build report. This run checked the pushed changes against
the spec, corrected the Codex lookup and repeated the final checks.

## Pushed work and proof

The tests below run as part of the locked suite. The cycle tests use private
homes, tmux and stand-ins writing invented session records.

| Commit | Change | Evidence |
| --- | --- | --- |
| 4f4ca78 | Match Claude Code refusals, persist a shared pause, release the item and retire its session before replacement | Five-hour and weekly cycle tests, late reset, quoted records, unreadable files and damaged pause state |
| 3f49154 | Match Codex launch prompts and structured stops, select the later full window | Codex reader tests and cycle tests for full windows and missing windows |
| 1986e98 | Recognise completed wrap-up turns and grow unknown waits from 5 to 120 minutes | Wrap-up, release, delay cap, concurrent stops and recovery tests |
| 67a2223 | Exclude limit outcomes from attempts and retry selection while retaining run history | Three stops with a cap of two, pushed running counts, packet correction and two real take-backs |
| 53ebc5b | Select an eligible fallback or wait | Fallback and judge tests, including both harnesses paused |
| 24f96ca, a1d2913 | Keep the on-demand session and notify it once after the pause | Lead cycle tests and handled-stop reader test |
| b732842 | Show pauses and waiting work and let a person resume a harness | Board, ticket, page key, agent refusal and resume cycle checks |
| 14fa718 | Exclude runs starting later than the stopped run from the Codex lookup and pass the session as one argument to remove a lint suppression | Regression and targeted results below |

## AC4 correction

The lookup excluded the current run but accepted newer runs. Before the fix,
`cargo test --locked --test cycle limits_codex_does_not_borrow` failed with
`known: true` and a five-hour window from a later run. After the fix,
`cargo test --locked --test cycle limits_codex` passed all three tests.
Run start times have second precision, so runs starting in the same recorded
second can supply windows to each other. DESIGN documents this boundary.

## Verification scope

Build used stand-ins. Independent Verify owns the live poll timing, hub
restart and browser walkthrough. No provider request was made to check usage.
The original ticket quotation retains its trailing spaces.

## Final Build checks at 14fa718

- `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings` exited 0.
- `cargo test --locked` exited 0 with 348 passed (174 library, 12 CLI, 144 cycle, 18 machine), 0 failed, 0 ignored.

Build passes. The factory gate and independent Verify remain due.

# Rework after review (run q-0316-r1, on Claude Code)

All code changes are in 5305ba1. Each check was red before its fix, unless noted.

| Finding | Cause | Fix | Check |
| --- | --- | --- | --- |
| r1 | `read_head` ended at the first `response_item` that was no message, which Codex writes before any prompt | Only a record of the agent's own ends the search; other `user`, `developer`, and `system` records are passed over, and prompts come only from messages | Both stand-ins write `additional_tools`. Without the fix 4 older cycle tests and `a_codex_session_is_found_by_the_prompt_it_began_with` failed |
| r2 | The lead's try counted from the start of its session | `told_at` in the pause record: its try starts when it is told to go on | `limits_lead_waits_longer_each_time_in_one_session` (5, 10, 20 minutes) |
| r3 | The pause was asked about before changed settings were taken over | `start_seat` takes them over first, then asks. A seat with an open session is asked about as before | `limits_lead_follows_the_harness_it_starts_on_next`, both directions |
| v1 | Whole seconds of a run's start were compared with a finer end of the pause | Compared in whole seconds | `the_wait_for_an_unknown_time_doubles_up_to_two_hours` |
| v2 | Only runs older than the lead's session were looked at | For an on-demand seat, runs that began up to its stop count. For runs nothing changes | `limits_lead_on_codex_learns_the_time_from_a_run_begun_after_it` |
| v3 | Missing test; the code was right | No code change | `limits_never_hide_what_the_stopped_run_pushed` and a case in `reserving_a_retry_reads_nothing`. Both fail when the code is changed to leave such runs out |

The empty `///` line in `src/sdlc.rs` is gone. `docs/DESIGN.md` is updated.

On real files, read only: all 131 past Codex runs of this factory are found, with
29 stops, 21 of them with a reset time (`evidence/build-3-codex-lookup.txt`).
Verify should repeat this, as review asked. A live limit was not tried.

## Final checks at 5305ba1

- `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`: exit 0.
- `cargo test --locked`, its test binaries run side by side: 174 library, 12 CLI,
  148 cycle, 18 machine = 352 passed, 0 failed, 0 ignored.

# Merge of main (run q-0322-r1, on Claude Code)

Finding v4 is fixed: merge commit 110243d brings in `origin/main` at 8ab47d1 (T-20).
Answers 1 and 2 limit this run to the merge, so nothing else changed.

Conflicts, each with both sides kept:

- `src/runner.rs`, `src/watchdog.rs`: neighbouring imports.
- `src/sdlc.rs`: T-20's question functions and T-24's comment on `route_status`
  stood in the same place.
- `docs/DESIGN.md`: the API table has `waits_for` of T-24 and `/api/questions` of T-20.
- `tests/cycle.rs`: the two groups of new tests follow each other. Both had a constant
  `LEAD`, which git did not report. T-24's is now `LEAD_SEAT`.

Read where the tickets meet, without a change:

- Nothing is typed to a lead whose harness is paused, so the question's record does
  not say that the lead was told.
- The number of tries on a card leaves out runs that a usage limit stopped, because
  the router takes them off before it names the reason.
- If the lead stops at a limit within 10 minutes after it was told of a question, the
  card says until then that it is still looking. That fits T-20's rule and its known
  limit, and a person can answer meanwhile.

## Checks at 110243d

In `evidence/build-4-merge.txt`. Only this ticket's artifacts changed after it.

- Formatting and Clippy: exit 0.
- `cargo test --locked`: 177 library, 12 CLI, 191 cycle, 18 machine = 398 passed,
  0 failed, 0 ignored. No test of either side is missing.
- `specs preview sdlc-factory` and the page checks of T-18 and T-20 pass.

Not done here: T-24's own page walkthrough, and the match of real Codex session files
to their runs after the merge. Answer 1 gives the latter to Verify. `factory gate` was
not run by hand; the factory runs it on the pushed head.
