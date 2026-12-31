# T-26: Cancel must not fail because the session is already gone

## Problem

Cancelling a ticket on the page sometimes shows an error although the ticket was
cancelled: `tmux kill-session failed: no server running on …`. A second try is
refused, since the ticket is closed by then. The test
`a_person_runs_a_project_from_the_page` fails now and then for this reason.

The fault is in the product, not in the test's timing. Cancel ends the run on
record and then stops its session. The hub's dispatcher stops the session of
every ended run too. Both look for the session, list its processes, and then kill
it. When the session goes away in between, the kill fails, and that is taken for a
real failure. A session that ends by itself in that moment has the same effect.

`factory down` has the same fault with a worse result: it stops half-way, the
instance stays `stopping`, and the other agents work on. The dispatcher and the
watchdog report an error where nothing is wrong.

## Outcome

A session that is gone counts as stopped, whoever ended it. Cancel says it worked
when it worked. An agent that could not be stopped is still an error.

## Terms

- **Stop**: what cancel, the dispatcher, the watchdog, and `factory down` do with
  a session. They look for it, list its processes, kill it, and wait until those
  processes are gone. The ones left after 5 seconds are killed.
- **Late**: the session was there at the look and gone at the kill.
- **Gone**: tmux says that the session is not there, or that no server runs.

## Acceptance criteria

A session that goes away during the stop:

- AC1 (repro): a person cancels a ticket whose agent is at work, and the
  dispatcher stops the session between cancel's look and cancel's kill. Cancel
  answers 200. The session is gone, the ticket is `wontfix`, none of its items is
  open, and its run is marked `session_closed`. This holds when it was the last
  session of the tmux server and when others are left. On the base cancel answers
  400 every time.
- AC2: the same holds when the session ended in any other way in that moment, for
  example by itself.
- AC3: whether the session is gone after the failed kill decides, not what the
  kill said. Besides `can't find session` and `no server running`, tmux can say
  `server exited unexpectedly` or `no current target`.
- AC4: when the dispatcher or the watchdog is late, its round reports no error for
  that, and the run is marked `session_closed`. The watchdog still queues the item
  again.
- AC5: when `factory down`, or Stop on the page, is late for a session, it goes
  on. The other sessions are stopped, `--force` releases the claims, the instance
  is `stopped`, and the exit code is 0.

What must not pass for a stop:

- AC6: cancel is late as in AC1, and the agent ignores the hangup. Cancel answers
  200 only when the processes it had listed are gone, after the usual 5 to 7
  seconds. On the base the agent lives on for 5 seconds after the answer.
- AC7: the kill fails and the session is still there. Cancel answers 400 with
  tmux's words. `factory down` fails and the instance stays `stopping`. The
  dispatcher reports the error and tries again in its next round. All as today.
- AC8: the kill fails and tmux cannot say whether the session is there, for
  example because of `Permission denied`. This is an error, as today. (A *first*
  look that fails still counts as no session, also as today.)

Tests and documents:

- AC9: tests with a stand-in for tmux force each order of AC1 to AC8, and AC1 goes
  through the hub as the page does. They wait for a state, never for a fixed time.
  Those for AC1 to AC6 fail on the base.
- AC10: what `a_person_runs_a_project_from_the_page` asks of cancel stays word for
  word: 200, the session gone right after it, every item `done`, and 400 for a
  second cancel. No retry, delay, or softer check is added there or in its
  helpers. 40 runs of it pass, 20 at a time. On the base about 1 in 13 failed.
- AC11: `docs/DESIGN.md` says what counts as stopped wherever it describes a stop,
  and lists the known limits below. `cargo test --locked` and the repository lint
  command pass.

## Must stay the same

- S1: a stop that reports success has waited for the processes it listed. One that
  survives even the kill is an error.
- S2: cancel first closes the ticket and ends its run on record, then stops the
  session. So nothing new starts, and the old agent cannot close its item.
- S3: a move that comes too late, such as a second cancel, is refused.
- S4: a run whose session is still there is not marked closed, and no other run of
  its item or ticket starts beside it.
- S5: sessions are named exactly. No other session is ever stopped instead.
- S6: without tmux, or when the first look finds no session, nothing changes.
- S7: the form of the records, the page, and the bundled skills do not change.

## Non-goals

- A tmux server for the factory alone (GitHub issue 31).
- Other words or a retry button for a cancel that really could not stop its agent.
- Stops of the same session that wait for each other (see Follow-ups).

## Findings on the base

