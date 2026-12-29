# SDLC Software Factory

A Rust runtime that gives a git repository a persistent team of coding-agent
seats, a durable queue, and an autonomous SDLC cycle:

```
triage → define → plan → build → gate → verify → review → ship → done
```

- `docs/DESIGN.md` is the contract between modules, the config shape, the spec
  shape, the queue, and the hub API. Read it before changing anything and
  change it together with the code.
- `src/` is the Rust package. The binary is `factory`.
- `skills/` and `specs/` are bundled into the binary by `build.rs`.
- `tests/` holds offline unit tests and CLI flow tests.
- User state lives under `$FACTORY_HOME` (default `~/.factory`). Project
  launch files live under `.factory/` in the repository.

## Rules

- Prefer editing existing files. Keep the standard library unless a small,
  established crate removes real risk. Current dependencies are `clap`,
  `serde`, `serde_json`, `serde_yaml`, `chrono`, and `anyhow`.
- The pushed ticket branch is the truth. `docs/sdlc/<ticket-id>/status.json`
  routes work. The factory keeps no second state machine; `instance.json`, the
  board, and event lines are projections.
- YOLO mode is on by default. Every agent starts with permission bypass.
  `FACTORY_YOLO=0` disables it for default-policy seats; a seat's `locked` or
  `full-bypass` policy wins. No step may wait on a prompt.
- Clean work continues without a person. Do not add a human gate for a routine
  closeout. Escalate only for person-only actions, important uncertain
  decisions, high-risk tickets without written authority, attempt caps, or
  unrepairable failures.
- Issue text reaches an agent only as a file. It never goes into prompts, queue
  summaries, event messages, or notify lines. Each line names the reference, the
  reason, counts, and paths only.
- Bundled skills install offline on first use into `$FACTORY_HOME/skills`,
  `~/.claude/skills`, and `~/.agents/skills`. Never call a skill installer from
  the network. Never overwrite an unmanaged skill folder without `--force`.
- Never change the bundled skills to fit one ticket. Fix the ticket.
- The author and the judge differ: build and verify/review use different model
  families. Verify and review never edit product code.
- A finding that needs an unusual setup is minor, and is recorded as a known
  limit. It is major only when it can lose data, weaken security or privacy,
  make a step wait on a prompt, or break normal use.
- A finding that needs two independent failures at once is minor, also for
  security, unless someone without access to this computer account can cause it.
- Do not use the old platform name anywhere in the product, docs, skills, or
  tests. The product name is **SDLC Software Factory**.

## Before finishing a change

Run the checks and make them pass:

```sh
cargo test
```

For a change that touches the bundled skill index, specs, or CLI help, also run:

```sh
cargo run -- specs preview sdlc-factory
```
