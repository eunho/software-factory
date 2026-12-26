# T-10 independent review

Reviewed 000d333531109961dea507a4fc6287a8a1760dfe from base 638c4f7.
`git diff --exit-code 692e47a 000d333 -- . ':!docs/sdlc/t-10'` returned 0
with no output. Verify covered the reviewed code.

## Findings

<a id="r1"></a>

### r1 · minor · open: a timed-out local check can overlap its successor

At `src/machines.rs:1101` the new local check hands a script to an outer
shell. The script runs the login shell in a pipeline at line 596. On timeout
line 518 kills only the outer shell. The hub can then start a new round while
the previous shell or tool is still running (AC13).

Reproduced with an isolated home, no listed machines and a loopback
`factory serve`. Set SHELL to an executable that logs its PID and execs
`sleep 33` on first invocation and `sleep 2` thereafter. During the first
sleep, send a keyed JSON POST to /api/do/machine with empty name and
to=check. It returned 200. Once the second PID appeared, the stored problem
was “the check did not finish within 25 s”. Simultaneous ps output:

    PID   PPID  ELAPSED COMMAND
    1843  1840    00:01 sleep 2
    88796 88791   00:26 sleep 33

This requires a local shell or tool outlasting the deadline. The hub still
responds and records the timeout. A permanently stuck tool could leave
processes behind each round. Isolate the local probe in a process group,
terminate its descendants at timeout and test that the old PID is gone
before a queued recheck starts. Keep shared SSH connections separate.

### v1 · minor · open: rapid checks share a timestamp

Confirmed in evidence/ac13.log, versions 1 through 3 all completed at
11:13:54Z. The whole-second clock at src/machines.rs:1134 and src/util.rs:55–56
explains this. Findings still change. Retain Verify's recommendation for
subsecond precision and a consecutive-check test.

## Axes

- **Correctness.** The view joins results against current destinations. Recording
  rechecks membership and closes a late connection after removal. The wake flag
  coalesces pending requests. The two timing limits above remain.
- **Scope.** Changes cover the read, action, scheduler, dashboard, tests and
  design. CLI checks retain their own live path. No remote project operations.
- **Security.** The action uses the shared guard and CLI validation. Refused
  destinations are withheld. Versions, reasons and fixes flow through DOM
  append as text. No new dependency or change to SSH options.
- **Tests.** The HTTP tests exercise guard failures and state changes, with
  on-disk assertions after removal and restart. Existing CLI assertions remain.
  The shell stand-ins complete normally, which misses r1.
- **Simplicity.** The hub delegates to the machines module. One scheduler and
  a shared check implementation keep the CLI and dashboard aligned. The old
  flag correctly avoids inferring freshness from timestamp inequality.

Review used offline stand-ins. Browser, cadence and lint results come from
Verify's dashboard.log, ac7.log and ac20.log. No live SSH host was exercised.

## Verdict

Pass to Ship with two open minors. Neither reproduced condition disrupts
ordinary use. Review reran `cargo test --locked` with seat variables cleared.
124 unit, 12 CLI, 85 cycle and 14 machine tests passed, zero failures.
