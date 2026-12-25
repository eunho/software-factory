# Build: t-3

## Slice 1: tests pass with inherited seat variables and git settings

Commit `3953646`.

- `tests/support/clean_env.rs` (new): a constructor removes every `FACTORY_*`
  variable and `GIT_CONFIG_GLOBAL` before `main`; one test covers AC4.
- `src/lib.rs`, `tests/cli_flow.rs`, `tests/cycle.rs`: include that file.
- Red first: with the removal empty, the new test failed in all three test
  binaries.

### Hub start timeout (change beyond the plan)

`a_person_runs_a_project_from_the_page` failed once in the full run with
"not within 15 seconds: the hub answers", as seen at triage. The spec keeps it
out of scope unless it recurs on a clean run; it recurred with the inherited
variables cleared.

Cause, measured under the full `cycle` suite: `factory serve` installs the
bundled skills before it listens. The install took 11.1 s of the 15 s wait, and
the hub then listened in 0.1 s. Run alone, the install takes about 1.3 s.

Fix, test setup only: `Hub::start` runs `factory skills install` before it
starts the hub. The 15 s limit and every assertion are unchanged.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --check` (AC7) | pass |
| `cargo test --locked` (AC6) | pass: 109 library, 6 `cli_flow`, 61 `cycle`, 0 ignored |
| `factory gate t-3` | lint pass, test pass |
| Seat run, AC1 | 109, 6, 61 passed, 0 failed, 0 ignored |
| Seat run with every other `FACTORY_*` set badly, AC2 | 109, 6, 61 passed, 0 failed |
| Inherited home and skill directories after AC2, AC3 | empty |
| One library test and one `cycle` test by name, AC5 | 1 passed each |


The seat runs follow the "Seat run" block of `plan.md`. Every test result line
reports ok; the script filtered the output and did not record the exit codes
separately.

## Note for verify

- The spec gives 61 `cycle` tests on the base. Listing them at `405ec63` gives
  60. The branch has those 60 plus the new one, so 61; the plan's "at least 62"
  rests on the same miscount. Triage most likely counted a checkout with an
  extra uncommitted test.
- The Linux section name in `tests/support/clean_env.rs` was not run; only macOS
  was. The new test fails if the constructor does not run.
- The follow-up in the spec (the seat git filter has no `smudge` command) showed
  again: `git worktree add` of the base failed until the filter was overridden
  for that one command.
