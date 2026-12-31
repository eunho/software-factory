# T-26 independent verification

Candidate `6b83808b02858e58993b048a7312f6eb1b7fbef6` against `f42352aa978410980b277faada4d62008f137c7e`. The packet records a green gate. Checks below are independent runs on macOS with tmux 3.8a.

## Proofs

All log paths are relative to [evidence](evidence/). The forced tests exercise the real CLI and hub with private tmux servers. They hold the cancel kill until a separate dispatcher round ends the session. The prototype also runs with the hub's own dispatcher.

| Criterion | Verdict | Observation and log |
| --- | --- | --- |
| AC1 | Pass | Both server layouts returned 200 with the session gone, ticket wontfix, all items done and run closed. The similarly named session survived. forced.log, orders.log |
| AC2 | Pass | Removing the session just before the kill also gave 200 and the same state. forced.log, orders.log |
| AC3 | Pass | Both alternate kill messages and a transient unclear lookup led to success after confirmed absence. forced.log |
| AC4 | Pass | Dispatcher and watchdog reported no errors and closed the run. Watchdog took back q-0001. forced.log, orders.log |
| AC5 | Pass | Forced down and page Stop released the claim and stopped all three sessions. CLI exited 0, page returned 200. forced.log, orders.log |
| AC6 | Pass | HTTP 200 after 6.150 seconds, agent gone at response. Separate forced test checked both listed processes immediately. timing.log, forced.log |
| AC7 | Pass | Live session produced 400 with original error, dispatcher error and retry, or down exit 1 in stopping. Subsequent stops succeeded. orders.log, forced.log |
| AC8 | Pass | Persistent permission failure after a failed kill preserved the 400 and original message. The isolated test restored visibility and confirmed the next tick stopped the agent. forced.log, orders.log |
| AC9 | Pass | Same tests on archived base with only candidate tests/cycle.rs overlaid. All nine AC1–6 cases failed as expected, all four error controls passed. Base answered 400 after 1.074 seconds with the agent alive for five more seconds. All 13 passed on candidate. baseline.log, base-time.log, forced.log |
| AC10 | Pass | 40/40 exact runs at concurrency 20. Page test, post, done and eventually unchanged. Hub start still passes one second and no extra environment. page.log, compare.log |
| AC11 | Pass | Shared stop rule, caller references and both limits documented. Formatting and Clippy passed. 412 tests passed, zero ignored. compare.log, lint.log, suite.log |

## Reproduction and limits

Run `bash docs/sdlc/t-26/evidence/check.sh` from the candidate checkout with evidence scripts present. It unsets TMUX, runs the forced cases, prototype, lint, suite, repetitions and base comparison. Additional commands appear in compare.log, timing.log and base-time.log. Temporary paths, socket names and checkout paths are normalized. The base comparison expects exit 101 and requires checking the nine failure reasons.

No open findings. The live prototype reproduced two documented limits. An unavailable tmux lookup returned 400 but the agent remained alive eight seconds later. Cancellation before triage startup left the later agent alive even after down. The plan treats these as separate follow-ups. AC6 covers processes listed before the kill. It does not establish that a caller unable to list them waits. Linux was not tested.
