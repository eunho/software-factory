# T-5 independent verification, attempt 2

**Fail. Return to Build for v2.** Judged `97897aea882a55c0e35bd85f2598acf6b00a98db` against `ed39fc5`. No new answers. Verification changed only T-5 artifacts. All runtime probes used isolated records.

## Findings

**v2 · major · open — Relative agent paths change the roles returned by /api/agents.** Run `python3 docs/sdlc/t-5/evidence/q-0038/team.py` after cargo test. The [reproducer](evidence/q-0038/team.py) prints equality checks. Exit 0 means the probe and its control completed. [Results](evidence/q-0038/control.log) reproduce the [first run](evidence/q-0038/ac2-13.log).

- AC2. A user team has an absolute manifest path and a lead with `agent_ref: "path:leader"`. Both processes start beside the leader folder with the same absolute home. GET returns eight roles. The CLI exits 0 but replaces the roles with a project error about missing agent.yaml.
- AC13. With identical `FACTORY_HOME=../records`, the CLI returns eight roles from folder a and an error from sibling b. Changing just the agent reference to its absolute path restores all eight roles in all three CLI calls.
- `src/team.rs:156-178` loads and validates the recorded team. `src/specs.rs:418-424` resolves relative agent paths from the process directory. Only the CLI with an absolute home changes that directory to root (`src/cli.rs:468-474`). Use a common stable base for recorded relative agent references, preserving valid project-relative launches. Add hub parity and sibling-directory tests with an actual relative agent path.

**v1 · closed.** The bundled-name collision now passes both comparisons in the [original probe with longer startup polling](evidence/q-0038/extended.log). The [initial](evidence/q-0038/ac1-13.log) and [retry](evidence/q-0038/retry.log) runs exhausted the original polling window before assigning page. Only the polling count changed for the successful run. The new cycle tests also cover team lookup and project start beside a same-named file.

## Proofs

[Probe](evidence/q-0038/extended.log) records CLI arguments, extra environment names, input length, exit and stdout. [Suite](evidence/q-0038/ac15.log) records the lint and test commands. The Rust cycle tests drive the binary and loopback HTTP hub with tmux installed.

| Criterion | Verdict | Evidence |
| --- | --- | --- |
| AC1 | pass | Probe shows offline board before and after adding demo. |
| AC2 | fail | Suite api_reads_answer_as_the_hub_does covers all ten paths and queries. The additional agents case fails under v2. |
| AC3 | pass | Same test compares raw artifact bytes without a final newline. |
| AC4 | pass | Probe, api_reads_refuse_as_the_hub_does and cycle reads cover excluded paths, missing and repeated parameters, unknown records and exit codes. |
| AC5 | pass | api_actions_do_what_the_page_does compares answers, ticket and queue state, answer count and pause/resume with HTTP. No CLI key appears. |
| AC6 | pass | Same test compares late cancel and missing project errors and records. CLI flow checks incomplete JSON. |
| AC7 | pass | Probe returns not found, exit 1 and empty home. |
| AC8 | pass | Probe accepts a valid 262144-byte pause and rejects 262145 unchanged. Bounded take at src/cli.rs:489 shares src/actions.rs:22 with src/hub.rs:647. |
| AC9 | pass | Probe denies agent actions and permits reads. api_actions_are_for_a_person covers blank and conflicting run values and --run. |
| AC10 | pass | Probe compares successful pause reply and stored flag with and without both ambient variables. |
| AC11 | pass | Probe parses whole stdout. the_factory_updates_itself_and_goes_back_when_it_must reads one JSON answer before releasing the update worker. |
| AC12 | pass | Probe and api_reads_work_with_no_hub_and_leave_nothing check offline files, skills, key and pid. |
| AC13 | fail | v2 reproduces different project data from siblings. |
| AC14 | pass | [Help, design sections 11 and 12 and specs preview](evidence/q-0038/ac14.log). |
| AC15 | pass | Suite shows configured lint and cargo test --locked exit 0 with 109 library, 11 CLI and 66 cycle tests passing. |

The separate cargo test run also passed all 186 tests. SSH and cross-machine behavior are outside this verification.
