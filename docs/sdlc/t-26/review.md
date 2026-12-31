# T-26 independent review

**Pass.** Route to Ship with one open minor finding and no majors or blockers.

Reviewed pushed head `4fbd336` against `origin/main` at `f42352a` in takeover run
`q-0349-r1`. The factory gate passed lint and test on `6b83808`. Verify tested
that commit and the recorded verdict points to `fed5616`. For each of those
commits, `git diff --exit-code <commit> 288d638 -- . ':(exclude)docs/sdlc/t-26'`
returned 0. The takeover changed only the ticket's status and decision log.

## Finding

### r1 · minor · A single tmux lookup can exceed the two-second limit

Open. At `src/supervise.rs:377-395`, the new loop waits synchronously for
`has-session` and accepts a clear answer before checking the clock. A stalled
client can hold up cancel, shutdown or a dispatcher round indefinitely. The
two-second limit described at `docs/DESIGN.md:584-588` applies only between
unsuccessful attempts.

I ran `factory down demo --force` in separate temporary homes using the
private servers and fake agent from `prototype/orders.py`. After the agent
started, I stopped the test hub. A child-local tmux stand-in returned exit 1
with `simulated kill failure` on the first kill of the exact run session.
For the gone cases it ended that session first. I counted subsequent exact
lookups and measured the whole command.

| Lookup behavior | Calls | Seconds | Exit | Instance | Agent alive |
| --- | ---: | ---: | ---: | --- | --- |
| Delay 3 seconds, then forward to tmux, session gone | 1 | 3.217 | 0 | stopped | no |
| Delay 3 seconds, then report permission denied | 1 | 3.086 | 1 | stopping | yes |
| Permission denied once, then gone | 2 | 0.357 | 0 | stopped | no |
| Permission denied once, then live | 2 | 0.182 | 1 | stopping | yes |
| Permission denied on every lookup | 34 | 2.129 | 1 | stopping | yes |

All three failures preserved the original kill diagnostic. The overrun
requires an unusually slow lookup after a failed kill. These cases returned
the correct session state and involved no prompt, so the repository severity
rule makes this a minor limit. Bound each lookup by the remaining time,
terminate and reap the client on expiry, and test a late clear answer.

## Review by axis

- **Correctness.** The losing caller now checks the exact session after a failed
  kill and still waits for the processes it listed, including the five-second
  escalation and survivor check (`src/supervise.rs:362-432`). A live or
  persistently unclear answer preserves the error. I traced cancellation and
  dispatcher cleanup in `src/runner.rs:41-96,166-189`, watchdog take-back in
  `src/watchdog.rs:263-284` and forced shutdown in `src/supervise.rs:1137-1198`.
  Custody and release ordering are unchanged. See r1.
- **Scope.** The only changes outside this ticket are the supervisor, cycle
  tests and design. The design describes each stop caller and both requested
  known limits. No page, record, skill or policy change.
- **Security.** The new query uses a separate exact target argument, with
  no shell evaluation or additional error text sent to the page. The tests
  isolate tmux and PATH changes in child processes and check that a session
  sharing the target's prefix survives. No dependency change.
- **Tests.** The marker and competing dispatcher tick in `tests/cycle.rs:4124-4500`
  force the order. The tests check HTTP results, persisted state, process
  liveness at response and retry behavior. Verify's `evidence/baseline.log`
  shows nine failures at the expected stop assertions and four passing
  controls. `forced.log` shows all 13 passing and `page.log` has 40 distinct
  successful runs at concurrency 20. The permission test returns promptly
  on each lookup, leaving the slow-client case uncovered.
- **Simplicity.** One shared stop path keeps the four callers consistent.
  The small diagnostic classifier isolates the dependency on tmux wording.
  The larger test fixture shares setup and assertions and preserves the
  original hub defaults.

## Fresh checks

On macOS with tmux 3.8a and TMUX unset for runtime checks, from the ticket worktree:

- `python3 -I docs/sdlc/t-26/evidence/compare.py` confirmed the page test,
  `post`, `done` and `eventually` are unchanged.
- `python3 -I docs/sdlc/t-26/evidence/timing.py target/debug/factory` reported
  HTTP 200 after 6.273 seconds with the hangup-resistant agent and session
  gone at response and the ticket in `wontfix`.
- `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings` exited 0.
- `cargo test --locked` exited 0 with 412 passed, 0 failed and 0 ignored,
  including all 13 `late_stop_` tests and the original page test.

## Residual risk

Linux and other tmux versions were not exercised here. Per plan, the missing
socket diagnostic counts as no server. The first lookup still treats an
unavailable tmux as absence, and a competing caller may miss processes it
could not list. Cancellation before triage starts its session remains a
separate known race. See `docs/DESIGN.md:2349-2359` and `evidence/orders.log`.
