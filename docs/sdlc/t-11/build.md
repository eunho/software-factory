# Build: T-11

## Slices

1. `fix: stop every process of a timed-out local machine check` (`d2cdba4`):
   - `check_here` (`src/machines.rs`) starts `sh -s` with `own_session`
     (`src/branch.rs`, now `pub(crate)`).
   - `within` takes a `group` flag. At the limit it sends `KILL` to the process
     group before it kills and reaps the shell. Only the local check passes
     true; both `ssh` callers pass false.
   - `tests/machines.rs`:
     `machine_timed_out_check_of_this_computer_leaves_nothing_running`
     (AC1 to AC5).
2. `docs: say what a timed-out local machine check stops` (`ec182ab`):
   `docs/DESIGN.md`, Machines (with the two known limits) and section 14.

## Proof

- AC6, the new test on the unchanged `src/` (same as base `69d8d1d`),
  `cargo test --locked --test machines timed_out`:

  ```
  left running: ["90640", "90643", "90645"] of ["90640", "90643", "90645"]
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 14 filtered out
  ```

  After that run, one later wait in the test was corrected: it now waits for
  `old: false`, because this computer still reads `online` after a timeout. The
  assertion that failed above did not change.
- After the change, `factory gate t-11`: `gate lint pass`, `gate test pass`
  (`cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`,
  `cargo test --locked`).

## Findings fixed

None were open.

## Not checked

Linux and a non-Unix build were not tried.
