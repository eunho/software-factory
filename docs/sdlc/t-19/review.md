# T-19 independent review

**Fail.** Three major findings and one minor. I reopened v1 because the
private file can point at a replacement listener even when the original hub
ended before validation. Return to Build, then repeat Verify on the fix.

Reviewed `6e3b92ffee9c814133b6317806a6249a0cc77ebd` against
`main` at `979e77388a87b084df16f4a14e604d2e780f6416`. Run `q-0229-r1`
used Codex. Build `q-0222-r1` used Claude Code. [Answer 1](answers.md)
covered that Build and its subsequent Verify and Review.

## Findings

### v1 — A hub address record can remain trusted after the hub exits

**Major, reopened, `open: true`.** AC4, AC8, AC14 and answer 1. In
`src/service.rs:202-225`, the TCP connection proves that something accepts
connections. The PID check proves that a process has the saved command
line. Two daemons launched from the same binary in different homes both
run the same command. Neither check ties that socket to that process.
The inference in `docs/DESIGN.md:1695-1704` fails when the PID is reused.

I extended the scenario in `tests/machines.rs:1540-1585` in a disposable
CLI probe. I used its technique of holding the old record lock and renaming
the file to model PID reuse. The record bytes stayed intact.

1. Configure A on a free IPv4 loopback port. Start it, open its record,
   stop A and confirm it is gone. Hold the exclusive lock and put an
   unrelated listener on A's port, 49257 in this run.
2. Start B with the same binary in a separate home at port zero.
   The two recorded command lines matched. For B (PID 1123),
   `lsof -nP -a -iTCP -sTCP:LISTEN -Fn -p 1123` showed only 127.0.0.1:49282.
3. In A's home, try the original filename, then the filename for B's PID.
   Check both foreground discovery and an explicit `hub.pid` for that PID.

| Record in A | `daemon status` address | Both open modes in A |
| --- | --- | --- |
| Original PID, held | null, reachable true | Status control only |
| B's PID, held, no PID file | 127.0.0.1:49257, running false | Exit 0, keyed redirect to 49257 |
| B's PID, held, PID file present | 127.0.0.1:49257, running true | Exit 0, keyed redirect to 49257 |
| B's PID, lock released, no PID file | null, reachable true | Exit 1, no file |

In both failing rows, `daemon start` also returned 0 with A's old address.
Only plain `open` called the stand-in. The probe compared each fragment to
the disposable key in memory. An earlier run with ports 60488 and 60566
gave the same result for `--print`. No browser navigated. I simulated the
overlap of lock lifetime and PID reuse. The replacement predated validation,
outside the timing limit in the spec.

Both discovery paths return the address to `listening_address`
(`src/service.rs:273-279,300-303,385-390`). The existing regression
substitutes `sleep`, whose command differs. The unit test at
`src/service.rs:552-577` accepts a matching sleep process while the test
owns the listener.

Require evidence specific to the original hub instance and its listener,
and withhold the key when that association cannot be established. Add the
identical-command, different-home case to both discovery paths and correct
the design guarantee.

### r1 — Opener output can carry the page key

**Major, `open: true`.** The confidentiality requirement in `spec.md:128-129`
applies to both output streams. `src/cli.rs:1151-1154` inherits them when
starting the opener. With the stand-in from `tests/machines.rs:435-441`
that echoes the file to both streams, I compared captured bytes to the
temporary key. On the candidate and on a separate build of `979e773`,
`open` exited 0 with the key in both streams. `open --print` exited 0
with the key in neither stream and no opener call. On the candidate, a
quiet opener kept both streams clean. Having the echoing opener exit 1
still exposed the key on both streams and triggered the fallback message.

This is an inherited exposure when an opener prints file contents. It can
put the key in a captured command transcript. The new test at
`tests/machines.rs:1399-1413` checks the dashboard line and files but misses
the captured key. Discard opener output as `src/actions.rs:148-154` does.
Assert absence on both streams, including the opener failure path, without
printing their contents in a failure.

### r2 — Cleanup signals historical PIDs

**Major, `open: true`.** `tests/machines.rs:1078-1088,1116-1124` collects
every PID ever observed in the PID file or record names. After stopping
the daemon it sends SIGKILL to all of them, including duplicates and PIDs of
processes already killed and reaped by the test (`tests/machines.rs:1579-1585`).
A PID reassigned to another process could cost that process unsaved work.

