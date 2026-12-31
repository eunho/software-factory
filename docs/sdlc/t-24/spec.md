# T-24: Wait for usage limits to reset instead of using up tries

## Problem

Claude Code and Codex stop when a usage limit is reached. The session stays open
and silent. The factory takes the run back after `stale_minutes`, starts it on
the same harness again, and counts a try each time. After three a person is
asked, and nothing names the limit.

On 2026-12-28 this happened to 13 runs, about 30 minutes each, and sent a ticket
to a person six times.

## Outcome

The factory notices the stop from what the program records, pauses that harness
for all projects until the limit resets, and then goes on by itself. No try is
used up. A role with a fallback uses it meanwhile. The page says which harness is
paused, since when, and until when, and a person can end the pause.

## Terms

- **Limit stop**: a run or an on-demand seat's session stopped because its
  harness reached a usage limit. "Sources" says how it is recognised.
- **Pause**: no run starts on a harness. It holds for every project of this
  factory home, and has a kind, a start, and an end.
- **Kind**: 5-hour limit, weekly limit, spend limit, credits used up, or not
  known.
- **Main**, **fallback**, **failed start**, **taken back**, **the same work**,
  **cannot run**, **builder**, **barred**: as in T-18.

## Sources

Both programs write one JSON record per line to a session file. Only the fields
named here count, at the top level of a record in the run's own file. Screen
text and message text are never used. Neither format is a promised interface;
these were checked with Claude Code 2.1.358 and Codex 0.179.0.

Claude Code: `projects/<folder>/<session id>.jsonl` in `~/.claude` or
`CLAUDE_CONFIG_DIR`. The factory chooses the id with `--session-id`, so the file
is known.

- **Refused request**: `type: "assistant"`, `isApiErrorMessage: true`,
  `error: "rate_limit"`, `apiError: "usage_limit_reached"`, and `quotaLimits`
  with `rateLimitType` and `resetsAt` (Unix seconds). `five_hour` is the 5-hour
  limit, `seven_day` the weekly one, `overage` a spend limit.
- **Wrap-up**: when the 5-hour limit is reached in the middle of a turn, a
  record with `isMeta: true` and `usageLimitNote: "wrap_up"` tells the agent to
  finish soon. The turn then ends in the normal way, with no error and no reset
  time. `usageLimitNote: "release"` takes the note back.
- **Goes on by itself** after the reset, as a new turn in the same session. It
  does not when the reset is more than 24 hours away, after repeated limit
  stops, or when the setting is off. So the factory cannot rely on it.

Codex: `sessions/<year>/<month>/<day>/rollout-<time>-<id>.jsonl` in `~/.codex` or
`CODEX_HOME`. The id cannot be chosen. The run's file is the one whose first
typed prompt is the run's launch prompt, which names the run.

- **Stop**: an `event_msg` of type `task_complete` whose
  `error.codex_error_info` is `usage_limit_exceeded`, or one of the
  `…_spend_limit_exceeded` values the program also treats as a usage limit.
- **Reset time and kind**: not in the stop. `token_count` records hold
  `rate_limits.primary` (300 minutes, the 5-hour limit) and `secondary` (10080
  minutes, the weekly one), each with `used_percent` and `resets_at`. When
  credits are used up too, the last record has empty windows, and the time stands
  only in an earlier run's file. Without a full window,
  `rate_limits.rate_limit_reached_type` tells used-up credits
  (`…_credits_depleted`) from a spend limit (`…_usage_limit_reached`).
- **Goes on by itself**: not seen, and nothing in its source does it.

## Acceptance criteria

Noticing a limit:

- AC1 (repro): a run on either harness makes a limit stop. Within a minute, at
  the default poll time, the run has ended as stopped by a usage limit, its
  session is gone, its item waits in the queue, and the harness is paused. Today
  it is taken back after `stale_minutes` and counted.
- AC2: this holds for the 5-hour and the weekly limit, on Claude Code and on
  Codex. The pause ends at the reset time on record.
- AC3: a Claude Code turn that ended after a wrap-up note, with the item still
  open and no release, is a limit stop with an unknown time. A run that completed
  its item during wrap-up is done as usual.
