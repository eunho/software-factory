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

The lead is `execution: on-demand`: it starts when a question is open. The
other seven seats are `execution: per-run`: the dispatcher starts a fresh session for each queue
item and stops it when the run ends, so no phase carries context from one
ticket to the next.

## Requirements

- Rust 1.89 or newer (only needed to build from source).
- `git`.
- `tmux` for live seats.
- Claude Code (`claude`) and Codex (`codex`), each signed in once by a person,
  for the starter team. Login and account setup stay human steps.
- Optional: GitHub CLI (`gh`) for repositories on GitHub.

Install the tools on macOS with Homebrew:

```sh
brew install rust git tmux gh
```

On Debian or Ubuntu:

```sh
sudo apt-get install git tmux
# Install Rust with rustup: https://rustup.rs
```

Install Claude Code and Codex from their official docs, then run `claude` and
`codex` once by hand to sign in. `factory doctor` reports any tool that is
missing.

## Install

### One command

From the repository root, run:

```sh
./install.sh
```

The script builds and installs `factory` with Cargo. It adds `~/.cargo/bin` to
your `PATH` when needed. Then it runs `factory setup` to check tools, create
`~/.factory`, and install the bundled skills. At the end it prints the next
steps.

Use `./install.sh --no-setup` to skip `factory setup`.

If Rust is not installed yet, install it with rustup first:

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. "$HOME/.cargo/env"
./install.sh
```

### Manual install

```sh
cargo build --release
cargo install --path . --locked
factory --version
```

`cargo install` puts the `factory` binary in `~/.cargo/bin`. Make sure that
directory is on your `PATH`. You can also run the binary directly from
target/release/factory after `cargo build --release`.

The binary embeds `skills/` and `specs/` at compile time. Run `factory setup`
once to check tools and install the bundled skills.

## Quick start

```sh
cd /path/to/your/repository
factory setup                        # tools, home, bundled skills
factory init                         # writes docs/sdlc/config.json (never commits)
git add docs/sdlc/config.json && git commit -m "Add factory policy" && git push
                                     # the gate reads it on the base branch
