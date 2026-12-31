# Plan: T-26

## Approach

All stops go through `tmux_kill_session` in `src/supervise.rs`, so the product
change is one place, about 30 lines. When the kill fails, look again:

| The look after a failed kill | Result |
| --- | --- |
| tmux says the session is gone | Go on to the usual wait for the listed processes, then `Ok(true)` |
| the session is there | Error at once, with the words of the kill, as today |
| no clear answer | Look again every 50 ms for up to 2 seconds, then the same error |

- "Gone" is a failed `has-session` whose error starts with `can't find session`
  or `no server running on`, or is `error connecting to … (No such file or
  directory)`. tmux 3.8a gives the last one when its socket file is missing, which
  also means no server. Everything else, such as `Permission denied`, `server
  exited unexpectedly`, or a tmux that cannot be started, is no clear answer.
- Do not use `tmux_has_session` or `session_alive` for this look: the first takes
  no answer for gone, the second takes every failure for gone.
- A late caller must not return early. It goes through the same wait and the same
  `kill -KILL` as a caller whose kill worked (AC6, S1).
- The first look, `session_processes`, and all callers stay as they are.
  `watchdog::stop_session`, the dispatcher, `cancel`, and `down` are right once
  the shared function is.

The tests go into `tests/cycle.rs`, with a stand-in for tmux.

- The stand-in is a shell script in a `bin` folder under the cycle's private tmux
  folder. Only the child process under test gets it on `PATH`. The test's own
  `cycle.tmux` calls use the real tmux. It acts on one named session, once, and
  passes all other calls on. `prototype/tmux` is the model; the tests keep their
  own copy and do not read `docs/`.
- `Hub::start` calls a new start function that also takes the poll time and extra
  environment. `Hub::start` itself keeps its poll of 1 second and adds nothing.

**Force "dispatcher first" without timing.** The prototype starts cancel right
after a round of the hub's dispatcher, which is only likely to give the order.
The tests use this instead:

1. Start the hub with a poll of 3600 seconds and the stand-in on its `PATH`.
   Start the run with `cycle.tick()`, so the hub's own dispatcher does nothing.
2. Post the cancel from a second thread. The stand-in makes a file `held` when the
   kill arrives, and waits until the session is gone.
3. When `held` is there, run `cycle.tick()` with the real tmux. It is the
   dispatcher's own code in another process, and it stops the session.
4. Cancel's kill then goes on and fails.

Tried on the base with a changed copy of the prototype: 9 of 9 runs gave the
wanted order (last session, others left, agent ignores the hangup) and the 400.

## Slices

### Slice 1: cancel answers 200 when the session is gone, and only then

- Criteria: AC1, AC2, AC3, AC6, AC8, cancel's part of AC7, S1, S2, S4, S5
- Changes: `tmux_kill_session` and the look in `src/supervise.rs`; the stand-in,
  the hub start function, and the tests in `tests/cycle.rs`.
- Tests, written first. Each name starts with `late_stop_`:
  - AC1, last session of the server, and again with another session left: 200,
    session gone, ticket `wontfix`, no open item, `session_closed` true. The other
    session is still there (S5).
  - AC2: the stand-in ends the session just before the kill. 200.
  - AC3: the same, and the kill says `server exited unexpectedly`, or `no current
    target`. Once more with the first look after it also unclear. 200.
  - AC6: AC1 with the harness of `a_stopped_session_leaves_no_process_behind`,
    which ignores the hangup. Read the process states in the cancel thread, right
    after the answer: none is alive.
  - AC7: the kill fails once. 400 with the stand-in's words, the session is there,
    the run is not closed. The next `cycle.tick()` stops the agent and closes it.
  - AC8: the kill fails and `has-session` says `Permission denied` until the test
    removes a file. 400, the agent is alive.
  - In `supervise::tests`: a table of tmux's words and what each one means.
- Check: `cargo test --locked --test cycle late_stop_` and
  `cargo test --locked --lib supervise` -> all pass. Before the change to
  `src/supervise.rs`, the tests for AC1, AC2, AC3, and AC6 fail with 400, and those
  for AC7 and AC8 pass. Record both runs in `build.md`.
