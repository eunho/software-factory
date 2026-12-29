# Build: T-18

All eight slices of the plan are built. Each was checked and pushed on its own.

| Slice | Commit | Criteria |
| --- | --- | --- |
| 1 A run starts on what its record says | d7b009a | AC9, AC11, S1 |
| 2 A role can hold a fallback | df1dc75 | AC12, AC15 |
| 3 Work goes on when the main cannot run it | 789c2f6 | AC1, AC2, AC3, AC5 |
| 4 A person learns what was tried | fd65c4a | AC4 |
| 5 A judge never starts on the builder's harness | 30146d1 | AC6, AC7, AC8, S3 |
| 6 Settings can be repaired one judge at a time | 1c36530 | AC14 |
| 7 The page offers the fallback and shows it | 2a3be53, and the table width in the last commit | AC10, AC13, AC15 |
| 8 The design document | last commit | AC16 |

## Where to look

- `src/runs.rs`: `setup` chooses harness, model, and effort under the queue
  lock; `begin` records it; the launch in `src/runner.rs` uses the record.
  `builder` and `no_judge` hold the rule for judges.
- `src/proof.rs`, `src/sdlc.rs`: the route `no-judge` and its hold.
- `src/team.rs`: checks of a setting, and `judged_by_its_author`.
- `src/web/app.js`: `settings`, the run list, `inUse`.
- `docs/DESIGN.md`: section "Fallback", and the places that refer to it.

## Commands run on the final code

| Command | Result |
| --- | --- |
| `cargo fmt --check` | clean |
| `cargo clippy --all-targets --locked -- -D warnings` | clean |
| every test binary of `cargo test --locked` | 143 unit, 116 `cycle`, 12 `cli_flow`, 15 `machines`: all passed |
| `node docs/sdlc/t-18/evidence/page.mjs src/web` | every line `ok` |
| `cargo run -- specs preview sdlc-factory` | works; the starter team is unchanged |

The test binaries ran side by side, `cycle` in two halves that together are all
its tests. `cargo test --locked` as one command was not run here; the factory
gate runs it.

## Found and fixed while building

- The settings table grew wider than a window of 1280, which hid "At once" and
  "Reset" behind a scroll bar. The columns are narrower now, and the page check
  measures it.
- The reason a person gets first depended on the settings, so a change of them
  could have asked again. It now depends on the run records only
  (`fallback_set`).

## Open points for verify

- `per_run_sessions_survive_races_retries_and_shutdown` failed once, in the
  first check of slice 1. The cause is not known: the log was not kept. It then
  passed alone, three times on the branch and three times on the base, and in
  the final full run. Slice 1 was pushed before that failure was noticed; the
  later checks stop on any failure.
- The page check uses made-up data. No real hub was driven in a browser.
- Real harnesses without credit were not tried (a non-goal). The tests use
  stand-ins.
- The agent list shows a run through its ticket. A run without a ticket shows on
  the agent's own page only (a known limit in `docs/DESIGN.md`).

## Changed tests

`only_the_assigned_judge_can_pass_a_ticket`: the claim of a judge on the
builder's harness is now refused. The assertion that such a verdict does not
count is kept; the test changes the run record after the claim to reach it.

## Second run: the factory gate was red (test) at 013c53a

`the_factory_updates_itself_and_goes_back_when_it_must` failed. The other 115
`cycle` tests passed.

- **Cause.** The update file the failed test left says "the new version does not
  work: its hub does not start", and the update ended 25 seconds after it could
  begin. Before a new version is put in place, its hub had 20 seconds to answer
  on an empty home, where it first installs the bundled skills. That start took
  4 to 9 seconds when measured on this machine, on this branch and on an older
  build of the base alike, so the limit is short when it is busy. The code is
  from the base; this ticket had not changed it.
- **Fix** (6802037). `try_out` in `src/update.rs` uses `HEALTH_LIMIT`, two minutes,
  as the start of the real hub does. A hub that ends is still refused at once.
  `docs/DESIGN.md` names the limit.
- **Changed test.** It waited a minute for the stage `waiting`. It now waits
  until the update gets there or ends, and then shows the error. What it asserts
  is the same.
- **Proof.** In two copies outside the repository, the new version's trial hub
  started 25 seconds late. With the old limit the test fails with the error of
  the gate; with the new one it passes.

Commands run on 6802037:

| Command | Result |
| --- | --- |
| `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` | clean (run just before the commit, same code) |
| test binaries of `cargo test --locked` | 143 unit, 116 `cycle` (two halves side by side), 12 `cli_flow`, 15 `machines`: all passed |
| `node docs/sdlc/t-18/evidence/page.mjs src/web` | exit 0 |

`cargo test --locked` as one command was again left to the factory gate.

## Third run: the factory gate was red (test) at 5d83cfb

`machine_actions_add_check_and_remove_under_the_page_key` failed: reading an
answer of the hub ended with "Connection reset by peer". The 116 `cycle` tests
and the other 14 `machines` tests passed.

- **Defect found.** The hub took a pause of 3 seconds for the end of a request,
  though its limits are 5 seconds for a head and 10 for a body. It then answered
  400 and closed with the rest unread, which resets the connection and throws
  the answer away. The same happened to every body over 256 KB: the "too long"
  answer was lost. The code is from the base; this ticket had not changed it.
- **Fix** (ee39b81), in `src/hub.rs`. `read_more` reads until the limit, not
  until the first pause. `finish` sends the answer, ends its side, and drops what
  still comes for at most 2 seconds before it closes. `docs/DESIGN.md` says so.
- **Proof.** Two new unit tests in `src/hub.rs`:
  `a_request_that_pauses_is_still_answered` and
  `an_answer_arrives_when_the_rest_of_the_request_was_not_read`. Both failed
  before the fix and pass after it. Against a real hub, a client that paused 3.5
  seconds, and one with a body over the limit, got the error of the gate or a
  broken pipe before the fix, and the right answer after it.
- **Not proven.** That a pause caused the red gate. The log does not say which
  request failed. Before the fix, the test passed 24 times alone and the whole
  `machines` binary passed 11 times, up to six side by side; 279,024 requests
  beside such a run had no reset and took at most 0.064 seconds. The defect is the
  only way to that error found here.
- **Changed test helper.** `send` in `tests/machines.rs` now names the request
  and the time it took when reading fails. It asserts the same.

Commands run on ee39b81:

| Command | Result |
| --- | --- |
| `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` | clean (run just before the commit, same code) |
| test binaries of `cargo test --locked`, side by side | 145 unit, 116 `cycle` (two halves), 12 `cli_flow`, 15 `machines`: all passed |
| `node docs/sdlc/t-18/evidence/page.mjs src/web` | exit 0 |

`cargo test --locked` as one command was again left to the factory gate.

## Fourth run: answer 1

The answer is in `answers.md`. It changes AC4 and asks for this build. No
product code was written for it; the code changes are the merge.

- **Base merged** (a5bad0c): `origin/main` at 979e773, with T-17. Conflicts, with
  both sides kept:
  - `docs/DESIGN.md`, settings page: T-17's lock notice, and this ticket's
    fallback fields in place of the second-try model.
  - `docs/DESIGN.md`, list of tests: the entries of both.
  - `tests/machines.rs`: T-17's `request`, which sends in one piece to the
    address of the hub, now holds this ticket's message for a failed read.
- **Kept:** the fixes in `src/update.rs` (6802037) and `src/hub.rs` (ee39b81).
- **AC4** in `spec.md` now says that the limit of six failed starts counts for a
  ticket's work only.

| Finding | What was done |
| --- | --- |
| v1, now minor | No code, as the answer says. Recorded under Known limits in `docs/DESIGN.md`; the text on failed starts points there. |
| v2, minor | No code, as the answer says. The known limit now says what the list shows: the agent as idle, with its main harness. |

Neither is fixed, so both stay open in `status.json` as minor findings.

Commands run on the merged code, with the document changes above in place:

| Command | Result |
| --- | --- |
| `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` | clean |
| `cargo test --locked`, as one command | exit 0: 154 unit, 116 `cycle`, 12 `cli_flow`, 18 `machines` |
| `node docs/sdlc/t-18/evidence/page.mjs src/web` | exit 0 |
| `node docs/sdlc/t-17/evidence/page.mjs src/web target/debug/factory` | exit 0, all passed |
| `cargo run --locked -- specs preview sdlc-factory` | `Validation: ok` |

## Fifth run: the factory gate was red (test) at fc38c18

`unlock_over_a_connection` failed: "Connection reset by peer" after 46 ms, with
nothing read. The other 17 `machines` tests and the 116 `cycle` tests passed.

