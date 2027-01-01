# T-35 Build

Run q-0377-r1, on Claude Code, built all six slices of the plan. Run q-0381-r1,
also on Claude Code, fixed the findings of the first verification. Run
q-0390-r1, on Claude Code too, fixed those of the review.

## Answer 1 · Build takeover q-0399-r1 (Codex)

I restarted the interrupted merge from the pushed ticket head. Commit
f85ac86 merges origin/main at ed8d6ac. The only conflict was the API
table in docs/DESIGN.md. It now documents both waits_after on work and
stand_ins on ticket details. The code and tests merged automatically.

The first regression run on that merge failed all eight cases as expected.
`cargo test --locked --test cycle -- errors_intake_handoff errors_tries_are_used_up errors_asks_about`
showed both destinations still open on both harnesses, two briefs with
only the cap reason, and four cards advising an answer. With the fixes
and the two ticketless cases (`errors_asks_when_both`), all ten passed.
The cycle tests use harness stand-ins.

- **r6.** Intake bypassed routed triage checks. A factory release after
  a session error now makes that retry subject to admission and withdrawal.
  The handoff tests also exercise a retry before the ticket moves on and
  check that the old item stays done after the wait expires. A queue test
  checks both claim paths while another phase owns the ticket. The first
  guard also blocked unrelated work sharing an external reference. Three
  runs tests caught it. The guard now applies to factory tickets only.
- **r7.** The attempt-cap route adds the card's error sentence to the brief
  alongside the cap and fallback details. The tests compare the full card
  reason with the packet and check the two-try cap.
- **r8.** Corrective advice on external and ticketless work directs the
  person to hand the item back. Tests check the advice and exercise the
  handoff and restart.

Commit 8e0ceb5 addressed the three findings. Its full cycle run passed
278 of 279 tests. The new guard kept a manually filed, ineligible Review
item queued instead of escalating it. In ad4e0fa the reservation checks
eligibility before deferring to the active phase. The existing escalation
test passed. The new lock test now uses an eligible reviewer to isolate
custody, and proves reservation succeeds once Build finishes.

On ad4e0fa, `cargo fmt --check`,
`cargo clippy --all-targets --locked -- -D warnings` and
`cargo run -- specs preview sdlc-factory` exited 0. The preview listed
the bundled team. `cargo test --locked` passed 526 tests (217 library,
12 CLI, 279 cycle, 18 machines), zero failed or ignored. This includes
the reporter reply and both triage handoff cases. The factory runs its
own gate before Verify.

## Findings of the review fixed (7c42cf4)

The new command-line tests ran against the code before the fix too: all of them
failed there, for both harnesses.

- **r1, an issue elsewhere never reached a person.** `tickets::is_external` says
  that the factory has no record of a ticket. Only a missing record counts, so one
  that cannot be read is still an error. `runner::ask_about_errors` then sends the
  item itself to the person, as for work without a ticket. A ticket of the factory
  is held as before. Once an error ended a run of such an issue's phase, its
  item's own runs count (`runs::phase_of`), so that handing it back starts it
  anew. Without an error, nothing changes. The page offered an answer field that
  could only fail, and now shows the command for the item. Checks:
  `errors_asks_about_an_issue_elsewhere` (`GH-42`) and
  `errors_asks_about_a_phase_of_an_issue_elsewhere` (`42` with a phase): one
  question, the handback, three more tries, one question again.
- **r2, a reused packet named the wrong attempt.** `sdlc::refresh_attempts` writes
  those lines anew just before a run starts, by the dispatcher or by a claim. It
  says no more than before about why. Check:
  `errors_packet_and_page_count_the_same_tries`.
- **r3, the page counted tries from before an answer.** `dashboard::place` counts
  only runs that saw the latest answer, as the factory does. Same check.
- **r4, addressing an item again ended its wait.** `queue::handoff_item` alone now
  decides what a handback is: from the person to a seat, after an error. It notes
  the claims until then in `settled_claims`, and `runs::row_of` reads that instead
  of the history. Check: `errors_wait_also_when_the_item_is_addressed_again`.
- **r5, a finished run was reported as failed.** `watchdog::give_back` reports an
  item only when it was given back. The same held for usage limits. Check:
  `watchdog::tests::a_run_that_finished_meanwhile_is_not_reported`, which
  completes the item between the look and the release.

One existing unit test changed:
`errors_are_forgotten_when_a_person_hands_work_without_a_ticket_back` used T-1
without a record of it. It now has one for the ticket's case, with the same
assertion, and checks the case without one as well.

