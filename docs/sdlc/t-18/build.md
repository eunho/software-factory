# Build: T-18

All eight slices of the plan are built. Each was checked and pushed on its own.

| Slice | Commit | Criteria |
| --- | --- | --- |
| 1 A run starts on what its record says | d7b009a | AC9, AC11, S1 |
| 2 A role can hold a fallback | df1dc75 | AC12, AC15 |
| 3 Work goes on when the main cannot run it | 789c2f6 | AC1, AC2, AC3, AC5 |
| 4 A person learns what was tried | fd65c4a | AC4 |
| 5 A judge never starts on the builder's harness | 30146d1 | AC6, AC7, AC8, S3 |
| 6 Settings can be repaired one judge at a time | 1c36530 | AC14 |
| 7 The page offers the fallback and shows it | 2a3be53, and the table width in the last commit | AC10, AC13, AC15 |
| 8 The design document | last commit | AC16 |

## Where to look

- `src/runs.rs`: `setup` chooses harness, model, and effort under the queue
  lock; `begin` records it; the launch in `src/runner.rs` uses the record.
  `builder` and `no_judge` hold the rule for judges.
- `src/proof.rs`, `src/sdlc.rs`: the route `no-judge` and its hold.
- `src/team.rs`: checks of a setting, and `judged_by_its_author`.
- `src/web/app.js`: `settings`, the run list, `inUse`.
- `docs/DESIGN.md`: section "Fallback", and the places that refer to it.

## Commands run on the final code

| Command | Result |
| --- | --- |
| `cargo fmt --check` | clean |
| `cargo clippy --all-targets --locked -- -D warnings` | clean |
| every test binary of `cargo test --locked` | 143 unit, 116 `cycle`, 12 `cli_flow`, 15 `machines`: all passed |
| `node docs/sdlc/t-18/evidence/page.mjs src/web` | every line `ok` |
| `cargo run -- specs preview sdlc-factory` | works; the starter team is unchanged |

The test binaries ran side by side, `cycle` in two halves that together are all
its tests. `cargo test --locked` as one command was not run here; the factory
gate runs it.

## Found and fixed while building

- The settings table grew wider than a window of 1280, which hid "At once" and
  "Reset" behind a scroll bar. The columns are narrower now, and the page check
  measures it.
- The reason a person gets first depended on the settings, so a change of them
  could have asked again. It now depends on the run records only
  (`fallback_set`).

## Open points for verify

- `per_run_sessions_survive_races_retries_and_shutdown` failed once, in the
  first check of slice 1. The cause is not known: the log was not kept. It then
  passed alone, three times on the branch and three times on the base, and in
  the final full run. Slice 1 was pushed before that failure was noticed; the
  later checks stop on any failure.
- The page check uses made-up data. No real hub was driven in a browser.
- Real harnesses without credit were not tried (a non-goal). The tests use
  stand-ins.
- The agent list shows a run through its ticket. A run without a ticket shows on
  the agent's own page only (a known limit in `docs/DESIGN.md`).

## Changed tests

`only_the_assigned_judge_can_pass_a_ticket`: the claim of a judge on the
builder's harness is now refused. The assertion that such a verdict does not
count is kept; the test changes the run record after the claim to reach it.