- **Cause.** The test, not the hub. `free_port` listens at a free port, closes
  it, and gives its number to the hub. macOS cannot make a socket in one step
  that children do not inherit. A child that another test started at that moment
  kept the socket open. It took the first connection in place of the hub, and
  reset it when it ended.
- **Fix** (cee2e07), in tests only. `tests/support/free_port.rs` connects to the
  address after closing it, and takes another one while something still answers.
  A child can inherit the socket only before that, so the check misses none.
  `tests/machines.rs` and the two places in `tests/cycle.rs` that did the same
  use it. No assertion changed.
- **Proof.** A program outside the repository took free ports in a loop while
  eight threads started `sleep 0.05`. No server ran, so nothing should answer.

  | Port from | Tries | Answered by a stray child |
  | --- | --- | --- |
  | the old way, first run | 241,268 | 72 |
  | the old way, beside the fix | 294,468 | 58 |
  | `tests/support/free_port.rs` | 174,954 | 0 |

  The six connections it printed all gave the error of the gate, with nothing
  read; the first after 59 ms.
- **Not reproduced in the test itself.** Nine runs of the hub tests that end
  quickly, on the old code, did not fail.
- **The third run** (5d83cfb) had the same error, and this cause fits it too. The
  defect it fixed in `src/hub.rs` is real and has its own tests; the fix stays, as
  answer 1 says.

**Follow-up, not done here.** `try_out` in `src/update.rs` picks the port of the
trial hub in the old way. A stray child could answer for a new version whose hub
does not start. That is rare, and the check of the real hub after the change
still goes back. The code is from the base, except for its time limit.

Commands run on cee2e07:

| Command | Result |
| --- | --- |
| `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` | clean |
| test binaries of `cargo test --locked`, side by side | 154 unit, 116 `cycle` (two halves), 12 `cli_flow`, 18 `machines`: all passed |
| `node docs/sdlc/t-18/evidence/page.mjs src/web` | exit 0 |
| `node docs/sdlc/t-17/evidence/page.mjs src/web target/debug/factory` | beside all the tests: 2 lines failed, the page was not there within 6 seconds; alone, right after: exit 0, all passed |
| `cargo run --locked -- specs preview sdlc-factory` | `Validation: ok` |

`cargo test --locked` as one command was left to the factory gate.

## Sixth run: answer 2

The answer is in `answers.md`. It asks for r1 and r2, with a hold when the
latest builder cannot be determined, and for r3 and r4 as known limits.

| Finding | What was done |
| --- | --- |
| r1, major | Fixed (4989e22). `runs::builder` now has three answers: the harness and run, nothing built, or not known with the reason. The router, the claim, the verdict check, and the settings check all use it. |
| r2, minor | Fixed (4989e22). A build record without `runtime` counts as not known at all four places. The seat's present harness no longer stands in for it, nor for a judge's own record. |
| r3, minor | No code, as the answer says. Under Known limits in `docs/DESIGN.md`; stays open. |
| r4, minor | No code, as the answer says. Under Known limits in `docs/DESIGN.md`; stays open. |

How it behaves:

- **Not known** means: the latest build's record names no harness, the folder of
  run records cannot be read, or an unreadable record may be a build of this
  ticket. Its queue item tells; when that is gone too, it may be.
- **Before a judge starts**, the ticket is held for a person with the name of the
  record, and a claim is refused with nothing written. As with a judge without a
  harness, the repair counts once it is answered.
- **After a judge ran**, its pass is not counted while the builder is not known.
  Once the record is repaired it counts at the next tick, without an answer.
- **Settings:** a change that could take the last harness that may judge from a
  judge is refused. Other changes go through.

Tests added:

- `judges_wait_while_the_builder_is_not_known` (`tests/cycle.rs`), for an
  unreadable record and one without a harness: before verify, with review queued
  already, and after review's pass; each time with the repair. With the old
  `src/` it failed: a review started.
- `a_judge_does_not_start_while_the_builder_is_not_known` (`src/runs.rs`).
- `no_harness_is_taken_from_a_judge_while_the_builder_is_not_known`
  (`src/team.rs`).

One assertion in `a_judge_gets_the_harness_that_did_not_build` was adapted to
the new return type of `builder`; it asserts the same.

**Known limit added:** a run record that was deleted, not damaged, is not
noticed.

Commands run on 4989e22:

