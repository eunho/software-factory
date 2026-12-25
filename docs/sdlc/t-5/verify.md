# T-5 independent verification

**Fail. Return to Build.** Candidate `19e22374c8e4ab2852354f1b4f56dfabe4a92bf5` against `ed39fc5`. The claim changed only this ticket's status. No answers were supplied. No product files changed during verification.

## Findings

**v1 · major · open — Team lookup breaks hub parity and directory independence.** See [scratch transcript](evidence/ac2-13.log) and [reproducer](evidence/probe.py). Run `python3 docs/sdlc/t-5/evidence/probe.py` after building the debug binary. The script prints equality results, so exit 0 means it completed. Both comparisons printed False.

- AC2, lines 350–381. With an absolute home and both processes started in a folder containing a file named `sdlc-factory`, the live hub's GET of `/api/projects` reports an invalid builtin spec and omits the seat count. The CLI reports the bundled team with eight seats. Same project and records, different team data.
- AC13, lines 230–289. Run the CLI from two sibling directories with the identical `FACTORY_HOME=../records`. Only the directory containing that file loses the eight-seat team. Absolute home controls match (lines 290–349).
- In `src/cli.rs:468-474` only the absolute-home CLI changes directory. In `src/specs.rs:296-302,902-905` a bare bundled name can resolve to a file in the caller's directory. Resolve known team references consistently in the shared read code, preserve explicit path inputs, and test both home forms with a hub started in the colliding directory.

## Proofs

[Probe](evidence/ac2-13.log) records CLI arguments, environment names, input size, exit and stdout. The script masks scratch paths and machine names. [Suite](evidence/ac15.log) includes the named Rust integration tests against the real binary and loopback hub. The cycle helper compares parsed JSON excluding generated timestamps, and compares artifact bytes directly.

| Criterion | Verdict | Evidence and observation |
| --- | --- | --- |
| AC1 | pass | Probe, offline board changes from empty to demo after adding the record. |
| AC2 | fail | Suite api_reads_answer_as_the_hub_does covers all ten paths and queries. Probe v1 fails for projects. |
| AC3 | pass | Same cycle test compares raw spec bytes with no final newline. |
| AC4 | pass | Probe and suite api_reads_refuse_as_the_hub_does plus cycle read test cover excluded paths, missing and repeated parameters and unknown records. |
| AC5 | pass | Suite api_actions_do_what_the_page_does compares replies, ticket and queue state, answers, pause and resume across two factories. No CLI key created. |
| AC6 | pass | Same cycle test compares late cancel and missing project refusals and records. CLI flow also rejects incomplete input. |
| AC7 | pass | Probe, unknown action exits 1 with not found and empty home. |
| AC8 | pass | Probe, valid padded pause succeeds at 262144 bytes and fails unchanged at 262145. Both use src/actions.rs:22 via src/hub.rs:647 and bounded take in src/cli.rs:488. |
| AC9 | pass | Probe, agent variables deny pause and allow reads. Suite api_actions_are_for_a_person covers --run and conflicting run. |
| AC10 | pass | Probe compares successful pause and persisted flag with and without both ambient variables. |
| AC11 | pass | Probe parses each complete JSON output. Suite the_factory_updates_itself_and_goes_back_when_it_must receives one reply before releasing the update worker. |
| AC12 | pass | Probe and suite api_reads_work_with_no_hub_and_leave_nothing check offline files, key, skills and pid. |
| AC13 | fail | Probe v1, relative home. |
| AC14 | pass | [Help and design](evidence/ac14.log), sections 11 and 12, both forms and successful specs preview. |
| AC15 | pass on recheck | Suite lint and cargo test exit 0. [Locked rerun](evidence/ac15-recheck.log) passed all 184 tests. |

The first cargo test --locked exited 101. The session-launch test hit OS error 2 spawning a subprocess at tests/cycle.rs:156. Both complete repeats passed without code changes. The cause of that one failure remains undetermined. No SSH or cross-machine behavior was tested.
