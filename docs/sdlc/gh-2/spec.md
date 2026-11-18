# GH-2: Rebuild the factory as a Node app modeled on the Tiny Software Factory

This ticket is too big for one cycle, as it says itself. This spec is a **capability
map**: eight child tickets, built in order, each leaving a working factory. The operator
approved the split on 2026-11-18. GH-2 is now the map ticket of the effort and stays open,
and each child runs its own cycle with its own spec.

## Problem

The factory is a Python program limited to the standard library. Its board is read-only.
Its only conversational front door is the `sdlc-factory` skill in a Claude Code terminal,
and its settings live in a JSON file edited by hand. It also runs only on POSIX. On the
operator's Windows machine, 11 of its 16 test modules fail to import (`No module named
'fcntl'`), and 4 more tests fail or error on process groups, POSIX paths and line endings
(`evidence/python-tests-windows.txt`). The operator wants it
rebuilt as a Node app on the pattern of the Tiny Software Factory (TSF), with the cycle and
its contracts unchanged.

## Outcome

`bin/factory` is a Node app, and the Python package is gone. The factory runs the cycle
exactly as `docs/DESIGN.md` defines it today: triage, define, the answer step, plan, build,
gate, verify, review, ship and retro. `status.json` on the pushed ticket branch is the only
truth about a ticket. Steps resolve to an agent, model and effort by risk and escalate by
attempt. Verify and review run on another model family than build. Budgets, limits, the
breaker, the push guard, protected paths, the ledger and the event stream all work as
before.

In the browser the operator sees TSF's layout. Tickets are in the list. A ticket's
artifacts and live log are in focus. The decisions queue holds everything that needs them,
and settings cover steps, agents and models. A durable lead agent on the Claude Agent SDK
sits in the chat pane: it files ideas, reports, relays the operator's answers, and runs
cron prompts. Every operation is one action, reachable by the app over HTTP and by the lead
agent as a tool.

## Capability map

| Id | Issue | Module | Responsibility | Depends on | Order |
|---|---|---|---|---|---|
| M1 | #3 | Node foundation | Node package and rule, config and step resolution, ledger, events, the read-only and settings CLI commands | none | 1 |
| M2 | #4 | One ticket's cycle | git, trackers, agent launch and output, the gate, the runner; `run`, `add`, `approve`, `logs`, `takeover`, `project init`, `doctor` | M1 | 2 |
| M3 | #5 | Triage, answers, retro | triage, the answer step, handover (adopt), the retro | M2 | 3 |
| M4 | #6 | Always on | the daemon, board JSON, the hub with TSF's safety defaults; `serve`, `status`, `service` | M3 | 4 |
| M5 | #7 | Node takes over | `bin/factory` runs Node; Python deleted; docs rewritten | M4 | 5 |
| M6 | #8 | The factory app | the action registry; list, focus, decisions queue; server push | M5 | 6 |
| M7 | #9 | Settings with locks | settings for steps, agents and models, edited through actions, with locks | M6 | 7 |
| M8 | #10 | Lead agent and cron | the durable lead agent on the Agent SDK; cron prompts | M7 | 8 |

The order is linear. M1 to M5 reach parity and hand over. M6 to M8 add what TSF brings, on
the one remaining implementation. M7 comes before M8 so that locks exist before an agent
can change any setting.

## Rules every child keeps

- **The cycle is unchanged.** Every contract in `docs/DESIGN.md` holds, and so do the file
  formats under `$FACTORY_HOME` (config, ledger, events, state, logs) and on ticket
  branches. Until M5, the Python and Node versions can therefore share one `$FACTORY_HOME`
  and one set of ticket branches.
- **Python is the behavior to match until M5.** Each child ports the scenarios and
  assertions of the Python tests for what it replaces into the Node suite, which is offline
  and uses a stub agent, local bare remotes and the local tracker. Those ported tests are the
  parity evidence, because the Python suite cannot run on Windows.
- **A working factory after every merge.** `bin/factory` (Python until M5) still runs the
  whole cycle. The Node part a child adds works on its own for what it covers, through the
  Node entry point.
- **Docs change with the code.** Each child updates `docs/DESIGN.md`, and `AGENTS.md` and
  `README.md` wherever a command, a prerequisite or a rule changes.
- **AGENTS.md rules hold.** Every step agent runs with its permission-bypass flag. Issue
  text reaches an agent only as a file. Event messages and notify pings never carry issue
  text. The skills are never changed to suit the factory.
- **Windows, macOS and Linux.** The Node factory runs on all three. Where they differ
  (killing a process tree, file locks, the service), each gets its own path and a test.
  Gate checks run through bash, which is Git Bash on Windows.
- **The gate until M5.** The test command is the Node suite, plus the Python suite wherever
  Python can run it (macOS and Linux). On Windows the Python tests are the reference the
  Node tests are ported from, not a check.

## Child tickets

Created on approval as #3 to #10 with the bodies below, each a sub-issue of #2 with a
blocked-by link to the issue it depends on and the `ready-for-agent` and `enhancement`
labels. Each body also carries the rules above. #2's body is now the map of these children.

### M1 (#3): Node foundation: config, step resolution, ledger and events

Start the Node version beside the Python one.

- Replace the "Python, standard library only, no third-party dependencies" rule in
  `AGENTS.md` and `docs/DESIGN.md` with the approved Node rule (ADR 0001): "Node 24+, ES
  modules, plain JavaScript with no build step. Runtime dependencies are
  `@anthropic-ai/claude-agent-sdk`, `zod`, `croner` and `marked`, each pinned to an exact
  version with `package-lock.json` committed. Adding a dependency needs an ADR. Tests use
  `node:test`, run offline, and spend nothing." Describe the Node runtime and its entry
  point in `DESIGN.md`.
- Port config loading, merging and validation (defaults, `$FACTORY_HOME/config.json`,
  projects, flags), step resolution by risk and attempt, and the family split check.
- Port the ledger: the same JSONL records, safe with concurrent writers in other processes,
  the Python factory included.
- Port the event stream and the notify hook, and the timestamp format.
- Port the CLI shell with `steps`, `ledger`, `events`, `pause`, `resume`, `project add` and
  `project list`: the same flags, output and exit codes.
- Land what define wrote on the `gh-2` branch: `docs/sdlc/config.json`, `GLOSSARY.md`,
  and the accepted ADRs 0001 to 0003. The config's test command becomes the Node suite,
  plus the Python suite wherever Python can run it. `main` has no config yet, so the gate
  judges M1 by its own copy; every later child is judged by the one M1 lands.

Works after merge: the Python factory runs as before, and the Node entry point answers those
commands on the same `$FACTORY_HOME` with the same output.

Done when: the Node suite (the ported config, ledger, events and CLI tests) passes offline.
For the same config, the Node `steps --project P --risk high --attempt 3` prints the table
`bin/factory steps` prints. A family-split violation exits 1 with the same message.

### M2 (#4): Node drives one ticket through the cycle

Port everything one ticket needs, except triage, the answer step and the retro (M3):

- Git operations: fetch, worktrees, reading from origin, push classification, the
  per-repository lock, tool excludes, and installing the push guard.
- The trackers: GitHub through `gh`, and local files.
- Launching agents, directly and in an hc terminal through `_exec`. A timeout kills the
  agent's whole process tree, on Windows as on POSIX. Provider waits and environment
  failures are classified as today.
- Reading agent output (`claude-json`, `codex-jsonl`, `text`) and its readable view.
- The gate: checks read from the base branch and run through bash (Git Bash on Windows),
  and protected paths.
- `runner.advance`: choosing the phase, takeover, the attempt cap, the budget, the author
  and judge check at dispatch, parking with the block comment, relaying answers, finishing,
  follow-ups and cleanup.
- The CLI commands `run`, `add`, `approve`, `logs`, `takeover`, `project init` and `doctor`.

Works after merge: the Node `run P N` drives a triaged ticket from define to ship with stub
agents, parking every human block for the operator (what `autonomy.answers: "human"` does
today).

Done when: the ported runner, gate, gitops, tracker, agent and CLI scenarios pass. A
stub-agent run against a local bare remote ends `done`, with the same ledger records and
branch commits as the Python run of the same scenario. A run that times out leaves no
agent process alive.

### M3 (#5): Node triages, answers for the operator, and runs the retro

- Port triage: the issue file as quoted data, the decision JSON and its validation, the
  second attempt, parking after two invalid answers, comment markers, and the outcomes.
- Port the answer step: policy approval, rating by an agent of another family, the rule in
  code, the factory's answers in `answers.md` and on the issue, the cap per phase, and
  `human_risks`.
- Port the handover (`adopt`) and the retro.

Works after merge: the Node `run` answers for the operator where policy allows, and the
Node triage of one issue gives the same outcome as the Python one.

Done when: the ported triage, answer and retro scenarios pass. A stub-agent run in which
define blocks on a medium-risk ticket gets the factory's answer and ends `done`. The same
run on a high-risk ticket parks with reason `spec-approval`.

### M4 (#6): Node runs always on: `serve`, `status` and the hub

- Port the daemon: intake, reconcile, dispatch and the watchdog; slots, pause, budgets, the
  breaker, provider waits, ownership, base CI, idle and reminder events, and shutdown with
  its 120-second grace.
- Port the board JSON and the hub: board, artifacts, status for peers, healthz, peer
  polling, and the bearer token off loopback.
- Add TSF's safety defaults: loopback bind by default, and a Host allowlist and an Origin
  check on every request.
- Serve the current dashboard unchanged.
- The CLI commands `serve`, `status` and `service`. On Windows, `service` installs a logon
  task.

Works after merge: the Node `serve` runs the factory unattended, with the same board at the
same URL.

Done when: the ported daemon, board and hub tests pass. `serve --once` on a fixture project
triages and advances tickets with stub agents. A request with a Host or Origin outside the
allowlist gets 403. A non-loopback bind without a token refuses to start.

### M5 (#7): Node takes over

- `bin/factory` runs the Node version, and the hc `_exec` path and the service units point
  at it.
- Delete the Python package and its tests.
- Rewrite the Layout section of `DESIGN.md`, the README, and the `AGENTS.md` test command
  and prerequisites.
- The `sdlc-factory` skill keeps working unchanged, because the commands stay the same.
- One step only the operator can take: switch the test command in `docs/sdlc/config.json`
  on `main` to the Node suite alone. It is a protected path, so a branch cannot change it.

Works after merge: one implementation, with every command and the board working as before.

Done when: no Python is left in the runtime and the full Node suite passes. `bin/factory
doctor` passes on the operator's machine. One real ticket on a scratch project goes from
triage to merge under the Node `serve`.

### M6 (#8): The factory app: list, focus, the decisions queue and the action registry

- Replace the read-only board with TSF's layout:
  - tickets in the list, by project, column and status, with live ones marked;
  - a ticket's artifacts in focus, rendered in a sandboxed frame, and its live log streamed;
  - the decisions queue for every needs-you item: spec approval, question, attempt cap,
    budget, merge (a link to the pull request) and error, plus triage that needs a human.
    It is answered from the app by an operator comment on the issue (ADR 0003).
- One action registry. Each operation (file an idea, answer, pause, resume, read the board,
  read an artifact, and so on) is defined once with a schema. The app reaches it over HTTP,
  and agents are offered every action not marked operator-only. The CLI's `add`, `approve`,
  `pause` and `resume` call the same actions.
- Board changes are pushed to the app, with no polling from the page.
- The first slice runs the `sdlc-verify-setup` skill, because no scripted way yet exists
  to drive the browser surface.

Works after merge: the operator runs the factory from the browser for daily work, and the
terminal is optional.

Done when, driven through the app: a parked ticket appears in the decisions queue, and
answering it posts the comment, which the next poll relays. An artifact renders. A running
step's log updates without a reload. Every registry action can be reached over HTTP. A
POST that is not JSON gets 415, and a foreign Origin gets 403.

### M7 (#9): Settings for steps, agents and models, with locks

- A settings view and actions that read and change the config: steps, risk overrides,
  escalation ladders, agents, autonomy, limits and notify, globally and per project.
- Every change is validated by the config loader, family split included, and written to
  `$FACTORY_HOME/config.json`. The resolved step table updates as settings change.
- Locks are paths an agent may not change. The lock list itself is always locked. The
  default locks cover whatever widens what agents may do, raises spending, or changes who
  may answer: agent commands, `family_split`, limits and budgets, `autonomy`, `approvers`,
  `protected_paths`, `hub` and `machines`.

Works after merge: the operator tunes the factory from the app. The daemon picks each
change up at its next poll, as it does for a hand edit.

Done when: changing build's model in the app shows in `factory steps`. A change that breaks
the family split is refused with the reason. An agent's change to a locked path is refused.

### M8 (#10): The lead agent and cron prompts

- One durable lead agent in the chat pane, on the Claude Agent SDK. Prompts queue on the
  server and run one turn at a time. The conversation resumes across restarts, with
  compaction, interrupt and reset.
- Its tools are the registry's agent actions. Any other tool is denied, never prompted
  for, and it has no coding tools.
- It files ideas and relays answers only as verbatim quotes of the operator's chat
  messages, checked in code (ADR 0003). It reports from the board and the event stream,
  and it is told about `needs-you` events.
- Cron prompts each have a name, a schedule and a prompt, and the lead agent runs them.
  They live in the config. A factory-wide switch turns them on, and none ship enabled.
- Tests run against a fake engine and spend nothing.

Works after merge: the operator talks to the factory in the app, and it keeps them posted.

Done when, in the app: "file this: <idea>" creates an issue whose body is the quoted text.
Answering with words the operator did not type is refused by the action. A cron prompt
fires on schedule and its turn shows in the chat. Restarting the server keeps the
conversation.

## Decisions

- **The split (Q1, approved).** GH-2 splits into M1 to M8, built in that order, each
  leaving a working factory. GH-2 is their map and stays open. ADRs 0001 to 0003 are
  accepted.
- **Node version and dependencies (Q4, approved).** Node 24+ (v24.20.0 is installed here),
  ES modules, plain JavaScript with no build step. The rule that replaces "Python, standard
  library only" reads: "Node 24+, ES modules, plain JavaScript with no build step. Runtime
  dependencies are `@anthropic-ai/claude-agent-sdk`, `zod`, `croner` and `marked`, each
  pinned to an exact version with `package-lock.json` committed. Adding a dependency needs
  an ADR. Tests use `node:test`, run offline, and spend nothing." ADR 0001.
- **Platforms (Q2, approved).** The Node factory runs on Windows, macOS and Linux. Killing
  a timed-out agent's process tree and installing the service get a Windows path (a logon
  task), and gate checks run through bash (Git Bash on Windows). ADR 0001.
- **The gate during the transition (Q3, approved).** From M1 the test command is the Node
  suite, plus the Python suite wherever Python can run it (macOS and Linux), until M5
  removes Python. On Windows the Python tests are the reference the Node tests are ported
  from, not a check. M5 leaves one step to the operator: switching the command on `main` to
  the Node suite alone, since the config is a protected path. ADR 0001.
- **The transition.** The Node version grows beside Python under its own entry point and
  takes over `bin/factory` in M5. ADR 0001 records the rejected per-command routing.
- **Steps stay agent CLI processes.** Every step keeps running as an agent CLI process; the
  Agent SDK runs only the lead agent (ADR 0002). That is how the ticket's "durable agents on
  the Claude Agent SDK" is read: TSF's durable agents are its chat agents, and steps on the
  SDK would break the family split, because the SDK runs Claude only.
- **The lead agent fits the AGENTS.md rules.** Triage left this open. The lead agent is
  not a step. It has no coding tools, and any tool it is not given is denied rather than
  prompted for, the way TSF's engine refuses ungranted tools
  (`tiny-software-factory/tsf/server/engine.js`). It never waits on a prompt and cannot do a
  phase's work. It dispatches nothing itself: the daemon remains the only dispatcher.
- **Issue text and the lead agent.** No prompt the lead agent receives (system prompt,
  operator message, cron prompt, event notice) contains issue text. Action results that
  carry issue or artifact text return it marked as quoted data. Operator-only actions,
  locks, and the quoting rule of ADR 0003 bound what injected text could make it do.
- **Answers stay on the issue.** The decisions queue is derived from ticket state and the
  tracker, and answering posts an operator comment on the issue. There is no store of asks
  (ADR 0003).
- **What the lead agent may post (Q5, approved).** It files ideas and relays answers only
  as verbatim quotes of messages the operator typed in the chat, checked in code by the
  action, so it can never approve a spec in words the operator did not type, and it cannot
  paraphrase an answer (ADR 0003).
- **State stays rebuildable.** What the Node app adds is config or trail, never ticket
  state. Settings and cron prompts are config, in `$FACTORY_HOME/config.json`. The lead
  agent's transcript and session id are trail, like the ledger and logs. Deleting
  `state/` still loses nothing that matters.
- **The hub's safety defaults** combine TSF's (loopback bind, Host allowlist, Origin check)
  with the factory's existing bearer token for any non-loopback bind. The token covers every
  `/api` request, actions included. Actions are POST with a JSON body. Artifacts and other
  agent- or issue-derived content render sandboxed, as they are served today.
- **Merging stays on GitHub.** The decisions queue's merge item links to the pull request.
  The app gets no merge button.
- **Repo setup for the cycle.** This first define run in the repo wrote
  `docs/sdlc/config.json` on the `gh-2` branch, with the only check command the repo has
  (`python3 -m unittest discover -s tests -v`, run once: see the evidence). This branch never
  merges, so M1 lands the config. All six state labels and both category labels already
  existed, so none were created. The push guard is installed in the shared git directory,
  and the probe proved it live: it refused the base branch with exit 1.

## Seams

Each child's tests go through the seams the Python tests use today: the CLI (argv in,
stdout and exit code out), the runner's `advance` with a stub agent and a local bare
remote, the local tracker, and the hub over HTTP. M6 and M7 add the action registry
(an action called by name with arguments, as the operator or as an agent) and the browser.
M8 adds the engine interface, which a fake replaces in tests.

## Out of scope

- From TSF: the team (members and rooms), pages, subagents, tool summaries, the image
  harness, theme, navbar and hotkey editing, and a coding layer for the lead agent.
- Running steps on the Agent SDK (ADR 0002).
- A merge button. Merging stays on GitHub.
- Changing the `sdlc-*` skills.
- Proposed follow-ups:
  - **Protect `main` on GitHub.** The API answers `403 Upgrade to GitHub Pro or make this
    repository public to enable this feature.` for this private repository. After upgrading
    or making the repository public, require pull requests and block force pushes under
    Settings → Branches → Add rule for `main` (or
    `gh api -X PUT repos/eunho/software-factory/branches/main/protection ...`). Until then,
    the push guard is the only barrier.
  - **A CI workflow that runs the Node suite on Windows, macOS and Linux.** It needs the
    operator's call on Actions minutes for a private repository.

## Not yet specified

- **Whether the `sdlc-factory` skill retires once the lead agent exists.** First learn how
  the operator uses the lead agent after M8.
- **Acting on other machines from the app**, such as pausing a peer or changing its
  settings. Peers are read-only today. First decide how a peer authenticates writes.

## Assumptions

Each was decided without a human and is logged in `decisions.tsv`.

1. **"Leaves a working factory" means `bin/factory` keeps working after every merge.**
   Python runs it until M5, and the Node part each child adds works on its own through the
   Node entry point. Reason: it is the only reading in which M1 to M4 can each ship before
   the Node version can run the whole cycle.
2. **Parity is proven by porting the Python tests' scenarios into the Node suite,** not by
   running both side by side. Reason: the Python suite cannot run on Windows (evidence).
3. **Plain JavaScript with no build step, and `node:test`.** Reason: TSF's pattern, with
   nothing to compile.
4. **One lead agent; TSF's members and rooms are not taken.** Reason: the ticket names "a
   lead agent in the chat pane" and lists what to take, and the team is not in that list.
5. **Cron prompts and settings live in `$FACTORY_HOME/config.json`,** not in a database.
   Reason: they are config, and the factory keeps no state it cannot rebuild.
6. **Merging stays on GitHub, with no button in the app.** Reason: the factory never
   merges outside the ship phase's path, and a button would widen that.
7. **The CLI keeps every command, flag and exit code.** Reason: the `sdlc-factory` skill and
   the notify setups depend on them.
8. **Step agents keep the CLI path (ADR 0002).** Reason: the family split, Herdr watching,
   and skill loading.

## Open questions

None. The operator answered `approved` on 2026-11-18 (`answers.md`), which accepts every
recommendation. Q1 to Q5 are folded into Decisions above.