At 7c42cf4, after which only files of this ticket's folder changed:
`cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, and
`node --check src/web/app.js` exited 0. The test binaries of `cargo test --locked`,
run side by side, exited 0 with 508 passed (206 library, 12 CLI, 272 cycle, 18
machine), 0 failed, 0 ignored. `evidence/page.py` in Chrome passed its nine checks
(`evidence/page.txt`); `question-elsewhere` is new.

Follow-up, older than this ticket: when the sessions of an item for an issue
elsewhere fail to start six times in a row, `hold_if_unstartable` has the same
fault as r1. No error end is involved, so it is left as it is.

## Findings fixed (c67bc11)

Both are about work without a ticket that a person hands back after errors. Each
new check failed before the fix, for both harnesses.

- **v1, spent tries stayed.** Only the row of runs started anew, while
  `item.retries` kept its number. `queue::handoff_item` now sets it to 0 when
  work without a ticket phase goes from the person to a seat and an error ended
  one of its runs. So the work has all its tries, and starts on the ordinary
  model and effort. A ticket's phase, and work that was only silent, keep their
  count as before. Check: `errors_asks_when_another_error_used_up_the_tries`
  goes through three more tries after the handback, the first without
  `retry_model`, and then a person is asked with the same words.
- **v2, the first run was missing from the wait.** Times are in whole seconds,
  and a start in the second of the handback counted as older. `runs::row_of` now
  compares claim numbers, which the item's history gives exactly. Check:
  `errors_asks_when_both_harnesses_are_out` gives the two older runs and the new
  one the very second of the handback. The new one waits, and the older ones do
  not count.
- **Found beside them.** An item that the person had blocked before handing it
  back did not start anew, since its history then says `blocked` and not
  `queued`. It does now. Check:
  `errors_are_forgotten_when_a_person_hands_work_without_a_ticket_back`, which
  also covers what keeps its count.

`docs/DESIGN.md` says both, under "Error ends" and at `handoff`.

At c67bc11, after which only files of this ticket's folder changed:
`cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings`
exited 0. The test binaries of `cargo test --locked`, run side by side, exited 0
with 499 passed (205 library, 12 CLI, 264 cycle, 18 machine), 0 failed, 0 ignored.
The sections below are from the first build.

## Commits

| Commit | Slices | Change |
| --- | --- | --- |
| 49259a8 | 1 | A run whose session ended with an error ends as `session-error`, with kind, code, and HTTP status on its record |
| fe04676 | 2 | An error that the ticket did not cause uses no try |
| be620c7 | 3, 4, 5, and most of 6 | The next run waits, or the other harness takes over; a person is asked with a reason that helps; the page shows both; the contract |
| the commit of this report | 6 | The browser check and its pictures |

Slices 3 to 5 are one commit and not three, as the plan had it. They were
written together, and slice 3 alone would leave a queued item that nobody is
asked about. To go back, revert that commit as a whole; slices 1 and 2 stand
without it, but then the limit of 12 error ends is missing.

## Where to look

- `runs::choose` decides from the run records, without reading a file. The table
  in `errors_choose_the_harness_of_the_next_run` goes through each kind.
- `runs::next_step` is the one place that the dispatcher, the reservation, and
  the page ask.
- `runner::ask_about_errors` holds a ticket, or sends work without a ticket to
  the person (`queue::ask_instead`).
- `questions::about_errors` makes the sentence when it is read, and checks every
  name and code again.

## Proof

| Criteria | Check |
| --- | --- |
| Kinds, the 20 seconds, no message kept | `--lib errors::`, `--lib limits::`, `--test cycle errors_` |
| Waits, the other harness, never the builder's, restarts | `--lib runs::tests::errors_`, `--test cycle errors_` |
| A person is asked once | `--test cycle errors_asks`, each with two more rounds where the seat is free |
| The words of AC6 | `--lib questions::tests::errors_are_told_with_what_helps` |
| The page | `--test cycle errors_page`; `evidence/page.py` in Chrome, result in `evidence/page.txt`, pictures beside it |

At be620c7, after which only files of this ticket's folder changed:

- `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings`
  exited 0.
- The test binaries of `cargo test --locked`, run side by side, exited 0 with 498
  passed (204 library, 12 CLI, 264 cycle, 18 machine), 0 failed, 0 ignored.

The tests use stand-ins with invented records. No real program was started and no
provider was asked. The pictures show made-up records on a factory of their own.

The cases "no fallback", "the other one is paused", and "the other one built the
code" after a sign-out are in the unit table. With a real dispatcher, the tests
go through: both harnesses out, a build that only one harness could do, a second
refusal of a judge, used-up tries, a lost run after an error, and the 12th error
on a full seat.

## Places that name an outcome

`grep -rn "usage-limit\|launch-failed" src`, without tests and the places in the
table "How an error end counts":

- `proof.rs` (`run_series`, `misreported`), `sdlc.rs` (answers delivered,
  `launched`), and `runs.rs` (`did_not_start`) leave out only runs that never
  started. A run that ended with an error did start and may have pushed work, so
  it is checked there like a run that was taken back. Left as they are.
- `runner.rs` counts failed starts in a row. An error end is none and breaks the
  row.
- `runs.rs` (`fallback_reason`) compared two equal outcomes. It now asks for
  `launch-failed` by name, so two error ends do not pass as failed starts.

`skills/` and `specs/` are unchanged.

## Known limits

They are in `docs/DESIGN.md`, "Known limits", under "Error ends".
