# Simplicity review for GH-3

The pinned head is `f5b4681a2ec0bd48c477da24363f67502badb9f9`. The merge base is `3cdc6b52ff9ee49b46b088f5c054d6b8618025a6`. I reviewed the three-dot diff and the two-dot commit list at those refs. The diff from verified commit `93ca941ca71214825413d9171694ff30430d6aa3` to the pinned head is empty outside `docs/sdlc/gh-3`.

Both findings are minor.

## Findings

- **r11, minor, still open** at `tests/node/cli-ledger.test.js:24`. The empty-ledger assertion starts the same CLI command twice against one unchanged home. It spreads the second response into the expected object and overwrites the three fields under test. The extra call starts another process in every gate. Invoke plain `ledger` once and compare its exit code, stdout and stderr with literals. Keep the distinct `ledger --json` case.
- **simplicity-new-1, minor** at `tests/node/cli-state.test.js:40`. The new redaction test makes a second CLI invocation for malformed config. Both it and the existing AC2 test at `tests/node/cli.test.js:84` enter the same `cfg.loadConfig()` path (`src/cli.js:127` and `src/cli.js:257`) and the same error handler (`src/cli.js:363`). The separate invocation duplicates file setup, CLI startup and the exit and diagnostic checks. Give the existing AC2 case the synthetic token fixture and assert that the token is absent from its diagnostic, while retaining its exit, stdout, prefix and one-line checks.

## Scope and growth checked

- Read the spec and plan's command, library and shared-file boundaries alongside `build.md` attempt 4, `verify.md`, relevant decisions, `AGENTS.md`, `CLAUDE.md`, `docs/DESIGN.md` and ADRs 0001–0003.
- Inspected the `bin/factory.js` entry point, all nine `src/` modules, `scripts/test.sh`, the package files, and every file in `tests/node/`, including helpers and fixtures. Checked forwarding layers, one-caller abstractions, lifetime of state, configuration, dead code, debug output and test duplication. The command registry and output helpers serve multiple commands. Config and state share the atomic writer. The planned ledger summaries and family-split check have library consumers in the offline tests.
- Inspected every `93ca941` hunk. `src/config.js` added 15 lines and removed three for private exclusive creation, descriptor closure, cleanup and the short diagnostic. `src/pyjson.js` added eight and removed three to preserve large integers through the existing Python-value adapter. `tests/node/cli-state.test.js` added 32 and removed one for the new regression assertions and the independent Python availability check. The writer starts cleanup only after acquiring its own temporary file. The adapter uses the existing number parsing and formatting boundary.
- Recomputed `build.md:105` using `git diff --shortstat <pinned-base>...93ca941^ -- . ':!docs'` and the same command at `93ca941`. Both diffs have 29 files and two deletions. Additions rise from 2,720 to 2,768, with 17 net runtime and 31 net test lines in the fix commit. The overlapping malformed-config invocation accounts for the avoidable growth found in the fix.

This review used source and history inspection and relied on the existing Linux and Windows verification for the pinned product.