factory up --dry-run                 # inspect seats, commands, startup paths
factory up                           # launch the team in tmux and start the dispatcher
factory add "Export orders as CSV"   # file a local ticket, queue triage
factory ps --nodes                   # seat liveness and queue depth
factory status                       # terminal summary
```

`factory up` also starts the background dispatcher and hub (`factory daemon
start`) unless it already runs; pass `--no-daemon` to skip it. The read-only
board is at <http://127.0.0.1:4790/> (status: `factory daemon status`, stop:
`factory daemon stop`). `factory ps` shows when the dispatcher last ticked.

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

- Claude Code: `--dangerously-skip-permissions --settings
  '{"skipDangerousModePermissionPrompt":true}'`
- Codex: `--dangerously-bypass-approvals-and-sandbox`

The startup prompt is passed as each harness's initial prompt argument. On a
fresh repository, `factory up` waits for each interactive screen and accepts
the harness's folder-trust dialog for the repository you chose (`Yes, I trust
this folder` for Claude Code, `Trust and continue` for Codex). The harness then
saves that trust decision. A harness that has never been signed in must still be
opened once by a person to log in.

Turn it off for seats that use the default policy with `FACTORY_YOLO=0`
(`false`, `no`, and `off` also work). A seat's `policy` field still wins in both
directions:

| Seat policy | Behavior |
| --- | --- |
| `default` (or omitted) | follows `FACTORY_YOLO`; on when unset |
| `locked` | forces the non-bypass floor (Claude `--permission-mode dontAsk` allowing only reads, edits, `factory`, and `git`; Codex `-s workspace-write -a never`) |
| `full-bypass` | forces permission bypass even when `FACTORY_YOLO=0` |

No step waits on a prompt. If an agent cannot proceed, it writes `blocked` with
a question and stops.

## How work moves

1. `factory add` writes the idea into a ticket file and queues **triage**. The
   issue text is never put in the queue summary, event line, or prompt.
2. Triage writes the brief and sets the local state. `factory advance` queues
   the next due seat.
3. The dispatcher starts a fresh session for each phase item (it reserves the
   item for one run first, so two dispatchers never start the same work). The run reads the task packet and artifacts, does
   the work, writes `docs/sdlc/<ticket-id>/status.json`, commits and pushes
   the ticket branch, completes the item, and runs `factory advance`. A run
   that goes silent (`factory heartbeat`) or whose session dies is taken back
   and retried; after the attempt cap a person is asked.
4. Before verify and before ship, the factory runs the deterministic gate
   itself on the pushed head, with `typecheck`, `lint`, and `test` from
   `docs/sdlc/config.json` **on the base branch** (never the ticket branch's
   or the checkout's copy; a policy with no checks fails). Red routes back to
   build.
5. Verify and review run fresh and on a different model family. They never edit
   product code; a phase that changes files outside its lane, or any
   `protected_paths` entry, goes to a person.
6. Ship syncs with the base and merges with `factory merge`: the factory gates
   that exact commit, checks both verdicts, looks whether a person has to approve
   (see When a ticket is ready to merge), and only then runs the merge command
   and reads the base. The factory closes the ticket
   only when the gated head's code is on the base branch. Define may instead
   split a ticket into children filed with `factory add --parent`.

The pushed ticket branch is the truth. The queue is custody. The hub and
`instance.json` are projections that can be rebuilt.

## Human involvement

The factory is built so a person mostly does not need to be there.

- `factory init` writes `gates.define: "auto"` and `gates.merge: "auto"`.
- Routine, reversible choices are decided by the phase or lead seat and
  recorded in `decisions.tsv`, or with `factory answer --factory`, as the
  factory's.
- A person is asked only for:
  - a credential, account, payment, access, or other person-only step;
  - an important decision with low confidence and no written authority;
  - a high-risk ticket with no written authority;
  - a phase at its attempt cap;
  - a merge, when they chose to be asked or the ticket is one of the cases below;
  - a merge or environment failure the factory cannot repair.
- Every escalation becomes one durable item in the human attention queue:
  `factory queue list --destination human`.
- A person's answer (`factory answer T-1 "..."`) is recorded verbatim in the
  factory's answer inbox, outside the repository, and resumes the blocked
  phase. The next packet lists it; the phase acknowledges it in `status.json`.
  A seat cannot record a person's answer or close a ticket as done.

### When a ticket is ready to merge

Under Projects, each project has a setting **When a ticket is ready to merge**:

- **Ask me first**: every proven ticket waits under Needs you, with its proof and
  a button **Merge it**.
- **Merge it when it is proven**: tickets that passed the checks, verify, and
  review are merged without you.
- **As the project's file says**: `gates.merge` in `docs/sdlc/config.json` on the
  base branch, `"human"` or `"auto"`.

You are asked in any case when a ticket has a risk you keep for yourself
(`autonomy.human_risks`, by default `high`) or none on record, when a
criterion was proven only with a stand-in for something outside the repository (or it
is not on record what the ticket rests on outside, or how it was proven), when it changes a
protected path or the settings file, when a step used up its tries, and when the
factory cannot tell one of these. A changed test or check script does not ask you
unless its path is in `protected_paths`. The factory's own repository always asks.

Verify tries outside programs, services, and data for real where that costs and changes
nothing. What it could not try is listed with the reason in the question, on the
ticket's page, and in the pull request.

Your approval covers the commit you saw and clean merges of the base into it.
Words in the answer field reach the agent and approve nothing. Every ticket says
later who approved it, or **Merged without a person** with the proof, or that it
was merged outside the factory; Home lists the ones no one approved.

## Common commands

| Command | What it does |
| --- | --- |
| `factory setup [--dry-run]` | check tools, create home, install bundled skills |
| `factory doctor [--strict]` | inspect config, skills, specs, tools |
| `factory specs list\|show\|preview\|validate` | factory specs |
| `factory agents list\|show\|validate` | agent specs |
| `factory skills list\|show\|install` | bundled skills |
| `factory context list\|get` | skill context library |
| `factory up [spec] [--cwd DIR] [--name NAME] [--dry-run] [--no-daemon]` | start seats in tmux and the dispatcher |
| `factory down [NAME] [--force]` | stop seats, keep queue and tickets |
| `factory ps [--nodes]` | instances and seat liveness |
| `factory send <seat@instance> "message"` | type into a live seat terminal |
| `factory whoami` | calling seat identity and queue depth |
| `factory add "<idea>" [--title T] [--parent T]` | file a local ticket (or a child of one) and queue triage; one an agent files waits as `proposed` |
| `factory ticket state T-3 needs-triage` | approve a proposed ticket (`wontfix` declines it) |
| `factory ticket list\|show\|state\|category` | local tickets |
| `factory route <ticket>` | show the next due step |
| `factory advance <ticket> [--force]` | queue the next due seat |
| `factory answer <ticket> "<text>"` | record an answer and resume |
| `factory gate [ticket] [--dir DIR]` | run the deterministic gate |
| `factory ship-check <ticket>` | gate the pushed branch; says whether it is proven and whether its merge needs a person |
| `factory merge <ticket> -- <command>` | how ship merges: check again, run the command, read the base (exit 3: a person decides first) |
| `factory init [path]` | write `docs/sdlc/config.json` |
| `factory machine add <name> <ssh destination>`, `list`, `remove <name>` | name other machines (`add` and `remove` are for a person) |
| `factory machine check [<name>]` | over SSH: reachable, tools, sign-ins, and the command that fixes each gap |
| `factory queue create\|list\|show\|claim\|complete\|block\|handoff\|transitions` | durable queue |
| `factory open` | open the dashboard in a browser with its buttons unlocked |
| `factory api <path>` \| `factory api --do <action>` | what the dashboard reads and does, from the command line; `--do` takes a JSON body on standard input and is for a person |
| `factory update` | build and switch to what was merged in the factory's own repository |
| `factory serve [--once]` | hub and dispatcher loop |
| `factory daemon start\|stop\|status` | background hub |
| `factory events [-n N] [--follow]` | event stream |
| `factory status` | terminal summary |
| `factory heartbeat [item]` | a working seat shows it is alive |

Global flags: `--json` for machine output where supported, `--instance NAME`
to select an instance, `--run RUN` for a seat to name the run it holds (the
`run` that `queue claim` returned; per-run sessions have `FACTORY_RUN` set).

## Queue items

Every unit of work is a queue item:

```sh
factory queue create --destination delivery-build@sdlc-factory \
  --summary "T-42 slice 1" --body-file /tmp/packet.md --ticket T-42