A temporary guard observed 36 `kill -s KILL` requests for which `ps`
returned no command in the focused v1 test. I did not observe a live
unrelated process being killed.
Keep child handles where possible. Only stop a remaining daemon after
checking ownership in the test's own home. Drop the historical kill loop.

### r3 — A space in the executable path hides a live daemon

**Minor, known limit, `open: true`.** AC2 and AC9. The inherited
`split_whitespace` in `src/service.rs:81-95` splits the program name.
After `await_start` accepts the child, `daemon_status` discards its PID and
searches for a foreground hub by configured port
(`src/service.rs:237-251,273-279,335-340`). Port zero cannot match the
assigned port.

With a copy of the binary under `Two Words/factory` and port 0, `daemon start`
exited 0 with `running=false`, `pid=null`, `address=null` and a URL ending
in `:0/`. Both open modes exited 1 reporting that the hub ended. After
`daemon stop`, socket inspection still showed three live listeners on
56584, 56599 and 56614. I stopped those test processes. The same binary
under `OneWord/factory` kept a single PID and stopped it. The base also
misidentified the spaced path at a fixed port. With the candidate, changing
the configured port from 59520 to 59531 while the first daemon ran left
both listeners running after `open --print` and `daemon stop`. Use a process
identity check that handles spaces consistently across start, status and
stop. Cover this layout with a real CLI test.

## Axes

| Axis | Assessment |
| --- | --- |
| Correctness | Fail. The socket address, IPv6 formatting and ordinary daemon precedence agree with the spec. v1 defeats stale-record rejection. r3 limits port zero and changed settings. |
| Scope | Pass. The full diff covers six Rust modules, the machine integration tests, README, design and this ticket's artifacts. No policy, dependency, skill or unrelated change. |
| Security | Fail. The typed address and loopback-only fragment constrain the redirect. v1 can choose the wrong listener and r1 can disclose the key. |
| Tests | Fail. Real dual-family listeners and the prior v1 control are useful. They miss an identical command and echoed key. r2 makes cleanup unsafe on a shared host. |
| Simplicity | Pass. The typed doorway and single announcement guard are clear. Consolidate daemon identification as part of v1 and r3. No separate style finding. |

## Evidence and limits

Verify `q-0227-r1` judged `e854a6b183869e90021cf47200c90a1598c9d1ed`.
The live verdict names `6e3b92f`. The retained [gate](evidence/recheck-gate.txt)
matches the live lint and test receipt under the base policy.
`git diff --quiet e854a6b 6e3b92f -- . ':(exclude)docs/sdlc/t-19'` exited 0.
The review claim changed only status. The [original v1 evidence](evidence/ac4-record-lifetime.txt)
and [recheck](evidence/recheck-cli.txt) remain intact.

- `cargo build --locked`, `cargo fmt --check` and
  `cargo clippy --all-targets --locked -- -D warnings` each exited 0.
- `cargo test --locked --lib` with filters `service::`,
  `actions::tests::only_a_loopback_address_gets_the_key` and
  `supervise::tests::a_hub_run_by_hand_is_the_dispatcher` passed 8, 1 and 1.
- `cargo test --locked --test machines open_sends_nothing_to_the_address_of_an_ended_hub_whose_record_is_still_locked -- --exact`
  passed 1. The CLI probes above extend its coverage.
- `cargo test` exited 0. All 295 tests passed, including the update and
  rollback case that failed once in Verify. No tests were skipped.

For the focused integration test and the full suite, a temporary `kill`
wrapper forwarded `-s KILL` only for the worktree's test hub command.
In the full run it forwarded 6 requests and declined 193 with no command,
16 for zombies and 7 for live targets without a matching command. Those
are requests, possibly repeated. I did not establish the identity of the
unmatched processes. No review hub remained after cleanup. The factory's
own gate is separate and predates this guard.

Fresh checks on macOS used disposable homes, loopback sockets and stand-in
openers. No operator hub, real browser or other platform was tested.

A hub exiting after validation and before browser navigation remains the
separate timing limit documented in the spec.
