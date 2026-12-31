# Plan: T-24

Wait for usage limits to reset instead of using up tries.

Written against the base at `f47765e` (T-18 merged). The ticket branch still
starts at `979e773`: build merges the base first. Every name below is from the
base, not from the ticket branch.

## Approach

One new module, `src/limits.rs`, does two things and nothing else knows the
formats of the programs:

1. **Read a session file** and say whether the session *now stands* at a limit
   stop: `Stop {harness, kind, at, until: Option}`.
2. **Keep the pauses** in `$FACTORY_HOME/state/pauses.json`, one entry for each
   harness, for all projects.

The rest is small changes at existing seams:

| Seam | Change |
| --- | --- |
| `agent::run_command`, `supervise::start_seat` | Claude Code gets `--session-id <uuid>` |
| `watchdog::sweep` | before `never_started` and `stall_reason`: is the run at a limit stop? |
| `queue` | `release_limited`, a sibling of `release_launch` |
| `runs::setup` (inside `begin`, under the queue lock) | the one place that decides start or wait |
| `runner::dispatch` | asks the same decision first, to spare git reads |
| `sdlc` router and packet | limit stops do not count in `attempts` |
| `dashboard`, `hub`, `actions`, `web/app.js` | show a pause and end it |

### Design rules that hold in every slice

**Reading.** A forward state machine per file, over complete lines only. A
process-wide map keeps `(offset, state)` for the files of open runs, so each
round parses only new bytes; a file shorter than its offset is read anew, and
entries of closed runs are dropped. `serve --once` reads a file once. A line
counts only by its own top-level fields, so quoted text cannot match. Any read
or parse problem gives "no stop" (S1).

- *Claude Code.* Skip `isSidechain: true`. A refused request of a known type
  sets the stop. Every later `assistant` record replaces that state: another
  refusal is a new stop, anything else clears it. `usageLimitNote` sets or
  clears the wrap-up mark. The turn has ended at `type: "system"`,
  `subtype: "turn_duration"`; with the mark set, that is a stop of the 5-hour
  kind with no time. An `assistant` record after it clears stop and mark.
- *Codex.* `event_msg` / `task_complete` (also `turn_complete`, its other name
  in the source) with one of the five errors below sets the stop; a later
  `task_started` clears it. The newest `token_count` with windows is kept beside
  it, and the newest one of any form. One with a `limit_name` is not used for
  windows, and a stop whose newest `token_count` has a `limit_name` is no stop
  (AC7).
- The Codex errors: `usage_limit_exceeded`, `api_key_spend_limit_exceeded`,
  `project_spend_limit_exceeded`, `organization_spend_limit_exceeded`,
  `gateway_spend_limit_exceeded`. Not `rate_limit_exceeded`,
  `session_budget_exceeded`, or `server_overloaded`. Some other errors are
  objects, not strings.

**Which file.** `Run.agent_session` (new, optional) holds the session's id.

- Claude Code: made at the start, a version 4 UUID from `/dev/urandom` (as
  `actions::page_key` reads it). The file is `projects/*/<id>.jsonl`; look into
  each folder, do not rebuild its name.
- Codex: found by its first typed prompt, then stored. **Checked for this plan**
  on 43 files of 0.179.0: there is no `user_message` event. The prompt is a
  `response_item` with `payload.type: "message"`, `role: "user"`, and the text in
  `content[0].text`. It was the *second* such record; the first is written by
  the program. So: among the user messages before the agent's first own record,
  one equals the launch prompt exactly. It stood within the first 140 KB; stop
  looking after 1 MB. Look only in day folders from the day before the start to
  today (names are local time), at files not older than the start, and skip a
  `session_meta` with `forked_from_id`. The prompt comes from one function that
  the launch uses too.
- Folders: `CLAUDE_CONFIG_DIR` else `~/.claude`; `CODEX_HOME` else `~/.codex`.
  `team::known_models` reads `CODEX_HOME` itself today; let it share the helper.

