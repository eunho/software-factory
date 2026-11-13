# Software Factory

An always-on runtime that takes GitHub issues through
triage → define → plan → build → gate → verify → review → ship using the
`sdlc-*` skills (https://github.com/eunho/skills). A person approves each spec;
the rest runs unattended.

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
- No third-party dependencies.

Before finishing any change: `python3 -m unittest discover -s tests -v`.
