# T-3

## Ticket (quoted data)

> Tests fail inside a seat session
>
> Make the tests clear inherited FACTORY_* variables so cargo test passes inside a seat session

## Brief

Triage: ready for an agent.
- Category: bug
- What is asked: `cargo test` passes when run from inside a factory seat session, because the tests no longer pick up what that session exports.
- Verified on base `405ec63`, inside a seat session (`cargo test --no-fail-fast`, with `--locked` for the runs with variables cleared):
  - Nothing cleared: exit 101. Library tests 69 passed, 39 failed; `cycle` tests 32 passed, 28 failed. One message seen: `FACTORY_SEAT '<seat>' is not a seat of this instance`.
  - `FACTORY_SEAT`, `FACTORY_RUN`, `FACTORY_RUN_SESSION`, `FACTORY_INSTANCE` cleared: exit 101. Library 108 passed, `cli_flow` 5 passed, `cycle` 32 passed, 29 failed.
  - Those four and `GIT_CONFIG_GLOBAL` cleared: library 108 passed, `cli_flow` 5 passed, `cycle` 60 passed, 1 failed (`a_person_runs_a_project_from_the_page`, "not within 15 seconds: the hub answers"). That test passed when run alone.
- So `FACTORY_*` is only part of the cause. A seat session also exports `GIT_CONFIG_GLOBAL`, pointing at the factory's git settings with the note-scrubbing filter, and the `cycle` tests inherit it.
- Where it lives: test setup, both the in-process library unit tests and the helpers that start child processes in the CLI and cycle tests.
- Already done or decided: not fixed on the base. The CLI and cycle helpers clear some variables, not all, and the library unit tests clear none. T-1 and T-2 do not cover it.
- Blocked by: none
- Not checked: why each `cycle` test fails under the inherited git settings. Whether the hub timeout is only load on this run. Other inherited variables that did not cause a failure here.
- Assumptions:
  - The outcome ("passes inside a seat session") is the goal, so clearing the inherited `GIT_CONFIG_GLOBAL` in tests is in scope along with `FACTORY_*`.
  - The fix belongs in test setup. What a seat session exports, and how the product treats those variables, stays as it is.
  - A test that sets one of these variables on purpose keeps doing so. No test is removed or weakened.
  - Checking this needs a run with the seat variables present, since the factory gate may not have them.
  - The single hub timeout is not part of this ticket unless it recurs on a clean run.
