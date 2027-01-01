# Plan: T-35

Checked against the code at base `5fc9d07`. The spec can be built as written.

## Approach

The watchdog already reads a run's session file, ends the run, and queues its
item again at a limit stop (T-24). An error end takes the same path with another
outcome. What comes next is decided in one place, from the run records, each
time the dispatcher looks at the item. So nothing is scheduled or kept beside
the records, and a restart gives the same result.

1. **Notice** (`limits.rs`, new `errors.rs`). `errors.rs` holds the kinds, the
   fixed words, the providers' pages, and two pure functions that turn one
   record of Codex or Claude Code into an error. `limits.rs` keeps the reader
   and keeps the last error beside the limit stop. A limit stop always wins.
2. **End** (`watchdog.rs`, `queue.rs`, `runs.rs`). Under the queue lock:
   write `error` (kind, code, HTTP status) to the open run record, save the
   queue, end the run as `session-error`. Then stop the session.
3. **Decide** (`runs.rs`). One function, `runs::next_step`, gives `Start(setup)`,
   `Paused(pauses)`, `After(time, error)`, or `Ask(facts)`. The dispatcher, the
   reservation (`runs::begin`), and the page all use it. It replaces
   `Decision` and the body of `waits_for`.
4. **Ask** (`runner.rs`, `questions.rs`). The dispatcher asks, as it does after
   six failed starts. For a ticket this is `escalate_ticket`, whose hold keeps
   the router from queuing the step again beside the question. Work without a
   ticket has no hold, so its item itself goes to the person.

### How the next run is chosen

`row` is `same_work`, which now also goes on after `session-error`. Errors are
counted over the whole row, whatever lies between them.

1. Ask, if the row has 12 error ends or 2 refusals, or if its latest run was
   another error and the tries are used up (`runs::attempts` for a ticket's
   phase, `item.retries` for other work, both against `limits.max_attempts`).
2. A harness is *out* if a run of the row on it ended signed out, model not
   available, or with an access error.
3. Look at the latest run of the row that is no limit stop:

   | It ended with | Harness |
   | --- | --- |
   | overloaded or not reachable | the same one, also when that run had `paused` set |
   | signed out, model not available, access | the other one if it may take over, else ask |
   | a refusal | the other one if it may take over, else the same one |
   | another error | T-18's rules, as after a run that was taken back |
   | anything else | T-18's rules, as today |

   If T-18's rules name a harness that is out, take the other one. If that is
   barred or out too, ask. T-18's row still leaves out limit stops and runs with
   `paused`.
4. If the harness is paused, T-24's rule applies, but never with a harness that
   is out. A limit pause after an older error end only waits: a person is asked
   about a paused harness only when the latest run is what put its harness out.
5. If the latest run of the row **on the chosen harness** was an error end, wait
   until the end of the latest run of the row plus 1, 2, 4, ... at most 30
   minutes, by the number of error ends in the row.

"May take over" is the spec's term: not barred, not paused, not out, and for a
build `leaves_judges`. Steps 1 to 5 go into a function without file access, so a
table can test them.

### Traps in today's code

- `fallback_reason` compares two outcomes that are equal and calls them failed
  starts. Two error ends in a row would pass as that. Compare with
  `launch-failed` by name.
- `take_back` tells the person how often the work was taken back from
  `item.retries`. Another error raises that number too, so the sentence would be
  wrong. Use the new reason when the row has an error end.
- A session that is gone within the 20 seconds would be taken back as `stalled`
  by the same sweep. While an error is too young to count, skip the item for
  that round.
- The dispatcher stops at a full seat (`busy >= capacity`) before it looks at an
  item. A question must not wait for a free place, so look for `Ask` first.
- The question comes after `admitted`, as for failed starts: the hold rests on
  the status and head just fetched, and would fall away with an older one.
- `run.fallback` is shown and goes into the `run-started` event. Its words are
  only "run <id> on <harness> ended with an error". Kind and code stay in
  `run.error`.

## Slices

Each slice ends green, committed, and pushed, with its part of `docs/DESIGN.md`.
New CLI tests start with `errors_`, use stand-in records with invented ids and
texts, and put `SECRET-TEXT` where a program's message would be. Each runs for
both harnesses. Time is moved by editing `ended_at` in run records, never by
sleeping.

Merge the base before slice 1, and again before slices 4 and 5 (T-34 changes
`proof.rs`, `sdlc.rs`, `dashboard.rs`, `app.js`, and `docs/DESIGN.md`).

