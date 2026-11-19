# Software Factory

An always-on runtime that takes GitHub issues through
triage → define → plan → build → gate → verify → review → ship using the
`sdlc-*` skills (https://github.com/eunho/skills). It runs unattended and
answers for the operator where a phase stops to ask, unless the question is
important and uncertain, needs something only a person can do, or the ticket
is high risk.

- `docs/DESIGN.md`: the contract between modules, the config shape, the board
  JSON. Read it before changing anything, and change it together with the code.
- `factory/`: the Python package. Standard library only, Python 3.11+.
- `config/defaults.json`: shipped defaults. User config lives in `~/.factory/config.json`.
- `tests/`: offline tests with a stub agent and local bare git remotes.

Rules:

- The factory never does a phase's work and keeps no state of its own that
  cannot be rebuilt from git and GitHub. `status.json` on the pushed ticket
  branch is the truth.
- Every agent runs with its permission-bypass flag. No step may wait on a prompt.
- Issue text reaches an agent only as a file, never inside a prompt.
- Node 24+, ES modules, plain JavaScript with no build step. Runtime dependencies are `@anthropic-ai/claude-agent-sdk`, `zod`, `croner` and `marked`, each pinned to an exact version with `package-lock.json` committed. Adding a dependency needs an ADR. Tests use `node:test`, run offline, and spend nothing.
- Never change the skills to suit the factory: they must keep working when a
  person runs them by hand. The factory adapts around them.
- Every answer the factory gives for the operator is visible: on the issue,
  in `answers.md` as the factory's, in the ledger and the event stream. Event
  messages and notify pings never carry issue text.

Before finishing any change: `bash scripts/test.sh`.
