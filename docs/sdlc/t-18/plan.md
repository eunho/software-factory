# Plan: T-18

## Approach

The spec can be built as written. No new dependency, no new module, no change
to `skills/` or to the starter team. Checked on `2ca069f`: `cargo test --locked`
is green (261 tests), and every seam named below was read in the code. Nothing
was prototyped.

Four ideas carry the change:

- **One place decides, and it is the place that records.** `runs::begin` is
  called under the queue lock by both the dispatcher's reservation and a claim
  by hand, and `team::change` writes the instance record under the same lock.
  So `begin` reads the seat fresh, chooses the harness, and writes harness,
  model, effort, and reason on the run. The launch builds its command from that
  run, never from the dispatcher's earlier copy of the seat.
- **The choice is a pure function** of the work's earlier runs, the role's main
  and fallback, and the builder. All of AC1 to AC7 is a table over it, so most
  tests need no tmux.
- **The builder is found in one place**, `runs::builder(paths, instance,
  ticket)`: the latest `build` run that is not `launch-failed`. `team.rs` and
  `proof.rs` each have their own copy today; both use this one.
- **A judge without a harness is a hold**, as six failed starts are. The hold
  mechanism already asks once, asks again after an answer that changed nothing,
  and refuses a claim by hand with the reason.

### The choice

Earlier runs of the same work, newest first: runs of the ticket and phase with
the same `answers_seen`, while their outcome is `launch-failed` or `stalled`. A
run of another phase or another outcome ends the list. Runs from before the
ticket's latest `wontfix` do not count: cancelling also ends a run `stalled`,
and that says nothing about the harness. For an item that is not a ticket's
phase: the runs of that item, with the same rule on outcomes.

| Case, first match wins | Starts on |
| --- | --- |
| no fallback | main (a judge whose main is barred: nobody, AC8) |
| judge, main barred | fallback; the reason names the build run |
| judge, fallback barred | main |
| no earlier run, or the last one's harness is neither of the two | main |
| last run `stalled` | the other one |
| last two both `launch-failed` on the same harness | the other one |
| otherwise | the last run's harness |

A run that stays on the fallback after one failed start keeps the reason of the
run before it.

## Slices

### Slice 1: a run starts on what its record says

- Criteria: AC9 (all but the fallback's reason), AC11, S1, S4, S6
- Changes:
  - `runs.rs`: `Run` gets optional `model`, `effort`, and `fallback` (the
    reason). `begin` fills in harness, model, and effort: for a per-run session
    from the seat's `run_template` (its `runtime`, not the seat's: a test edits
    only the template), with the retry values as today; for a seat's own session
    from the seat. A claim by hand on a per-run seat records the harness only, as
    today: the factory started no session.
  - The retry rule moves from `runner::launch` to `begin` unchanged:
    `item.retries > 0`, or an earlier attempt of the phase since the latest
    answer. `begin` runs before its own record exists, so it is `attempts > 0`
    there, not `> 1`.
  - `agent::run_command` takes harness, model, and effort instead of the template
    and `retry`. Launch policy stays the template's.
  - `state.rs`: `SeatState` gets an optional `effort`, set where `model` is set
    (`up` and `team::refresh`).
  - `run-started` names the harness.
  - `supervise::startup_packet`: no `Runtime` and `Model` lines for a per-run
    seat. `team::refresh` also takes these two lines out of the startup file of a
    per-run seat, above `## Skills` only: a fallback set on the page reaches a
    running project without a new `up`.
- Tests: the run record holds what the fake harness was started with; a template
  changed between the dispatcher's read and the reservation is what counts; an
  old run record and an old instance record load; the startup file of a per-run
  seat names no harness.
- Check: `cargo test --locked --lib -- runs:: agent:: queue:: supervise:: team::`
  and `cargo test --locked --test cycle -- per_run_sessions never_starts exits_at_startup`
  -> pass
- Risk / rollback: the riskiest seam, since every per-run start goes through it.
  It changes no choice yet, so any other difference is a bug. Revert the commit.

### Slice 2: a role can hold a fallback

- Criteria: AC12, the loading part of AC15, S2, S5, S6, S8
- Changes:
  - `specs.rs`: `Member.fallback` with `runtime`, `model`, `effort`; the runtime
    goes through `normalize_runtime`. `validate_factory` refuses, naming the
    seat: not per-run, the seat's own runtime, an unknown runtime or effort.
  - `team.rs`: `RoleSetting.fallback` with `harness`, `model`, `effort`, unknown
    fields refused as in the setting. `tidy` and `check` cover it; the model rule
    is one function for main and fallback. `overlay` replaces it with the rest,
    for per-run seats only. `view` returns it.
  - `agent.rs`: `RunTemplate.fallback`, optional.
