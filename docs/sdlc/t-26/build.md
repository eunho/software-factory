# Build: T-26

All stops go through `tmux_kill_session` in `src/supervise.rs`. When the kill
fails, it now asks tmux again. A session that is gone takes the usual path: wait
for the listed processes, kill those left. One that is still there, or no clear
answer within 2 seconds, is the same error as before. No caller changed.

## Slices

| Slice | Commit | What |
| --- | --- | --- |
| 1 and 2 | `0520086` | the look after a failed kill; 13 `late_stop_` tests with a stand-in for tmux; a table of tmux's words in `supervise::tests` |
| 3 | `921d72c` | `docs/DESIGN.md`: what counts as stopped, the two known limits, the tests |

Slices 1 and 2 are one commit: the tests of both were written before the change,
and slice 2 needed no product change, as planned.

## Differences from the plan

- None in the product.
- The hub waits its poll time before its first round, and only an action that
  worked wakes it. With a poll of 3600 seconds its dispatcher therefore does
  nothing before cancel has answered.

## Evidence

| Check | Result |
| --- | --- |
| `cargo test --locked --test cycle late_stop_` before the change to `src/` | 9 failed (AC1 to AC6, with the errors of the spec), 4 passed (AC7, AC8) |
| the same after the change | 13 passed |
| the same with the wrong shortcut ("kill failed, no session found, so done"), in a throwaway copy | 2 failed: AC6 (`alive after the answer`) and AC8 (200 instead of 400) |
| `cargo test --locked --lib supervise` | 10 passed |
| 40 runs of `a_person_runs_a_project_from_the_page`, 20 at a time | 40 passed, 67 seconds |
| that test, `Hub::post`, `Hub::done`, and `eventually` against the base | no difference |
| `prototype/orders.py` on the changed binary | every row of the spec's table as wanted |
| `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings` | exit 0 |
| all tests of `cargo test --locked`, run as three commands side by side (`--test cycle`; `--lib --bins` with the other test files; `--doc`) | 412 passed (204 in `cycle`), 0 failed |

`factory gate` itself was not run here; its commands were, as above.

## For verify

- In the order "cancel, kill fails, tmux cannot be asked" the agent lives on after
  the 400, and no later round stops it: the dispatcher takes no answer for gone
  and marks the run closed. The base does the same (run side by side). It is the
  known limit "tmux cannot be asked" and a follow-up of the plan.
- "cancel before the session starts" still shows its known limit, as on the base.
- Not checked: Linux.

## Findings fixed

None were open.