- Check that the tests see the wrong shortcut: with "the kill failed and
  `tmux_has_session` is false, so return `Ok(true)`" in a throwaway copy, AC6 and
  AC8 fail.
- Risk / rollback: a stop that says it worked while the agent lives on. AC6 and
  AC8 guard that. Revert the commit; no record changes its form.

### Slice 2: the dispatcher, the watchdog, and `down` go on when they are late

- Criteria: AC4, AC5, the rest of AC7, S4, S6
- Changes: tests in `tests/cycle.rs`, also named `late_stop_`. No product change
  is expected. If one is needed, keep it in the shared function.
  - Dispatcher: the item is completed, then one tick with "ended by itself":
    `errors` is empty and the run is closed.
  - Watchdog: the run's start and heartbeat are long ago, then the same tick:
    `errors` is empty, `taken_back` names the item, and the run is closed.
  - `down --force` with the run's session and two seat sessions: exit 0,
    `stopped`, no session left, the claim released. Again with Stop on the page: 200
    and the same end.
  - The kill fails, dispatcher: an error, the session is there, the run is not
    closed; the next tick closes it.
  - The kill fails, `down`: exit 1 and `stopping`; a second `down` ends `stopped`.
- Check: `cargo test --locked --test cycle late_stop_` -> all pass. To show that
  the tests for AC4 and AC5 fail on the base, run them in a throwaway worktree of
  the base with this `tests/cycle.rs`; those for "the kill fails" pass there.
- Risk / rollback: tests only. S6 is covered by the existing tests that run
  without tmux.

### Slice 3: the documents agree, and the page test is steady

- Criteria: AC10, AC11, S3, S7
- Changes: `docs/DESIGN.md` only.
  - Say once, under `down`, what counts as stopped: the session is gone, whoever
    ended it, and the listed processes are gone. A failed kill with the session
    still there, or with no clear answer, is an error. Refer to it from
    `session_closed`, the page's `cancel`, and steps 3 and 4 of the dispatcher.
  - Add the two known limits of the spec's Follow-ups to the known limits. The
    existing line on "tmux cannot be asked" stays.
  - Name the new tests in the paragraphs on `supervise::tests` and `tests/cycle.rs`.
- Check: the diff of `a_person_runs_a_project_from_the_page` and `Hub::done` is
  empty, and the 40 runs below print `40` and no `failed`.
- Risk / rollback: none for the product.

## Verification surface

The real binary with a hub and a private tmux server for each case:

```sh
python3 -I docs/sdlc/t-26/prototype/orders.py target/debug/factory   # 15 to 20 seconds
```

Compare with the spec's table. `cancel before the session starts` still shows the
known limit. An order that needs the dispatcher first can now and then come out the
other way there; the `late_stop_` tests are the proof for AC1 and AC6.

The 40 runs of AC10, 20 at a time (2 minutes here while another suite ran):

```sh
T=$(cargo test --locked --test cycle --no-run 2>&1 | sed -n 's/.*(\(.*\))$/\1/p'); L=$(mktemp -d)
seq 40 | env -u TMUX xargs -P 20 -I{} sh -c '"$1" --exact a_person_runs_a_project_from_the_page \
  >"$2/{}" 2>&1 || echo "run {} failed"' _ "$PWD/$T" "$L"
grep -l "test result: ok. 1 passed" "$L"/* | wc -l
```

On the base, 8 of 40 failed this way, all with `tmux kill-session failed: no
server running on …` and 400 instead of 200. That is more often than the spec's 1
in 13, on a busier computer.

## Gate commands

- `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`
- `cargo test --locked`

## Notes for build

- T-22 changes `tests/cycle.rs` and `docs/DESIGN.md` too, and is close to its
  merge. Fetch and merge `origin/main` before slice 1 and again before the end.
- Unset `TMUX` in every command. Never run `tmux kill-server` outside a cycle's
  private server.
- Wait with `eventually`, never with a fixed sleep.

## Follow-ups

- A ticket cancelled between the reservation of its triage run and the start of
  the session (spec, Follow-ups).
- When tmux cannot be asked, the dispatcher and the watchdog report the error but
  mark the run closed, since `tmux_has_session` takes no answer for gone. This is
  as today and falls under the known limit "tmux cannot be asked".
