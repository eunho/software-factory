# GH-3: M1: Node foundation: config, step resolution, ledger and events

- Issue: https://github.com/eunho/software-factory/issues/3 (open)
- Author: @eunho, created 2026-11-18T03:56:20Z
- Labels at snapshot: `enhancement`, `ready-for-agent` (now `in-progress`, set by this run's claim)
- Parent: #2 (sub-issue; #2 is the map of the Node rebuild, M1 to M8)
- Blocked by: none. Blocks: #4 (M2).
- Comments: none at 2026-11-18T04:16Z.
- Triage: the issue was written by the gh-2 define run as one child of an approved split, labeled
  `ready-for-agent`. Its body is the brief. It is a feature, so there is no repro to rerun. Its
  sources are `docs/sdlc/gh-2/spec.md` and ADRs 0001 to 0003 on the `gh-2` branch.

## Body (verbatim)

Part of #2, the map of the Node rebuild (M1 of M1 to M8, built in order). The split, its decisions and these bodies come from [docs/sdlc/gh-2/spec.md](https://github.com/eunho/software-factory/blob/gh-2/docs/sdlc/gh-2/spec.md). ADRs (accepted, on the `gh-2` branch until M1 lands them): [0001](https://github.com/eunho/software-factory/blob/gh-2/docs/adr/0001-rebuild-the-factory-on-node.md), [0002](https://github.com/eunho/software-factory/blob/gh-2/docs/adr/0002-steps-run-as-agent-cli-processes.md), [0003](https://github.com/eunho/software-factory/blob/gh-2/docs/adr/0003-answers-stay-on-the-issue-and-the-lead-agent-only-quotes.md).

Blocked by: none

## Responsibility

Start the Node version beside the Python one.

- Replace the "Python, standard library only, no third-party dependencies" rule in `AGENTS.md` and `docs/DESIGN.md` with the approved Node rule (ADR 0001): "Node 24+, ES modules, plain JavaScript with no build step. Runtime dependencies are `@anthropic-ai/claude-agent-sdk`, `zod`, `croner` and `marked`, each pinned to an exact version with `package-lock.json` committed. Adding a dependency needs an ADR. Tests use `node:test`, run offline, and spend nothing." Describe the Node runtime and its entry point in `DESIGN.md`.
- Port config loading, merging and validation (defaults, `$FACTORY_HOME/config.json`, projects, flags), step resolution by risk and attempt, and the family split check.
- Port the ledger: the same JSONL records, safe with concurrent writers in other processes, the Python factory included.
- Port the event stream and the notify hook, and the timestamp format.
- Port the CLI shell with `steps`, `ledger`, `events`, `pause`, `resume`, `project add` and `project list`: the same flags, output and exit codes.
- Land what define wrote on the `gh-2` branch: `docs/sdlc/config.json`, `GLOSSARY.md`, and the accepted ADRs 0001 to 0003. The config's test command becomes the Node suite, plus the Python suite wherever Python can run it. `main` has no config yet, so the gate judges M1 by its own copy; every later child is judged by the one M1 lands.

Works after merge: the Python factory runs as before, and the Node entry point answers those commands on the same `$FACTORY_HOME` with the same output.

Done when: the Node suite (the ported config, ledger, events and CLI tests) passes offline. For the same config, the Node `steps --project P --risk high --attempt 3` prints the table `bin/factory steps` prints. A family-split violation exits 1 with the same message.

## Rules every child keeps

- **The cycle is unchanged.** Every contract in `docs/DESIGN.md` holds, and so do the file formats under `$FACTORY_HOME` (config, ledger, events, state, logs) and on ticket branches. Until M5, the Python and Node versions can therefore share one `$FACTORY_HOME` and one set of ticket branches.
- **Python is the behavior to match until M5.** Each child ports the scenarios and assertions of the Python tests for what it replaces into the Node suite, which is offline and uses a stub agent, local bare remotes and the local tracker. Those ported tests are the parity evidence, because the Python suite cannot run on Windows.
- **A working factory after every merge.** `bin/factory` (Python until M5) still runs the whole cycle. The Node part a child adds works on its own for what it covers, through the Node entry point.
- **Docs change with the code.** Each child updates `docs/DESIGN.md`, and `AGENTS.md` and `README.md` wherever a command, a prerequisite or a rule changes.
- **AGENTS.md rules hold.** Every step agent runs with its permission-bypass flag. Issue text reaches an agent only as a file. Event messages and notify pings never carry issue text. The skills are never changed to suit the factory.
- **Windows, macOS and Linux.** The Node factory runs on all three. Where they differ (killing a process tree, file locks, the service), each gets its own path and a test. Gate checks run through bash, which is Git Bash on Windows.
- **The gate until M5.** The test command is the Node suite, plus the Python suite wherever Python can run it (macOS and Linux). On Windows the Python tests are the reference the Node tests are ported from, not a check.

