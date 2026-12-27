# Plan: T-11

## Approach

Only the check of this computer changes. `check_here` (`src/machines.rs`)
starts its `sh -s` in a session of its own with `own_session`
(`src/branch.rs`, made `pub(crate)`). On a timeout the shared helper `within`
also kills that process group, but only when its caller asks for it.

- `within` gets one explicit flag (stop the whole group). `check_here` passes
  true; the two `ssh` callers (`check_one`, `Ssh::close`) pass false, so how
  they run and stop is unchanged.
- At the limit, with the flag, on Unix: `kill -s KILL -- -<child id>` (the form
  `stop_group` in `branch.rs` uses, `KILL` only, output discarded) **before**
  the existing `child.kill()` and `child.wait()`. The shell is not yet reaped,
  so its id cannot have been reused. Without Unix, nothing changes.
- Do not reuse `stop_group`: it sends `TERM` and waits, and the spec says
  `KILL` with no grace period.
- No new dependency. No new setting. The 25 s limit, the report, and the
  stored result are untouched.
- A shortened-limit seam is not needed: the regression test drives the built
  hub and waits out the 25 s once.

## Slices

### Slice 1: a timed-out local check leaves nothing running

- Criteria: AC1, AC2, AC3, AC4, AC5, AC6
- Changes:
  - `tests/machines.rs`: first, one `#[cfg(unix)]` test on the served `Hub`
    with a listed stand-in machine.
    1. Wait for the first good round (this computer online, `git` listed).
    2. Replace `<sandbox>/shell` with a stalling stand-in. For `$2` equal to
       `exec sh -s` it appends `$$` to a pid file, starts a child `sh` that
       does `trap '' TERM HUP INT`, records itself, starts a `sleep 120`
       grandchild, records it, and waits; the stand-in then waits too.
    3. Start a bystander `sleep` from the test (same group as the hub).
    4. Start a round with the `machine` action `check` on the listed machine.
    5. Wait for `the check did not finish within 25 s` on this computer. Within
       1 s every recorded process is gone (`ps -o stat= -p <pid>` prints
       nothing or starts with `Z`). Assert three pids were recorded.
    6. The bystander still runs, the earlier tools are kept with `old` true,
       and the hub answers.
    7. Restore the quick stand-in, start another round, and see this computer
       online again with `old` false.
    A drop guard kills the bystander and every recorded pid, so a failing run
    (base) leaves nothing behind.
  - `src/branch.rs`: `own_session` becomes `pub(crate)`.
  - `src/machines.rs`: `check_here` applies it under `#[cfg(unix)]`; `within`
    takes the flag and kills the group at the limit; update its doc comment.
    The three call sites pass the flag.
- Check: `cargo test --locked --test machines` -> all pass, and the new test
  fails before the `src/` change (run it once on the unchanged source and keep
  the output for `build.md`: this is the AC6 proof against base `69d8d1d`).
  `cargo test --locked machines::` -> the existing unit tests pass, including
  the plain `sh` fallback and the hanging `ssh` ones (AC5, `ssh` unchanged).
- Risk / rollback: a wrong group id could signal the hub. `setsid` makes the
  child id the group id, and the bystander and hub assertions catch a miss.
  Rollback: revert the commit; no stored data changes.

### Slice 2: the design says what a timeout stops

- Criteria: AC7, AC8
- Changes: `docs/DESIGN.md` (Machines, beside the 25 s paragraph; say it is the
  check of this computer, not `ssh`): at the limit the check's session and
  process group are killed. Known limits: a process that leaves the group or
  session is not stopped; Ctrl-C on a hub in a terminal, or a hub stopped
  during a check, no longer reaches the check's processes, and nothing then
  enforces their limit. In section 14, add the timeout to what the machines
  tests cover.
- Check: the gate commands below -> exit 0.
- Risk / rollback: documentation only; revert.

## Verification surface

Verify drives the built binary as triage did: `factory serve --host 127.0.0.1`
with only `PATH`, a fresh `HOME` and `FACTORY_HOME` (its config naming a free
port), no listed machines, and `SHELL` set to a stand-in that records its own
and a child's and grandchild's pid and outlasts the limit. Once
`machine-checks.json` holds the timeout problem, `ps -o pid,ppid,pgid,command`
shows none of them, the hub still answers `/api/machines`, and a sibling
process started from the same shell still runs. Stop the hub afterwards.

## Gate commands

```sh
cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

## Follow-ups

- Stop an in-flight local check when the hub itself is stopped, if a leftover
  from that is ever seen.
