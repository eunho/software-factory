# T-18: Fall back to the other harness when a role's own cannot do the run

## Problem

A role has one harness. When that harness cannot run (no credit, a broken
program), every item of the role fails until a limit sends it to a person. A
second try can change only the model or effort of the same harness.

## Outcome

A person can give each per-run role one fallback on the other harness. Work goes
on when the main harness cannot run it, and a judge never works on the harness
that built what it judges. Each run says what it ran on and why.

## Terms

- **Main**: the role's harness, model, and effort. **Fallback**: one more set of
  the three, on the other harness.
- **Failed start**: a run that ended `launch-failed`. **Taken back**: a run that
  ended `stalled`, because its session was gone or silent.
- **The same work**: the runs of one phase of one ticket that follow each other
  with no run of another phase, no answer, and no run that ended in another way
  (done, failed, blocked, handed off) between them. For an item that is not a
  ticket's phase: the runs of that item. The queue item may change: when a dead
  run had pushed its claim, the router replaces the item.
- **Cannot run**: the harness of the work's last run cannot run the work when
  that run was taken back, or when the last two runs were both failed starts on
  that harness.
- **Builder**: the harness on record for the ticket's latest build run, failed
  starts aside. **Barred**: the builder, for verify and review.

## Acceptance criteria

When the fallback is used:

- AC1 (repro): a role has a fallback and its main fails to start twice in a row.
  The next run of the work starts on the fallback, with the fallback's model and
  effort. After one failed start it is still the main.
- AC2: a run on the main is taken back. The next run of the work starts on the
  fallback, both when the dead run had pushed nothing (same item) and when it
  had pushed its `running` status (new item).
- AC3: when the fallback cannot run the work either, the next run starts on the
  main again, and so on until a limit is reached. After a single failed start
  the next run stays on the same harness. When the settings changed and the
  harness last used is no longer one of the role's two, it starts on the main.
- AC4: the limits count over both harnesses: `max_attempts` runs of the phase,
  or six failed starts in a row of the item, then a person. The limit of six
  counts for a ticket's work only: work without a ticket keeps today's
  behaviour and is tried on (changed by answer 1). The growing delay
  between failed starts counts over both too. The reason names each harness that
  was tried and what happened on it.
- AC5: other work starts on the main: the role's next item, rework after
  findings or a red gate, work resumed after a block, and work after an answer.
  This holds also when the run before it was on the fallback.

Judges:

- AC6: a verify or review run whose main is the builder starts on the fallback,
  at the first try. Any other starts on the main. So after a build on the
  fallback the judges' usual harness is barred, and after rework on the main it
  is used again. A pass from such a fallback run counts, and the ticket reaches
  ship.
- AC7: AC1 to AC3 never put a judge on a barred harness. When the harness that
  is left cannot run the work, it is tried again until a limit of AC4. The
  ticket then goes to a person, and the reason says also that the other harness
  built the code.
- AC8: when a judge has no harness that is not barred (its main is the builder
  and it has no fallback, or the seat has its own session on that harness), the
  ticket goes to a person before any run of the judge starts, once, with a
  reason that names the role, the harness, and the build run. A claim by hand is
  refused. Answering without a change asks again. Once the role has a harness
  that may judge, the answer starts the judge.

What is on record and shown:

- AC9: each run records the harness, model, and effort its session was started
  with, and for a fallback run the reason. A value left to the harness is not
  recorded. The record is right also when the settings change while the run is
  being started. The `run-started` event names the harness, and a fallback with
  its reason. Reasons are fixed text with harness names and run ids.
- AC10: the ticket's run list on the page shows harness, model, and effort of
  each run, and marks a fallback run as such with its reason. While a run is
  open, the agent list and the agent's page show what that run uses. Older run
  records without these values still show.
- AC11: what a per-run session is given to read at its start (prompt and startup
  file) names no harness or model other than its own.

Settings and team specs:

- AC12: a setting may hold `fallback` with `harness`, `model`, and `effort`; a
  seat in a team spec may hold `fallback` with `runtime`, `model`, and `effort`.
  Model and effort may be left out. Refused, naming the role, with nothing
  saved or started: the main's own harness, an unknown harness or effort, a
  model name that is odd or belongs to the other harness (settings, as for the
  main), and in a team spec a fallback on a seat that is not per-run. A setting
  still replaces the spec's values as a whole, the fallback included. The change
  counts from the next run.
- AC13: the settings page offers per-run roles a fallback (none, or the other
  harness with model and effort) in place of the two second-try fields. The
  model list works as the main's does ("Other…" included). Changing the main
  harness moves the fallback to the other one and empties its model. The lead
  gets no fallback.
