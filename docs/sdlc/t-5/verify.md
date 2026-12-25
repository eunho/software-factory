# T-5 independent verification · q-0044-r1

**Fail — return to Build for v4.** Judged `af06a43f9a4cdc3ba7497f2d48d717002eae8e68` against `ed39fc5`. Answer 2 resets Verify to attempt 1. Answer 1 excludes old records with relative team references from AC2 and AC13. The failure below requires no instance record.

## v4 · major · open · User team paths in /api/projects depend on the caller's directory

Run `python3 -u docs/sdlc/t-5/evidence/q-0044/projects.py` after `cargo build --locked`. The [probe](evidence/q-0044/projects.py) installs a copy of the starter team as own under a scratch home. The [responses](evidence/q-0044/projects.log) show HTTP 200 and CLI exit 0. Probe exit 0 means it completed. Both equality checks print False.

- AC2. The hub reports `<scratch>/records/specs/factories/own/factory.yaml`. From child with FACTORY_HOME=../records the CLI reports `<scratch>/child/../records/specs/factories/own/factory.yaml`.
- AC13. Keeping the arguments and environment identical and changing only the working directory to sibling replaces child with sibling in the JSON. A consumer comparing team paths sees different identifiers for the same file.
- All five paths pass samefile. The absolute-home control matches the hub. Resolving just teams[].path makes every response identical.

At src/util.rs:74 making the home absolute retains parent components. src/specs.rs:964,972 prints that spelling in the team list returned by src/hub.rs:1061. Give existing user manifests a stable path in the shared listing, respecting symlinks and preserving reads of absent homes. Add a hub comparison with a user team and two sibling callers using ../records.

**v1, v2 and v3 stay closed.** The [runtime log](evidence/q-0044/ac1-13.log) replays probe.py, q-0038/team.py and q-0040/manifest.py. The name collision and relative agent comparisons match. With a relative home, real up stores an absolute team path and all callers and the hub return eight roles. Scratch prefixes and machine names are masked.

## Criterion evidence

The [suite log](evidence/q-0044/ac15.log) records the configured commands and named tests below. The runtime and [documentation](evidence/q-0044/ac14.log) logs include command lines and exits.

| Criterion | Verdict | Proof |
| --- | --- | --- |
| AC1 | Pass | Runtime log shows offline board before and after adding demo. |
| AC2 | Fail | api_reads_answer_as_the_hub_does covers ten paths and queries. The user team case above fails. |
| AC3 | Pass | Same test compares raw artifact bytes with no final newline. |
| AC4 | Pass | Runtime log and api_reads_refuse_as_the_hub_does cover excluded paths and parameter errors. Cycle reads compare four missing records with HTTP. |
| AC5 | Pass | api_actions_do_what_the_page_does compares HTTP and CLI results and records for add-ticket, ticket, answer and pause/resume. No CLI page key appears. |
| AC6 | Pass | Same test compares stale cancellation and unknown project refusals and preserved records. api_actions_refuse_what_the_page_would covers incomplete input. |
| AC7 | Pass | Runtime log shows unknown action, exit 1, not found and empty home. |
| AC8 | Pass | Runtime log shows 262145 refused unchanged and 262144 accepted. cli::api_do bounds stdin at shared MAX_BODY plus one. |
| AC9 | Pass | Runtime log and api_actions_are_for_a_person cover seat, run, conflicting --run, blank values and allowed reads. |
| AC10 | Pass | Runtime probe compares pause response and persisted state with and without both ambient variables. |
| AC11 | Pass | Full stdout parses. the_factory_updates_itself_and_goes_back_when_it_must reads one JSON answer before releasing the update worker. |
| AC12 | Pass | Empty offline home and api_reads_work_with_no_hub_and_leave_nothing check skills, page key and hub pid. |
| AC13 | Fail | Sibling comparison above isolates the working directory. |
| AC14 | Pass | Documentation log shows help, DESIGN sections 11 and 12, legacy limit and specs preview. |
| AC15 | Pass | Configured lint and cargo test --locked exited 0 with 109 library, 11 CLI and 69 cycle tests passing. tmux 3.8a was present. |