- AC4: for Codex the time is the `resets_at` of the window at 100 percent, from
  the newest record that has windows: in the run's own file, or else in the file
  of an earlier factory run on Codex. When both windows are full, the later time
  counts. A full window without a stop pauses nothing.
- AC5: a time counts only when it is later than the stop and at most 32 days
  after it. Without one the harness is paused for 5 minutes. When a run started
  after such a pause makes a limit stop and the time is still not known, the next
  pause is twice as long, up to 2 hours. Several runs stopped by the same limit
  lengthen it once. It starts at 5 minutes again after a run on that harness
  ended in another way.
- AC6: a limit message or an exact copy of such a record in a prompt, an agent's
  text, a file, or a tool's output pauses nothing. Nor does another session's
  file, a stop after which the same session worked on, or a stop that was
  already handled.
- AC7: limits of one model (`seven_day_opus`, `seven_day_sonnet`, a Codex
  `limit_name` for one model), kinds not named above, short-term rate limits, and
  an overloaded server pause nothing. They are handled as today.

While a harness is paused:

- AC8: no run starts on it, in any project. Sessions already at work are left
  alone and end only by their own limit stop.
- AC9: work goes on by itself, not before the reset and within two minutes after
  it (or after the hub is back), always with a new run. A stop that is noticed
  after its reset leads to a new run at once. The old session is gone before the
  new run starts, so the two never work on the same item, also when the old one
  was about to go on by itself. Pushed work is kept and taken over.
- AC10: a limit stop is no try, no failed start, and no retry (`retry_model`),
  and does not make a harness "cannot run". A ticket with more limit stops than
  `max_attempts` in one phase, each of which had pushed `running`, still goes on.
  Neither the count in `status.json` nor what the next run is told about its
  tries sends it to a person.
- AC11: the lead, as every `on-demand` seat, is not started on a paused harness,
  and nothing is typed into its session. Its own limit stop pauses the harness
  too. Its session is not ended, since a person may be using it. After the pause
  it is started, or told once to go on, when items still wait for it.

Fallback:

- AC12: the harness is chosen as in T-18. When that one is paused, the run starts
  on the role's other one, if it has one that is neither barred nor paused. The
  run is marked with the reason, which names the paused harness. New work after
  the pause starts on the main again.
- AC13: a judge never starts on the builder's harness because of a pause. It
  waits, as does a role without a fallback.
- AC14: a build does not switch because of a pause when verify or review would
  then have no harness that may judge. It waits.
- AC15: when both harnesses are paused, everything waits, however long. No item
  or ticket goes to a person only because of a limit or because it waited.

The page and the person:

- AC16: Home shows each paused harness with the kind of limit, since when, and
  until when. When the time is not known, it says so and shows when the next try
  is. When both are paused, it says that nothing starts, and until when.