Base `f42352a`, macOS, tmux 3.8a. `prototype/orders.py` forces each order on the
real binary, with a hub and a tmux server of its own for each:

```sh
python3 -I docs/sdlc/t-26/prototype/orders.py target/debug/factory   # 20 seconds
```

| Order | On the base | Wanted |
| --- | --- | --- |
| AC1 cancel, dispatcher first | 400 `no server running` | 200 |
| AC1 the same, other sessions left | 400 `can't find session` | 200 |
| AC2 cancel, session ended by itself | 400 | 200 |
| AC3 cancel, session ended, other words | 400 | 200 |
| AC4 dispatcher, session ended by itself | 1 error | no error |
| AC4 watchdog, session ended by itself | 1 error, item queued again | no error, item queued again |
| AC5 down, session ended by itself | exit 1, `stopping`, 2 other agents left | exit 0, `stopped`, none left |
| AC6 cancel, dispatcher first, agent ignores hangup | 400, agent alive for 5 s more | 200, agent gone |
| AC7 cancel, kill fails | 400, the next round stops the agent | the same |
| AC7 dispatcher, kill fails | errors, run not closed | the same |
| AC7 down, kill fails | exit 1, `stopping` | the same |
| AC8 cancel, kill fails, tmux cannot be asked | 400 | the same |

- Without any help the page test failed 2 of 30 times here, both with this error,
  and 1 of 8 times in triage, where the message was not kept.
- Of 240 late kills of a server's last session, 10 got the other words of AC3. A
  look right after them gave a clear answer each time.
- The table can be met, and it tells a good change from a bad one. This was tried
  in a throwaway copy. One more look after a failed kill, then the usual wait, met
  every row, and 40 of 40 runs of the page test passed. The shortcut "the kill
  failed and no session is found, so it is done" failed AC6 and AC8: cancel
  answered 200 while the agent was still at work.

Not checked: Linux.

## Decisions and assumptions

| Decision | Why | Authority |
| --- | --- | --- |
| A session that is gone when the kill fails counts as stopped | Its end is what the caller wanted | triage assumption |
| Every caller is covered, not cancel alone | They share the fault, and `down` leaves agents at work | triage brief, findings |
| A look after the failed kill decides, not the kill's words | 10 of 240 late kills had other words | findings |
| Gone needs a clear answer from tmux | Otherwise cancel says 200 while the agent works on | triage assumption, findings |
| A late caller waits for the processes it listed, and need not wait for ones it had no time to list | The one that ended the session waits for them and kills them. It matters only when the agent also ignores the hangup, for about 5 seconds | `AGENTS.md`: two independent failures at once are minor |
| A session that went away during the stop is reported as stopped, not missing | It was there when the stop began | factory default |
| The forced orders are kept in `prototype/` | Later steps can repeat them on the changed binary | factory default |

## Open questions

None.

## Follow-ups

Known limits to record in `docs/DESIGN.md`:

- An agent ignores the hangup and two parts of the factory stop its session at
  once. The later one can return about 5 seconds before the agent is gone, if it
  came after the session had closed (as today) or had no time to list the
  processes (an error today). The other one still ends the agent.
- A ticket is cancelled in the instant between the reservation of its triage run
  and the start of the session, a fraction of a second. Cancel answers 200, the
  agent starts afterwards, and nothing stops it, not even `factory down`, because
  its run is already marked closed. It cannot close its item. A person has to end
  the session. By reading, the other steps are safe: they hold the ticket's lock
  until the session has started. The order `cancel before the session starts`
  shows the gap.

Later work: close the second gap. It is a fault of its own and older than this
ticket.

## Note for plan and build

- One function in `src/supervise.rs` stops a session for all callers. The trial
  changed about 20 lines there and nothing else.
- A tmux server that is just ending may give no clear answer for an instant. Look
  again for a moment before that counts as an error.
- Cancel is the late one every time when it starts right after a round of the
  dispatcher, which ends by writing `state/tick.json`, and its kill is held until
  the session is gone. With fixed delays the dispatcher sometimes looked first.
- Put the stand-in on the `PATH` of the child process. Changing it in the test
  process would reach the tests that run beside it.
- Agents run inside a tmux server, and `TMUX` wins over `TMUX_TMPDIR`. Unset it in
  every test and command, and never end a whole server.
- `docs/DESIGN.md` describes stops under `down`, `session_closed`, the page's
  `cancel`, and steps 3 and 4 of the dispatcher loop.
- T-22 also changes `tests/cycle.rs` and `docs/DESIGN.md`, but not the stop. Merge
  the base before touching either.
