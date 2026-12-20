# SDLC Software Factory

A persistent team of coding-agent **seats** for one git repository. Each seat
has a stable address, a runtime, a role, guidance, and a set of skills. Work
moves through a durable queue and an autonomous SDLC cycle:

```
triage → define → plan → build → gate → verify → review → ship → done
```

The factory runs unattended by default. Clean work continues without a person.
A person is reached only when the factory is stuck, needs an action only a
person can take, or faces an important decision with no written authority.

## What is in the box

- **A Rust CLI (`factory`)**: seats, queue, tickets, SDLC routing, deterministic
  gate, local hub, and background daemon. No Node, no Python.
- **The starter team `sdlc-factory`**: eight seats from intake to ship.
- **A bundled skill library**: the factory operating skills, the SDLC phase
  skills, pod handbooks, product skills, and engineering craft skills.
- **Seats plus guidance**: the starter factory and its role files live in
  `specs/`; the binary embeds them.
- **YOLO mode on by default**: every agent starts with its permission-bypass
  flag, so no step waits at a prompt.
- **Automatic first-run skill install**: on first use the factory installs its
  bundled skills for Claude Code and Codex. It never calls `npx` or the
  network.

## The starter team

| Seat | Role | Runtime |
| --- | --- | --- |
| `control-lead@sdlc-factory` | coordinates seats, answers routine blocks, opens attention items | Claude Code |
| `intake-triage@sdlc-factory` | sorts a ticket, writes the brief, sets the state | Claude Code |
| `delivery-define@sdlc-factory` | writes a checkable spec | Claude Code |
| `delivery-plan@sdlc-factory` | cuts vertical slices with checks | Claude Code |
| `delivery-build@sdlc-factory` | builds and fixes findings | Claude Code |
| `assurance-verify@sdlc-factory` | proves criteria on the real artifact | Codex |
| `assurance-review@sdlc-factory` | independent review on separate axes | Codex |
| `delivery-ship@sdlc-factory` | syncs, gates, and merges the pull request | Claude Code |

Build and verify/review use different runtimes by design: the author and the
judge are separate. The validator enforces that split in the starter spec.

## Requirements

- Rust 1.75 or newer (only needed to build from source).
- `git`.
- `tmux` for live seats.
- Claude Code (`claude`) and Codex (`codex`), logged in, for the starter team.
- Optional: GitHub CLI (`gh`) for repositories on GitHub.

## Build and install

```sh
cargo build --release
cargo install --path .
factory --version
```

The binary embeds `skills/` and `specs/` at compile time. Run `factory setup`
once to check tools and install the bundled skills.

## Quick start

```sh
cd /path/to/your/repository
factory setup                        # tools, home, bundled skills
factory init                         # writes docs/sdlc/config.json (never commits)
factory up --dry-run                 # inspect seats, commands, startup paths
factory up                           # launch the team in tmux
factory add "Export orders as CSV"   # file a local ticket, queue triage
factory ps --nodes                   # seat liveness and queue depth
factory status                       # terminal summary
```

Open the read-only board with `factory serve` at
<http://127.0.0.1:4790/>. To run the hub in the background:
`factory daemon start` (status: `factory daemon status`, stop:
`factory daemon stop`).

To see the next phase for a ticket without changing anything:

```sh
factory route T-1
factory advance T-1
```

If the ticket is blocked, record an answer and resume the blocked phase:

```sh
factory answer T-1 "q1: CSV, keep the existing header"
```

## First run and skills

Skills are bundled with the binary under `skills/`. On the first command that
needs them, the factory installs every bundled skill into:

1. `$FACTORY_HOME/skills/` (canonical copy, default `~/.factory/skills/`),
2. `~/.claude/skills/`,
3. `~/.agents/skills/`.

The install is versioned and idempotent. A skill folder the factory does not
own is never overwritten; it is skipped and reported. `factory skills install
--force` replaces managed skills and conflicts. Nothing is downloaded.

```sh
factory skills list
factory skills show factory-sdlc
factory skills show factory-define
factory context get factory-verify
factory skills install
```

The skill index starts at `factory-skills`. The SDLC contract lives in
`factory-sdlc-contract`; the autonomous human policy lives in `factory-human`.

## YOLO mode

YOLO mode is **on by default**. Seats start with:

- Claude Code: `--dangerously-skip-permissions`
- Codex: `-s danger-full-access`

Turn it off for seats that use the default policy with `FACTORY_YOLO=0`
(`false`, `no`, and `off` also work). A seat's `policy` field still wins in both
directions:

| Seat policy | Behavior |
| --- | --- |
| `default` (or omitted) | follows `FACTORY_YOLO`; on when unset |
| `locked` | forces the non-bypass floor (`--permission-mode acceptEdits`, `-s workspace-write`) |
| `full-bypass` | forces permission bypass even when `FACTORY_YOLO=0` |

No step waits on a prompt. If an agent cannot proceed, it writes `blocked` with
a question and stops.

## How work moves

1. `factory add` writes the idea into a ticket file and queues **triage**. The
   issue text is never put in the queue summary, event line, or prompt.
2. Triage writes the brief and sets the local state. `factory advance` queues
   the next due seat.
3. Each phase seat claims its queue item, reads the task packet and artifacts,
   does the work, writes `docs/sdlc/<ticket-id>/status.json`, commits and pushes
   the ticket branch, completes the item, and runs `factory advance`.