- AC17: each ticket that waits for a pause says so where its state is shown (Home
  and the ticket's page), with the harness and the same times. The ticket's run
  list shows a limit stop as such, not as `stalled`, and does not count it as a
  try.
- AC18: a person can end a pause on Home. Waiting work then starts in the next
  round. Limit stops from before that moment do not pause again. A new one does,
  again without using up a try. Like other changes on the page this needs the
  page's key, and agents are refused.
- AC19: a pause, its end, and the growing delay survive a restart of the hub and
  an update. A record of the pauses that cannot be read is reported and counts as
  no pause, so nothing waits without end.
- AC20: tests with stand-ins that write the records of both programs cover AC1 to
  AC15, AC18, AC19, S1, and S3: both harnesses, both kinds of limit, wrap-up, an
  unknown time, the fallback, the judge rule, both paused, and quoted text. The
  page (AC16 to AC18) is shown in a browser during verify. `docs/DESIGN.md` is
  updated in each place that describes these rules. `cargo test --locked` and the
  repository lint command pass.

## Must stay the same

- S1: a run that goes silent without a limit stop is taken back after
  `stale_minutes` and counted, as today. So is one whose session file is missing,
  unreadable, or in an unknown form.
- S2: T-18's rules, limits, and reasons when no harness is paused.
- S3: a run stopped by a limit may have pushed work. The checks of who built,
  what a phase changed, and which answers were seen still count it, as they count
  a run that was taken back.
- S4: launch policy, isolation wrapper, checkout, and prompt handling. No run
  waits on a prompt.
- S5: nothing is asked of an agent, and no request goes to a provider to learn
  the usage. The try after an unknown time is a run of waiting work.
- S6: existing settings, team specs, instance records, and run records load.
- S7: events, run records, and the page hold only the harness, the kind, times,
  and references. Nothing else from a session file is copied, shown, or logged.
- S8: a project that a person paused stays paused when a harness's pause ends.
- S9: bundled skills do not change.

## Non-goals

- Slowing down before a limit, choosing a harness by cost, limits of single
  models (ticket).
- Reading sessions that the factory did not start.
- Pauses by account, or shared between computers.
- Seats of custom teams that keep one session for all items (`execution: seat`).
  They behave as today.

## Findings on the base

Checked on base `979e773` and on T-18's branch at `1e11380`, by reading the code,
this factory's records, and the session files on one computer. No request was
sent to a provider.

- Seen in session files: Claude Code's refused request for `five_hour`,
  `seven_day`, and `overage`, its wrap-up note, and its going on by itself; for
  Codex 19 stops, all with credits used up and empty windows. **Not seen**: a
  Codex stop by a window alone, of hours or a week. Its source at
  `rust-v0.179.0` writes the full window as a `token_count` just before the turn
  ends, and its own test `usage_limit_error_emits_rate_limit_event` expects that.
- The wrap-up form leaves no error record, so a check for errors alone would
  miss it. The next run is refused at once, and that record has the time.
- One Codex run worked on for ten minutes with a full window, on credits.
- Tries are counted twice: from run records, and in `attempts` in `status.json`,
  which agents write. The router sends a ticket to a person on either. The
  takeover packet tells the next agent to count an interrupted run.
- Lines typed into the lead's stopped session made it hit the limit again three
  times. The program stops going on by itself after repeated hits.
- `CODEX_HOME` is already honoured in one place, `CLAUDE_CONFIG_DIR` in none.
- The test suite already runs stand-ins for both programs with their own home
  folder, so they can write session files.

## Decisions and assumptions

| Decision | Why | Authority |
| --- | --- | --- |
| One ticket, not split | The parts need each other, and each merge needs a person | factory default |
| The session file is the source, not a hook or the screen | A hook fires on errors only and misses wrap-up; screen text can be quoted | ticket |
| After a limit stop always a new run | Going on by itself is not dependable, and one rule fits both harnesses | ticket leaves it open |
| The lead keeps its session | A person may be talking to it, and it is one session either way | factory default |
| Spend limits and used-up credits count too | Every Codex stop seen was recorded that way, while a window was full | findings |
| A time from an earlier Codex run may be used | For eight of nine runs it stands nowhere else | findings |
| 32 days as the longest time | The longest limits seen are monthly | findings |
| 5 minutes, doubled up to 2 hours | A refused start costs little; two hours is a short wait next to a week | factory default |
| An unknown form never pauses | A wrong pause would stop all projects | brief |
| A build waits when no judge would be left | Otherwise the pause sends the ticket to a person | ticket |
| An unreadable record counts as no pause | The next limit stop writes it anew without using up a try | factory default |

## Open questions

None.

## Follow-ups

Known limits to record in `docs/DESIGN.md`:

- An isolation wrapper that hides the session files, or a harness folder the hub
  does not know, keeps today's behaviour. So does a new version of a program that
  changes the records.
- An agent that blocks its item itself during wrap-up asks a person, as any
  block does.
- With `CLAUDE_CODE_RETRY_WATCHDOG` set, Claude Code waits inside a request and
  records no stop.
- In a project that a person paused, a limit stop is noticed when it is resumed.

Later work: cover seats that keep one session (`execution: seat`).

## Note for plan and build

- T-18 must be on the base first; this builds on its fallback, judge rule, and
  run records. If it is not merged when plan starts, block the item with
  `factory queue block <id> --reason "<reason>" --on T-18`.
- T-20 and T-22 also change the page and `docs/DESIGN.md`. Merge the base before
  touching either.
- The code names `launch-failed` in about a dozen places. A limit stop is treated
  like it only where tries are counted, not in the checks of S3.
- Session files reach several megabytes. Do not read whole files in every round.
- Records of a Claude Code subagent (`isSidechain`) are not the run's stop.
- Stand-in records use invented ids and times, never copies of real ones.
