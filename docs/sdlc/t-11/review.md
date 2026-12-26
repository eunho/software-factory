# T-11 independent review

Pass with two minor findings. Route to Ship.

Reviewed the full change from merge base `69d8d1d` to pushed head
`b7ebf76cdbfb5bb5bbac88573efe60696391e8f3`. Verify covered build
`b4dd2fc`. `git diff --name-only b4dd2fc b7ebf76` lists only Verify's
report, evidence and ticket status. No pending answers.

## Axes

- **Correctness** — Pass with r1. The Unix pre-exec hook propagates setsid
  failure (src/branch.rs:92–102). Only the local shell uses that hook here
  (src/machines.rs:1115–1120). The group signal precedes reaping, so the
  leader's ID is still reserved. The direct kill and wait remain in place.
  Verify's live.log shows five group members gone within 24 ms of observing
  the timeout, a surviving hub and sibling, then fallback recovery after
  the automatic 60.115 s interval.
- **Scope** — Pass. Both SSH paths opt out (src/machines.rs:482,957).
  Socket handling, scheduling, probe input, storage, CLI and dependencies
  are unchanged. DESIGN.md:1673–1680 records both agreed exclusions.
- **Security** — Pass. The group argument comes from the spawned child
  and is passed directly after the option terminator. The new session
  isolates it from the hub's group and controlling terminal. See r2 for
  a test cleanup risk.
- **Tests** — Pass with r2. The public hub test checks three descendants,
  ignored signals, bystander survival, retained tools and recovery. The
  retained base.log shows all three alive on base at the same assertion
  that passed in checks.log. No existing assertion was weakened.
- **Simplicity** — Pass. Reusing own_session keeps unsafe code in one
  place. The separate immediate kill avoids the git helper's grace period.
  No new user setting or test-only timeout is needed.

Review rerun on macOS with FACTORY_* and GIT_* variables cleared: `cargo test -q` exited 0. All 236 tests passed (124 unit, 12 CLI, 85 cycle, 15 machines), zero ignored.

## Findings

### r1 — Minor — Missing external kill leaves descendants running

open: true

At src/machines.rs:528–535 the helper discards both launch errors and
unsuccessful exit status. Only the direct child is then guaranteed a kill
attempt. Reproduced on macOS using the live.py setup with the hub PATH
limited to a directory of links to sh, cat, sleep, grep, hostname, git,
uname and ps. Allow 20 s for setup and inspect the original group 1.1 s
after the stored timeout. The first shorter setup attempt was inconclusive.

```text
PID    PPID   PGID   STAT COMM
90681  1      90618  S    sh
90705  90681  90618  S    /bin/sh
91077  90705  90618  S    sh
91181  91077  90618  S    sleep
```

Confirmed cleanup by PID after checking group membership. This requires
an unusual utility search path. Prefer a direct Unix group signal with
error handling to remove the external executable dependency.

### r2 — Minor — Test cleanup signals stale PIDs

open: true

tests/machines.rs:738–745 sends KILL to every saved PID even on success,
after lines 800–820 have observed the processes stop and run another
round. Under unusually rapid PID reuse this could signal an unrelated
process. Disarm cleanup for confirmed exits and check process identity
before signaling survivors on the failure path.

## Limits

Live observations cover macOS and offline SSH stand-ins. Linux, non-Unix
builds and real SSH sessions remain untested here. Descendants leaving the
group and hub shutdown during a probe remain outside the agreed scope.