**The pause record.** For each harness: the current pause (`kind`, `since`,
`until`, `known`, the run or seat that showed it), the last delay and the end of
the last pause with an unknown time, `ended_by_person_at`, the last stop handled
for each on-demand seat, and the on-demand seats that still have to be told to go
on. Changed under its own lock file, written with `write_json`. Lock order:
queue lock, then this one, never the other way. A pause is over when `until` has
passed; nobody has to end it.

**From stop to pause** (one pure function with `now` as an argument):

1. A stop at or before `ended_by_person_at` pauses nothing.
2. `until` is the time on record if it is later than the stop and at most 32
   days after it. Otherwise `known` is false and `until` is the stop plus the
   delay. Both count from the stop, not from when it was noticed, so a stop
   noticed late pauses nothing and its item starts at once (AC9).
3. The delay is 5 minutes. It is twice the last one, at most 2 hours, when the
   run started at or after the end of the last pause with an unknown time and no
   run on that harness has ended in another way since that pause began. Ask the
   run records of all projects for that; no hook at `runs::end`. `launch-failed`
   is not "another way": no harness ran.
4. Into a pause that still holds: a known time replaces an unknown one, of two
   known times the later stays, an unknown one changes nothing. `since` stays.

**Ending the run.** In this order: write the pause, `queue::release_limited`,
kill the session, set `session_closed`. `release_limited` puts the item back to
`queued` only while that run holds it, leaves `retries` alone, writes a history
note of fixed words, and ends the run with the new outcome `usage-limit`.
`close_orphan_runs` recognises the note (as `is_release` does), so a crash
between two steps never turns the stop into `stalled`. A crash earlier than that
repeats the step in the next round with the same result. The run id fences the
old session before it is killed. `runs::still_running` guards the next start by
ticket today; make it guard by item too, for work without a ticket (AC9).

**`launch-failed` in the code.** Treat `usage-limit` like it in
`runs::is_attempt` and `dashboard::place` (tries). Do **not** in `runs::builder`,
`proof::run_series`, `proof::misreported`, `sdlc::settle_acknowledged`, and
`sdlc::standing` (S3). `runner::launch_failures` needs no change: a run that
reached a limit did start.

## Slices

Each ends green and committed, with its part of `docs/DESIGN.md`. Tests named
`limits_…` go into `tests/cycle.rs`; those with sessions use the real tmux and
the two stand-ins, as T-18's do. Stand-in records use invented ids and times.

### Slice 1: a refused Claude Code run pauses the harness and starts anew after the reset

- Criteria: AC1, AC2, AC9 for Claude Code; AC5 (which times count); AC6, AC7 for
  Claude Code; AC8; AC19 (record); S1, S6, S7.
- Changes: merge `origin/main`. `limits.rs` with the Claude Code reader and the
  pause record; `Run.agent_session`; `--session-id` before the prompt in
  `run_command`; detection in `sweep`; `release_limited` and its note; the wait in
  `setup` and `dispatch`. A wait is an outcome of its own through `begin` and
  `reserve_for_run` (`Ok(None)`, nothing written), never an error: errors reach
  `hold_if_unjudgeable` and the tick's error list. It applies to per-run starts
  only; claims by hand and `execution: seat` stay as they are. An unreadable
  record is one tick error and no pause. Events `harness-paused` and
  `run-limited` name harness, kind, times, and references only.
- Test support: `fake-harness` takes the id from `--session-id` and writes a
  first record into `user-home/.claude/projects/x/`; a helper appends records.
- Check: `cargo test --locked limits` -> passes, with these cases: 5-hour and
  weekly; item queued, session gone, `retries` unchanged; nothing starts in a
  second project on the same harness; a session at work there is left alone; a
  time in the past starts a new run in the same round; times before the stop and
  33 days after it are not known; the same record inside a prompt, an agent's
  text, and a tool result; a stop followed by more work; a subagent's stop;
  `seven_day_opus`, an unknown type, an overload error; a missing file and a
  broken one are taken back after `stale_minutes` and counted; a new process
  reads the same pause; a damaged record is reported and starts work; run records
  without the new field load.
- Risk / rollback: the riskiest seam, so first. A wrong match would stop all
  projects; the exact fields and the AC6 cases guard it. Reverting the commit
  leaves `pauses.json` and one extra field that older versions ignore.

