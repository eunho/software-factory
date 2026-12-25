# T-5 independent verification, attempt 3

**Fail. AC2 and AC13 fail for a named user team installed under a relative factory home.** Return to Build for v3, subject to the factory attempt cap. Judged `e239ef4b4fdcedc72dcf3ec67d080f138f81c5ef` against `ed39fc5`. No answers were supplied. Only T-5 verification artifacts changed.

## v3 · major · open · Relative team manifests lose all roles

Run `python3 -u docs/sdlc/t-5/evidence/q-0040/manifest.py` after building the debug binary. The [probe](evidence/q-0040/manifest.py) uses an isolated home and a copy of the bundled team. It creates the record with the real command `FACTORY_HOME=records factory up own --name demo --no-daemon`. The [first run](evidence/q-0040/manifest.log) and [repeat with control](evidence/q-0040/control.log) both report False for both comparisons. Exit 0 indicates probe completion.

- AC2. From the launch directory, with the same absolute home, GET /api/agents returns eight roles. The CLI exits 0 with a project error naming missing /records/specs/factories/own/factory.yaml.
- AC13. With the same records, the CLI finds eight roles from the launch directory using records and none from its child using ../records. Changing only the stored spec_ref to its absolute path restores eight identical roles in all three calls.
- The named user lookup stores the relative user_file at src/specs.rs:361 and src/supervise.rs:864. On read, src/team.rs:156 passes it to src/specs.rs:330, which joins it to the process directory. The CLI changes that directory to / for an absolute home at src/cli.rs:472. Resolve named team references against a stable factory location when recording them and handle existing relative user-team records consistently. Test a real launch with a relative home, then compare hub and CLI from different directories.

**v1 and v2 remain closed.** The [replays](evidence/q-0040/ac1-13.log) show equality for the bundled-name collision and the relative agent reference with all eight roles. v3 affects the team manifest itself before any member lookup.

## Proofs

The [runtime log](evidence/q-0040/ac1-13.log) records the commands for both prior probes. Only the first probe's startup polling window was extended. The [suite log](evidence/q-0040/ac15.log) records commands, outputs and exits for the tests below, including real loopback HTTP comparisons with tmux present.

| Criterion | Verdict | Evidence |
| --- | --- | --- |
| AC1 | Pass | Runtime log shows offline board before and after adding demo. |
| AC2 | Fail | api_reads_answer_as_the_hub_does compares ten paths and queries. The additional user team case fails under v3. |
| AC3 | Pass | Same cycle test compares artifact bytes including an unterminated final line. |
| AC4 | Pass | Runtime log and api_reads_refuse_as_the_hub_does cover excluded paths and missing or repeated parameters. Cycle reads compare four missing records and exit codes. |
| AC5 | Pass | api_actions_do_what_the_page_does compares ticket creation, cancellation, answers, pause and resume with HTTP, including stored state and absence of a CLI page key. |
| AC6 | Pass | Same test checks late cancellation and unknown project errors and unchanged state. CLI flow covers incomplete input. |
| AC7 | Pass | Unknown action exits 1 with not found and leaves the scratch home empty. |
| AC8 | Pass | Runtime log shows 262145 bytes refused unchanged and 262144 accepted. src/cli.rs uses take with the shared MAX_BODY plus one. |
| AC9 | Pass | Runtime log and api_actions_are_for_a_person check reads and refusals under seat, run and --run including conflicts. |
| AC10 | Pass | Runtime probe compares pause response and persisted flag with and without both ambient variables. |
| AC11 | Pass | Whole stdout parses. the_factory_updates_itself_and_goes_back_when_it_must receives the response before releasing the worker. |
| AC12 | Pass | Empty offline home and api_reads_work_with_no_hub_and_leave_nothing cover skills, key and hub pid. |
| AC13 | Fail | v3 changes the result when the caller moves to a child directory. |
| AC14 | Pass | [CLI help, design sections 11 and 12 and successful specs preview](evidence/q-0040/ac14.log). |
| AC15 | Pass | Configured lint and cargo test --locked exited 0 with 109 library, 11 CLI and 68 cycle tests passing. |