| Command | Result |
| --- | --- |
| `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` | clean |
| test binaries of `cargo test --locked`, side by side | 156 unit, 117 `cycle` (two halves), 12 `cli_flow`, 18 `machines`: all passed |
| `node docs/sdlc/t-18/evidence/page.mjs src/web` | exit 0 |
| `cargo run --locked -- specs preview sdlc-factory` | `Validation: ok` |

`cargo test --locked` as one command was left to the factory gate.

## Seventh run: review findings r5 and r6

| Finding | What was done |
| --- | --- |
| r5, major | Fixed (fc4a2f5). `runs::builder` compares the claims of the ticket's build items, in the queue and its archive, with the run records. A claim without a record of a build of this ticket makes the builder not known. |
| r6, major | Fixed (fc4a2f5). `Run::harness` accepts only the harnesses the factory has. `builder` uses it, and so the choice of harness, the router, and the settings check; the verdict check uses it for the judge's own record too. |

How it behaves:

- **Left out**: a claim whose session never started (the item's history says so),
  and a claim before the latest build on record. So no build claims, or only
  failed starts, still means nothing was built.
- **A blank or unsupported name** reads "names an unknown harness". A missing
  field still reads "names no harness".
- **Recovery** is as for r1: before a judge ran, put the record back and answer;
  after it ran, its pass counts at the next tick.
- **On this machine** all 56 build claims of the factory's own instance have a
  record with a known harness, so the stricter rule holds none of its tickets.

**Known limit, narrowed:** a missing record is not noticed when its queue item is
gone too.

Tests:

- `a_build_whose_record_is_missing_is_noticed` (`src/runs.rs`): failed starts,
  a lost record, a lost folder, an archived item, a record of another ticket,
  older and later builds, and recovery.
- `judges_wait_while_the_record_of_the_build_...` (`tests/cycle.rs`), four tests:
  unreadable, missing, no harness, unknown harness. Each covers before verify,
  with review queued, and after review's pass, with recovery. Each also gives the
  review's own record a blank and an unsupported harness. They replace
  `judges_wait_while_the_builder_is_not_known`, whose two cases and assertions
  are kept; as four tests they run side by side.
- The blank and unsupported names were added to
  `a_judge_does_not_start_while_the_builder_is_not_known`, and the blank name to
  `no_harness_is_taken_from_a_judge_while_the_builder_is_not_known`.

Before the fix, the two tests in `src/runs.rs` failed because the judge started
or nothing was reported. The cycle test failed because a review with a blank
harness on its record led to `queued:ship`. It stopped there, so its new cases
for the build's record were not seen to fail in a cycle.

v1, v2, r3, and r4 stay open as minor known limits (answers 1 and 2).

Commands run on the code of fc4a2f5:

| Command | Result |
| --- | --- |
| `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` | clean |
| test binaries of `cargo test --locked`, side by side | 157 unit, 120 `cycle` (two halves), 12 `cli_flow`, 18 `machines`: all passed |
| `node docs/sdlc/t-18/evidence/page.mjs src/web` | exit 0 |
| `factory specs preview sdlc-factory`, built from this code | `Validation: ok` |

`cargo test --locked` as one command was left to the factory gate.

## Eighth run: review findings r7, r8, and r9

| Finding | What was done |
| --- | --- |
| r7, major | Fixed (e667850). `runs::builder` compares each record that says `launch-failed` with its claim. When the queue does not show that the factory gave that claim back, the builder is not known: no judge starts and no pass counts. |
| r8, minor | Fixed (e667850). An unreadable record is ruled out by the same evidence as a missing one: its claim was given back, or the latest build on record came after it. |
| r9, minor | Fixed (e667850). The agent page takes title and link from the ticket of the run whose terminal it shows, by instance and run id. |

How it behaves:

- **Given back** means the entry that `release_launch` writes: by the factory,
  from `claimed` to `queued`, naming the run (`queue::is_release`). The same words
  as the outcome of a completed item prove nothing.
- **No false hold during a release.** The queue is saved before the record, so a
  reader may see the claim, and then the record as failed. `builder` looks at the
  item again before it reports the contradiction. No test forces this timing.
- **A record without a claim** that says `launch-failed` still counts as no build:
  the factory died before it saved the claim, so no session was started.
- **Recovery** is as for r1 and r5.
- **On this machine** none of the build claims of the factory's own instance
  has a record that contradicts the queue.

**Known limit, widened in words:** a stale record, like a missing one, is not
noticed when its queue item is gone too.

Tests:

- `a_failed_start_counts_only_when_the_queue_shows_it` (`src/runs.rs`): the
  interrupted reservation of the review, with the orphan's bytes put back after
  the build completed; a caller's note with the factory's words; the archive; a
  real failed start, also with an unreadable record; older and later builds;
  recovery.
- `judges_wait_while_the_record_of_the_build_says_it_did_not_start`
  (`tests/cycle.rs`): before verify, with review queued (no review starts), and
  after review's pass (no receipt), each with recovery.
- `evidence/page.mjs`: one agent on two tickets, in both orders of the list.

Before the fix, the first failed because no contradiction was reported, the
second because a review started, and the page check, run on the old page, because
it linked to T-4 in place of T-3.

v1, v2, r3, and r4 stay open as minor known limits (answers 1 and 2).

Commands run on the code of e667850:

| Command | Result |
| --- | --- |
| `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` | clean |
| test binaries of `cargo test --locked`, side by side | 158 unit, 121 `cycle` (two halves), 12 `cli_flow`, 18 `machines`: all passed |
| `node docs/sdlc/t-18/evidence/page.mjs src/web` | exit 0, all passed |
| `cargo run --locked -- specs preview sdlc-factory` | `Validation: ok` |

`cargo test --locked` as one command was left to the factory gate.

## Ninth run: review finding r10

| Finding | What was done |
| --- | --- |
| r10, major | Fixed (320b8d1). A start the factory gave back is never the latest build, whatever its record says, and recovery ends it `launch-failed`. |

Cause: `release_launch` saves the queue before the run record. When the second
write is lost, the record stays open. `close_orphan_runs` then named it after
what its item had become (`stalled` or `done`), and `runs::builder` took it for
the latest build.

- `runs::builder` leaves out every run whose claim the queue shows as given back
  before it picks the latest build. This also covers records that an older
  version already closed with the wrong word, and a released start no longer
  hides an earlier build whose record is missing.
- `queue::close_orphan_runs` asks `queue::is_release` first, also for an item
  that was withdrawn or archived since.

**What remains:** a tick routes before it recovers records. Until the end of
that tick, the open record still counts as an attempt. An older wrong record
keeps counting as one. Neither decides who may judge.

Tests:

- `a_released_start_is_no_build_while_its_record_does_not_say_so` (`src/runs.rs`):
  the readable, still open record; recovery with the item queued, withdrawn, and
  archived; one attempt; records closed as `done` and `stalled`.
- `fallback_build_keeps_its_judges_when_released_rework_is_recovered` and
  `..._is_withdrawn` (`tests/cycle.rs`): the review's cycle, with recovery before
  and after the withdrawal. Both judges run on Claude Code, checked by record and
  by the program that started, and Ship is queued. The lost write is simulated by
  putting back the bytes of the open record.

Before the fix, the unit test failed because the released start was the builder,
and the cycle test because recovery said `stalled`. With only the change in
`builder`, the unit test failed on the recovery. The cycles do not submit a pass
from Codex: no judge starts there any more, and the refusal of such a pass uses
the same `builder`.

v1, v2, r3, and r4 stay open as minor known limits (answers 1 and 2).

Commands run (code of 320b8d1; b48027d then changed two assertions of the new
unit test for clippy, after which lint and the unit tests were run again):

| Command | Result |
| --- | --- |
| `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` | clean on b48027d |
| unit tests | 159 passed on b48027d |
| `cycle`, in two halves side by side | 122 of 123 passed; see below |
| `cli_flow` and `machines` | 12 and 18 passed |
| `node docs/sdlc/t-18/evidence/page.mjs src/web` | exit 0, all passed |
| `factory specs preview sdlc-factory`, built from this code | `Validation: ok` |

**One failure, not explained:** `a_run_reports_only_its_own_phase` failed once,
when the test's own `git push` to its local remote exited with an error and no
message (`tests/cycle.rs:47`). The machine was running the whole suite in
parallel. The test then passed in four of four reruns, side by side, on
b48027d. This run did not change that step; the cause was not found.

`cargo test --locked` as one command was left to the factory gate.

## Tenth run: the factory gate was red (test) at 4d3853c

`a_released_start_is_no_build_while_its_record_does_not_say_so` failed with three
attempts in place of one. The fault was in the test, not in the product:
`fixture` in the tests of `src/runs.rs` named its home by process and whole
second, and this test asks for three homes in a loop. When two rounds fell into
one second, they shared a home, and the later round saw the runs of the earlier.

Fixed in f7ab85d: every call of that `fixture` gets a number of its own in the
name. No assertion and no product code changed.

The test alone, 25 times before the fix: 25 failures. 40 times after it: 40
passes.

Commands run on f7ab85d, the suite in parts side by side:

| Command | Result |
| --- | --- |
| `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` | clean |
| unit tests | 159 passed |
| `cycle`, in two halves | 62 and 61 passed |
| `cli_flow`, `machines`, doc tests | 12, 18, and 0 passed; none failed |
| `node docs/sdlc/t-18/evidence/page.mjs src/web` | all passed |
| `cargo run --locked -- specs preview sdlc-factory` | `Validation: ok` |

`cargo test --locked` as one command was left to the factory gate. v1, v2, r3,
and r4 stay open as minor known limits (answers 1 and 2).

## Eleventh run: review findings r11, r12, and r13

| Finding | What was done |
| --- | --- |
| r11, major | Fixed. A forced `down` gives back starts that failed (`watchdog::never_started`, `queue::release_launch`) before it stops any session. Every other claim is handed off as before. |
| r12, major | Fixed. When the event of a reservation cannot be written, `reserve_for_run` gives the claim back before it returns the error. |
| r13, minor | Fixed. The dispatcher checks the limit of six again before a launch. An item whose last run is still open on record waits until recovery has closed it, so a seventh start is not made in the same tick either. |

**Added for both majors:** `runs::builder` no longer trusts a run that shows no
sign of a session. That is a per-run build that ended `stalled` or `handoff`,
whose prompt did not come up and whose agent sent no heartbeat. It covers what
the two fixes cannot reach: a factory that died between the reservation and the
start, a release that failed too, and records an older version closed that way.
When the build before it ran on another harness, the judges are held for a person
(answer 2). When both ran on the same harness, nothing changes.

**What remains:** such a run still counts as an attempt. An agent that was
stopped or handed its item off within seconds of its start, before its prompt
settled, is held as well when the harnesses differ. `docs/DESIGN.md` says how a
person repairs the record.

Tests:

- `fallback_build_keeps_its_judges_when_the_factory_stops_before_the_release` and
  `..._when_a_reservation_cannot_be_logged` (`tests/cycle.rs`): the review's two
  cycles. The rework ends `launch-failed`, both judges run on Claude Code, checked
  by record and by the program that started, and Ship is queued. The other
  restart order, release first, is covered by the two tests of r10, without a
  real `down`.
- `fallback_build_is_not_the_latest_once_rework_ran_until_a_forced_stop`: a live
  session is still handed off, and its harness is the builder.
- `a_sixth_failed_start_reaches_a_person_after_its_record_was_lost`: one question
  with both counts, and no seventh run.
- `a_build_that_may_not_have_started_is_not_taken_for_the_builder` (`src/runs.rs`).

Before the fix, the tests of r11, r12, r13, and the unit test failed; the one for
the live handoff passed, as it should. After a `down` the tests put the instance
record back in place of running `up`. They do not submit a pass from Codex: no
judge starts there, and the refusal of such a pass uses the same `builder`.

v1, v2, r3, and r4 stay open as minor known limits (answers 1 and 2).

Commands run on the final code, the suite in parts side by side:

| Command | Result |
| --- | --- |
| `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` | clean |
| unit tests | 160 passed |
| `cycle`, in three parts | 42, 43, and 42 passed |
| `cli_flow` and `machines` | 12 and 18 passed |
| `node docs/sdlc/t-18/evidence/page.mjs src/web` | exit 0, all passed |
| `cargo run --locked -- specs preview sdlc-factory` | `Validation: ok` |

`cargo test --locked` as one command was left to the factory gate.

## Twelfth run: answer 6

r14 is minor by answer 6 and is not fixed. It is recorded in `docs/DESIGN.md`
under Known limits, "Fallback harness". No product code and no test changed.
r14 stays open as a minor finding, like v1, v2, r3, and r4.

By answer 6, the verify and review that follow judge only what changed since
`56b1e2b`: that entry and this ticket's files.

`factory gate T-18` on the final `docs/DESIGN.md`: lint pass, test pass.