### Slice 1: a run whose session ended with an error ends within a minute

- Criteria: AC1, AC2, AC3, AC4; AC7 for records, queue, events, and logs.
- Changes:
  - `errors.rs`: `Kind` (`refused`, `signed-out`, `model`, `overloaded`,
    `access`, `other`; `access` has the words of another error), `SessionError`
    (`kind`, `code`, `status`), and the two functions. Row order as in the spec.
    A code of another form than 64 letters, digits, and underscores is dropped
    after the kind was found.
  - `limits.rs`: `Codex` also takes `turn_aborted` with an `error`, and keeps the
    error until a `task_started` or a turn that ends without one. `Claude` keeps
    it until a later `user`, `assistant`, or `api-request` record that is not a
    subagent's. What T-24 reads stays as it is, its `assistant` rule included.
    A usage limit that is no stop becomes another error. `end_of_run` gives a
    limit stop, an error, or an error that is too young (under 20 seconds by the
    record's time). `stop_of_seat` stays for on-demand seats.
  - `runs.rs`: `Run.error`, optional. `end_with` drops it unless the outcome is
    `session-error`, so a run that went on and finished shows none.
  - `queue.rs`: `release_failed` beside `release_limited`, with a fixed note and
    the event `run-failed`. It raises `retries` for another error only.
    `close_orphan_runs` knows the note.
  - `watchdog.rs`: after the limit stop and before `never_started`; `Sweep` and
    the tick report get `failed`.
- Check: `cargo test --locked --lib errors:: && cargo test --locked --lib limits::`
  -> a case for every row of both tables, in the order that matters (a 401 with
  `request_forbidden` is access), objects with and without a status, unknown and
  missing codes, going on, quoted records, subagents, retries.
  `cargo test --locked --test cycle errors_` -> a run on each harness ends as
  `session-error` with kind and code, its session is gone, its item is queued,
  no `SECRET-TEXT` is in any file of the factory home; a 5-second-old error ends
  nothing, also when the session is gone; a completed item stays `done`.
  `cargo test --locked --test cycle limits_` -> as before.
- Risk / rollback: the riskiest seam, since a wrong match ends a healthy run.
  The 20 seconds, the top-level rule, and the quoted-record tests guard it.
  Revert the commit; older code reads the new records and ignores `error`.
- Until slice 3 such a run starts again at once. Do not install the branch in
  between.

### Slice 2: an error that the ticket did not cause uses no try

- Criteria: AC14, and the table "How an error end counts".
- Changes:
  - One predicate on `Run` for "used no try": `launch-failed`, `usage-limit`, and
    `session-error` of any kind but another error. A `session-error` without a
    readable `error` uses one. `runs::is_attempt` and `dashboard::place` use it.
  - `runs::limit_stops` also counts error ends without a try, apart from limit
    stops. `sdlc::without_limit_stops` takes off both.
  - The packet names the number to write. With limit stops its text stays as it
    is. For error ends it says only that earlier runs of this phase are no
    attempts, and never why.
  - `limits::worked_since` also skips `session-error`.
  - No change, but a test each: `merging.rs` (through `runs::attempts`),
    `is_retry`, `launch_failures`, `builder`, `proof::run_series`,
    `settle_acknowledged`.
- Check: `cargo test --locked --test cycle errors_tries` -> with
  `max_attempts: 2`, three signed-out or overloaded ends that each pushed
  `running` leave the step going, `attempts.build` is 1 in the packet, and
  `model` is not the retry model; two other errors use up the tries.
  `cargo test --locked --lib runs::` and `--lib limits::` -> the rest of the
  table, each line once without a try and once with one.
- Risk / rollback: a wrong count could loop without end or ask too early. Slice 3
  adds the limit of 12. Revert the commit.

### Slice 3: the next run waits, or the other harness takes over

- Criteria: AC8 to AC13 as far as a run starts or waits; AC15.
- Changes: `same_work`, the choice above, `next_step`, `fallback_reason`,
  `begin`, `waits_for`, and the dispatcher. `Ask` starts nothing yet.
- Check: `cargo test --locked --lib runs::` -> a table over (row, main, fallback,
  barred, paused, judges) for every line of "What happens after each kind", with
  and without a fallback, and for a build whose judge has one harness only. It
  also covers: waits of 1, 2, 4, 8, 16, 30, 30 minutes; signed out on main, then
  a silent run on the fallback, which stays there; a refusal with an overload in
  between; an overload on a run with `paused`; an answer and a finished run,
  which start anew.
  `cargo test --locked --test cycle errors_` -> for each harness as main: an
  overload starts nothing before its time and the same harness after it; signed
  out starts the other in the next round; a judge never starts on the builder's
  harness; the same after the factory stops between the queue save and the end of
  the run; the same for work without a ticket.
  `cargo test --locked --test cycle fallback_` and `limits_` -> as before.
- Risk / rollback: T-18's and T-24's choices must not change without an error end
  (S2). Their tests are not edited, except where a function was renamed. Revert
  the commit.

### Slice 4: a person is asked, with a reason that helps

- Criteria: AC6, AC9, AC10, AC11, and AC12 as far as a person is asked; AC7 for
  the reason; AC15 for answers.
- Changes:
  - `questions.rs`: `Why::SessionErrors` with the step, each harness with its
    kinds, codes, and counts, the runs that were taken back, the harness that may
    not judge, and what ended it. The sentence is made when it is read, and every
    name and code in the record is checked again. It says what helps: sign in,
    check the account, check the model in the settings, look at the service, or
    the page of each provider that refused.
  - `runner.rs`: ask before the seat's capacity is looked at and after
    `admitted`. Work without a ticket goes to `human@<instance>` through a small
    function beside `queue::unblock`.
  - `proof::tell_what_was_tried` (the attempt cap) and `queue::take_back` use the
    new reason when the row has an error end. `runs::in_words` names error ends
    with kind and code.
- Check: `cargo test --locked --lib questions::` -> the example sentence of AC6,
  word for word, and a record with a made-up harness, kind, and code, which shows
  none of them.
  `cargo test --locked --test cycle errors_asks` -> a person is asked once, and
  nothing starts, after: a second refusal, on one harness and over two; signed
  out with no fallback, a paused one, a barred one, and one that is out; the
  12th error end; tries used up by other errors; the same for work without a
  ticket; and with a full seat. Two more rounds add no second question. An answer
  starts the step again on the main harness with no wait.
- Risk / rollback: a hold that falls away would ask again and again; the test
  with two more rounds covers it. Revert the commit.

### Slice 5: the page shows the error and when work goes on

- Criteria: AC5, AC6 on the page.
- Changes:
  - `dashboard.rs`: `Work.waits_after` (kind, code, harness, time of the next
    run) from `next_step`, read only when the item's latest run was an error end.
  - `app.js`: in the run list an error end with kind, code, HTTP status, and
    whether it used a try. On Home and on the ticket's page: "Waits after an
    error", the kind, and the time of the next run. The page maps kinds to fixed
    words, as it does for limits, and shows an unknown kind as another error.
- Check: `cargo test --locked --test cycle errors_page` -> `/api/ticket` and the
  board have the kind, code, and time, and no `SECRET-TEXT`; `attempts` leaves
  the run out. Then open Home, the ticket, and its run list in a browser for one
  overloaded, one signed-out, and one other error, and keep the pictures in
  `docs/sdlc/t-35/evidence/`.
- Risk / rollback: display only. Revert the commit.

### Slice 6: the contract is complete

- Criteria: AC16, S1 to S7.
- Changes: `docs/DESIGN.md`: module map, `release_failed` and `close_orphan_runs`
  (Queue), reasons (Questions), outcomes and attempts (Runs), the same work
  (Fallback), a new section "Error ends" after "Usage limits" with the kinds and
  both tables of the spec, events, dispatcher loop, invariants, tests, and the
  known limits of the spec. "Usage limits" says today that such a run is taken
  back when it is silent; correct that.
- Check: `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings
  && cargo test --locked` -> all pass.
  `git diff origin/main --stat -- skills specs` -> empty (S7).
  `grep -rn "usage-limit\|launch-failed" src` -> every place is either in the
  table "How an error end counts" or explained in `build.md`.
- Risk / rollback: none beyond the text.

## Verification surface

- The CLI tests drive the built binary, tmux, and a stand-in agent.
- Verify can also run the real programs offline, as the spec's note says: a
  scratch home folder, invented credentials, and a local service that answers 401,
  503, or a refusal. Use a factory home of its own, never the one at work.
- The page in a browser, on that same scratch factory.
- Time from the record to the end of the run, at the default poll of 15 seconds,
  is the measure for AC1.

## Gate commands

- `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`
- `cargo test --locked`

## Follow-ups

- Hold a harness for all work while it is signed out, and show that on Home.
- Cover on-demand seats and seats that keep one session.
