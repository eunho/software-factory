# T-35 Build

Run q-0377-r1, on Claude Code. All six slices of the plan are done.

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