- AC14: saving is refused only when the change takes away the last harness that
  may judge an open ticket's latest build. It is allowed when a judge's fallback
  may do it, and a ticket whose judge had no harness before does not block other
  changes.
- AC15: `retry_model` and `retry_effort` in settings and team specs still load
  and apply to runs on the main as today, rework included, also beside a
  fallback. A fallback run uses only the fallback's values. On the page they
  are no longer offered; a role that has them says so, and saving another change
  keeps them. Setting a fallback on the page removes them. Changing the harness
  empties the old retry model, as today.
- AC16: tests cover AC1 to AC9, AC12, AC14, and AC15, among them both cases, the
  judge rule after a fallback build, rework that stays on the main, and both
  harnesses failing. The page (AC10, AC13) is shown in a browser during verify.
  `docs/DESIGN.md` is updated in each place that describes these rules.
  `cargo test --locked` and the repository lint command pass.

## Must stay the same

- S1: a role without a fallback starts the same command, retries, and reaches a
  person as today. The one exception is AC8.
- S2: build and verify/review must have different main harnesses in a team spec
  and in the settings, with today's messages.
- S3: a verdict from a run on the builder's harness is refused when it is
  counted, whatever chose the harness.
- S4: launch policy, isolation wrapper, checkout, and prompt handling are the
  same on the fallback. No fallback run waits on a prompt.
- S5: `capacity` counts a role's runs on both harnesses together.
- S6: existing settings, team specs, instance records, and run records load.
- S7: failed starts are no attempts; a taken-back run is one.
- S8: the starter team has no fallback and keeps `retry_effort` for build.
  Bundled skills do not change.

## Non-goals

- A fallback for the lead or any seat that is not per-run, more than one
  fallback, and choosing a harness by cost (ticket).
- Noticing sooner that a harness has no credit. One that stays open and silent
  is taken back after `stale_minutes`, as today.
- Remembering across work that a harness is down: each new work tries the main
  first (ticket).

## Findings on the base

Checked on `2ca069f`, by reading the code and running the named tests:

- A retry is often a new queue item. When a run pushed its `running` status and
  died, its item can no longer start and the router queues another
  (`a_retry_gets_a_packet_for_what_the_dead_run_left`). Every phase pushes that
  status first, so counting take-backs per item, as the brief assumes, would
  miss the usual case.
- An answer to a held ticket also queues a new item
  (`a_session_that_never_starts_goes_to_a_person`).
- The runtime on a run record is read from the seat's record, while the command
  comes from the dispatcher's earlier copy of it. The two can differ.
- The check on saving looks at every open ticket, whatever the change was. With
  a fallback build and a judge without one, it would refuse all changes, also
  the one that repairs it for one judge at a time.
- The startup file is written at `up` and names a runtime and model. It is not
  updated when the settings change, so it can be wrong today.

## Decisions and assumptions

| Decision | Why | Authority |
| --- | --- | --- |
| Take-backs count for the same work, not the same queue item | See the first finding | ticket, case 1 |
| After the fallback also fails, the main is tried again | A reboot takes back healthy runs; a fallback that is not set up must not make a role worse than without one | factory default |
| Failures alone send a ticket to a person only at the limits, also when the other harness is barred | The ticket keeps the limits and counts them over both; one dead session is no reason to ask a person, and a role with a fallback should not ask sooner than one without | ticket; AGENTS.md |
| The latest build run decides who is barred, also when an earlier run on the other harness left code on the branch | The ticket names the latest build; with two harnesses the other choice is always a person | ticket |
| A build fallback without a judge fallback is allowed | The ticket checks the main harnesses as today and each run by itself; AC8 covers the rest | ticket |
| Old retry values and a fallback may stand together in a file | They speak of different runs, and the ticket keeps their meaning | ticket |
| A fallback set on the page replaces them | It takes their place in the settings | ticket |
| The spec key is `runtime`, the settings key `harness` | Each file already uses that word | factory default |
| A setting's fallback on a role that is not per-run has no effect | As the retry values and capacity do today | factory default |

## Open questions

None.

## Follow-ups

- Tell a person, or skip the main for a while, when a harness fails for several
  tickets in a row.
- Known limit to record in `docs/DESIGN.md`: after a build moved to the other
  harness halfway, the judge may share a harness with the author of the first
  part.

## Note for plan and build

T-17 also changes the dashboard script and `docs/DESIGN.md`. Merge the base
before touching either.
