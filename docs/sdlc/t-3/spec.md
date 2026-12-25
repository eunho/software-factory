# Tests pass inside a seat session

## Problem

A factory seat session exports `FACTORY_*` variables and a `GIT_CONFIG_GLOBAL`
that points at the factory's git settings. The tests inherit them, so
`cargo test` fails inside a seat (see `ticket.md`: 67 failures with nothing
cleared). The agents that build and verify this repository run the tests there,
so they get red results that have nothing to do with their change.

## Outcome

`cargo test` gives the same result inside a seat session as in a clean shell.

## Acceptance criteria

The "seat environment" is: `FACTORY_SEAT`, `FACTORY_RUN`,
`FACTORY_RUN_SESSION` and `FACTORY_INSTANCE` set to values naming no test
fixture, and `GIT_CONFIG_GLOBAL` naming a file that sets
`core.attributesFile` to a rule `**/t-[0-9]*/** filter=factory-private` and
defines that filter with `required = true` and a `clean` command but no
`smudge`. It can be built in a temporary directory without a running factory.

- AC1 (repro): in the seat environment, `cargo test --locked --no-fail-fast`
  exits 0.
- AC2: it also exits 0 when, in addition, every other `FACTORY_*` variable the
  code reads (at least `HOME`, `HOST`, `YOLO`, `TMUX`, `SKILLS_AUTO`,
  `CLAUDE_BIN`, `CODEX_BIN`, `GH_BIN`, `CLAUDE_SKILLS_DIR`,
  `AGENTS_SKILLS_DIR`) is set to a value that would break a test that used it:
  wrong name, wrong flag, or a path that does not work.
- AC3: after the AC2 run, the directories named by the inherited
  `FACTORY_HOME`, `FACTORY_CLAUDE_SKILLS_DIR` and `FACTORY_AGENTS_SKILLS_DIR`
  are still empty.
- AC4: clearing is by the `FACTORY_` prefix, not only the names above: a test
  or check shows that an inherited, made-up `FACTORY_` variable does not reach
  the tests or the processes they start.
- AC5: a single test picked by name, from the library and from `cycle`, passes
  in the seat environment, so the result does not depend on which test ran
  first.
- AC6: in a clean shell `cargo test --locked` still passes, with no fewer tests
  than on the base (108 library, 5 `cli_flow`, 61 `cycle`) and none newly
  ignored.
- AC7: `cargo fmt --check` passes.

## Must stay the same

- What a seat session exports and how the `factory` binary reads it.
- A test that sets a `FACTORY_*` variable or `GIT_CONFIG_GLOBAL` on purpose
  still gets that value, including the test of the private-notes filter.
- No assertion is weakened, and no test is removed, ignored or forced to run
  single-threaded to hide the problem.

## Non-goals

- Changing product code paths, including the git settings written for seats.
- Isolating tests from the person's own `~/.gitconfig` or from variables that
  are neither `FACTORY_*` nor `GIT_CONFIG_GLOBAL`.
- The one hub start timeout seen during triage, unless it recurs on a clean run.

## Decisions and assumptions

| Decision | Why | Authority |
| --- | --- | --- |
| Inherited `GIT_CONFIG_GLOBAL` is in scope | Clearing only `FACTORY_*` leaves 29 `cycle` tests failing, and the ticket's goal is a passing run in a seat | `ticket.md` triage brief |
| The fix is in test setup; code under `src/` changes only for test-only parts | The product reads these variables on purpose | factory default |
| Cover every `FACTORY_*` name, not only the four that failed | The ticket says `FACTORY_*` | spec |
| How to clear (helper, shared setup, per child process) is left to plan | Internal structure. Note: library tests run in parallel threads in one process, so changing the process environment inside a running test is a race | factory default |
| Risk is low, no person question | Test-only and reversible | factory default |

## Open questions

None.

## Follow-ups

- Product bug, not fixed here: the git settings the factory writes for seats
  mark `factory-private` as required and give it no `smudge` command
  (`src/private.rs`). Git then fails any checkout of a ticket artifact file.
  In this run, `git worktree add` for `t-3` failed with
  `docs/sdlc/t-1/answers.md: smudge filter factory-private failed`. It was
  worked around for that one command with
  `-c filter.factory-private.smudge=cat`. This affects every seat and deserves
  its own ticket soon.
- The triage commits for this ticket were on a local branch (`self-update`) and
  not on `origin/t-3`. Define copied them onto `t-3`. The originals are still on
  `self-update` and would put `docs/sdlc/t-3/` into that branch's pull request.

## Verification plan

1. Build the seat environment in a temporary directory, export it, and run
   `cargo test --locked --no-fail-fast` (AC1). Before the fix this fails.
2. Add the AC2 values with empty directories for AC3, run again, then list those
   directories.
3. Run one library test and one `cycle` test by name in the same environment.
4. Run `cargo test --locked` with those variables unset, and `cargo fmt --check`.

The factory gate does not have the seat variables, so steps 1 to 3 must be run
by verify with them set.
