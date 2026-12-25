# T-5 verification · q-0048-r1

**Fail. Return to Build for v4.** Candidate `09908bf14e2a0d9fd514fdb5cfdd6024f84dad89` against main `ed39fc5`. Both answers apply. The exception for old relative team records cannot apply here because the fixture has no instances.

## v4 · major · open again · Hub and CLI disagree on the user team path after first startup

Run `cargo build --locked` then `python3 -u docs/sdlc/t-5/evidence/q-0048/fresh.py`. The [probe](evidence/q-0048/fresh.py) starts a local hub with `FACTORY_HOME=alias/records`, where alias links to storage and records does not exist yet. The hub creates records. Add one user team and read /api/projects through both interfaces from the same directory with identical environment. The [first run](evidence/q-0048/fresh.log) and [repeat](evidence/q-0048/repeat.log) agree.

| Caller | Result | teams[].path relative to scratch root |
| --- | --- | --- |
| Hub | HTTP 200 | alias/records/specs/factories/own/factory.yaml |
| CLI | exit 0 | storage/records/specs/factories/own/factory.yaml |

Both paths identify the same file. The probe exits 0 on completion and prints False for equality. Resolving only teams[].path makes the documents equal. A client comparing the returned paths sees two identifiers for one team.

At src/util.rs:80 canonicalization falls back to the unresolved name if the home is missing. The hub retains that value at src/hub.rs:470 while subsequent invocations resolve the existing home. src/specs.rs:964,972 publish the difference. Resolve the longest existing ancestor for a missing relative home and append its missing components without creating directories on reads. Add a first-start regression alongside the existing linked-home test.

## Proof commands

Logs below are in [evidence/q-0048](evidence/q-0048/). Run `sh docs/sdlc/t-5/evidence/q-0048/recheck.sh` after building for the offline, live hub, path and documentation probes. ac15.log records the build and suite commands. The suite ran with FACTORY_HOME, FACTORY_INSTANCE, FACTORY_RUN, FACTORY_RUN_SESSION, FACTORY_SEAT, GIT_CONFIG_GLOBAL, GIT_EDITOR and GIT_PAGER unset. Local paths and machine names are masked.

| Criterion | Verdict | Observation |
| --- | --- | --- |
| AC1 | Pass | probe.log shows an offline board with zero instances and then demo. |
| AC2 | Fail | api_reads_answer_as_the_hub_does compares ten paths and queries. fresh.log and repeat.log show unequal user team paths after first startup. |
| AC3 | Pass | Same cycle test compares raw artifact bytes without a trailing newline. |
| AC4 | Pass | Same test compares four missing records with HTTP. api_reads_refuse_as_the_hub_does checks excluded paths and missing or repeated parameters. |
| AC5 | Pass | api_actions_do_what_the_page_does compares HTTP and CLI replies, ticket and queue state, answer count and pause/resume. No CLI key appears. |
| AC6 | Pass | Same test compares late cancellation and unknown project refusals and checks unchanged state. api_actions_refuse_what_the_page_would checks incomplete JSON. |
| AC7 | Pass | probe.log shows unknown action, not found JSON, exit 1 and an empty home. |
| AC8 | Pass | probe.log shows 262145 bytes refused unchanged and 262144 accepted. api_do caps input at shared MAX_BODY plus one. |
| AC9 | Pass | api_actions_are_for_a_person and probe.log cover seat, run, --run, blank values, unchanged records and permitted reads. |
| AC10 | Pass | probe.log compares pause replies and stored state with and without both ambient variables. |
| AC11 | Pass | Probes parse whole stdout. the_factory_updates_itself_and_goes_back_when_it_must receives one JSON reply before releasing the worker. |
| AC12 | Pass | probe.log and api_reads_work_with_no_hub_and_leave_nothing check the offline home, skill directories, key and pid. |
| AC13 | Pass | links.log and projects.log compare sibling callers using links and parent components. See also team.log, manifest.log and probe.log for v1–v3. |
| AC14 | Pass | [Help and DESIGN](evidence/q-0048/ac14.log) show both forms, section 12 reference to section 11, refusal, size, exits and legacy limit. Specs preview validates. |
| AC15 | Pass | ac15.log records lint and cargo test --locked exiting 0 with 110 library, 11 CLI and 70 cycle tests passing. tmux 3.8a was present. |
