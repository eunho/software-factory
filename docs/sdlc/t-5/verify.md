# T-5 verification · q-0052-r1

Candidate `0ddcd5a248852305a5d0df5acf446a0b9a3d5307` against the spec after answer 3. Answer 4 authorized a fresh attempt.

## Evidence

- [Gate and integration tests](evidence/q-0052/ac15.log) use the commands from main with seat and Git overrides cleared as in [recheck.sh](evidence/q-0052/recheck.sh). tmux was present (`tmux -V` returned `tmux 3.8a`).
- `sh docs/sdlc/t-5/evidence/q-0052/recheck.sh` runs [the independent probes](evidence/q-0052/check.py) and captures [probe.log](evidence/q-0052/probe.log) and [ac14.log](evidence/q-0052/ac14.log). The probes reuse prior fixtures with absolute homes and check relative refusal separately. Local paths and machine names are redacted.

| Criterion | Verdict | Proof |
| --- | --- | --- |
| AC1 | Pass | probe.log shows the offline board empty, then populated with demo. |
| AC2 | Pass | api_reads_answer_as_the_hub_does compares ten live HTTP paths including filtered queue and terminal, omitting generated_at. probe.log shows relative home refusals for read, action, serve and up, exit 1 with an absolute path instruction. |
| AC3 | Pass | The same cycle test compares the exact bytes of a multiline spec lacking a final newline. |
| AC4 | Pass | The cycle test compares four missing records. api_reads_refuse_as_the_hub_does covers missing and repeated parameters. probe.log shows excluded paths refused with no files left. |
| AC5 | Pass | api_actions_do_what_the_page_does compares replies and records across add-ticket, cancellation, answer, pause and resume. No CLI page key. |
| AC6 | Pass | That test compares stale cancellation and unknown project errors and unchanged records. api_actions_refuse_what_the_page_would checks incomplete JSON. |
| AC7 | Pass | probe.log shows an unknown action returns not found and exit 1, leaving the home empty. |
| AC8 | Pass | probe.log shows pause refused at 262145 bytes without mutation and accepted at 262144. src/cli.rs:486 limits input to the shared actions::MAX_BODY plus one. |
| AC9 | Pass | api_actions_are_for_a_person and probe.log check seat, run, --run, blanks, permitted reads and unchanged state. |
| AC10 | Pass | probe.log compares pause replies and stored state with both ambient variables set and unset. |
| AC11 | Pass | Probes parse complete stdout. the_factory_updates_itself_and_goes_back_when_it_must gets one reply while the worker is still waiting. |
| AC12 | Pass | api_reads_work_with_no_hub_and_leave_nothing checks skill locations, pid and key. The independent offline probe also left the home empty. |
| AC13 | Pass | probe.log compares callers beside a conflicting file, with a project-relative agent, a newly recorded team and a linked absolute home. |
| AC14 | Pass | ac14.log shows both help forms, DESIGN sections 11 and 12 with the CLI cross-reference, and successful specs preview. |
| AC15 | Pass | ac15.log records formatting, Clippy and cargo test --locked exiting 0. All 109 library, 12 CLI and 68 cycle tests passed. |

## Findings and limits

No open findings. The collision and relative agent probes confirm v1 and v2. A fresh up recorded an absolute manifest and both callers and the hub returned eight roles (v3). For v4, the original relative home is refused. A fresh hub and two callers given the same absolute link returned identical project JSON before any path normalization.

Different spellings of one folder may still produce different path strings. Answer 3 accepts that limit and excludes legacy relative team records. No migration was tested.