- Tests: each refusal; a setting without a fallback removes the spec's; retry
  values beside a fallback load from both files; the starter team has none.
- Check: `cargo test --locked --lib -- specs:: team:: agent::` -> pass, and
  `cargo run --locked -- specs preview sdlc-factory` -> the same output as on the
  base
- Risk / rollback: an older `factory` refuses an `agents.json` that holds
  `fallback` (unknown fields are errors), and then no agent starts. Before going
  back, take the fallbacks out of that file. Say so in `docs/DESIGN.md`.

### Slice 3: work goes on when the main harness cannot run it

- Criteria: AC1, AC2, AC3, AC5, the rest of AC9, AC15 (runs), S7
- Changes:
  - `runs.rs`: the choice, without its judge rows, called by `begin`.
  - A fallback run uses only the fallback's model and effort, never the retry
    values.
  - Reasons are fixed text: `claude-code failed to start twice in a row`,
    `run q-0012-r1 on claude-code was taken back`. The `run-started` message
    carries them.
- Tests:
  - A table over the pure function: every row above; main and fallback failing by
    turns up to the sixth; settings that changed in between; work after done,
    failed, blocked, handoff, an answer, another phase, and a cancelled ticket.
  - With tmux, in `tests/cycle.rs`: one test for AC1 and one for each half of
    AC2. `with_per_run_seat` gets a variant with a fallback and one fake program
    per harness, so that one can be missing. Let the fakes write their arguments
    beside `started-<run>`, so model and effort are checked on what was started.
  - Move stored times back instead of waiting, as the tests there do.
- Check: `cargo test --locked --lib -- runs::` and
  `cargo test --locked --test cycle -- fallback` -> pass, more than 0 run
- Risk / rollback: rework that moves to the fallback would change the author
  unasked; the table covers it. Without a fallback set nothing changes. Revert
  the commit.

### Slice 4: a person learns what was tried

- Criteria: AC4
- Changes:
  - One function in `runs.rs` words the runs of the phase since the latest
    answer, per harness: `claude-code: 2 taken back, 1 failed start; codex: 3
    failed starts`. It gives nothing for a role without a fallback, so today's
    texts stay (S1).
  - Three places add it to their reason: `runner::hold_if_unstartable`,
    `queue::take_back` (the note that goes to a person), and the attempt cap. The
    cap is worded in `proof::check_inner` and twice in `sdlc::route_status`, which
    has no access to runs: add it to all three at the end of `proof::check`, where
    the route's reason is `attempt-cap`. The router's brief replaces the item from
    `take_back` on the next tick, so both must say it.
  - The counts themselves need no change: failed starts are counted per item and
    attempts per phase, neither by harness. Tests hold that in place.
- Check: `cargo test --locked --lib -- runner:: queue:: proof::` and
  `cargo test --locked --test cycle -- fallback` -> pass, among them: both
  harnesses failing to start reach a person after six, both taken back after
  `max_attempts`, and each brief names both harnesses
- Risk / rollback: the reason is part of the question's identity. It must not
  change while nothing runs, or the person is asked again. Test two ticks in a
  row. Revert the commit.

### Slice 5: a judge never starts on the builder's harness

- Criteria: AC6, AC7, AC8, S3
- Changes:
  - A judge is a run of phase `verify` or `review` by a seat of that role, as in
    `proof::authorized_judge`. The phase alone does not make one: a build seat's
    own `verify` item keeps today's refusal.
  - The judge rows of the choice.
  - `proof::check`: a route to `verify` or `review` whose seat has no harness left
    becomes a route to a person with the reason, unless a run of that phase is
    open. A seat with its own session has only its own harness.
    `advance_ticket_locked` stores that as the ticket's hold when none stands, so
    it lasts until an answer. `decide` gets it from the same check, so a claim by
    hand is refused with the reason in its message.
  - The reason names role, harness, and build run, and says what to do: give the
    role a harness or a fallback that may judge, then answer.
  - `begin` refuses as well, before anything is saved: for settings that changed
    since admission, and for a claim by hand on a per-run seat whose main is
    barred (the message says the dispatcher starts it on the fallback).
  - `runner::dispatch`: a judge's item that somebody filed by hand passes no
    router. When its judge has no harness, hold the ticket as
    `hold_if_unstartable` does, or it is an error on every tick.
  - AC7: the text of slice 4 adds that the other harness built the code, also
    when no run was on a fallback.