factory queue claim q-0001 --by delivery-build@sdlc-factory
factory queue complete q-0001 --outcome "slice 1 pushed; next: verify" --run q-0001-r1
factory queue block q-0002 --reason "needs product call" --on q1
factory queue handoff q-0002 --to assurance-review@sdlc-factory --note "ready"
```

A seat address is `<pod>-<member>@<instance>`. A unique member name also
resolves. `human@<instance>` is the person's attention queue. Queue summaries
and event lines carry references and reasons, never issue text. Only the
claimant completes, blocks, or hands off a work item, and every claim is a run
on record under `~/.factory/instances/<name>/runs/`.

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
- `factory gate <ticket>` — run the check commands yourself. The factory's own
  gate results are under `~/.factory/instances/<name>/gates/<ticket>/`.
- `factory ps` — the dispatcher's last tick and errors (`state/tick.json`).
- `factory doctor --strict` — treat missing optional tools or skills as errors.

You can also watch a seat directly in tmux. Use the session name shown by
`factory ps --nodes`:

```sh
tmux attach -t factory-sdlc-factory-delivery-build
```

Press `Ctrl-b d` to detach without stopping the seat.

## Configuration and state

- `~/.factory/config.json` (optional) sets the hub under `daemon`: `host`,
  `port`, `token`, and `poll_seconds`. Defaults apply when the file is absent:
  loopback hub on `127.0.0.1:4790`.
- `isolation.wrapper` in the same file is a command prefix for every seat,
  per-run session, and gate command, for example
  `{"isolation": {"wrapper": ["sudo", "-u", "factory-agent", "--"]}}`, a
  container runner, or a sandbox tool. With YOLO on and no wrapper, agents
  run with your user's full authority; `factory doctor` warns about it.
- `~/.factory/` keeps installed skills, custom specs, instance queues, tickets,
  logs, and `events.jsonl`. Use `FACTORY_HOME` to choose another directory.
- The target repository gets `docs/sdlc/config.json` from `factory init`.
- Tickets live in the repo under `docs/sdlc/<ticket-id>/`. `status.json` there
  on the pushed ticket branch is the source of truth.

Environment variables:

| Variable | Purpose |
| --- | --- |
| `FACTORY_HOME` | state directory, an absolute path; default `~/.factory` |
| `FACTORY_YOLO` | `0`, `false`, `no`, or `off` turns YOLO off for default-policy seats |
| `FACTORY_SEAT` | calling seat address for `whoami`, queue defaults, and events |
| `FACTORY_INSTANCE` | default instance when `--instance` is absent |
| `FACTORY_SKILLS_AUTO` | `0` disables first-run skill install |
| `FACTORY_HOST` | host label in state and events |
| `FACTORY_CLAUDE_SKILLS_DIR` | override the Claude Code skill target |
| `FACTORY_AGENTS_SKILLS_DIR` | override the shared agents skill target |
| `FACTORY_TMUX` | `0` runs without tmux checks or session starts |
| `FACTORY_CLAUDE_BIN` / `FACTORY_CODEX_BIN` | replace the harness program |
| `FACTORY_SSH_BIN` | replace `ssh` for `factory machine` |

## Troubleshooting

- **`factory: command not found`** — add `~/.cargo/bin` to your `PATH`, or run
  `~/.cargo/bin/factory`.
- **`tmux was not found` or `tmux is required`** — install tmux (`brew install
  tmux` on macOS, `sudo apt-get install tmux` on Debian/Ubuntu). Run `factory up
  --dry-run` to inspect the plan without tmux.
- **`claude` or `codex` was not found** — install the harness, then open it
  once to sign in. To use a different runtime, edit the factory spec.
- **A skill was skipped during install** — an unmanaged folder with the same
  name already exists. Review it, then run `factory skills install --force` to
  replace it.
- **`several factory instances exist`** — choose one with `--instance NAME` on
  the command, or set `FACTORY_INSTANCE=NAME`.
- **A seat is not live** — run `factory ps --nodes`, then `factory down` and
  `factory up` in the repository. `factory events -n 50` shows recent errors.
- **`factory down` refuses while work is claimed** — complete or release the
  claimed queue items, or run `factory down --force` to release them.
- **The hub port is already in use** — set another `daemon.port` in
  `~/.factory/config.json`, or start the hub with `factory serve --port N`.

## Project layout

```
Cargo.toml
build.rs                 embeds skills/ and specs/ into the binary
src/                     Rust package modules
src/dashboard.rs         work, ticket, and terminal data for the page
src/actions.rs           what the page's buttons do, and the key that guards them
src/team.rs              harness, model, and effort per role
src/update.rs            the factory updates itself from its own repository
src/private.rs           keeps this computer out of pushed notes
src/issues.rs            GitHub issues labelled `factory`
src/projects.rs          adding a repository, pause, start
src/web/                 the dashboard page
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
cargo fmt --check
```

To inspect the starter team from source without installing:

```sh
cargo run -- specs preview sdlc-factory
cargo run -- skills list
```

## License

Apache License 2.0. See [LICENSE](LICENSE).
