# Verify T-19

**Verdict: fail.** Return to Build for v1 before Review. Candidate
`0230b25a15b8a5cc9461c6376263c6be3db8f2e6`, run `q-0203-r1`.

## Acceptance criteria

| Criterion | Verdict | Evidence |
| --- | --- | --- |
| AC1 | Pass | [Live CLI](evidence/live-checks.txt). Both localhost loopback addresses resolved. With a real listener on the other address, both open modes selected the hub address reported by lsof. |
| AC2 | Pass | [Live CLI](evidence/live-checks.txt). Default IPv4 and bracketed IPv6, ephemeral and explicit ports, settings changed while the hub ran. |
| AC3 | Pass | [Live CLI](evidence/live-checks.txt). Busy port, exit 1, no private file and no opener in either mode. |
| AC4 | Fail | [Record lifetime](evidence/ac4-record-lifetime.txt). The Rust CLI check passed for a killed hub with a released lock and for an unrelated PID. The lock can outlive the hub, and a held record remains eligible after the owner exits. |
| AC5 | Pass | [Live CLI](evidence/live-checks.txt) and [Rust checks](evidence/ac13-ac15-rust-checks.txt). The real earlier daemon refused both modes and gave one restart line. Rust exercised a missing, truncated, and temporarily delayed record. |
| AC6 | Pass | [Rust checks](evidence/ac13-ac15-rust-checks.txt) and [Live CLI](evidence/live-checks.txt). Rust rejected malformed records and port zero. Redirects emitted a parsed numeric address and a nonzero port. |
| AC7 | Pass | [Rust checks](evidence/ac13-ac15-rust-checks.txt). Real CLI coverage of the IPv4 wildcard, with and without print, checks the keyless URL and the locked-buttons notice. The doorway unit check also covers the IPv6 wildcard. |
| AC8 | Pass | [Live CLI](evidence/live-checks.txt) and [Rust checks](evidence/ac13-ac15-rust-checks.txt). Busy port and earlier foreground hub caused bind failure, with no URL or PID file. Rust also checked a failed record write, old log lines, and concurrent starts. |
| AC9 | Pass | [Live CLI](evidence/live-checks.txt) and [Dispatcher CLI](evidence/ac10-ac11-dispatcher.txt). JSON and TCP reachability followed the bound address after settings changed. The earlier daemon returned a null address, used the bracketed settings URL, and named the source in text. |
| AC10 | Pass | [Dispatcher CLI](evidence/ac10-ac11-dispatcher.txt). A foreground hub matching a configured name was reused by both open modes and daemon start. Real tmux with stand-in agents yielded an instance and dispatcher both running, with one hub and no daemon PID. Daemon stop left that hub running. |
| AC11 | Pass | [Dispatcher CLI](evidence/ac10-ac11-dispatcher.txt). Both open modes kept the daemon address with a foreground hub listening on another port, including after changing settings to that other port. |
| AC12 | Pass | [Live CLI](evidence/live-checks.txt) and [Dispatcher CLI](evidence/ac10-ac11-dispatcher.txt). Serve output agreed with the independently observed listening socket. |
| AC13 | Pass | [Rust checks](evidence/ac13-ac15-rust-checks.txt). The integration tests use real address-specific listeners for AC1 and the resolver addresses available on the host. The other cases use unit and CLI integration checks. AC4's inherited-lock interval is a coverage gap. The AC11 Rust test exercises daemon selection, and the independent CLI exercise covers open directly. |
| AC14 | Fail | [Design excerpts](evidence/ac14-design.txt). The design documents the fields, state, and expected behavior. Its lock-lifetime guarantee conflicts with the Build observation in v1. |
| AC15 | Pass | [Rust checks](evidence/ac13-ac15-rust-checks.txt). Formatting and Clippy passed. All 293 Rust tests passed. |

## Finding

**v1 (major, open) — A hub address record can remain trusted after the hub exits.**
Build observed a process briefly retaining the file lock beyond its original
holder's lifetime. The verifier confirmed by inspection that
`src/service.rs:169` treats a held lock as sufficient and that the foreground
lookup at `src/service.rs:192` can consider records after the daemon is gone.
The record therefore does not prove that the listening process is still alive.
This leaves the page-key destination guarantee incomplete. The spec's known
limit starts after open validates a live hub. Here the record can already be
stale at validation. Build should tie acceptance to the live listening hub,
add a defensive check for record lifetime, and update the design.
[Evidence](evidence/ac4-record-lifetime.txt).

## Scope

The [probe script](evidence/live-checks.py) ran on macOS with disposable homes,
stand-in openers, and OS socket inspection. The older executable was built
from `979e773`. Verification inspected the generated navigation file and checked
its permissions. Browser execution, other operating systems, and the live
inherited-lock interval were outside the executed checks. The inherited-lock
finding uses Build's retained observation and inspection of the candidate.