### Slice 2: the same for Codex, with the time from its windows

- Criteria: AC1, AC2, AC6, AC7, AC9 for Codex; AC4.
- Changes: the Codex reader; finding the file by the prompt and storing its id;
  the time from the run's own file, else from earlier factory runs on Codex in
  any project. For those, go by the file's last change, newest first, and stop
  once the next file is older than the newest record found. Runs from before this
  version have no id and are found by their prompt too. This search runs only when
  a stop is handled. Kind by `window_minutes` (300, 10080), not by position;
  without a full window by `rate_limit_reached_type`, else not known.
  `used_percent` can exceed 100.
- Test support: `fake-codex` writes a day folder and file with `session_meta`,
  the program's own user message, and the prompt it was given.
- Check: `cargo test --locked limits_codex` -> passes: a full 5-hour window; a
  full weekly one; both full gives the later; empty windows after a full one in
  the same file; the time only in an earlier run's file, and the newest of two;
  no full window at all; credits and spend kinds; each of the five errors; a full
  window without a stop pauses nothing; a `limit_name`; another session's file
  that quotes the prompt; a fork.
- Risk / rollback: the format of a stop by a window alone was not seen in a real
  file, only in the source. An unknown form falls back to today's behaviour.

### Slice 3: wrap-up, and a growing delay when the time is not known

- Criteria: AC3, AC5, AC19 (delay).
- Changes: the wrap-up mark and the end of the turn; rules 3 and 4 above.
- Check: `cargo test --locked limits_unknown` and
  `cargo test --locked limits_wrap_up` -> pass: wrap-up with the item open; wrap-up then `release`; an item
  completed during wrap-up ends `done` and pauses nothing; a wrap-up turn still
  going on; 5, 10, 20, 40, 80, 120, 120 minutes; three runs stopped together count
  once; back to 5 after a run that ended `done`, also when read by a new process;
  a known time replaces an unknown one.
- Risk / rollback: an agent that ends its turn to wait for its own background
  work during wrap-up is stopped too. The spec wants that; pushed work is kept.

### Slice 4: a limit stop is no try, anywhere

- Criteria: AC10, S3.
- Changes: `is_attempt` leaves `usage-limit` out, which also keeps `retry_model`
  away. `same_work` goes on through it, and `fallback_reason` does not see it.
  Before `route_status` (called in two places, `sdlc.rs:1679` and `:2614`), take
  the phase's limit stops since the latest answer off `attempts` in a copy of the
  status. Taking off too much is safe: `runs::attempts` holds the same limit from
  the run records. `packet_text` tells the next agent, when the phase had such
  stops: how many, that they are no tries, and to set `attempts.<phase>` to
  `runs::attempts + 1`, whatever `status.json` says, and not to block for the
  limit. It is a plain note, not a `Factory route:` line. Its takeover sentence
  says "Count this attempt" today; it must not contradict the note.
  `in_words` says "1 stopped by a usage limit".
- Check: `cargo test --locked limits_tries` -> passes: five stops in one phase
  with `max_attempts` 3, each with a pushed `running` and a raised count, and the
  ticket still goes on, with no item for a person; then three real take-backs do
  reach a person; the packet's number; `retry_model` unused after a stop; a build
  stopped after a push is still the builder for the judge rule, its changes are
  still checked, and the answers it saw still count.
- Risk / rollback: this touches the attempt cap. The existing cap tests must pass
  unchanged.

### Slice 5: the fallback takes over, judges and builds keep their rule

- Criteria: AC12, AC13, AC14, AC15, S2.
- Changes: `setup` first chooses as today, then looks at the pauses. Choice
  paused: take the role's other harness when it has one that is neither barred
  nor paused. For the build phase only, also require that every verify and review
  seat of the project has a harness other than that one (paused or not: it then
  waits). Otherwise wait, naming the harnesses waited for. A new field on the run,
  `paused`, names the harness it avoided; on the fallback, `fallback` holds the
  reason too. A run that avoided a pause does not count as evidence in
  `fallback_reason`, in either direction, but does not end the row of the same
  work. So the work returns to the harness T-18 would choose once the pause is
  over.