4. After a build pass, the deterministic gate runs `typecheck`, `lint`, and
   `test` from `docs/sdlc/config.json`. Red routes back to build.
5. Verify and review run fresh and on a different model family. They never edit
   product code.
6. Ship merges when `gates.merge` is `auto` (the default) and every check and
   verdict is green. `done` closes the ticket.

The pushed ticket branch is the truth. The queue is custody. The hub and
`instance.json` are projections that can be rebuilt.

## Human involvement

The factory is built so a person mostly does not need to be there.

- `factory init` writes `gates.define: "auto"` and `gates.merge: "auto"`.
- Routine, reversible choices are decided by the phase or lead seat and
  recorded in `decisions.tsv` or `answers.md` as the factory's.
- A person is asked only for:
  - a credential, account, payment, access, or other person-only step;
  - an important decision with low confidence and no written authority;
  - a high-risk ticket with no written authority;
  - a phase at its attempt cap;
  - a merge or environment failure the factory cannot repair.
- Every escalation becomes one durable item in the human attention queue:
  `factory queue list --destination human`.
- A person's answer is recorded verbatim and resumes the blocked phase.

## Common commands

| Command | What it does |
| --- | --- |
| `factory setup [--dry-run]` | check tools, create home, install bundled skills |
| `factory doctor [--strict]` | inspect config, skills, specs, tools |
| `factory specs list\|show\|preview\|validate` | factory specs |
| `factory agents list\|show\|validate` | agent specs |
| `factory skills list\|show\|install` | bundled skills |
| `factory context list\|get` | skill context library |
| `factory up [spec] [--cwd DIR] [--name NAME] [--dry-run]` | start seats in tmux |
| `factory down [NAME] [--force]` | stop seats, keep queue and tickets |
| `factory ps [--nodes]` | instances and seat liveness |
| `factory send <seat@instance> "message"` | type into a live seat terminal |
| `factory whoami` | calling seat identity and queue depth |
| `factory add "<idea>" [--title T]` | file a local ticket and queue triage |
| `factory ticket list\|show\|state\|category` | local tickets |
| `factory route <ticket>` | show the next due step |
| `factory advance <ticket> [--force]` | queue the next due seat |
| `factory answer <ticket> "<text>"` | record an answer and resume |
| `factory gate [ticket] [--dir DIR]` | run the deterministic gate |
| `factory init [path]` | write `docs/sdlc/config.json` |
| `factory queue create\|list\|show\|claim\|complete\|block\|handoff\|transitions` | durable queue |
| `factory serve [--once]` | read-only hub and dispatcher loop |
| `factory daemon start\|stop\|status` | background hub |
| `factory events [-n N] [--follow]` | event stream |
| `factory status` | terminal summary |

Global flags: `--json` for machine output where supported, `--instance NAME`
to select an instance.

## Queue items

Every unit of work is a queue item:

```sh
factory queue create --destination delivery-build@sdlc-factory \
  --summary "T-42 slice 1" --body-file /tmp/packet.md --ticket T-42
factory queue claim q-0001 --by delivery-build@sdlc-factory
factory queue complete q-0001 --outcome "slice 1 pushed; next: verify"
factory queue block q-0002 --reason "needs product call" --on q1
factory queue handoff q-0002 --to assurance-review@sdlc-factory --note "ready"
```

A seat address is `<pod>-<member>@<instance>`. A unique member name also
resolves. `human@<instance>` is the person's attention queue. Queue summaries
and event lines carry references and reasons, never issue text.

## Custom factories

Factory specs are YAML under `~/.factory/specs/factories/<name>/` or a path
passed to `factory up`. Agents are under `~/.factory/specs/agents/<name>/`. A
factory has pods, members, edges, a culture file, and agent references:

```yaml
version: "0.2"
name: my-factory
summary: One useful sentence.
culture_file: CULTURE.md
pods:
  - id: delivery
    label: Delivery
    members:
      - id: build
        agent_ref: "builtin:agents/build"
        runtime: claude-code
        profile: default
        cwd: "."
    edges: []
edges:
  - kind: delegates_to
    from: control-lead
    to: delivery-build
```

```sh
factory specs validate my-factory/factory.yaml
factory specs preview my-factory
factory up my-factory --cwd /path/to/repo
```

Each agent spec selects skills and guidance. The starter guidance files under
`specs/agents/*/guidance/role.md` are the model: ownership, prohibitions,
commands, done condition, and escalation.

## Watching and debugging

- `factory ps --nodes` — live seat sessions, runtime, queue depth.
- `factory queue list` / `factory queue transitions <id>` — custody history.
- `factory status` or `factory serve` — queue, tickets, attention items, events.
- `factory events --follow` — one line per thing that happens. Safe to paste
  into an agent session: no issue text.
- `factory gate <ticket>` — run the check commands yourself.
- `FACTORY_HOME` chooses another state directory (default `~/.factory`).

## Project layout

```
Cargo.toml
build.rs                 embeds skills/ and specs/ into the binary
src/                     Rust package modules
skills/                  bundled skills (installed automatically)
specs/factories/         built-in factory specs
specs/agents/            built-in agent specs and role guidance
docs/DESIGN.md           module and data contracts
AGENTS.md                project rules
tests/                   offline unit and CLI tests
```

Run the checks with:

```sh
cargo test
```

## License

Apache License 2.0. See [LICENSE](LICENSE).
