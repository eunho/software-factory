# T-5 verification · q-0046-r1

**Fail. Return to Build for v4.** Candidate `b7ff72b37cd28488b48513201174a566ed2a07a3` against main `ed39fc5`. Answers 1 and 2 apply. No product files changed during Verify.

## v4 · major · reopened · User team paths in /api/projects depend on the caller's directory

The [original sibling test](evidence/q-0046/projects.log) now passes for `../records`. The [new test](evidence/q-0046/links.py) uses a shared home linked as `records` in two directories. It creates a user team and **no instance**, so the exception for legacy instance records cannot apply.

Run `cargo build --locked` then `python3 -u docs/sdlc/t-5/evidence/q-0046/links.py`. Exit 0 indicates probe completion. The [responses](evidence/q-0046/links.log) show HTTP 200 and CLI exit 0. All three processes use the same environment including `FACTORY_HOME=records`. Only the working directory changes.

| Caller | Returned user team path under the scratch root |
| --- | --- |
| Hub and CLI in root | records/specs/factories/own/factory.yaml |
| CLI in child | child/records/specs/factories/own/factory.yaml |
| CLI in sibling | sibling/records/specs/factories/own/factory.yaml |

Both the homes and manifests pass samefile. Both AC2 and AC13 comparisons print False. The absolute control matches the hub. Resolving only teams[].path makes all responses equal. A client matching team files by returned path sees different identifiers for one file.

At src/util.rs lines 74–94 the home becomes absolute but symlinks are resolved only before a parent component. src/specs.rs lines 964 and 972 expose the resulting spelling. Use a stable path for existing user manifests in the shared listing, retaining existing behavior for absent homes and unreadable files. Include a regression comparison with linked homes.

## Evidence and commands

[Run the probes](evidence/q-0046/recheck.sh) with `sh docs/sdlc/t-5/evidence/q-0046/recheck.sh` after building. Scratch paths and machine names are masked. [Suite output](evidence/q-0046/ac15.log) includes commands and test names. The suite ran with FACTORY_HOME, FACTORY_INSTANCE, FACTORY_RUN, FACTORY_RUN_SESSION, FACTORY_SEAT, GIT_CONFIG_GLOBAL, GIT_EDITOR and GIT_PAGER unset.

v1 through v3 remain closed. [Name collisions](evidence/q-0046/probe.log) give equal answers. [Relative agents](evidence/q-0046/team.log) and [relative home at up](evidence/q-0046/manifest.log) return eight roles consistently and up records an absolute path.

| Criterion | Verdict | Observation |
| --- | --- | --- |
| AC1 | Pass | probe.log shows an offline board with zero instances and then demo. |
| AC2 | Fail | api_reads_answer_as_the_hub_does compares ten paths and queries. links.log shows the user team mismatch. |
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
| AC13 | Fail | links.log isolates the caller directory. |
| AC14 | Pass | [Help and DESIGN](evidence/q-0046/ac14.log) show both forms, section 12 reference to section 11, refusal, size, exits and legacy limit. Specs preview validates. |
| AC15 | Pass | ac15.log records lint and cargo test --locked exiting 0 with 110 library, 11 CLI and 70 cycle tests passing. tmux 3.8a was present. |
