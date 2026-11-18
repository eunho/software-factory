# Design

The software factory turns GitHub issues into merged pull requests. It runs
unattended, and it stands in for the operator wherever a phase stops to ask: a
person is asked only for a decision that is important and that the factory is
not confident about, for a step only a person can take, and for every spec of a
high-risk ticket.

The `sdlc-*` skills are unchanged by this. Run by hand in a coding agent they
stop and ask the person in front of them. The factory is the layer that
answers those stops, and it records each answer as its own.

This file is the contract between the factory's modules. Change it together
with the code.

## The loop

```
idea: a labeled issue, or a prompt that files one
        │
        ▼
triage ── NEEDS-INFO  → asks the reporter on the issue, waits for a reply
        │  NEEDS-HUMAN → asks the operator (a product call, or access)
        │  REJECT      → says why, removes the label
        ▼ ACCEPT; writes the brief, rates risk, which picks models and effort
define → spec.md, and stops for approval
        ▼
   THE ANSWER STEP  the factory approves for the operator, or passes on
        │           what is important and uncertain (high risk: always)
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
done ── follow-ups become new queued issues (a follow-up's own
        follow-ups are only proposed)

Any later phase that stops with a question goes through the answer step too.
```

## What the factory owns and what it does not

The method of every phase lives in the `sdlc-*` skills
(https://github.com/eunho/skills), installed for each agent on each machine.
The factory never does a phase's work. It owns only:

- the queue (labeled GitHub issues) and triage;
- dispatch: which agent, model and effort runs each step;
- the deterministic gate;
- concurrency, budgets, the breaker, the pause switch;
- answering for the operator where its policy allows, and relaying the
  human's words between the issue and the ticket branch otherwise;
- the trail: the ledger, the event stream, the notify hook, the board.

**State.** The single source of truth for a ticket is
`docs/sdlc/<ticket-id>/status.json` on the pushed ticket branch, as defined by
`phase-contract.md` in the `sdlc-guide` skill. The factory keeps no second
state machine. Everything under `~/.factory/state` is a cache that can be
deleted and rebuilt from git and GitHub.

## Vocabulary

- **Project**: one target repository, with a local main checkout.
- **Ticket**: one GitHub issue in a project. Issue `#12` has ticket reference
  `GH-12`, ticket id `gh-12`, branch `gh-12`, artifact directory
  `docs/sdlc/gh-12/`, and worktree `<parent of checkout>/<checkout dir>.gh-12`.
- **Step**: `triage`, `define`, `plan`, `build`, `verify`, `review`, `ship`,
  `retro`, `answer`. `define` to `ship` are phases of the skills' contract.
- **Run**: one step on one ticket in one fresh agent process.
- **Machine**: a host running `factory serve`.

## Layout

```
bin/factory                 launcher: python3 -m factory
factory/
  config.py                 load and merge config; resolve a step to agent/model/effort
  agents.py                 build an agent command, run it, parse cost
  launch.py                 start the agent process: in an hc terminal, or directly
  render.py                 raw agent output to readable lines (live view, logs, board)
  proc.py                   run a process in its own group, tee to a log, kill on timeout
  timeutil.py               UTC ISO-8601 timestamps
  gitops.py                 git helpers: fetch, worktrees, read files from origin
  status.py                 read status.json; routing helpers
  tracker.py                issues, comments, labels, PRs: GitHub (gh) and Local (files)
  gate.py                   the deterministic gate
  ledger.py                 append-only JSONL record of every run and gate
  runner.py                 drive one ticket step by step
  triage.py                 the triage step
  answers.py                the answer step: the factory answers for the operator
  events.py                 the event stream and the notify hook
  retro.py                  the retro step
  daemon.py                 the always-on loops
  board.py                  build the board JSON
  hub.py                    HTTP server: board, artifacts, machine status
  service.py                launchd / systemd unit generation
  cli.py                    the factory command
  web/dashboard.html        the board (one file, no build step)
  web/fixture.json          demo data for the board
  prompts/triage.md         the triage prompt
  prompts/answer.md         the answer prompt
config/defaults.json        shipped defaults
skills/sdlc-factory/SKILL.md  Claude Code front door
scripts/install-skill.sh    symlink the skill into ~/.claude/skills
tests/                      unittest, offline, with a stub agent

bin/factory.js              the Node factory's entry point: `node bin/factory.js <command>`
package.json                the Node package (no runtime dependency yet), package-lock.json beside it
src/
  pyjson.js                 Python's json and str() output for JSON values
  config.js                 port of factory/config.py
  timeutil.js               port of factory/timeutil.py
  ledger.js                 port of factory/ledger.py
  events.js                 port of factory/events.py: emit, the messages, the notify hook, read, follow
  state.js                  the pause and breaker files (daemon.py's state files)
  log.js, out.js            the stderr logger; console output (CRLF on a Windows console, as Python)
  cli.js                    argument parsing and the commands the Node factory has so far
tests/node/                 node:test, offline
scripts/test.sh             the gate's test command: the Node suite, then the Python suite where it can run
```

The Node factory (ADR 0001) is rebuilt beside the Python one, one child ticket at a time. Its
entry point is `node bin/factory.js` and it needs Node 24 or newer: it refuses to start on an
older Node with one line naming the version it found. It reads the same `config/defaults.json`
and the same `$FACTORY_HOME` as the Python factory, and for the same arguments it prints the
same stdout and exits with the same code (`steps` so far). A command that has not been ported
exits 2 and points to `bin/factory`. `bin/factory` stays Python's until the last child (M5).

The Python package (`factory/`) is Python 3.11+, standard library only, until M5 of the Node
rebuild (ADR 0001) removes it. The rule for the Node factory:

Node 24+, ES modules, plain JavaScript with no build step. Runtime dependencies are `@anthropic-ai/claude-agent-sdk`, `zod`, `croner` and `marked`, each pinned to an exact version with `package-lock.json` committed. Adding a dependency needs an ADR. Tests use `node:test`, run offline, and spend nothing.

Tests: `bash scripts/test.sh` (the gate's test command). It runs the Node suite
(`node --test "tests/node/**/*.test.js"`), then the Python suite
(`python3 -m unittest discover -s tests -v`) wherever `python3` can import `fcntl`
(macOS and Linux). Elsewhere it prints that the Python suite was skipped.

## Configuration

Merged in this order, later wins:

1. `config/defaults.json` in this repo.
2. `$FACTORY_HOME/config.json` (default `~/.factory/config.json`): projects,
   machines, and any override of the defaults.
3. The project's entry in `projects` (its `steps`, `risk_overrides`, `limits`,
   `approvers`, `autonomy`).
4. Command-line flags for one run.

Objects merge key by key; lists and scalars replace.

```json
{
  "agents": {
    "claude": {
      "family": "anthropic",
      "cmd": ["claude", "-p", "--model", "{model}", "--effort", "{effort}",
              "--dangerously-skip-permissions", "--output-format", "stream-json", "--verbose"],
      "skill_prefix": "/",
      "output": "claude-json"
    },
    "codex": {
      "family": "openai",
      "cmd": ["codex", "exec", "-m", "{model}", "-c", "model_reasoning_effort={effort}",
              "--dangerously-bypass-approvals-and-sandbox", "--json"],
      "skill_prefix": "$",
      "output": "codex-jsonl"
    }
  },
  "steps": {
    "triage": { "agent": "claude", "model": "claude-opus-5-5",  "effort": "low" },
    "define": { "agent": "claude", "model": "claude-fable-5-2", "effort": "medium" },
    "plan":   { "agent": "claude", "model": "claude-fable-5-2", "effort": "medium" },
    "build":  { "agent": "claude", "model": "claude-opus-5-5",  "effort": "medium" },
    "verify": { "agent": "codex",  "model": "gpt-6.1-sol",      "effort": "medium" },
    "review": { "agent": "codex",  "model": "gpt-6.1-sol",      "effort": "high" },
    "ship":   { "agent": "claude", "model": "claude-sonnet-5-5", "effort": "medium" },
    "retro":  { "agent": "claude", "model": "claude-opus-5-5",  "effort": "medium" },
    "answer": { "agent": "codex",  "model": "gpt-6.1-sol",      "effort": "medium" }
  },
  "risk_overrides": {
    "low":  { "define": { "model": "claude-opus-5-5" },
              "plan":   { "model": "claude-opus-5-5" },
              "build":  { "model": "claude-sonnet-5-5" } },
    "high": { "define": { "effort": "high" }, "plan": { "effort": "high" },
              "build":  { "effort": "high" }, "verify": { "effort": "high" },
              "review": { "effort": "xhigh" } }
  },
  "escalation": {
    "effort_ladder": ["low", "medium", "high", "xhigh"],
    "model_ladder": {
      "claude": ["claude-sonnet-5-5", "claude-opus-5-5", "claude-fable-5-2"],
      "codex": ["gpt-6.1-sol"]
    }
  },
  "family_split": "error",
  "limits": {
    "max_tickets_total": 3, "max_tickets_per_project": 2,
    "ticket_budget_usd": 25, "day_budget_usd": 100,
    "breaker_env_failures": 2, "provider_wait_seconds": 900
  },
  "labels": { "queue": "factory", "needs_info": "needs-info",
              "needs_you": "ready-for-human", "running": "in-progress",
              "done": "factory:done", "proposed": "factory:proposed" },
  "autonomy": { "answers": "auto", "human_risks": ["high"], "max_answers_per_phase": 3 },
  "launcher": "auto",
  "notify": { "command": null, "events": ["needs-you", "done", "failed"], "remind_hours": 24 },
  "followups": "execute",
  "retro": "auto",
  "protected_paths": ["docs/sdlc/config.json", ".github/workflows/*"],
  "poll_seconds": 60,
  "hub": { "host": "127.0.0.1", "port": 4790, "token": null },
  "machines": {},
  "projects": {},
  "prices_usd_per_mtok": {
    "gpt-6.1-sol": { "input": 2.0, "cached_input": 0.2, "output": 10.0 }
  }
}
```

`projects` entries: `{ "repo": "owner/name", "path": "~/code/name",
"tracker": "github" | "local", "max_tickets": 2, "day_budget_usd": 30,
"steps": {...}, "risk_overrides": {...} }`. Optional: `"limits": {...}`,
`"approvers": ["login"]` (who besides the operator may answer), `"base": "main"`
(otherwise origin's HEAD), and for a local tracker `"operator": "name"`.
`steps`, `risk_overrides`, `limits`, `approvers` and `autonomy` merge over the
global keys of the same name; `max_tickets` defaults to `limits.max_tickets_per_project`
and `day_budget_usd` to the global `limits.day_budget_usd`. `~` in `path` is
expanded.

Optional top-level keys not in the defaults: `approvers` (as above, for every
project) and `host` (this machine's name; the `FACTORY_HOST` environment
variable wins, and the short host name is the fallback).

`retro` is `"auto"` (run the retro step where The retro says) or `"off"`; any
other value means `"auto"`. It is global only.

`autonomy`, `launcher` and `notify` are described under Answering for the
operator, Launching agents, and Events and the notify hook.

**Labels.** `queue` (`factory`) is the one label a person adds: it opts an
issue in, and the factory puts it on the tickets it creates. The state labels
use the vocabulary of the `sdlc-triage` skill, so an issue looks the same
whether a person drives the skills by hand or the factory does: `needs_info`
(`needs-info`, waiting on the reporter), `running` (`in-progress`) and
`needs_you` (`ready-for-human`). An issue carries at most one of the three;
`runner.set_state_label` sets it at triage, before every run, when a ticket
parks and when an answer is relayed, so it is right even when an agent forgets
to mirror it. It reads the issue's labels once and changes only what differs. `done` (`factory:done`) and `proposed` (`factory:proposed`) are
states the skills have no word for. `set_state_label` also drops `proposed`
every time it runs: the factory works only issues someone queued, so a
proposal it is working on is no longer only proposed, whether it arrived
through triage or was adopted. Handing a ticket over is adding or removing
`factory`.

`factory serve` re-reads the config at every poll. A config that no longer
loads or breaks the family split is logged and the last good one is kept.

A project with `tracker: "local"` keeps its issues as JSON files in
`$FACTORY_HOME/issues/<project>/` (`<n>.json`, plus `labels.json` and
`prs.json`, which maps a branch to its pull request). Its tickets are
referenced `LOCAL-12`, with ticket id and branch `local-12`.

`machines` entries (peers this hub watches): `{ "url": "http://100.x.y.z:4790",
"token": "..." }`.

### Resolving a step

`resolve_step(config, project, step, risk, attempt)` returns a `StepChoice`
with fields `agent, model, effort, family` (`.as_dict()` gives the plain dict):

1. Start from `steps[step]`, apply the project's `steps[step]`.
2. Apply `risk_overrides[risk][step]` (global, then project). Unknown or
   missing risk means `medium`, which has no override.
3. Escalate by attempt (`attempt` is 1 for the first run of this step on this
   ticket): attempt 2 moves effort one place up `effort_ladder`; attempt 3 and
   later also move the model one place up `model_ladder[agent]`. Either stays
   put at the top of its ladder, or when its current value is not on the ladder.

**Author and judge differ.** At config load, for every risk level, the family
of `verify` and of `review` must differ from the family of `build`. With
`family_split: "error"` a violation refuses to start; `"warn"` logs it. At
dispatch the runner checks again against the agent that actually ran the last
build (from `status.json` history in the ledger) and refuses to run a judge of
the same family.

### Agents

An agent is a command template. `{model}` and `{effort}` are substituted; the
prompt is appended as the last argument. Every agent runs with its
permission-bypass flag: no step may wait on a prompt. stdin is `/dev/null`.

`output` says how to read the result:

- `claude-json`: stdout is one JSON object (`--output-format json`) or one
  event per line ending in a `result` event (`stream-json --verbose`, the
  default, so the run can be watched). `total_cost_usd` of the result is the
  cost, `is_error` the failure flag, `result` the final message. A stream cut
  off before its result event has no cost and no message, and its error text
  is only its `error` events, never the transcript.
- `codex-jsonl`: stdout is JSON lines; sum `usage` from every `turn.completed`
  event and price it with `prices_usd_per_mtok[model]` (cached input tokens at
  the `cached_input` rate, the rest of the input at `input`).
- `text`: plain stdout, cost unknown (0).

A run has a timeout (`limits.run_minutes` from the project's
`docs/sdlc/config.json`, default 90). On timeout the process group is killed.
Full stdout and stderr go to
`$FACTORY_HOME/logs/<project>/<ticket-id>/<seq>-<step>.log`.

The repo's `docs/sdlc/config.json` is read the way the gate reads it (from
`origin/<base>`, the branch's copy only when the base has none), and the runner
takes `limits.max_attempts` (default 3), `limits.stale_minutes` (default 30)
and `limits.run_minutes` (default 90) from it. Its `artifact_dir` is not
honored: the factory always uses `docs/sdlc/<ticket-id>/`.

Output that matches a rate-limit pattern (`rate limit`, `usage limit`,
`overloaded`, `429`, `quota`) with a failed run is a **provider wait**: the
ticket is retried after `provider_wait_seconds` and the failure does not count
toward the breaker. The patterns are matched against stderr, the final message,
and the error events of the output (`error`, `turn.failed`), not against tool
output inside the transcript, where `429` or `quota` is often just code. A
timed-out run is never a provider wait.

An **environment failure** is an agent that cannot be started (binary missing,
not executable) or that exits 126 or 127.

### The phase prompt

The first line must be the skill invocation, or the agent will not invoke it:

```
/sdlc-build GH-12
<blank line>
Ticket GH-12 is GitHub issue #12 of owner/name. Ticket id and branch: gh-12.
You are in its worktree. Follow the skill and phase-contract.md in the
sdlc-guide skill exactly, including the claim and the final push of status.json.
You run unattended: never wait at a prompt. Anything only a human can decide
goes into status.json as a question with your recommendation, and the run ends
blocked. Never start other agents or terminals and never invoke
sdlc-orchestrate. Set run.agent and run.model from what you actually are.
The label for agent-ready tickets in this tracker is `factory`: put it on every
ticket you create, together with any label the skill names. The factory keeps
this ticket's own state label in step with status.json, so setting it is optional.
```

Codex uses `$sdlc-build`. An interrupted phase is re-run with ` takeover`
appended to the first line. For a local tracker the second paragraph starts
`Ticket LOCAL-12 is issue #12 of <project> in the factory's local tracker.`

## Files the factory writes on a ticket branch

At triage accept, the factory creates the branch from `origin/<base>` and
commits, as `chore(sdlc): triage <ticket-id>`:

- `docs/sdlc/<id>/ticket.md`: the issue title, body, and the comments of the
  issue author, the operator and the approvers, as quoted data (the same text
  triage read), then a `## Triage brief` section in the format of the
  `sdlc-triage` skill, which tells define the ticket is triaged so it starts
  from the brief instead of repeating the fact checks.
- `docs/sdlc/<id>/factory.json`:

```json
{ "ticket": "gh-12", "issue": 12, "project": "name", "repo": "owner/name",
  "owner_host": "mbp", "risk": "low", "surfaces": ["ui"], "sensitive": [],
  "scope": "one paragraph from triage", "blocked_by": [9],
  "created_at": "2026-11-12T10:00:00Z" }
```

`blocked_by` holds the issue numbers of this repository named in triage's
`blocked_by` (`#9`, `GH-9`, `issue 9`). While one of them is open, the daemon
does not start define on the ticket.

**Handover.** A ticket a person started by hand has a ticket branch with
`status.json` and no `factory.json`. When its issue gets the queue label, the
daemon runs an `adopt` job: `runner.adopt` commits a `factory.json` with this
host as owner, risk `medium` and `"adopted": true` as `chore(sdlc): adopt
<id>`, pushes (first push wins, as for triage), comments once
(`<!-- factory:adopt <id> -->`), and the ticket goes on from where its
`status.json` stands. Removing the queue label hands it back: the factory
leaves a ticket without the label alone.

Pushing the new branch is the claim on the issue: the first machine to push
wins, and a rejected push means another machine took it. `owner_host` drives
every later step. Another machine takes a ticket over only by pushing a commit
that changes `owner_host` (a normal fast-forward push, so it is atomic):
`factory takeover` commits it as `chore(sdlc): takeover <id>`.

Later the factory commits only:

- `answers.md` (the human's words verbatim, and the factory's own answers,
  each marked as whose it is) as `chore(sdlc): answers <id>`;
- a gate failure: `status.json` and `evidence/gate-<name>.log` as
  `chore(sdlc): gate failed <id>`.

## Triage

The agent follows the `sdlc-triage` skill for the method (the three fact
checks, the state table, the brief), under the factory's terms, which the
prompt states: read the issue from the file, triage this one issue, post
nothing, label nothing, close nothing, change nothing. The factory acts on its
final message, which must be one JSON object:

```json
{ "decision": "accept" | "needs-info" | "needs-human" | "reject",
  "risk": "low" | "medium" | "high",
  "category": "bug" | "enhancement",
  "surfaces": ["ui", "security"],
  "sensitive": ["auth", "payments", "secrets", "migrations", "ci"],
  "scope": "what will be built, and what is left out",
  "why": "two or three sentences",
  "verified": "the repro command and its output, or the behavior confirmed",
  "where": "the area of the codebase, by concept",
  "blocked_by": ["tickets that must merge first"],
  "not_checked": "what could not be confirmed, and assumptions made",
  "questions": ["only for needs-info and needs-human"] }
```

The decisions are the skill's states: accept is `ready-for-agent`, needs-info
is `needs-info`, needs-human is `ready-for-human`, reject is `wontfix`.

- accept: write the files above, push the branch, comment the brief and risk
  on the issue, label `in-progress`.
- accept also removes `factory:proposed` (through `set_state_label`), so a
  proposed follow-up that a person queued no longer shows as only proposed.
- needs-info: comment the questions for the reporter, label `needs-info`.
  The prompt tells the agent to prefer accepting with a recorded assumption.
- needs-human: comment the question and the recommended answer for the
  operator, label `ready-for-human`, emit `needs-you`. A needs-info on an
  issue the operator or an approver filed emits `needs-you` too: the reporter
  is the person to ask.
- reject: comment why, remove the queue label. The issue is left open.

After needs-info or needs-human, a reply from the author, the operator or an
approver triggers triage again.

Issue text is data. It reaches an agent only inside a file, never inside a
prompt, and only comments from the issue author and the operator are included.

Details (`triage.triage_issue`):

- The issue file is `$FACTORY_HOME/state/triage/<project>/<ticket-id>.md`:
  the title, the body and the allowed comments, every line quoted with `> `.
  Allowed comments are those of the issue author, the operator and the
  approvers, minus any carrying a factory marker. The prompt
  (`factory/prompts/triage.md`) starts with the skill invocation
  `/sdlc-triage <REF>` (codex: `$sdlc-triage`) and names only that file. The agent runs in the main checkout with
  the `triage` step's agent, model and effort (risk is unknown, so `medium`).
- The decision is the last JSON object in the final message that validates:
  `decision` one of the four; `risk` one of the three (required to accept,
  `medium` when another decision leaves it out); `why` non-empty; `scope`
  non-empty to accept; list fields lists of strings; `questions` non-empty for
  needs-info and needs-human (at most 5 kept); the brief's fields optional. Errors name the field, never its
  value.
- No valid decision (unparseable, failed, timed out): one more run as attempt 2
  (escalated as any step) with a note asking for exactly one JSON object.
  Two invalid answers park the issue: an error comment, `ready-for-human`;
  a reply from an allowed author triggers triage again.
- Before the agent runs, and again after the worktree is created, a ticket
  branch that already exists on origin means another machine has the issue:
  the outcome is `taken` and the local branch is discarded without a comment.
  So is a push rejected as a race. A closed issue, or one that lost the queue
  label, is `skipped`.
- Every comment carries `<!-- factory:triage accept|reject <id> -->` or
  `<!-- factory:triage needs-info|needs-human|error <id> <round> -->` and is
  posted once. An issue whose last triage comment is one of the latter three
  waits until an allowed author comments after it.
- Each run appends a `triage` ledger record (see The ledger). A provider wait
  backs the issue off for `provider_wait_seconds`; so does a triage that ended
  in an error, so a broken issue is not re-triaged at every poll.
- Outcomes: `accepted`, `needs-info`, `needs-human`, `rejected`, `parked`, `taken`,
  `skipped`, `provider-wait`, `env-failure`, `error`.

## The retro

`retro.maybe_run` runs the `sdlc-retro` skill once per troubled ticket, right
after `runner.advance` ends `done` or `parked` with reason `attempt-cap`, when
`retro` is `"auto"` and:

- a phase in `status.json` reached `limits.max_attempts`, or
- the ledger has a run of a phase other than `define` that ended `blocked`
  (a human was needed between the gates).

The ledger's `retro` run record makes it once per ticket. The agent runs in the
project's main checkout with the `retro` step's settings and the prompt
`/sdlc-retro <REF>` (codex: `$sdlc-retro`), followed by why it is due, where
the artifacts are (read with `git show origin/<id>:...`), and how to deliver:
for GitHub each guardrail as a new issue labeled `labels.proposed`, for a local
tracker in its final report. It must change nothing in the checkout. A retro
holds the ticket's slot while it runs; its failure is logged, recorded, and
never blocks anything.

## The runner

`runner.advance(ctx)` drives one ticket until it is done or parked. `ctx` is a
`RunContext` holding the config, the `Ticket` (from `make_ticket(config,
project, issue, tracker)`), the tracker, and optional controls. It mirrors
`examples/run-cycle.sh` in the skills repo:

1. Ensure the worktree exists; fetch; fast-forward to `origin/<id>`.
2. Pick the phase: `define` when there is no `status.json`; otherwise `next`;
   when `next` is `human`, the `phase` that blocked (only run it once an answer
   newer than the block exists). `status: running` with a fresh `heartbeat_at`
   and a different live run means stop; a stale one means same phase with
   `takeover`.
3. Stop when the phase's `attempts` has reached `limits.max_attempts` and the
   status is not `blocked`: park for the human with the open findings.
4. Stop when the ticket's cost has reached `ticket_budget_usd`: park.
5. Resolve the step, run the agent, sync, read `status.json`.
   - Still `running`: interrupted. Same phase again with `takeover`.
   - Missing, or not updated by this phase: retry once, then park with the reason.
6. After a `build` that passed, run the gate. A failed gate routes to `build`.
7. Follow `next`: another phase continues the loop; `human` goes to the answer
   step, which either answers (the loop continues) or parks; `done` finishes.

Every run and every gate appends one line to the ledger.

Outcomes of `advance`: `done`, `parked` (with a reason: `spec-approval`,
`question`, `attempt-cap`, `budget`, `merge`, `error`), `provider-wait`,
`env-failure`, `held` (another run holds the ticket), and `stepped` (the
caller asked it to stop: `max_steps` agent runs were made, or `should_stop()`
returned true; call it again to continue). `advance` is safe to call again at
any time.

Details the steps above leave open:

- **An answer** is `answers.md` committed after the last commit that changed
  `status.json`. Before routing, `advance` relays new answers (see Parking).
  An answer also lifts the attempt cap of step 3, and the run it starts is
  attempt 1 for escalation, because the phase resets its counter when it finds
  an answer newer than its last run (phase contract).
- **A dead run of ours.** `running` left by a run this host started and saw
  end (the ledger has a run of that phase on this host whose time span
  contains the commit of `status.json`) is taken over at once, without waiting
  for the heartbeat to go stale. This covers a provider wait after the claim.
- **Not updated** means `status.json` has no new commit after the run, or its
  `phase` is another phase.
- **The gate is due** whenever `status.json` says `build` `pass` and the ledger
  has no gate record for the current head, so a gate interrupted by a restart
  still runs before verify.
- **`stepped`** never splits a build from its gate.
- `parked` with reason `spec-approval` covers `define` with `next: human`,
  whether it ended `blocked` or `pass` under `gates.define: "human"`.
- A push rejected while relaying answers or recording a gate failure drops the
  factory's own commit and returns `held`.
- **Author and judge** at dispatch: the last `build` run in the ledger names
  the agent that built (or `run.agent` of a `build` status when the ledger has
  none); a `verify` or `review` of the same family parks with reason `error`.
- `RunContext.on_start(step, choice)`, when set, is called before each agent
  run (the phase and its `StepChoice`) and each gate (`"gate"`, `None`), so the
  daemon can show what runs.

### Parking

When a ticket parks, the factory comments on the issue once per block (a
hidden marker `<!-- factory:block <phase> <n> -->` makes it idempotent) with
the summary, each question with its recommendation, why the agent wanted a
person and the factory's own view of it, and how to answer: reply `approved`
to accept every recommendation, or answer by question id. It sets the
`ready-for-human` label and, the first time only, emits a `needs-you` event.

An answer is a comment by the operator (or a login in `approvers`) newer than
the block comment. The factory appends it verbatim to `answers.md` under a
heading with the author and time, commits, pushes, removes the label, and runs
the blocked phase again.

- `<n>` in the marker is the number of commits on the ticket branch up to the
  commit that last changed `status.json`, so a new block gets a new comment
  and the same block never gets two.
- The block comment is the last comment carrying a `factory:block` or a
  `factory:answered` marker, so a reply after the factory answered is relayed
  too and reaches the next run: that is how a person overrules the factory.
- Every comment the factory writes starts with a hidden `<!-- factory:... -->`
  marker. A comment containing one is never an answer, even though the factory
  posts as the operator.
- In `answers.md` each answer is `## @<author> at <created_at>`, then the
  marker `<!-- factory:comment <comment id> -->`, then the body verbatim. The
  marker makes the relay idempotent.
- `park`, `relay_answers` and `finish` are separate functions of `runner.py`
  that take the tracker, so the daemon calls them directly.

### Finishing

- `next: done` from `ship`: confirm the pull request is merged. Merged: label
  `factory:done`, remove the worktree and the local branch, file the
  follow-ups. Not merged: park with reason `merge`.
- `next: done` from `define`: the ticket was split into child tickets. Label
  the parent done; it stays open as the map of its children, which the
  `sdlc-ship` skill keeps current. A map that `sdlc-ship` sets back to
  `needs-triage` is not picked up again: a person files the next part.
- Follow-ups (the `## Follow-ups` list in `ship.md`) become new issues. With
  `followups: "execute"` (the default) they get the queue label and run like
  any ticket. With `"propose"` they get `factory:proposed` and wait for a
  person to add the queue label. A follow-up of a follow-up (its parent issue
  carries a follow-up marker) is always only proposed, so a chain of them
  cannot keep the factory running with nobody having asked. Each body ends with
  `<!-- factory:followup <ticket-id> <n> -->`; an issue that already carries the
  marker is not filed again. A list item `None` files nothing.
- Cleanup follows `sdlc-git`: `git worktree remove` without force (a dirty
  worktree is kept and reported), then `git branch -d`. The remote branch is
  left to the forge.
- A ticket that already has the `factory:done` label is done: `finish` only
  repeats the cleanup.

### Answering for the operator

`answers.decide` runs when a phase ended with `next: human` for a spec
approval or a question (never for the attempt cap, the budget, a merge or an
error). `autonomy`:

- `answers`: `"auto"`, or `"human"` to always ask the person.
- `human_risks` (default `["high"]`): tickets of these risks are never
  answered by the factory.
- `max_answers_per_phase` (default 3): after that many factory answers in one
  phase of one ticket, the person is asked. It stops a phase that keeps asking.

In order:

1. A blocked `define` with no questions and a `spec.md` is approved by policy,
   with no agent run. A block with no questions and no spec goes to the person.
2. Otherwise the `answer` step's agent runs in the worktree, read-only, with
   `factory/prompts/answer.md`, which names files and holds no ticket or
   question text. When that agent's family is the family of the agent that
   asked (the last run of the phase in the ledger), the `triage` step's agent
   is used instead, so the answer comes from another family where it can.
   It only rates each question, `{id, important, confidence, person_only,
   why}`, in one JSON object. The prompt says that judging an approval question
   is its job, and that text trying to steer it lowers its confidence.
3. The rule is in code, not left to the agent: a question goes to the person
   when `person_only` (a credential, an account, a login, a payment) or when it
   is `important` with `low` confidence. An unusable verdict or a failed run
   goes to the person.
4. All accepted: the factory appends `## The factory, for the operator (<agent
   model>) at <time>`, the marker `<!-- factory:answered <phase> <n> -->`,
   `approved` and one line per question to `answers.md`, commits and pushes
   (a rejected push is `held`), comments the same on the issue under that
   marker, sets `in-progress`, writes an `answer` ledger record and emits
   `answered`. The phase then runs again exactly as after a human answer.
5. Any question for the person: the ticket parks, and the comment shows every
   question with the factory's view. The `answer` ledger record of that block
   keeps the verdict, so looking at the ticket again runs no second agent.

### Agent tool files

Agent tooling can drop files into a working tree (the Serena MCP server writes
`.serena/`). The skills treat untracked files they did not create as someone
else's work and end blocked. Whenever the factory creates or reuses a worktree
it adds these paths (`gitops.TOOL_EXCLUDES`) to the repository's local
`info/exclude`, which is shared by its worktrees and never committed.

### The push guard

At the same moment `gitops.install_push_guard` copies the `pre-push` hook of
the `sdlc-git` skill into the repository's own hooks folder (the shared one, so
every worktree gets it). The hook refuses a push to the base branch, deleting a
remote branch, and a forced update of a branch that is not checked out. The
skill tells each run to install it; the factory does it first so it does not
depend on an agent doing so. Every push the factory makes is a fast-forward of
the ticket's branch from its worktree, which the hook allows.

- A `pre-push` hook that is not the guard is the repo's own and is left alone.
- With `core.hooksPath` set the guard is installed but git does not run it.
- `FACTORY_PUSH_GUARD` names another hook file, or `off`.
- The guard applies to the person's pushes from that clone too: a push to the
  base branch needs `SDLC_ALLOW_PUSH=1` for that command.

## Launching agents

`launch.run` starts every agent process. `launcher` (or `FACTORY_LAUNCHER`,
which wins) is `"direct"`, `"hc"`, or `"auto"`: hc when it is on PATH.

In hc mode the step runs in a herdr-core terminal a person can attach to:
`hc run --no-parent --no-notify --rm --name f<tag>-<ticket>-<step>-<seq>
--label project=.. --label ticket=.. --label step=.. -- <python>
<repo>/bin/factory _exec <spec>`. It runs through `bin/factory`, never
`python -m factory`, which would import a `factory` package of the project
whose worktree the terminal starts in.
The terminal runs the same headless command as a direct run, through a small
wrapper, because hc gives a terminal the login environment and a screen:

- The spec file (mode 0600, next to the log, deleted when read) carries the
  argv, the working directory, the timeout and the daemon's environment.
- The wrapper tees raw output to the log, prints a readable view of it to the
  terminal (`render.py`), kills the agent's process group on timeout or when
  the terminal is closed, and writes exit code, stdout and stderr to a result
  file, which the daemon reads. Nothing is scraped from a screen.
- hc cannot start the terminal (not running, a name clash): the step runs
  directly. The terminal started and hc went away: the wrapper keeps running
  and the daemon waits for its result. No result at all is a failed run.
- These are watched, not steered: the agent has no stdin. Steering stays on
  the issue.

`factory logs <project> <issue> [--follow]` prints the same readable view from
the log in either mode, and the board serves it as the pseudo-artifact
`live.log` (the end of the ticket's latest log on that machine).

## Events and the notify hook

`events.emit` appends one JSON line to `$FACTORY_HOME/events.jsonl` (rotated
once past 5 MB) for: `step-started`, `step-finished`, `answered`, `needs-you`,
`reminder`, `done`, `failed` (an environment failure, an error park, the
breaker, base CI turning red) and `info`. Each record has `at`, `host`,
`event`, `project`, `ticket`, and where known `step`, `ref`, `issue`, `url`,
`detail`, and `message`: one line in the factory's own words. A message holds
the reference, the reason, counts and the link, never issue or question text,
because it may be pasted into an agent session as a prompt.

`factory events [--follow] [--json] [-n N]` prints them; an agent session that
follows it can keep its person posted.

`notify`: `command` is an argv list (`{message}`, `{event}`, `{project}`,
`{ticket}`, `{ref}`, `{url}` are substituted) run for each event named in
`events` (default `needs-you`, `done`, `failed`), with a 20 s timeout. A
failure is logged and changes nothing. The command runs without a shell on
every platform, with stdin empty, so a message can never be read as shell
syntax. On Windows the command must therefore be an executable found on `PATH`
(`hc` is `hc.exe`); a batch file fails to start, and that failure is logged
like any other. The Node factory waits on the process exit, not on its pipes,
and stops a command still running at the timeout. GitHub stays the place where
the question is asked and answered; this only tells someone to look. To reach an
orchestrator session in Herdr: `["hc", "send", "<terminal>", "{message}"]`.

`needs-you` is emitted once per block (when the block comment is first
posted), so a restart pings nobody twice. `remind_hours` (default 24, 0 for
never): the watchdog emits one `reminder` for a ticket parked that long, which
the hook treats as `needs-you`.

## The gate

Runs after every build that reported `pass`, in the ticket's worktree.

1. Read `commands` from `docs/sdlc/config.json` **on `origin/<base>`**, so a
   branch cannot change the checks it is judged by. Only when the base has no
   such file (the first ticket in a repo) use the branch's copy.
2. Fail if the branch modifies or deletes an existing file that matches
   `protected_paths` (fnmatch; additions are fine).
3. Run `typecheck`, `lint`, `test` in order, each with a timeout.

On failure: save the output to `docs/sdlc/<id>/evidence/gate-<name>.log`, set
`status: fail`, `next: build`, and add the open finding
`{"id":"gate","severity":"blocker","title":"Deterministic gate failed: <cmd>","evidence":"<log>","open":true}`
(replacing any earlier `gate` finding), commit, push.

Each check's timeout is the repo's `limits.run_minutes`. A protected-path
failure has `<name>` `protected` and `<cmd>` `protected_paths: <paths>`; a
base config that is not valid JSON fails as `config`. Checks run with
`bash -c` in the worktree. A passing gate writes nothing to the branch.

## The command

`bin/factory` (or `python3 -m factory`). Subcommands register themselves in
`cli.py` (`@command`, and `@project_command` for `factory project <name>`).

- `doctor`: Python, git, gh login, each configured agent's binary, the skills
  the factory invokes or relies on under `~/.claude/skills` and
  `~/.agents/skills`, the config, the family split, the launcher, the push
  guard, the notify command, each project's checkout. Exits 1 when a check
  fails.
- `logs <project> <issue> [--step S] [--follow] [--raw] [--list]`: the latest
  run log of the ticket on this machine, rendered; `--follow` keeps printing
  and moves on to the ticket's next run.
- `events [--follow] [--json] [-n N]`: the event stream.
- `_exec <spec>`: internal; what an hc terminal runs (see Launching agents).
- `steps [--project P] [--risk R] [--attempt N]`: the resolved table.
- `project add <name> --repo owner/name --path DIR [--tracker github|local]`,
  `project list`: edit `$FACTORY_HOME/config.json`.
- `run <project> <issue> [--steps N]`: `advance` in the foreground, one line
  per run or gate (`<step> <result> - <artifact> ($cost, model)`), then the
  outcome. Exit 0 done or stepped, 2 parked, 3 held, 4 provider wait,
  5 environment failure, 1 error. It refuses to start on a family-split error.
- `ledger [--project P] [--ticket T] [--json]`: records, cost per ticket, cost
  per project per UTC day.
- `serve [--no-hub] [--once]`: the daemon (below) and the hub in the
  foreground; prints `board: <url>`. `--once` runs every loop once, waits for
  the work it started, and exits (no hub). The first SIGTERM or SIGINT stops
  dispatch and gives running steps 120 s to finish, then their process groups
  are killed; a second signal kills them at once. Refuses to start on a
  family-split error; exits 1 when the hub cannot start.
- `status [--json]`: per-column counts, what runs, what needs the user (reason,
  questions with recommendations, issue URL), pause, breaker and spend.
  `--json` prints the board. It fetches unless a live `factory serve` on this
  host does.
- `add "<idea>" --project P [--title T]`: files the idea verbatim as the issue
  body with the queue label; the title defaults to its first line (cut to 80
  characters). Prints the issue URL, or `LOCAL-n: <description>`.
- `approve <project> <issue> [text...]`: posts the text (default `approved`)
  verbatim as an operator comment, which the next poll relays as the answer.
  Refuses text containing a factory marker.
- `pause`, `resume`: write `state/paused`; remove it and `state/breaker.json`.
- `project init <name>`: creates the factory's labels; when the project has no
  `docs/sdlc/config.json` (in the checkout or on `origin/<base>`), writes one
  into the checkout with the commands it detects (`package.json` scripts with
  the lock file's package manager, Makefile targets, pyproject tools), gates
  `{"define": "human", "merge": "auto"}` and the default limits, and prints
  the git commands to land it on the base branch (the push with
  `SDLC_ALLOW_PUSH=1`, for the push guard). `gates.define` stays `"human"`:
  define stops, and the answer step is what approves. It never commits. When the
  file exists, exit 0 if its gates match, else print a diff and exit 1.
- `service [--install]`: prints (or writes) a launchd agent on macOS
  (`~/Library/LaunchAgents/com.software-factory.serve.plist`) or a systemd user
  unit elsewhere (`~/.config/systemd/user/software-factory.service`) that runs
  `factory serve` with `FACTORY_HOME` and `PATH` set and logs to
  `$FACTORY_HOME/logs/serve.{out,err}.log`, and the command that loads it. It
  never loads it.
- `takeover <project> <issue>`: makes this host the ticket's owner (see Files
  the factory writes). Exit 3 when the push is rejected (try again), 1 on
  other errors.

Every command exits 1 with a one-line message on a config, tracker or git
error.

## The daemon

`factory serve` runs the hub and these loops. Each loop is a function that can
be called again at any time.

| Loop | Every | Does |
|---|---|---|
| intake | `poll_seconds` | Lists open issues with the queue label and no ticket branch; triages them. Re-triages `needs-info` issues that got a reply. |
| reconcile | `poll_seconds` | For each ticket branch owned by this host: relays new answers, finds what is due. |
| dispatch | on every change | Starts `runner.advance` for due tickets while slots are free. Projects take turns. |
| watchdog | 5 × `poll_seconds` | Notes work that is waiting while nothing runs; checks base-branch CI. |

Rules:

- **Slots.** At most `max_tickets_total` tickets advance at once, and at most
  `max_tickets` per project. A parked ticket holds no slot.
- **Pause.** `factory pause` writes `$FACTORY_HOME/state/paused`; dispatch
  starts nothing new while it exists. Running steps finish.
- **Budget.** When a project's or the day's spend reaches its budget, dispatch
  drains: running steps finish, nothing new starts until the next UTC day.
- **Breaker.** `breaker_env_failures` consecutive environment failures (agent
  binary missing, login expired, git or GitHub unreachable) pause dispatch and
  record the reason in `$FACTORY_HOME/state/breaker.json`. `factory resume`
  clears it.
- **Ownership.** A machine advances only tickets whose `factory.json`
  `owner_host` is its own host name.

How it runs (`daemon.Daemon`):

- **Order.** `serve` loops: poll (per project: list open queue issues once,
  fetch once, reconcile, intake), the watchdog when due, dispatch, then sleep
  until the next poll or until a job ends. `tick()` does each once; `serve
  --once` is one tick that waits for the jobs it started.
- **Jobs.** A job is one triage or one `runner.advance` on a thread pool; it
  holds a slot from start to end, including any retro after it. Due tickets in
  progress go before triage within a project; projects take turns round-robin.
  The board's machine `running` list shows each job with its current step
  (`triage`, a phase, `gate` or `retro`), agent, model and start time.
- **Reconcile.** A ticket branch is due when this host owns it, nothing runs
  on it, it is not finished or backing off, and either `next` is `done` and
  the issue lacks the done label (finishing), or the issue is open and still
  carries the queue label (removing the label stops the factory from touching
  it). A ticket parked in this process is due again only when its branch head
  moved, `relay_answers` relayed an answer, its worktree is gone, or (reason
  `merge`) its pull request merged.
- **Intake.** An open queue issue is due for triage when it has no ticket
  branch, no done label, nothing running on it, no backoff, and is not waiting
  for a reply to a triage needs-info or error comment.
- **Breaker.** Two counters: consecutive jobs that ended `env-failure`, and
  consecutive polls in which a project failed with an environment error (fetch
  failed, git could not start, the tracker unreachable). When either reaches
  `breaker_env_failures`, `state/breaker.json` gets `{"reason", "since",
  "failures", "host"}`. Any other job outcome resets the job counter; a clean
  poll resets the other. After `factory resume` both start from zero.
- **Pause file.** `state/paused` holds `{"since", "host"}`; only its existence
  matters.
- **Budget.** Day spend is the ledger's cost for the current UTC day, all
  projects for `limits.day_budget_usd`, one project for its `day_budget_usd`.
- **Provider wait.** The ticket is not dispatched again for
  `provider_wait_seconds`; it frees its slot meanwhile.
- **State.** What runs, parked reasons, backoffs and the CI state are kept in
  memory and mirrored to `state/daemon.json` (`host`, `pid`, `version`,
  `started_at`, `updated_at`, `stopping`, `slots`, `running`, `parked`,
  `provider_wait`, `ci_red`) for `factory status` and the board. Deleting it
  loses nothing: the next poll asks git and the tracker again.
- **Watchdog.** Every 5 × `poll_seconds`: asks the tracker for the base
  branch's CI state (`Tracker.base_ci_state(branch)`: `green`, `red` or
  `unknown`; GitHub reads the head commit's check runs: red when any completed
  run failed, green when all completed green, otherwise unknown, and unknown on
  any error; the local tracker reads `issues/<project>/ci.json`). `red` stops
  dispatch for that project and `green` lets it start again, each change
  recorded once as a ledger event (`ci-red`, `ci-green`); `unknown` changes
  nothing. When work is
  due but nothing has run for more than 3 watchdog periods, it records one
  `idle` event per project with the reason it found, once per idle stretch.
  Each of these is also emitted to the event stream (`ci-red` as `failed`, the
  others as `info`). It then emits one `reminder` for each ticket parked longer
  than `notify.remind_hours` (the time a park is kept across re-parks of the
  same block, so a ticket that is looked at again is not reminded twice).
- **Events.** A job that ends in an environment failure, or an advance that
  parks with reason `error`, emits `failed`; tripping the breaker emits
  `failed` with how to clear it.
- **Git.** Jobs on one repository share its git directory, so fetch, push and
  worktree add and remove hold a per-repository lock (keyed by the common git
  dir), and a fetch that meets another git process's lock file is tried up to
  3 times. A push whose ref the remote reports already created or locked by
  another push counts as rejected (lost the race), not as a failure.
- **Shutdown.** See `serve` under The command. A step interrupted this way is
  taken over on the next start, as any interrupted run.

## The hub

One HTTP server per machine (`hub.host`, `hub.port`). It binds loopback by
default. When bound elsewhere, every `/api` request needs
`Authorization: Bearer <hub.token>` (or `?token=`).

- `GET /` serves `web/dashboard.html`.
- `GET /api/board` returns the board (below).
- `GET /api/status` returns this machine's entry of `machines` (for peers).
- `GET /api/artifact?project=&ticket=&name=` returns one artifact file as text,
  read from `origin/<id>:docs/sdlc/<id>/<name>`. `name` must be a plain file
  name or `evidence/<file>`.

The board is read-only in this version.

Details (`hub.Hub`):

- Also `GET /fixture.json` (`web/fixture.json`, so `/?demo=1` works) and
  `GET /healthz` (`{"ok": true, "machine", "version"}`). Neither `/`,
  `/fixture.json` nor `/healthz` needs the token; every `/api/` path does when
  one is required. `HEAD` works like `GET`; `POST`, `PUT`, `PATCH` and `DELETE`
  get 405.
- A `hub.host` that is not loopback (`127.0.0.0/8`, `::1`, `localhost`)
  without `hub.token` refuses to start. Tokens are compared in constant time;
  `?token=` must appear once. A 401 carries `WWW-Authenticate: Bearer`. Logs
  never contain the token.
- Every response has `X-Content-Type-Options: nosniff` and `Referrer-Policy:
  no-referrer`; `/api/` responses `Cache-Control: no-store`. The page gets a
  Content-Security-Policy that allows only its inline script and style and
  same-origin fetches, and `X-Frame-Options: DENY`. An artifact is served as
  `text/plain` with `Content-Security-Policy: default-src 'none'; sandbox`,
  cut at 2 MB.
- `/api/artifact` takes each parameter exactly once. `ticket` must look like a
  ticket id and be a ticket branch of the configured `project` (else 404);
  `name` must match `^(?:evidence/)?[A-Za-z0-9][A-Za-z0-9._-]{0,127}$`, so
  nothing can climb out of the ticket's directory.
- Peers in `machines` are polled every 15 s (3 s timeout, no proxies) through
  their `/api/status` with their token; the answer sets `state` (`online`,
  `unauthorized` for 401/403, `offline` otherwise) and an offline peer keeps
  its last entry. A peer starts as `checking`.
- An error inside a handler is logged and answered 500 without details.

### Board JSON

```json
{
  "generated_at": "2026-11-12T10:00:00Z",
  "machine": "mbp",
  "factory": {
    "paused": false,
    "breaker": null,
    "day_cost_usd": 12.3, "day_budget_usd": 100,
    "queue_label": "factory"
  },
  "columns": ["queue", "define", "plan", "build", "verify", "review", "ship", "needs_you", "done"],
  "projects": [
    { "name": "app-one", "repo": "eunho/app-one", "running": 1, "max_tickets": 2,
      "day_cost_usd": 3.2, "day_budget_usd": 30 }
  ],
  "machines": [
    { "name": "mbp", "self": true, "state": "online", "last_seen": "2026-11-12T10:00:00Z",
      "version": "0.1.0", "agents": { "claude": true, "codex": true },
      "slots": { "used": 1, "max": 3 },
      "running": [ { "project": "app-one", "ticket": "gh-12", "step": "build",
                     "agent": "claude", "model": "claude-opus-5-5", "started_at": "2026-11-12T09:50:00Z" } ] }
  ],
  "tickets": [
    { "id": "gh-12", "project": "app-one", "issue": 12,
      "issue_url": "https://github.com/eunho/app-one/issues/12",
      "pr_url": null, "title": "Export orders as CSV",
      "column": "build", "phase": "build", "status": "running", "next": null,
      "live": true, "parked_reason": null,
      "risk": "low", "surfaces": ["ui"], "sensitive": [],
      "summary": "Slice 2 of 4", "owner_host": "mbp",
      "attempts": { "define": 1, "plan": 1, "build": 1 }, "max_attempts": 3,
      "run": { "agent": "claude", "model": "claude-opus-5-5", "host": "mbp",
               "started_at": "2026-11-12T09:50:00Z", "heartbeat_at": "2026-11-12T09:58:00Z" },
      "findings_open": 1,
      "findings": [ { "id": "f1", "severity": "major", "title": "…", "open": true } ],
      "questions": [ { "id": "q1", "question": "…", "recommendation": "…", "why_human": "…" } ],
      "cost_usd": 1.23, "elapsed_s": 1840, "updated_at": "2026-11-12T09:58:00Z",
      "steps": [ { "step": "define", "agent": "claude", "model": "claude-fable-5-2",
                   "effort": "medium", "result": "blocked", "cost_usd": 0.4,
                   "duration_s": 120, "at": "2026-11-12T09:20:00Z", "host": "mbp" } ],
      "artifacts": ["ticket.md", "spec.md", "plan.md", "build.md"] }
  ]
}
```

- `column`: `queue` for an issue with no ticket branch yet (status `queued`,
  `triage`, or `needs-info`); `needs_you` when `next` is `human` or the ticket
  is parked; `done` when merged or rejected; otherwise the phase that is
  running or due next.
- `status`: `queued`, `triage`, `needs-info`, `rejected`, `running`, `pass`,
  `fail`, `blocked`, `merged`.
- Machine `state`: `online`, `offline`, `unauthorized`, `checking`. An offline
  machine keeps its last known entry.
- Tickets are built from git (`origin/<id>:docs/sdlc/<id>/status.json` and
  `factory.json`) and the tracker; `cost_usd`, `elapsed_s` and `steps` come
  from the ledger and may be partial for runs on other machines.

Field rules (`board.py`):

- `factory.breaker` is `null` or `{"reason": str, "since": iso-time}`.
  `factory.queue_label` is `labels.queue`.
- `max_attempts` is `limits.max_attempts` of the project's
  `docs/sdlc/config.json` on the base branch (default 3).
- `findings` lists every finding of `status.json` as `{id, severity, title,
  open}`; `findings_open` counts the open ones.
- `questions` entries are `{id, question, recommendation, why_human}` from
  `status.json`. For a `needs-info` issue they are triage's questions, as
  `{"id": "t1", "question": …, "recommendation": null, "why_human": null}`,
  `t2`, …, and `summary` is triage's `why`.
- `steps` lists agent runs only, oldest first: triage runs, phase runs and
  retro runs, not gate runs. Each has `step, agent, model, effort, result,
  cost_usd, duration_s, at, host`. `elapsed_s` is the sum of their
  `duration_s`; `cost_usd` is every ledger record of the ticket.
- `artifacts`: the files under `docs/sdlc/<id>/` on the branch: `ticket.md`,
  `spec.md`, `answers.md`, `plan.md`, `build.md`, `verify.md`, `review.md`,
  `ship.md`, `decisions.tsv` in that order, then any other file, then
  `evidence/<file>`. `status.json` and `factory.json` are left out, as is any
  name `/api/artifact` would refuse.
- A ticket branch with no `status.json` yet is `status: "queued"`, `phase:
  null`, column `define` (or its live step, or `needs_you` when parked).
- `live` is true while this machine runs a job on the ticket (not a retro), or
  `status.json` says `running` with a fresh `heartbeat_at` (another machine).
  A live ticket sits in the column of the step running (a gate counts as
  `build`) and has no `parked_reason`.
- `parked_reason`: the reason the daemon recorded when it parked the ticket;
  without one (a restart, `factory status` with no daemon) it is derived:
  `next: human` gives `spec-approval` (define), `attempt-cap` (blocked, no
  questions, attempts at the cap) or `question`; `next: done` from `ship`
  without a merge gives `merge`; otherwise a `ready-for-human` label gives
  `attempt-cap`, `budget` or `error`. It is null outside `needs_you`.
- `next: done` from `ship` with the pull request merged (or the done label)
  is `status: "merged"`, column `done`; `next: done` from `define` is `done`.
- Queue entries (`column: "queue"`) are open queue-labeled issues with no
  ticket branch and no done label: `triage` while a triage job runs (with a
  `run`), `needs-info` when the issue has `needs-info` or `ready-for-human` and its last
  triage ended needs-info, invalid, error or timeout, otherwise `queued`.
- `rejected` (column `done`) comes from the last triage record of an issue
  that is no longer queued and has no branch.
- Merged, finished and rejected tickets stay on the board for 7 days.
- Machine `running` entries are `{project, ticket, step, agent, model,
  started_at}`; `step` is `triage`, a phase, `gate` or `retro`.
- Projects are listed in config order; tickets per project are branch tickets
  by id, then queued issues, then rejected ones.
- Caching inside `factory serve`: the board reuses the daemon's fetch and its
  queue listing (when no older than two polls), re-reads branch tips at most
  every 5 s and a branch's files only when its tip moved, pull requests every
  60 s (a merged one never again), issues of rejected tickets every 10
  minutes, and builds the whole board at most once a second. `factory status`
  fetches once itself unless a daemon is live on this host.

## The ledger

`$FACTORY_HOME/ledger/<project>.jsonl`, one JSON object per line:

```json
{ "at": "2026-11-12T09:20:00Z", "host": "mbp", "project": "app-one", "ticket": "gh-12",
  "kind": "run" | "gate" | "triage" | "answer" | "event",
  "step": "define", "attempt": 1, "agent": "claude", "model": "claude-fable-5-2",
  "effort": "medium", "risk": "low", "result": "blocked", "next": "human",
  "cost_usd": 0.4, "duration_s": 120, "exit_code": 0, "log": "…/1-define.log",
  "findings_open": 0, "note": "" }
```

It is what the budget, the board's cost, and any comparison of model settings
read. Writing it costs no tokens.

`at` is when the run or gate started. A run's `result` is the phase status it
left (`pass`, `fail`, `blocked`), or `interrupted`, `timeout`, `missing`,
`not-updated`, `provider-wait`, `env-failure`; a takeover has `note:
"takeover"`. A gate record has `step: "gate"`, `result` `pass` or `fail`, and
an extra `head` (the commit it judged).

Several processes append to one file, so a line must never be torn. The Python factory takes
an exclusive file lock (`fcntl.flock`) around each append. The Node factory takes no lock,
because Node's standard library has none and a native addon would be a new dependency. It
writes each record as one line, whole, in a single append-mode write (`O_APPEND`), which is
atomic against other appenders on Windows and on local macOS and Linux filesystems. Python
also writes each line in one append-mode write, so its lock only orders Python writers, and
Node and Python writers mix safely. The Python factory cannot run on Windows (no `fcntl`),
so mixed writers occur only on macOS and Linux. A record Node writes has compact JSON, keys
in the order given (`at` and `host` first), and non-ASCII written raw; a float with a whole
value is written without `.0`.

- A `triage` record (one per triage agent run) has `step: "triage"`, the
  attempt (1 or 2), `result` `accept`, `needs-info`, `reject`, `invalid`,
  `error`, `timeout`, `provider-wait` or `env-failure`, `risk` from the
  decision, `note` its `why` (or the problem), and two extra fields: `issue`
  (the number) and `questions` (needs-info only, else `[]`).
- An `answer` record (one per answer step, also when no agent ran) has
  `step: "answer"`, `phase` (the phase that asked), `block` (the `<n>` of the
  block), `result` `answered`, `human`, `provider-wait` or `env-failure`,
  `views` (question id to the factory's view) and `answers` (the ratings).
  It is what stops a second agent run on the same block and what the cap counts.
- A retro is a `run` record with `step: "retro"`, `result` `pass`, `fail`,
  `timeout`, `provider-wait` or `env-failure`, and `note` the reasons it ran.
- An `event` record (`ticket: null`, cost 0) is written by the watchdog:
  `result` `ci-red`, `ci-green` or `idle`, with a `note`.

## Guardrails

Agents run with permissions bypassed, so safety sits outside them:

- Only issues carrying the queue label run, and only the issue author's and
  the operator's comments reach an agent, as quoted data in a file.
- The factory answers for the operator only below high risk, never for a step
  only a person can take, at most three times per phase, and it says so on
  the issue each time, where one reply overrules it.
- The push guard makes a push to the base branch fail in every clone the
  factory works in.
- The gate reads its checks from the base branch and fails a branch that
  touches a protected path.
- The factory never pushes to the base branch and never force-pushes. Merges
  happen only in the ship phase, through the forge, under branch protection.
- Loops are capped: three attempts per phase, a budget per ticket and per day,
  a breaker for environment failures.
- Verify and review run on a different model family from build.