- Check: `cargo test --locked limits_fallback` and `cargo test --locked fallback`
  -> pass: a build moves to the fallback and names the paused harness; new work
  after the pause is on the main; the fallback paused after a take-back moves to
  the main; a judge whose other harness built the code waits; a build waits when
  the judges have no fallback; a role without a fallback waits; both paused:
  nothing starts, no error, and no item for a person; T-18's tests unchanged.
- Risk / rollback: a judge on the builder's harness would break a rule of the
  factory. The barred harness is taken out before any pause is looked at, and
  `proof` still refuses such a pass.

### Slice 6: the lead waits, and is told once

- Criteria: AC11; AC1 (an on-demand seat's session).
- Changes: `start_seat` adds `--session-id` to the seat's stored command (after
  the prompt; confirm that the program accepts that, without sending a request)
  and keeps the id and the start time on `SeatState`. The Codex file is the newest
  whose prompt fits and that is not older than that start. `sweep` also reads
  those sessions: a new stop pauses the harness, releases an item the seat had
  claimed as in slice 1, and leaves the session alone. `start_on_demand`,
  `nudge_item`, and `supervise::send` do nothing for an on-demand seat on a paused
  harness; `send` says why. What was held back puts the seat on the list in the
  pause record. After the pause, `dispatch` starts the seat, or types one fixed
  line into its live session, when an item still waits for it (for the lead also
  one for a person), and takes it off the list. That start ignores `started_for`.
- Check: `cargo test --locked limits_lead` -> passes: a stop pauses and keeps the
  session; no keys are sent during the pause with a new question; one line after
  it, not two; none when nothing waits; a lead without a session is started after
  the pause, also for an item it was started for before; the same stop is handled
  once over many rounds and after a new process.
- Risk / rollback: a person may type `/clear`, which begins another file. The
  lead's stop is then not seen; add it to the known limits.

### Slice 7: the page shows the pause, and a person can end it

- Criteria: AC16, AC17, AC18, AC20.
- Changes: `pauses` in the board's JSON (harness, kind, since, until, known; only
  those that hold). `Work.waits_for` in `dashboard::place` for a queued item, from
  the same decision as slice 5, worked out only while something is paused. Home
  gets a card for each pause, and the sentence that nothing starts, and until when
  (the earlier end), when both are paused. An unknown time reads "not known", with
  the time of the next try. Rows on Home and the ticket's page say what the ticket
  waits for. `TONE` gets `usage-limit`, shown as "usage limit". The action
  `harness` with `{harness, to: "resume"}` drops the pause and sets
  `ended_by_person_at`; `perform` wakes the dispatcher already. The key and the
  refusal of agents come from the existing doors. Event `harness-resumed`.
- Also: read `docs/DESIGN.md` through once against the spec. Places: module map,
  home layout, Queue, Runs, Fallback, Router and advance, Events, the endpoint and
  action tables, the board's JSON, Dispatcher loop, Invariants, Tests, and the
  four known limits of the spec.
- Check: `cargo test --locked limits_page` -> passes: board and ticket JSON, tries
  without the stop, resume with the key, without it (403), as an agent (refused),
  an old stop after a resume does not pause, a new one does without a try. Then
  the gate commands.
- Risk / rollback: T-20 and T-22 change the same files. Merge the base again
  before this slice.

## Gate commands

- `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`
- `cargo test --locked`

## How verify drives it

- A private `FACTORY_HOME`, `HOME`, and `TMUX_TMPDIR`, with `FACTORY_CLAUDE_BIN`
  and `FACTORY_CODEX_BIN` set to stand-ins as in `tests/cycle.rs`. A real hub
  (`factory serve`) at the default poll time shows AC1's minute and AC9's two
  minutes on the clock, with a reset time some minutes ahead.
- The page in a browser: one harness paused, both paused, an unknown time, a
  waiting ticket, its run list, and ending the pause with and without the key.
- Restart of the hub: `factory daemon stop` and `start` during a pause.
- No request goes to a provider, and the real session folders are not touched.

## Follow-ups

- Seats that keep one session (`execution: seat`), from the spec.
- Confirm a Codex stop by a window alone on a real file once one occurs.
