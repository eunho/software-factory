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
