# Software Factory

The software factory turns GitHub issues into merged pull requests. You label
an issue (or describe an idea to it) and it runs the whole cycle unattended:
triage, spec, plan, build, a deterministic gate, verification and review by a
different model family, then a pull request that is merged when it is green.

Where a phase stops to ask a person, the factory answers for you, and says so
on the issue. It asks you only for a decision that is important and that it is
not confident about, for something only a person can do (a credential, an
account), and for the spec of every high-risk ticket. The same `sdlc-*` skills
run by hand in a coding agent still ask you everything; the factory is the
layer that stands in for you.

It is a small Python program (`bin/factory`, standard library only) that
dispatches one fresh coding agent (Claude Code or Codex) per step. The method
of each step lives in the `sdlc-*` skills (https://github.com/eunho/skills);
the factory only owns the queue, triage, which agent and model runs each step,
the gate, budgets and limits, answering for you or relaying your answers, the
trail (ledger, events, notifications), and a read-only board.
The truth about a ticket is `docs/sdlc/<ticket-id>/status.json` on its pushed
branch. `docs/DESIGN.md` is the full contract.

```
idea: a labeled issue, or a prompt that files one
        │
        ▼
triage ── NEEDS-INFO  → asks the reporter on the issue, waits for a reply
        │  NEEDS-HUMAN → asks you (a product call, or access)
        │  REJECT      → says why, removes the label
        ▼ ACCEPT; writes the brief, rates risk, which picks models and effort
define → spec.md
        ▼
answer step: the factory approves for you, or passes on what is
        │    important and uncertain (high risk: always asks you)
        ▼
plan → plan.md
        ▼
build → commits, build.md
        ▼            ▲
gate (script) ─FAIL──┤  checks read from the base branch
        ▼ PASS       │
verify ──────FAIL────┤
        ▼ PASS       │
review ──────FAIL────┘  after a fix, verify runs again before review
        ▼ PASS
ship → pull request, sync with base, gate again, merge
        ▼
done ── follow-ups become new queued issues
```

Any phase that stops with a question goes through the answer step.

## Prerequisites

- Python 3.11 or newer, and git.
- Node 24 or newer, for the Node entry point (`node bin/factory.js steps`). The Node
  factory is being rebuilt beside the Python one; `bin/factory` stays Python's until then.
  `node bin/factory.js ledger` prints the ledger on Windows too, where the Python
  ledger cannot be imported. `node bin/factory.js events --follow` keeps printing new
  events. `node bin/factory.js pause`, `resume`, `project add NAME --repo OWNER/NAME --path DIR`
  and `project list` write and read the same files as the Python factory.
- `gh`, logged in (`gh auth login`), for projects on GitHub.
- The agent CLIs the config names: `claude` (Claude Code) and `codex`, each
  logged in. The defaults use both, because verify and review must run on a
  different model family than build.
- The `sdlc-*` skills installed for every agent on the machine.
- A local clone of each project repository, with `origin` pointing at GitHub.
- Optional: herdr-core (`hc`). When it is on PATH, every step runs in its own
  Herdr terminal you can watch.

## Quick start

```sh
npx skills@latest add eunho/skills -g --all      # the sdlc-* skills, for every agent
bin/factory doctor                                # python, git, gh, agents, skills, config
bin/factory project add app --repo you/app --path ~/code/app
bin/factory project init app                      # labels, and docs/sdlc/config.json if missing
```

The factory installs the push guard of the `sdlc-git` skill in each project
clone: a push to the base branch from that clone fails. When you mean one, run
it as `SDLC_ALLOW_PUSH=1 git push ...` (`project init` prints the command for
its config file).

`project init` writes `docs/sdlc/config.json` into the checkout (with the
typecheck, lint and test commands it can detect) but never commits it. The gate
reads that file from `origin/<base>`, so commit and push it to the base branch
yourself; the command prints how.

Then give it work, and start it:

```sh
gh issue edit 12 -R you/app --add-label factory   # an existing issue joins the queue
bin/factory add "Export orders as CSV" --project app   # or file a new one
bin/factory serve                                 # prints the board URL
```

Open the board at http://127.0.0.1:4790/ (`/?demo=1` shows demo data).
`bin/factory status` prints the same in the terminal.

## When it needs you

GitHub is where you are asked and where you answer. The factory comments on
the issue and labels it `ready-for-human`. The comment lists each question with
the agent's recommendation, why it wanted a person, and the factory's own view.
Reply on the issue: `approved` accepts every recommendation, or answer by
question id (`q1: JSON, keep the totals row`). Only comments by the gh user
the factory runs as (the operator) or by logins in `approvers` count. From the
terminal: `bin/factory approve app 12` or `bin/factory approve app 12 "q1: JSON"`.

When the factory answers for you, it comments "The factory answered for you"
with what it chose. Reply on the issue to overrule it: the next run reads your
reply, and a person's answer wins.

Labels follow the `sdlc-triage` skill: `needs-info` (waiting on the reporter),
`in-progress`, `ready-for-human`. `factory` opts an issue in; `factory:done`
and `factory:proposed` are the factory's own.

To be pinged as well, set a notify command. It runs for `needs-you` (and one
reminder after `remind_hours`), `done` and `failed`:

```json
{ "notify": { "command": ["hc", "send", "<your orchestrator terminal>", "{message}"] } }
```

Any command works (`{message}`, `{event}`, `{project}`, `{ticket}`, `{ref}`,
`{url}` are filled in), for example `["osascript", "-e", "display notification \"{message}\""]`.
A message names the ticket, the reason and the link, never issue text.

To have it always ask you: `"autonomy": {"answers": "human"}`. To have it ask
for medium-risk specs too: `"autonomy": {"human_risks": ["medium", "high"]}`.
Both work per project.

## Watching it work

- **Board**: http://127.0.0.1:4790/ while `factory serve` runs. A ticket's
  `live.log` shows what its latest step is doing.
- **Terminal**: `bin/factory status`; `bin/factory logs app 12 --follow` for
  one step as it runs; `bin/factory events --follow` for one line per thing
  that happens (an agent session can follow this to keep you posted).
- **Herdr**: with `hc` on PATH, each step is a terminal named
  `f<tag>-<ticket>-<step>-<n>` with `project`, `ticket` and `step` labels.
  `hc ls` lists them; `hc attach <name>` watches one. They run headless, so
  watch rather than type; steer on the issue. Set `"launcher": "direct"` to
  run agents without terminals.

To run it at login: `bin/factory service --install`, then run the command it
prints (`launchctl bootstrap ...` on macOS, `systemctl --user ...` on Linux).

For the Claude Code front door (file ideas, report status, relay approvals
from a conversation): `scripts/install-skill.sh` links
`skills/sdlc-factory` into `~/.claude/skills`.

## Choosing agent, model and effort

Each step (`triage`, `define`, `plan`, `build`, `verify`, `review`, `ship`,
`retro`) resolves to an agent, a model and an effort. Override any of it in
`~/.factory/config.json`, globally or per project:

```json
{
  "steps": {
    "build": { "agent": "claude", "model": "claude-opus-5-5", "effort": "high" }
  },
  "projects": {
    "app": {
      "repo": "you/app", "path": "~/code/app", "tracker": "github",
      "steps": { "review": { "effort": "xhigh" } },
      "risk_overrides": { "high": { "build": { "model": "claude-fable-5-2" } } }
    }
  }
}
```

The order, later wins: the step in `steps`, the project's `steps`, then
`risk_overrides` for the risk triage gave the ticket (global, then project;
`medium` has none by default; `low` picks cheaper models, `high` raises effort),
then escalation by attempt: the second run of a step on a ticket moves effort
one place up `escalation.effort_ladder`, the third and later also move the
model one place up `escalation.model_ladder[agent]`.

Verify and review must use a different model family than build at every risk
level. With `family_split: "error"` (the default) the factory refuses to start
otherwise.

Check the result before you rely on it:

```sh
bin/factory steps --project app --risk high --attempt 2
```

`factory serve` reloads the config at every poll; a config that no longer loads
is logged and the last good one kept.

## Commands

| Command | Does |
|---|---|
| `factory doctor` | Checks Python, git, gh, each agent binary, the skills, the config, each checkout. |
| `factory steps [--project P] [--risk R] [--attempt N]` | Shows the agent, model and effort each step resolves to. |
| `factory project add NAME --repo OWNER/NAME --path DIR [--tracker github\|local]` | Adds or updates a project. |
| `factory project list` | Lists projects. |
| `factory project init NAME` | Creates the labels; writes `docs/sdlc/config.json` if missing (never commits). |
| `factory serve [--no-hub] [--once]` | Runs the loops and the board until stopped. |
| `factory status [--json]` | What runs, what waits, what needs you. |
| `factory add "IDEA" --project P [--title T]` | Files the idea verbatim as a queued issue. |
| `factory approve PROJECT ISSUE [TEXT]` | Answers a waiting ticket on its issue (default `approved`). |
| `factory logs PROJECT ISSUE [--step S] [--follow] [--raw]` | What the agent of a ticket's latest run did, readable. |
| `factory events [--follow] [--json] [-n N]` | One line per thing that happened. |
| `factory pause` / `factory resume` | Starts nothing new / lifts the pause and clears the breaker. |
| `factory run PROJECT ISSUE [--steps N]` | Drives one ticket in the foreground. |
| `factory ledger [--project P] [--ticket T] [--json]` | Recorded runs and costs. |
| `factory service [--install]` | Prints or writes a launchd / systemd user unit for `factory serve`. |
| `factory takeover PROJECT ISSUE` | Makes this machine the owner of a ticket. |

Limits live under `limits` in the config: tickets at once in total and per
project, budget per ticket and per day (and `day_budget_usd` per project), and
the breaker, which stops dispatch after two environment failures in a row
(agent missing, git or GitHub unreachable) until `factory resume`. The repo's
own `docs/sdlc/config.json` sets attempts per phase (default 3) and the run
timeout.

## Several machines

Each machine has its own `~/.factory/config.json` with the same projects (its
own checkouts) and runs `factory serve`. To see the others on the board, bind
each hub to an address the others can reach and give it a token:

```json
{
  "hub": { "host": "100.64.0.2", "port": 4790, "token": "a long random string" },
  "machines": {
    "studio": { "url": "http://100.64.0.3:4790", "token": "studio's token" }
  }
}
```

A hub bound to anything but loopback refuses to start without `hub.token`.

Every machine triages queued issues; the first to push the new ticket branch
owns the ticket and drives every later step, and the others drop it. To move a
ticket to another machine (the owner is gone, say), run
`factory takeover <project> <issue>` on the new one: it pushes a commit that
changes `owner_host` in the ticket's `factory.json`. Costs and budgets are per
machine (each keeps its own ledger), so the board's cost for a ticket counts
only the runs of the machine you are looking at.

## Safety

Agents run with their permission checks bypassed (`--dangerously-skip-permissions`,
`--dangerously-bypass-approvals-and-sandbox`), as your user, with your
credentials, so no step ever waits on a prompt. The guardrails sit outside
the agents:

- Only issues with the queue label run. Issue text reaches an agent only as
  quoted data in a file, never in a prompt, and only the issue author's,
  the operator's and the approvers' comments are included.
- The factory answers for you only below high risk, never for a step only a
  person can take, at most three times per phase, and says so on the issue
  each time. You approve every high-risk spec before any code is written.
- The push guard refuses a push to the base branch from every clone it works in.
- The gate takes its checks from the base branch, so a branch cannot change
  what it is judged by, and it fails a branch that changes a protected path
  (`docs/sdlc/config.json`, `.github/workflows/*` by default).
- The factory never pushes to the base branch and never force-pushes; merges
  happen in the ship phase through GitHub.
- Loops are capped: attempts per phase, budgets per ticket, project and day,
  the breaker. Verify and review run on a different model family than build.
- The board is read-only and binds to loopback by default.

What is still up to you: protect the base branch on GitHub (pull requests
only, required status checks, no force pushes), and give the machine a GitHub
token scoped as narrowly as you can (only the project repositories, only the
permissions to read and write issues, pull requests and contents and to read
checks). Agents can do whatever that token and your user account can.

## Where things live

Everything is under `$FACTORY_HOME` (default `~/.factory`). Deleting `state/`
loses nothing that matters; the next poll rebuilds it from git and GitHub.

| Path | Holds |
|---|---|
| `config.json` | Your config: projects, machines, overrides of `config/defaults.json`. |
| `events.jsonl` | One line per event, for `factory events` and the notify hook. |
| `ledger/<project>.jsonl` | One line per agent run, gate, triage and watchdog event: cost, duration, result. |
| `logs/<project>/<ticket-id>/<n>-<step>.log` | Full output of each run. |
| `logs/serve.out.log`, `logs/serve.err.log` | The service's output, when run by `factory service`. |
| `state/paused`, `state/breaker.json` | The pause switch and the breaker's reason. |
| `state/daemon.json` | What the running daemon is doing (for `factory status`). |
| `state/triage/<project>/<ticket-id>.md` | The issue as quoted data, as triage read it. |
| `issues/<project>/` | Issues of a project with `"tracker": "local"` (no GitHub). |

A ticket's own record (spec, plan, decisions, verification evidence, review,
answers) is in `docs/sdlc/<ticket-id>/` on its branch in the project repo.

Tests: `python3 -m unittest discover -s tests -v` (offline; stub agents and
local git remotes).
