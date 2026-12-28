# Verify T-19

**Pass.** All 15 criteria passed. Route to Review. No open findings.

Run `q-0227-r1` checked `e854a6b183869e90021cf47200c90a1598c9d1ed` after answer 1.
The claim changed only this ticket's status. The previous verdict is in
`e854a6b:docs/sdlc/t-19/verify.md`. Earlier evidence files are unchanged.

## Evidence

- [CLI transcript](evidence/recheck-cli.txt) from [recheck.py](evidence/recheck.py)
  and [live-checks.py](evidence/live-checks.py). Disposable macOS homes, stand-in
  openers, OS socket inspection, and a separate build of `979e773`.
- [Rust output](evidence/recheck-rust.txt) for the build, formatting, Clippy and
  locked tests. [Factory receipt](evidence/recheck-gate.txt) for the candidate.
- [Design and test excerpts](evidence/recheck-coverage.txt).

| Criterion | Verdict | Observation and evidence |
| --- | --- | --- |
| AC1 | Pass | CLI reported both localhost families. Each direction with a competing listener matched lsof in both open modes. |
| AC2 | Pass | CLI checked default IPv4, bracketed IPv6, ephemeral ports and changed settings. Rust also exercised explicit ports. |
| AC3 | Pass | CLI busy port returned 1 twice with neither opener nor file. |
| AC4 | Pass | CLI independently reproduced the locked-record condition below. Rust also tested a killed daemon, an unreaped process and a stranger PID. |
| AC5 | Pass | CLI earlier daemon gave one restart line in each mode. Rust covered absent, truncated and delayed records. |
| AC6 | Pass | CLI parsed numeric destinations and checked ports. Rust rejected malformed records and port zero in a_record_that_is_not_whole_is_no_address. |
| AC7 | Pass | CLI opened IPv4 and IPv6 wildcard URLs without fragments, with a locked-buttons warning in both modes. |
| AC8 | Pass | CLI busy port and older foreground process failed with bind errors and no PID file. Rust checked publication failure and simultaneous starts. |
| AC9 | Pass | CLI compared JSON, reachability and settings after changes and verified the fallback text and IPv6 URL with the older daemon. |
| AC10 | Pass | CLI reused the manual hub, ran up with tmux and stand-in agents, found one record and no daemon PID, then checked that stop left the socket live. |
| AC11 | Pass | CLI retained the daemon PID and redirect with another manual hub even after settings pointed to its port. |
| AC12 | Pass | CLI compared the serve line and daemon log with listening sockets. |
| AC13 | Pass | Rust ran the cases mapped in build.md including the v1 regression. Coverage excerpts show the loop over available addresses and real listeners on the others. |
| AC14 | Pass | Design excerpts cover state, trust order, restart, wildcard behavior, start conditions, JSON and the remaining race. The CLI confirmed the revised trust rule. |
| AC15 | Pass | Rust output and candidate receipt cover both base policy commands. |

## Findings and limits

**v1 confirmed closed.** After a real foreground hub exited, the probe
held its record lock and put a replacement listener on the same port.
Status showed reachability but no trusted address. Both open modes exited 1
without writing the private file or invoking the opener. Releasing the port
allowed a new daemon to start. The probe deliberately held the lock to make
the condition repeatable. It did not depend on catching a fork during exec.

The CLI checks inspected the private redirect, permissions and opener arguments.
They did not load a browser, test another OS or exclude replacement after
validation and before navigation, the timing limit in the spec.

## Repeatability

Two cold CLI probes exceeded their 20-second subprocess timeout. The successful
CLI run copied a real offline skills installation into each disposable home
before startup. No hub wait or assertion changed. The first Rust run failed
at `tests/cycle.rs:3763` during update. The trial hub did not answer before
exit or the 20-second cutoff in `src/update.rs`. Its stderr is discarded there,
so the cause is uncertain. The complete unchanged rerun passed all 295 tests,
including update and rollback, consistent with the factory receipt. Both
runs are retained. Cold startup timing under load remains uncertain.