- Tests: a fallback build, then verify and review on their fallbacks, up to ship;
  then rework on the main and the judges on their main; a judge whose fallback is
  barred fails until the limit; no harness: one question, asked again after an
  answer alone, started after a repair and an answer; the same for a seat with its
  own session; a judge at work is not disturbed.
  - `only_the_assigned_judge_can_pass_a_ticket` has a part that lets a judge claim
    on the builder's harness, which AC8 now refuses. Assert that refusal there, and
    keep the S3 assertion by changing the harness on the run record after the
    claim. Do not drop it.
- Check: `cargo test --locked --test cycle -- fallback judge` -> pass
- Risk / rollback: a hold that comes back forever or blocks a healthy judge.
  Revert the commit; the check when a verdict is counted still protects.

### Slice 6: settings can be repaired one role at a time

- Criteria: AC14
- Changes, `team::judged_by_its_author`: for each open ticket with a builder and
  each judge, compare the settings before and after. Refuse only when a harness
  could judge before and none can after. When the settings before do not resolve,
  use the instance record. Keep today's message.
- Tests: refused as today; allowed with a judge's fallback; taking that fallback
  away is refused; a ticket that had no judge before blocks neither another change
  nor a repair of one judge at a time.
- Check: `cargo test --locked --lib -- team::` and
  `cargo test --locked --test cycle -- from_the_page` -> pass
- Risk / rollback: too lax, a ticket goes to a person at its judge. Revert the
  commit.

### Slice 7: the page offers the fallback and shows it

- Criteria: AC10, AC13, AC15 (page)
- Before it: merge the base. T-17 changes the same script and may have landed.
- Changes, `app.js` and the `.role` grid in `app.css`:
  - Settings: a list "none" or the other harness, then model and effort, in place
    of the two second-try fields. Model and effort are off while it is "none".
    `models()` takes the harness whose names it offers. The grid has one column
    more.
  - Changing the main harness moves a set fallback to the other one and empties
    its model and the old retry model.
  - Saving sends the retry values unchanged unless the person set a fallback; then
    it leaves them out. A role that has them says so in a line below it.
  - The lead has no fallback fields.
  - The ticket's run list: harness, model, and effort, leaving out what is not
    there; a fallback run has a mark and its reason as readable text, not only as
    a tooltip.
  - The agent list, the side list, and the agent's page take harness and model
    from the open run when there is one. On the agent's page that is the run whose
    terminal is shown.
- Check: build writes `docs/sdlc/t-18/evidence/page.mjs`, which drives the page in
  headless Chrome with made-up data, after the pattern of T-17's
  `evidence/page.mjs` (on branch `t-17`). Keep it under a minute.
  `node docs/sdlc/t-18/evidence/page.mjs src/web` -> every line `ok`, with at
  least one line for each sentence of AC10, AC13, and the page part of AC15,
  checking what is posted and not only what is drawn
- Risk / rollback: retry values lost when another change is saved. Page only;
  revert the commit.

### Slice 8: the design document

- Criteria: AC16
- Changes, `docs/DESIGN.md`, each place that describes these rules: the team spec
  and its validation; agent settings and "On the page"; the startup file; queue
  claims, `reserve_for_run`, and `take_back`; the run record; the hold;
  `/api/agents`; the dispatcher's launch step; the list of tests. Known limits:
  two authors after a build that moved halfway; going back to an older `factory`
  with a fallback set.
- Check: `grep -c fallback docs/DESIGN.md` -> more than on the base, then the gate
  commands
- Risk / rollback: text only.

## Gate commands

From `docs/sdlc/config.json`:

- `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`
- `cargo test --locked`

`tests/cycle.rs` alone takes about four minutes, so run the filtered checks per
slice and the whole suite at the end. `runs.rs` and `runner.rs` have no unit
tests yet: a filter on them proves something only once the slice added some. Clippy refuses more than seven arguments,
which `queue::take_back` already has. The gate does not run the page's script.

## Verification surface

- Runs: a `factory` with its own `FACTORY_HOME`, a private tmux server, and
  stand-ins through `FACTORY_CLAUDE_BIN` and `FACTORY_CODEX_BIN`, as
  `tests/cycle.rs` does. Read the run records, `events.jsonl`, and the arguments
  the stand-ins got.
- Page: the same hub in a browser, with run records of a main run, a fallback run,
  and one without the new values. Verify needs a probe of its own besides
  `page.mjs`.
- Never use the operator's factory home, hub, or tmux server.
- Not covered by stand-ins: how a real harness without credit behaves (non-goal).

## Follow-ups

Those in the spec. None added.
