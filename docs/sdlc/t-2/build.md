# Build: T-2

## Slice 1: the gate fails on a clippy warning (commit 35dfcb0)
`commands.lint` in `docs/sdlc/config.json` is now
`cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`.
No other line changed. No new test: the change is project configuration.

## Commands run
Run with the seat's `FACTORY_*` and `GIT_*` variables unset, per the plan.

| Command | Result |
| --- | --- |
| the new `lint` command | exit 0 |
| `cargo test --locked` | exit 0 (108 + 5 + 60 tests pass) |
| `git diff origin/main...HEAD -- . ':!docs/sdlc/t-2'` | one line, `commands.lint` |
| AC3: `cargo fmt --check` on an exported copy with a `needless_return` probe | exit 0 |
| AC3: the new `lint` command on that copy | exit 101, `error: unneeded return statement` (`needless_return`) |
| `factory gate T-2` on 35dfcb0 | `lint` pass, `test` pass, `gate: pass` |

The probe was never committed.

## Seat environment
`factory gate T-2` run with the seat variables set passed `lint` and failed
`test` (exit 101, tests under `queue::` and `sdlc::` among them). The same
head passes with the variables unset, as the plan recorded before this change.

## Findings fixed
None were open.

## Run 2: red factory gate at 59723ba (finding b1, still open)
The gate failed `test`: `a_person_runs_a_project_from_the_page` panicked with
"not within 15 seconds: the hub answers". The other tests passed.

Root cause: the test gives a first-run `factory serve` 15s to answer. Startup
installs the bundled skills and takes 5.4-6.2s alone. While the rest of the
suite runs it took 9.9s and 16.2s in two measured runs, with the hub alive and
no error. Timings: `evidence/hub-startup.txt`. Last gate log:
`evidence/gate-test.log`.

This ticket did not cause it. The factory gate reads its commands from the base
branch, so clippy did not run in the red gate, and no code differs from base.

Not fixed here: the fix is in `tests/cycle.rs`, and the spec (AC4, "Must stay
the same") allows no test change. Build routes to `define`.

Recommended change for `define` (factory default):
- Allow one test-only change in `tests/cycle.rs`: `Hub::start` waits up to 60s
  for the hub to answer. Keep the 15s limit of `eventually` for every other
  wait, and keep every assertion.
- Amend AC4 and "Must stay the same" to permit exactly that.

A new gate run without this change can pass by luck; 3 of 4 full runs on the
unmodified branch failed.

On this head the new `lint` command still exits 0.

## Follow-ups
- A first-run `factory serve` installs skills before it listens. Listening
  first would shorten the wait for a person too.

## Slice 2: the hub gets 60s to answer (commit 09811b0, fixes b1)
`Hub::start` in `tests/cycle.rs` now has its own wait: it tries to connect every
100ms and, after 60s, fails with "the hub did not answer after <time waited>".
`eventually`, its other uses, every assertion, and the hub's arguments and
environment are unchanged. No new test: the change is the test harness itself,
and the failure path below shows the bound.

The `define` route recommended in run 2 was taken: the spec now permits this one
test change (AC5, AC6).

Run with the seat's `FACTORY_*` and `GIT_*` variables unset. Output:
`evidence/slice2.txt`.

| Command | Result |
| --- | --- |
| the `lint` command | exit 0 |
| `cargo test --locked`, three runs in a row on 09811b0 | exit 0 each (108 + 5 + 60 tests pass) |
| AC5: the page test on a copy whose hub never listens | exit 101, "the hub did not answer after 60.080880625s" |
| `git diff origin/main...HEAD -- . ':!docs/sdlc/t-2'` | only `commands.lint` and the wait in `Hub::start` |
| `factory gate T-2` on 09811b0 | `lint` pass, `test` pass, `gate: pass` |

A manual `factory gate` reads the checkout's `config.json`, so the run above
included clippy. The factory's routing gate reads the base branch and will not
run clippy until this ticket merges.
