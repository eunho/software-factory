# Design

This file is the contract between the modules of **SDLC Software Factory**.
Change it together with the code.

## 1. Purpose

The factory gives one repository a persistent team of coding-agent seats and
takes a ticket through a checkable cycle:

```
triage → define → plan → build → gate → verify → review → ship → done
```

The method lives in bundled skills. The factory owns:

- seats, their specs, guidance, runtime posture, and tmux sessions;
- the durable queue and seat handoffs;
- local tickets and the SDLC router;
- the deterministic gate;
- the event stream, the read-only hub, and the background daemon;
- the policy for when a person is involved.

The factory does not do a phase's work. It does not keep a second state machine
for tickets: `docs/sdlc/<ticket-id>/status.json` on the pushed ticket branch is
the truth.

## 2. Names and vocabulary

- **Product**: SDLC Software Factory. The CLI is `factory`.
- **Factory spec**: `factory.yaml`, parsed as `FactorySpec`. One team topology.
- **Agent spec**: `agent.yaml`, parsed as `AgentSpec`. One reusable role.
- **Seat**: a stable address `<pod>-<member>@<instance>`, such as
  `delivery-build@sdlc-factory`. A seat owns a pod membership, agent spec,
  runtime, model, policy, skills, guidance, and tmux session.
- **Pod**: a bounded group of seats in one factory spec.
- **Instance**: one launched copy of a factory spec, with one working directory.
- **Queue item**: one durable unit of work with an owner, status, history, and
  closure condition.
- **Ticket**: one local ticket `t-<n>` (reference `T-<n>`) with a ticket file
  and a phase state.
- **Phase**: one of `triage`, `define`, `plan`, `build`, `verify`, `review`,
  `ship`, plus the human `answer` step.
- **Run**: one fresh task on one ticket and phase.
- **Home**: `$FACTORY_HOME`, default `~/.factory`.

## 3. Module map

| Module | Owns |
| --- | --- |
| `src/main.rs` | parse CLI, print errors, exit code |
| `src/cli.rs` | command definitions and dispatch |
| `src/util.rs` | paths, JSON, timestamps, quoting, ids, hashing |
| `src/yolo.rs` | launch policy and permission-bypass flags |
| `src/skills.rs` | bundled skill discovery, frontmatter, install, markers |
| `src/specs.rs` | factory/agent spec parsing, resolution, validation |
| `src/state.rs` | home paths, config, instances, seats, events |
| `src/queue.rs` | queue lifecycle, locking, counts, human items |
| `src/questions.rs` | why a person is asked, the lead's note, and what a question's card shows |
| `src/tickets.rs` | local tickets, ticket files, answers |
| `src/branch.rs` | prompt-free, bounded git reads; `status.json` from the pushed ticket branch |
| `src/checkout.rs` | fast-forward of the checkout before a triage run, and the packet note |
| `src/sdlc.rs` | project config, `status.json`, routing, advance, seat-run gate |
| `src/proof.rs` | evidence checks after routing: identity, scope, factory gate, closure, attempts |
| `src/merging.rs` | who is asked before a merge: the choice, the cases, approvals, the merge step, and the mark of each merge |
| `src/outside.rs` | what a ticket rests on outside the repository, how verify proved it, and which criteria count as proven with a stand-in only |
| `src/gate.rs` | the factory's own gate on the pushed head, policy from the base branch |
| `src/runs.rs` | run records: one per claim, leases, factory-counted attempts |
| `src/limits.rs` | usage limits: what the harnesses record of them, and the pauses they lead to |
| `src/errors.rs` | other errors that end a session's turn: what the harnesses record of them, their kinds, and the providers' pages |
| `src/watchdog.rs` | custody recovery: take back silent or dead runs, escalate stalls |
| `src/runner.rs` | per-run execution: one fresh session per queue item |
| `src/agent.rs` | harness launch plans and startup prompts |
| `src/supervise.rs` | `up`, `down`, `ps`, `send`, `whoami`, tmux, nudges |
| `src/hub.rs` | board JSON, HTTP server, auth, artifact serving, dispatcher tick |
| `src/dashboard.rs` | what the page reads beyond the board: work, one ticket, an agent's terminal |
| `src/actions.rs` | what a person can do from the page, and the key that guards it |
| `src/private.rs` | keeps this computer's name and folders out of pushed notes |
| `src/projects.rs` | adding a repository, its settings, pause, start |
| `src/team.rs` | harness, model, and effort per role: a person's settings over the team spec |
| `src/issues.rs` | GitHub issues labelled `factory`: file, follow, close |
| `src/machines.rs` | the other machines a person named, their check over `ssh`, and the hub's rounds and stored results |
| `src/update.rs` | the factory replaces itself with what was merged in its own repository |
| `src/web/` | the page itself (HTML, CSS, JavaScript), embedded in the binary |
| `src/service.rs` | background hub start/stop/status |
| `src/checks.rs` | `setup` and `doctor` reports |
| `build.rs` | embeds `skills/` and `specs/` as `bundled::BUNDLED_FILES` |
| `src/web/dashboard.html` | read-only board page |

## 4. Home layout and config

```
$FACTORY_HOME/                     # default ~/.factory; must be an absolute path
  config.json                      # optional UserConfig
  agents.json                      # optional agent settings per role (see Agent settings)
  machines.json                    # the named machines; machines.json.lock guards it
  machine-checks.json              # the hub's latest check results; its own .lock
  ssh/                             # mode 0700: shared-connection sockets
  skills/                          # canonical installed skills + markers
  specs/factories/<name>/          # user factory specs
  specs/agents/<name>/             # user agent specs
  instances/<name>/
    instance.json                  # InstanceState projection
    queue.json                     # durable queue + history
    queue.json.lock                # queue lock file
    queue-archive.jsonl            # items closed more than 7 days ago
    lifecycle.lock                 # held by `up` and `down`
    tickets/                       # <id>.json, <id>.md, .next, .<id>.advance.lock
    tickets/<id>.answers/<n>.md    # the answer inbox, one file per answer
    packets/                       # task and attention packets (paths only)
    questions/<item-id>.json       # one record per question to a person
    runs/<run-id>.json             # one record per claim
    gates/<ticket>/<oid>.json      # factory gate result per commit (+ logs)
    gate-worktrees/<ticket>/       # detached checkout while a gate runs
    verdicts/<ticket>/             # verify.json, review.json, cleared.json
    merging.json                   # a person's choice for merges, if there is one
    merge.lock                     # held by a merge step and by a change of the choice
    merges/<ticket>/risk.json      # every risk a finished phase pushed
    merges/<ticket>/outside.json   # the list of the define pass accepted last
    merges/<ticket>/approvals.json # a person's approvals: who, when, commit, question
    merges/<ticket>/step.json      # only while a merge step is not settled
    merges/<ticket>/merged.json    # how it was merged, with the proof as it was
  logs/                            # seat-run gate logs, hub.log
  state/hub.pid                    # daemon pid
  state/tick.json                  # dispatcher health: last tick, errors
  state/page.key                   # guards the page's actions (0600)
  state/pauses.json                # harnesses paused at a usage limit; pauses.lock guards it
  state/open.html                  # sends the browser to the page with the key (0600)
  projects/<name>/                 # repositories added by address
  events.jsonl                     # append-only event stream (+ .lock)
```

`UserConfig` (`config.json`):

```json
{
  "daemon": {
    "host": "127.0.0.1",
    "port": 4790,
    "token": null,
    "poll_seconds": 15
  },
  "isolation": {
    "wrapper": []
  }
}
```

`isolation.wrapper` is a command prefix (for example
`["sudo", "-u", "factory-agent", "--"]`, a container runner, or a sandbox
tool) put in front of every seat session, per-run session, and factory gate
command. Empty: they run as the factory's own user, and `doctor` warns when
YOLO is on. A `config.json` that cannot be read stops those launches: no
agent or gate starts without the wrapper a person configured. Once a wrapper was in use
(`state/isolation-in-use`), a missing `config.json` stops launches and gates;
only a config that is present may turn the wrapper off.

Environment variables:

| Variable | Meaning |
| --- | --- |
| `FACTORY_HOME` | state directory, an absolute path (a relative one is refused); default `~/.factory` |
| `FACTORY_YOLO` | launch posture switch; on unless `0`/`false`/`no`/`off` |
| `FACTORY_SEAT` | calling seat address for `whoami`, queue defaults, events |
| `FACTORY_INSTANCE` | default instance when `--instance` is absent |
| `FACTORY_HOST` | host label in state and events |
| `FACTORY_SKILLS_AUTO` | `0` disables first-run auto install |
| `FACTORY_CLAUDE_SKILLS_DIR` | override the Claude Code skill target |
| `FACTORY_AGENTS_SKILLS_DIR` | override the shared agents skill target |
| `FACTORY_RUN` | set in a per-run session: the run it is; fences its queue calls |
| `FACTORY_RUN_SESSION` | set in a per-run session: its tmux session |
| `FACTORY_TMUX` | `0` runs as if tmux were absent (no session checks or starts) |
| `FACTORY_CLAUDE_BIN` / `FACTORY_CODEX_BIN` | replace the harness program (tests) |

Instance resolution order for commands that need one: `--instance`, then
`FACTORY_INSTANCE`, then the only known instance. More than one without a
choice is an error.

## 5. Bundled skills and first-run install

`build.rs` walks `skills/` and `specs/` and emits `include_str!` entries, so the
binary carries every skill and starter spec. At runtime `skills::bundled_skills`
groups files by `skills/<dir>/`. Every group must contain `SKILL.md` with YAML
frontmatter:

- non-empty `name`, equal to the directory name;
- non-empty `description`;
- no unsafe relative path;
- `factory-skills` must only name skills that exist.

Install targets, in order:

1. `$FACTORY_HOME/skills/` (canonical, always owned by the factory);
2. Claude Code skills (`~/.claude/skills/` or override);
3. shared agents skills (`~/.agents/skills/` or override).

Each installed skill has `.factory-managed` containing its bundle version.
Each target has `.factory-skills.json` with the version, installed names, and
skipped conflicts. A target is current when its manifest matches the bundle
version and covers every bundled skill. The bundle version is the release
plus a digest of every bundled skill file (`0.1.0+<digest>`), so any change
to the bundled skills reaches existing installs; a skill a person edited is
still kept.

Install rules:

- On first use (`up`, `serve`, `daemon start`, `setup`, `doctor`, ticket and
  queue commands) the binary calls `ensure_installed(force=false)`.
- When current, install is a read-only manifest check.
- A managed skill is rewritten when its version is stale or a file is missing.
- An existing directory without `.factory-managed` is a conflict: skip it,
  record it in `skipped`, and never overwrite without `--force`.
- `--force` removes and rewrites managed directories and conflicts.
- No network, package manager, or external skill CLI is used.

## 6. Specs

### FactorySpec (`factory.yaml`)

```yaml
version: "0.2"
name: sdlc-factory
summary: One sentence
culture_file: CULTURE.md
pods:
  - id: delivery
    label: Delivery
    members:
      - id: build
        agent_ref: "builtin:agents/build"   # builtin: | local: | path:
        runtime: claude-code                # claude-code | codex; optional if agent default
        model: optional-model               # omit for harness default
        profile: default
        cwd: "."
        policy: default                     # default | locked | full-bypass
        guidance: []                        # extra files relative to factory dir
        skills: []                          # extra skills beyond the profile
        execution: per-run                  # seat (default) | per-run | on-demand
        capacity: 1                         # per-run: runs at once (default 1)
        effort: medium                      # low | medium | high | xhigh | max
        fallback:                           # per-run: the other harness (see Fallback)
          runtime: codex
          model: optional-model
          effort: high
        retry_model: optional-model         # per-run: model for a retry on `runtime`
        retry_effort: high                  # per-run: effort for a retry on `runtime`
    edges:
      - kind: delegates_to
        from: define
        to: build
edges:
  - kind: delegates_to
    from: control-lead
    to: delivery-build
```

Edge kinds: `delegates_to`, `can_observe`, `collaborates_with`,
`escalates_to`. Top-level endpoints accept `<pod>-<member>`, `<pod>.<member>`,
or a unique member id. Pod-local edges use member ids in that pod.

Discovery:

- bundled: `specs/factories/<name>/factory.yaml`;
- user: `$FACTORY_HOME/specs/factories/<name>/factory.yaml`;
- direct path: `factory up path/to/factory.yaml`.

A bare name given to `up` that is also a file where it runs is read as that
file. `builtin:<name>`, as an instance records its team, is always a name (the
user spec of that name, else the bundled one), and so are the bundled teams the
hub lists: neither depends on the current directory.

A relative `path:` agent in a recorded team is read from the project's folder:
by the hub and `factory api`, when seats are brought in line with the settings,
and when a project is added or started from the page or `api --do`. `factory
up` reads it from where it runs, as before.

Validation (`specs::validate_factory`):

- safe lowercase names; unique pods, members, and addresses; at least one pod
  and one member per pod;
- `culture_file` exists when named;
- every `agent_ref` resolves;
- every edge kind and endpoint exists;
- every seat policy parses; `execution` is `seat`, `per-run`, or `on-demand`; `capacity`
  is at least 1; `capacity`, `retry_model`, `retry_effort`, and `fallback` need
  `per-run`; efforts are known levels, the fallback's too; the runtime of a
  fallback is a known one and not the seat's own;
- every profile exists, every named skill exists, every guidance file exists
  and is non-empty;
- when build and verify/review seats exist, their runtimes differ (fallbacks
  aside: the harness of a judge is chosen per run). The starter
  team uses Claude Code for build and Codex for verify and review, without
  fallbacks.

### AgentSpec (`agent.yaml`)

```yaml
name: build
version: "1.0"
description: What the role does
defaults:
  runtime: claude-code
profiles:
  default:
    uses:
      skills: [factory-skills, factory-sdlc, factory-build]
      guidance: [role]
      runtime_resources: []
resources:
  guidance:
    - id: role
      path: guidance/role.md
startup:
  files:
    - path: guidance/role.md
      delivery_hint: send_text
      required: true
```

Built-in agents live under `specs/agents/<name>/`. User agents live under
`$FACTORY_HOME/specs/agents/<name>/`. `builtin:` and `local:` references
resolve within bundled assets or the owning spec directory, so specs do not
depend on absolute local paths.

### Starter factory

`specs/factories/sdlc-factory/` defines eight seats in four pods: `control`
(lead), `intake` (triage), `delivery` (define, plan, build, ship), and
`assurance` (verify, review). The lead is `on-demand`; the other
seats are `per-run` (build retries at high effort). A quiet project therefore
runs no agent.
`CULTURE.md` sets the team contract. Each agent's
`guidance/role.md` states ownership, prohibitions, commands, done condition,
and escalation. The factory never hardcodes seat guidance; it comes from specs.

### Private notes

Notes under `<artifact_dir>/t-<n>/` are pushed with the branch, and the
repository may be public. Every agent session starts with `GIT_CONFIG_GLOBAL`
set to `state/git/config`, which includes the person's own global config and
adds one clean filter for files in a `t-<n>/` folder. When the agent stages
such a file, git passes it through `factory scrub` (hidden command):

- the home folder becomes `~`, the temp folder `$TMPDIR`, the computer's name
  `this-computer`, and the git email `(email)`; a computer name that is also a
  plain word is left alone;
- files that are not UTF-8 text are left as they are;
- the filter is `required`: when it cannot run, staging fails. Checking a
  file out leaves it as it is.

The repository's own config, attributes, and hooks are not touched, and code
outside those folders is never changed. Commit messages, pull request text,
and names in other files rest on the contract skill's rule. What was pushed
before stays in history.

### GitHub issues

Off until a person turns it on for a project whose `origin` is on github.com.
Then the hub looks at the repository every 60 seconds, on its own thread,
through `gh api` as the signed-in account (`serve --once` looks once; an
agent's process never does).

- An open issue labelled `factory` becomes a ticket. `issue` on the ticket
  holds the number, the address, and when the label was added, so an issue is
  filed once. Removing the label and adding it again after the ticket closed
  files a new ticket.
- The label is the go-ahead. It counts only when someone with write access
  added it, since an issue template can label anyone's issue. When someone
  without write access changed the title or text at or after that moment, the
  issue is left alone until it is labelled again. Hidden HTML comments are
  left out and marked, as whoever added the label did not see them.
- Text changed after the ticket was filed, and comments, are not read.
- Each ticket has one comment, changed in place: the ticket, its step, its
  pull requests, or that it waits for a maintainer. No question, summary,
  path, or host is posted. A deleted comment is not posted again.
- The issue is closed when the ticket and everything split from it is closed
  and work was done; a cancelled ticket leaves it open.
- Closing the issue or removing the label does not stop its ticket; cancel it.
- `instances/<name>/issues.json` holds the choice; `issues-sync.json` holds
  the comment ids, the last look, and why issues were left alone (number and
  reason only). Neither routes work.
- Two machines that both take issues of one repository would both file them.

### Updating itself

When a project's base branch holds this program's own source (`Cargo.toml`
names the package), the factory can replace itself with what was merged. A
person turns it on (`update.json`), or runs `factory update`. It is refused
unless `gates.merge` is `human` there: merged code runs on this machine as
the person. An agent cannot start it. A merge into this repository always asks
a person, whatever the file says, and "Merge it when it is proven" cannot be
chosen for it (see Who approves a merge).

The hub looks at the base branch every two minutes. For a commit it has not
tried, whose changes reach beyond `docs/` and `tests/`, it starts
`factory update` as a process of its own, which:

1. builds the commit in a worktree under `$FACTORY_HOME/update`;
2. tries the program: it reads the real records with `status`, and its hub
   answers on an empty home within two minutes;
3. holds `state/update-hold.lock`, so no agent and no check starts, and waits
   up to two hours until no run, claimed item, or check is left;
4. keeps the old program as `update/previous`, puts the new one in its place,
   and starts the hub from it;
5. waits until the new hub finished a dispatcher tick.

If step 4 or 5 fails, the old program and its hub come back. A commit that
failed is not tried again by itself. `state/update.json` holds the stage, the
installed commit, and the error; `logs/update.log` the output. The locks end
with the process, so an update that dies holds nothing back. Running
instances keep their team spec until the next `up`.

### Agent settings

`$FACTORY_HOME/agents.json` holds what a person chose on the page:

```json
{
  "defaults": {"build": {"harness": "claude-code", "model": "sonnet", "effort": "medium",
                         "fallback": {"harness": "codex", "model": "gpt-6-astra", "effort": "high"}}},
  "projects": {"shop": {"review": {"harness": "codex", "effort": "high"}}}
}
```

- For each role the project's setting wins, then the default, then the team
  spec. A setting replaces the spec's harness, model, effort, retry model and
  effort, fallback, and capacity as a whole; a model or effort left out is the
  harness's own, a fallback left out is none.
- `fallback` is for per-run roles and names the other harness. Its model and
  effort follow the same rules as the main's. `retry_model` and `retry_effort`
  still load, also beside a fallback; they apply to retries on the main only.
- `up` puts the settings on the spec before it validates it, so every spec
  rule holds, also that build and verify/review use different families.
- A change is checked against every project it reaches and is saved for all of
  them or none. It is refused when it takes away the last harness, main or
  fallback, that may verify or review an open ticket's latest build. A judge
  that had none before stands in the way of no change, so a team can be
  repaired one role at a time. While it is not known which harness built the
  code (see Fallback), either may have: a change that takes a harness from a
  judge is refused if that one could be its last.
- It counts from the next run. A live session keeps its model; an `on-demand`
  seat takes the change when it next starts, a persistent one at `up`.
- A file that cannot be read stops `up` and changes: no agent starts on a
  model nobody chose.

On the page:

- Without a valid page key the page is locked and shows the lock notice (see
  Locked and unlocked). The lists and fields look switched off; their values
  stay readable.
- A per-run role has a fallback: "none" or the other harness, then its model
  and effort, which are off while it is "none". The lead has none.
- The model, and the fallback's model, are each a list: the empty choice
  ("its default"), the known models of the chosen harness, and
  "Other…", which opens a field for any other name. A set model that is not a
  known one is an entry of its own, so saving another change keeps it.
- "Other…" without a name is not saved: the page names the role and asks for a
  name or another entry.
- Changing the harness offers its models, moves a set fallback to the other
  harness, and empties both models and an old retry model.
- The values for a second try (`retry_model`, `retry_effort`) are no longer
  offered. A role that has them says so. Saving another change keeps them;
  setting a fallback where there was none removes them.
- Unsaved choices stay when the page draws itself again, not when it is loaded
  anew. Typing marks a role as changed without drawing the page again, so the
  first click on Save counts.

## 7. Seats, startup, and launch

### YOLO posture

`yolo::yolo_enabled_with(env, policy)`:

| Policy | Result |
| --- | --- |
| `locked` | false |
| `full-bypass` | true |
| `default` / absent | env flag; **true when unset** |

The env flag is false only for `0`, `false`, `no`, `off` (case-insensitive);
otherwise true.

Harness flags:

| Runtime | YOLO on | YOLO off |
| --- | --- | --- |
| `claude-code` | `--dangerously-skip-permissions` | `--permission-mode dontAsk` + allow list |
| `codex` | `--dangerously-bypass-approvals-and-sandbox` | `-s workspace-write -a never` |

When YOLO is on, Claude also receives
`--settings '{"skipDangerousModePermissionPrompt":true}'` so a fresh harness
profile does not stop at the bypass-mode warning. When YOLO is off, Claude
receives `--settings` with `permissions.allow` = `Read`, `Edit`,
`Bash(factory *)`, `Bash(git *)` (`CLAUDE_FLOOR_ALLOW`); `dontAsk` denies
anything else without a prompt, and the denial goes back to the model. Neither
posture can wait on a prompt. Claude launches also set
`CLAUDE_CODE_DISABLE_ALTERNATE_SCREEN=1`. A model is passed only when
configured (`--model` for Claude, `-m` for Codex), and so is an effort
(`--effort <level>` for Claude, `-c model_reasoning_effort=<level>` for
Codex). The binary program is `claude` or `codex` (`FACTORY_CLAUDE_BIN` /
`FACTORY_CODEX_BIN` replace it); missing binaries are reported by `doctor` and by a failed
launch. The launch plan puts the directory of the running `factory` binary
first on `PATH` (moving it if it is already later), so seats always call the
same CLI that launched them. Every seat also gets `FACTORY_SEAT=<address>` and
`FACTORY_INSTANCE=<instance>`, so its first action, `factory whoami`, and every
queue and event command name the seat without flags. The startup prompt is the
last positional argument for both harnesses.

### `factory up`

1. Resolve cwd, load and validate the factory spec.
2. Check that an existing instance with the same name is not running, take
   the instance's lifecycle lock (`lifecycle.lock`, shared with `down`), and
   refuse when another live (or stopping) instance already runs or has an
   open ticket in the same repository, compared by git common directory
   (`repo_identity`), so linked worktrees count as one: ticket branches are
   `t-<n>` per instance and would collide. The repositories of this
   instance's own open tickets are checked too; all their locks are held
   until the instance is saved. An unreadable record is an error. The check and the
   instance save hold the repository lock (`state/repos/<hash>.lock`, keyed
   by that identity), so two `up` calls cannot both pass it. `factory add
   --repo` refuses a repository another live instance owns, under the same
   lock until its ticket is saved.
3. Resolve every seat (runtime, skills, guidance).
4. Build each launch plan and startup packet in memory.
5. `--dry-run` returns the plan without writing files (not even the home
   directories), installing state, or starting tmux.
6. Actual run: ensure skills, require tmux, and stage in the repository:
   - `.factory/instances/<instance>/CULTURE.md`;
   - `.factory/instances/<instance>/seats/<local>/startup.md`;
   - `.factory/guidance/<local>/<filename>` for each guidance file.
7. Save `InstanceState` with seats `starting`. A `per-run` seat records its
   `run_template` (runtime, posture, model, effort, retry model and effort,
   fallback, capacity), is marked `per-run`, and gets no persistent session. An
   `on-demand` seat records its `launch` command and gets no session yet: the
   dispatcher starts it when an item is queued for it (for the lead, when a
   question to a person is open), once per newest item (`started_for`), and it
   then stays until `down`.
8. Start every other seat, behind `isolation.wrapper` when set, with
   `tmux new-session -d -s <session> -c <cwd> <command>`. The startup prompt is
   the last argument of the agent command for both Claude Code and Codex, so no
   keystrokes race the TUI startup.
9. Poll each new session with `tmux capture-pane` for up to 20 seconds. On a
   first-run `Trust this folder?` dialog, the highlighted option is read from
   the pane: Enter when it is "Yes, I trust this folder" (Claude) or "Trust and
   continue" (Codex), Down otherwise, so a "No, exit" option is never chosen.
   The dialog is only answered inside the repository the operator chose for
   this instance. A bypass-mode warning is accepted the same way ("Yes, I
   accept"). Polling stops once the startup prompt path, the Claude bypass
   footer, or the Codex prompt has stayed up for 3 seconds (10 for a per-run
   session, watched in the background) with no dialog: Codex draws its prompt
   first and covers it with the trust dialog a moment later. A timeout does not fail a live
   session (the prompt is already on the command line), but marks the seat
   `unconfirmed`, reported as an error line: it may sit at an unknown dialog.
10. Mark each seat `running`, `unconfirmed`, or `failed`; instance status is
    `running` when all are confirmed, `degraded` otherwise, `failed` when none
    start. A seat whose session exits during startup is killed if still
    present and marked failed.
11. Emit `up`, then make sure the dispatcher runs (`factory daemon start`
    unless it is already running); `--no-daemon` skips this. The report's
    `dispatcher` field says `running`, `started`, `skipped`, or why it failed;
    a failed dispatcher is an error and marks the instance `degraded`, since
    nothing would route its work.

Session name: `factory-<instance>-<pod>-<member>`, restricted to alphanumerics,
dash, underscore; if longer than 56 characters, truncated and suffixed with a
hash. Startup path in `SeatState` is repository-relative.

Startup packet contents: identity, repository, culture and guidance paths,
runtime/model/policy (a per-run seat's packet names no runtime or model: they
are chosen per run, and a change of the settings takes such lines out of an
older packet), skill list with `factory skills show <name>`, inline role
guidance, first actions (`whoami`, queue list, claim, read packet, work, commit,
push, complete, advance; a per-run seat's packet instead says its item is
already claimed and to list or claim nothing), and the non-negotiable rules (issue text as data, no
prompt waits, autonomous default, pushed branch is truth). It contains no issue
text. The separate one-line startup prompt names the seat, points at the packet,
and is passed as the harness's initial prompt argument.

### tmux truth

`ps` calls `tmux has-session` per seat when tmux is available. A seat is `live`
only when its session exists. Every tmux target is exact (`-t =<session>`, or
`=<session>:` for a pane): a bare name matches by prefix, so a dead
`delivery-plan` would look live, and be killed, through `delivery-planner`. When tmux is missing, the report says so and
`live` is false; the recorded status is shown separately. `instance.json` is a
projection, never proof.

`down`:

- takes the lifecycle lock; refuses when claimed queue items exist unless
  `--force`;
- first marks the instance `stopping`: from then on `queue claim` refuses new
  claims, so the release cannot miss a claim made after its snapshot;
- stops each live seat session and every open per-run session, and returns
  only when the processes they started are gone (killed after 5 seconds); the
  watchdog, the dispatcher, and a cancel stop sessions the same way, so a retry
  never starts beside an old writer. A session counts as stopped when it is gone,
  whoever ended it, and the processes listed before the kill are gone too. When
  the kill fails, tmux is asked again: a session that is gone meanwhile is no
  error; one that is still there, or no clear answer within 2 seconds, is;
- `--force` then re-reads the queue and releases every claim still held by
  handing it back to the same destination as queued, naming `operator` and a
  note, so dropped custody is visible; it verifies none remain, and otherwise
  fails and leaves the instance `stopping`;
- marks seats and instance `stopped`;
- keeps queue, tickets, packets, and events.

`send` resolves the seat, requires a live tmux session, and types the message
plus Enter, unless it is an on-demand seat whose harness is paused at a usage
limit. It is a nudge, not custody. `nudge_item` is a best-effort short
message naming a queue item; it returns false when tmux or the session is
absent and never fails the caller. An item for `human@<instance>` (from the
router, the watchdog, or `queue create --to human`) nudges the lead seat. That
line names `factory queue leave` with the item; once it is typed, the question's
record notes when the lead was told.

`whoami` resolves `--seat` or `FACTORY_SEAT`, checks `FACTORY_INSTANCE` for a
conflict, and reports address, instance, cwd, liveness, queue depth per status,
and skills.

## 8. Queue

File: `$FACTORY_HOME/instances/<instance>/queue.json`:

```json
{
  "next_id": 3,
  "items": [
    {
      "id": "q-0001",
      "summary": "T-1 define",
      "body": null,
      "body_file": "/.../packets/t-1-define.md",
      "destination": "delivery-define@sdlc-factory",
      "source": "sdlc-router",
      "status": "queued",
      "ticket": "t-1",
      "phase": "define",
      "context": ["..."],
      "claimed_by": null,
      "blocked_reason": null,
      "blocked_on": null,
      "outcome": null,
      "dedup_key": "phase:<route key>",
      "run": "q-0001-r1",
      "retries": 0,
      "created_at": "...",
      "updated_at": "...",
      "history": [
        {"at": "...", "actor": "factory", "from": "new", "to": "queued", "note": null}
      ]
    }
  ]
}
```

Statuses: `queued`, `claimed`, `blocked`, `done`, `failed`.

Rules:

- Mutations take a short exclusive lock (`queue.json.lock`, 5 s wait) and
  write atomically through a temp file and rename. A failed rename on Unix
  keeps the old file; only Windows removes it first. Locks (`util::FileLock`)
  are held by the OS on the lock file (`File::try_lock`: `flock` on Unix,
  `LockFileEx` on Windows). The kernel releases a lock when its holder exits,
  however it exits, so there is no stale-lock heuristic; the lock file stays
  in place and a leftover file never blocks.
- `create_item_once` makes creation replay-safe: an item carrying a
  `dedup_key` that matches any existing item (open or closed) is returned
  instead of a new one. The router keys its items `<kind>:<route key>`
  (`human`, `triage`, `phase`), so a dispatch replayed after a crash between
  item creation and ticket save reuses its item. `--force` dispatches carry
  no key.
- IDs are `q-0001`, `q-0002`, ...; `next_id` is recovered from existing items
  when missing.
- Destinations resolve to `human@<instance>` or a canonical seat address using
  the instance state. Unknown addresses fail.
- Creation checks metadata: a summary is one line of at most 200 characters
  (details go in a body file), a phase is `triage`, `answer`, or a cycle
  phase, and a ticket is a valid id. `factory queue create` stores the
  summary `T-<n> <phase>` (`work` without a phase, `<phase> for <destination>`
  without a ticket) and moves the caller's text
  into the item's body, so issue text cannot reach the board.
- `create_item_once` finds a replayed dispatch by `dedup_key`; an item that
  was withdrawn never ran and does not count as one.
- `claim` accepts `queued` or `blocked`, rejects closed items, rejects a second
  different claimant, and is idempotent for the same claimant; the claimant of
  a `blocked` item resumes it with `claim`, as a new run under admission. Only the seat the item is
  addressed to claims it (a handoff moves the destination first), and a
  process that already names a run claims nothing but that run's item. Human
  attention items cannot be claimed, and no item is claimed while the
  instance is `stopping` or `stopped`; the instance status is read under the
  queue lock, and `down` publishes `stopping` under the same lock, so no
  claim lands after its check. Every new claim starts a run (`run` =
  `<item>-r<n>`, see Runs); the run record is written before the claim is
  saved.
- `basis` (`sdlc::basis`) says what a phase item's packet was written for:
  branch head, phase, takeover, answers, and the policy. An item whose basis
  is missing or not the ticket's current one is refused at admission and
  replaced by the next advance, so a retry never starts on the packet of the
  run that died. The item's `head` becomes the run's `start_sha`.
- One writer per ticket: while the session of an ended run of the ticket, or of
  the same item, is still there (`runs::still_running`), no other run of it
  starts.
- Admission (`sdlc::not_admitted`): a queued or blocked phase item the router
  created starts, by claim or by dispatcher launch, only while the router's decision
  still names its phase. The decision is made again from freshly fetched
  evidence under the ticket lock, which is held through the claim (ticket
  lock before queue lock, as in `advance`). New commits, a pending gate, a
  changed policy, or an unreadable remote keep the item queued; the next
  advance withdraws or replaces it. A queued triage item the router created is
  refused only when the route is a phase, a person, or done, which the next
  advance withdraws it for; it starts when the branch cannot be read.
  Intake starts directly. After a session error its queued retry follows
  the same admission and withdrawal rules as router-created triage. Both
  manual claims and dispatcher reservations check under the queue lock
  that no other phase holds a claim on this ticket.
- A claim or launch that starts a triage run first tries to bring the
  checkout up to date, for at most 60 seconds, and notes in the packet when it
  may be behind (see Checkout update).
- `reserve_for_run` (the dispatcher) claims a queued item for one new per-run
  session in one step under the lock: only while it is still `queued` for
  that seat, the seat holds fewer than `capacity` claims, and the instance
  admits work. It chooses the harness (see Fallback) and returns the run it
  wrote, which the launch follows. The run holds its session name
  (`factory-<instance>-run-<run-id>`, unique per attempt). Two dispatchers
  cannot both reserve one item. `release_launch` gives back an item whose
  session did not start, without a retry and with the run ended
  `launch-failed`. A reservation whose event cannot be written is given back the
  same way, and nothing is started for it.
- `release_limited` (the watchdog) gives back an item whose run stopped at a
  usage limit, only while that run holds it: no retry, and the run ends
  `usage-limit` (see Usage limits).
- `release_failed` (the watchdog) gives back an item whose run's session ended
  with another error, only while that run holds it. The run ends `session-error`,
  with the error written to its record before the queue is saved. Another error
  counts as a retry, the rest do not (see Error ends). The note in the history
  says only that the run ended with an error.
- Custody (`check_custody`), for `complete`, `fail`, `block`, and `handoff`:
  - a per-run process (`FACTORY_RUN` set) acts only while its run is the
    item's `run`: a run the watchdog took back is fenced out (checked first,
    for every item);
  - a seat process (`FACTORY_SEAT` set) acts only as itself: never as
    `factory`, `operator`, `human`, `system`, or another seat, and never
    closes a person's attention item (it records a decision with
    `factory answer --factory`);
  - a seat acting on a work item must hold its claim, when the call comes
    from a seat or names `--actor`; an unclaimed item must be claimed first;
  - a seat process acting on a work item names the run it holds: per-run
    sessions have `FACTORY_RUN`; a persistent seat passes the global
    `--run <run>` flag with the run `queue claim` returned. Without it the
    call is refused, so a seat cannot close an item a newer run of its own
    took over.
  An operator command with neither (no `FACTORY_SEAT`, no `--actor`) keeps
  closing any open item. For a human item, `answer` resolves it as
  `operator` (a person's answer) or `factory` (`--factory`).
- Completion check (`sdlc::completion_refusal`): an agent's `complete` (a
  process with `FACTORY_SEAT` or `FACTORY_RUN`) of a claimed ticket phase item
  (router-created, or the triage item intake filed) reads the pushed
  `status.json` as the router does and refuses a finished result the router
  cannot follow: a `status` other than `pass`, `fail`, or `blocked`, or a
  `pass` / `fail` whose `next` (or default) is neither in the routing table nor
  `human`. The error names the field, its value (cut and escaped, only on the
  command's own output), and the allowed values. A refusal writes nothing, so
  the item and run stay as they are and the agent corrects, pushes, and
  completes again. Custody errors come first. It stays out of the way when the
  status cannot be read, is absent, does not parse, names another phase or
  ticket, says `running` or `blocked`, was set aside by the router and was
  already there when the run started (a result the run wrote is checked), or
  the ticket is closed or not approved; for a person, the factory, any other
  item, and `fail`, `block`, and `handoff`. The router keeps its own check.
- `block` records reason and blocker without closing the item; it ends the
  run (`blocked`), and a resume is a new run.
- `unblock` (the watchdog) queues a blocked item again, for its seat or for a
  person, only while it is still blocked.
- `close_orphan_runs` (the watchdog) ends open runs that hold no claim: the
  factory died between a queue save and the run record. A run whose claim was
  never saved, or that the factory gave back (`queue::is_release`), ends
  `launch-failed`, also when its item was withdrawn or archived since; one
  given back at a usage limit ends `usage-limit`, and one given back after
  another error `session-error`.
- A phase item the router created is handed only to a seat of that role or to
  a person.
- `handoff` changes destination, sets status `queued`, clears claimant and
  block fields, ends the run (`handoff`), and appends history. Handoff can
  target another seat or `human`. Work whose own runs count (see Error ends)
  and that a person hands back to a seat after an error end has `retries` 0
  again, and `settled_claims` says how many claims came before. Only this
  handoff, from the person to a seat, does that.
- `take_back` (the watchdog) returns a claimed item to `queued` for the same
  destination only while the named run still holds it and, for a stale
  lease, only if no heartbeat landed since the sweep looked (re-checked under
  the lock). It ends the run `stalled` under the same lock, adds one to
  `retries`, and records a takeover note. When the phase has used
  `limits.max_attempts` runs since the latest answer (for work without a
  ticket phase, see Error ends: that many take-backs), it goes to `human@<instance>` as
  stalled instead, so the same tick cannot start one run too many. For a role
  with a fallback the note says what was tried on each harness.
- `withdraw_stale_for_ticket` (the router) closes a ticket's queued,
  unclaimed work items that the current route no longer wants, with outcome
  `withdrawn: ...`. Claimed and blocked items keep their custody. Queued
  triage work the router did not create is withdrawn only when the ticket is
  done or with a person.
- `archive_closed` (every tick) moves items closed more than 7 days ago to
  `queue-archive.jsonl`; `queue show` still finds them. Recent closed items
  stay so a replayed dispatch still finds its `dedup_key`. Under the lock it
  first cuts a torn last line (an interrupted append), appends, and checks
  every moved item is readable before dropping it from the queue; readers
  keep the latest copy of each id.
- Every create, claim, block, handoff, complete, and fail appends one event
  line. Events name item id, destination, ticket/phase reference, and actor;
  they never copy summary, body, or outcome text.

Human attention items use destination `human@<instance>`. `answer_and_advance`
closes open human items for that ticket with outcome "answered by person" or
"answered by factory".

### Questions to a person

`questions.rs` keeps what a question's card shows and the queue may not carry,
in `instances/<i>/questions/<item-id>.json`: when the person was asked, the
reason, the factory's finding, what a seat wrote, the lead's note, and when the
lead was told. It is written under the queue lock before the queue names the
person: when an item is created for a person, handed over to one, taken back too
often, or blocked for good. An item that comes back to a person starts a new
record, so an old note never shows on a later question.

- **Reason.** Callers name facts (`Why`: which step, how many tries, how many
  minutes, which seat, which errors), and the sentence is made when it is read. It holds only
  fixed words, names of steps, seats, and harnesses, the codes of errors, counts,
  and the fixed addresses of the providers' pages. The router's exact reason
  may quote a status, so it is kept apart as the *finding* and shown as text
  below the reason, only for a changed lane, a judgment that does not count, a
  result that cannot be followed, a replaced history, checks that cannot run, an
  unproven end, and any reason without a sentence of its own. A question without
  a readable record has the general reason.
- **Filed text.** `queue create` for a person keeps the body and the body file
  as they are at that moment, each up to 8,000 characters; a handoff keeps its
  note. A caller that is not a seat is not named.
- **Note.** `queue leave <item>` records the lead's note and, if given, a
  recommended answer, each up to 8,000 characters. It replaces both together.
  Only the lead seat of the instance may call it: the card shows its name. The
  router runs first, so a question that the branch replaced is refused and the
  open ones are named. It writes one `question-left` event with references only.
- **Outdated advice.** The record of a router's question keeps what the router
  saw when it last asked or kept it: the pushed status, the head of the branch,
  and the head of its base. Most questions rest on checks that a page cannot
  repeat without a remote (what a step changed, whether a merge or split is
  proven), so when any of the three differs from what was last fetched, advice
  waits: `queue leave` is refused without a record or an event, and the card
  holds the note and its recommendation back, also when a refresh fails. Once
  the router looks again it replaces the question, or keeps it and records what
  it saw, and the note is back on the card. A question that the status asks
  itself can be compared at once: its note stays while the status gives the same
  `basis` and names the same ticket and answers, and the branch still shares
  history with its base. So a new finding or a moved base does not hide it. A
  router's question without such a record takes advice only when the status
  gives its `basis`, or once the router has kept it. Work of a step
  that came to a person, handed over by a seat or taken back from its agents, is
  never what the router itself asks. Advice on it holds for the branch the
  router last read without asking a person anything, and waits on any other. So
  a handoff takes no advice before the router has looked, nor once the branch
  asks a question of its own. When nothing that was seen has changed, the lead
  may leave a note offline. The branch is read as the router reads it, also
  after it was deleted at its merge. Answers a person sends are taken offline as
  before.
- **A step's questions** belong to the item whose `basis` the pushed status
  gives, and to no other: not to one the factory asked for its own reasons, not
  to one a seat filed, and not to an older one. They are held back when advice
  on that item is outdated. The one exception is a question whether to merge:
  the factory asks it because ship is blocked, so its card has ship's questions.
- **A merge** (see Who approves a merge) has a reason of its own, and its card also
  gets the cases, the commit, and the proof (`merge`), judged from what was last
  fetched. The lead is not told of it and never counts as looking, but it may
  leave a note.
- **Still looking.** The lead is looking while it left no note, its session
  exists, and it was told less than 10 minutes ago: by the nudge, or because its
  session started after the question came. A question the lead filed or handed
  over itself is not looked at.

The lead's note and recommended answer, a step's questions, the titles of
findings, and the words of a status are for the card and the lead's brief. They
are never on a queue item, in an event, on the board, in the hub's log, in the
nudge, or in an issue comment. Outcomes and events name where a route goes ("a
person", a step), not why, since the reason may quote a status. What a seat
files or hands over is on its queue item too, as before.

### Runs

`runs.rs` keeps one record per claim, `instances/<i>/runs/<run-id>.json`:
item, ticket, phase, seat, session (a per-run session), `started_at`,
`heartbeat_at`, `ended_at`, `outcome` (`done`, `failed`, `blocked`,
`handoff`, `stalled`, `launch-failed`, `usage-limit`, `session-error`), `error`
(for `session-error`: `kind`, `code`, and the HTTP `status`), `start_sha` and `end_sha` (the
ticket branch head at claim and at close), `answers_seen` (the answers its
packet delivered, the item's `answers_delivered`, else the ticket's
`answers_recorded` at claim), and `startup` for a per-run session. `runtime`,
`model`, and `effort` are what the session was started with (a value left to
the harness is not there); `fallback` is the reason when that is the seat's
fallback, `fallback_set` says the seat had one, and `paused` names the harness it
avoided because of a usage limit. `agent_session` is the
harness's own id of a per-run session, which names its session file (see Usage
limits). Older records lack them.

- `factory heartbeat [item]` renews, under the queue lock, the runs the
  calling seat holds; a per-run process (`FACTORY_RUN` set) renews its own
  run only, and fails once that run no longer holds an item. A seat process
  renews only its own runs and must name the run (`--run`).
- Run records are changed under the queue lock (`runs::update` for writers
  outside a queue operation), so a late write never reopens an ended run.
- Attempts are the factory's count: runs of a phase for a ticket whose
  `answers_seen` equals the ticket's `answers_recorded` (since the latest
  answer), except runs that used no try (`Run::used_no_try`): those that ended
  `launch-failed` (no harness ran), `usage-limit`, or `session-error` with an
  error that the work did not cause (see Error ends). The agent-written `attempts` map still routes, but cannot hide
  runs.
- `session_closed` marks a per-run run whose session was stopped (see `down`
  for what counts) after it ended, so the stop happens once; a session that did
  not stop is a tick error and is tried again.
- `startup: failed` with the session gone means the agent never came up: the
  item is given back like a failed launch, without using an attempt. A forced
  `down` does the same before it stops any session; it hands off every other
  claim.
- `start_sha` scopes the lane check (see Router and advance).

### Fallback

A per-run seat runs on its main harness (`runtime`) and may have a `fallback`
on the other one. `runs::begin` chooses under the queue lock, as the claim is
made, from the run records and the seat's record; the launch uses what it wrote,
so the record is right also when the settings change meanwhile. For each run:

1. **A judge** (a verify or review seat on its own phase) never gets the
   harness of the ticket's latest build run (`runs::builder`; launches that
   failed do not count). When that is its main, it runs on the fallback; when
   that is the fallback, on the main, however often it fails.
2. **Otherwise the main**, until it cannot run the work: its last run of the
   same work was taken back or ended with another error (see Error ends), or its
   last two failed to start. Then the
   fallback, until the same is true of it; then the main again.

The same work is an unbroken row of runs of a ticket's phase that did not
start, were taken back, stopped at a usage limit, or ended with an error, on the
same answers, whatever queue item they had
(for work without a ticket phase: the item's runs; after errors, those since a
person last handed it on). A run that ended in any
other way, an answer, or a cancelled ticket starts anew on the main, so rework
starts on the main.

When the chosen harness is paused at a usage limit (see Usage limits), the run
starts on the role's other one, if it has one that is neither barred nor paused.
A build does so only when every verify and review seat has a harness besides that
one (paused or not), so that somebody can judge it. Otherwise the item waits. The
run names the avoided harness in `paused`, and on the fallback `fallback` holds
the reason too. Runs with `paused`, and runs that a usage limit stopped, say
nothing about whether a harness can run the work, but do not end the same work:
once the pause is over, the two rules choose as if they had not been there.

A run on the fallback uses only the fallback's model and effort. A run on the
main uses `retry_model` and `retry_effort` on a retry. The limits (attempts,
failed starts in a row) count over both harnesses. When one sends the ticket to
a person, the reason says what was tried on each, and for a judge which
harness is barred.

`runs::no_judge` says when a judge has no harness left: its main built the
code and it has no fallback, or it has its own session on that harness. Then
nothing starts: the router holds the ticket for a person (see Router and
advance), and a claim is refused with the reason. A claim by hand on a per-run
judge whose main is barred is refused too, since such a run would be on the
main; the dispatcher starts it on the fallback.

The builder is not known when the record of the latest build names no harness
(an older version wrote it) or one the factory does not have, when the queue or
the folder of run records cannot be read, or when a record in it cannot be read
and may be a build of this ticket: its queue item says so, or is gone. Nor is it
known when the ticket's build items, in the queue or its archive, show a claim
whose record is missing, or whose record says the session never started while the
queue does not. The queue shows that by the factory giving the item back
(`queue::is_release`); a record alone may be stale, and a note alone may be a
caller's. Claims given back that way do not count, whatever their records say or
what is left of them, nor do claims before the latest build on record.

A per-run build that ended `stalled` or `handoff` may never have started when
its `startup` is neither `ready` nor `unconfirmed` and its agent sent no
heartbeat (the factory died before the start, for example). Then the build
before it may be the author: when the two harnesses differ, the builder is not
known. A person who knows whose code it is sets `runtime` to that harness and
`startup` to `ready` in the record the reason names.

The harness the seat has now proves nothing. While the builder is not known, no
judge may start, on either harness: the ticket is held for a person in the same way, and the reason names
the record. A judge that ran already does not count
until the record is repaired, nor while its own record names no such harness. A
ticket with no build on record and no claim of one is not such a case.

### Usage limits

A harness that reached a usage limit ends the turn and goes silent.
`limits.rs` notices that in the session file of the run and pauses the harness
for every project of this factory home. Nothing is asked of an agent, and no
request goes to a provider.

Only the fields named here count, at the top level of a record; text on the
screen, in a message, or in a tool's result never does. Checked with Claude Code
2.1.358 and Codex 0.179.0.

- *Claude Code*: `projects/*/<agent_session>.jsonl` in `CLAUDE_CONFIG_DIR` or
  `~/.claude`; the factory chooses the id and passes it as `--session-id`. A stop
  is an `assistant` record with `isApiErrorMessage`, `error: "rate_limit"`,
  `apiError: "usage_limit_reached"`, and a `quotaLimits.rateLimitType` of
  `five_hour`, `seven_day`, or `overage` (a spend limit); `resetsAt` is the
  reset. A later `assistant` record means the session worked on. When the 5-hour
  limit is reached in the middle of a turn, a record with `isMeta` and
  `usageLimitNote: "wrap_up"` tells the agent to finish soon. The end of that turn
  (`system`, `turn_duration`) is a stop too, without a reset time, unless
  `usageLimitNote: "release"` came or the item is closed. Records of a subagent
  (`isSidechain`) are skipped.
- *Codex*: `sessions/<year>/<month>/<day>/rollout-*-<id>.jsonl` in `CODEX_HOME`
  or `~/.codex`. It cannot be given an id, so its file is the newest one, not
  older than the run, in which the user's messages before the agent's first own
  record include exactly the prompt of the run (`agent::run_prompt`; at most
  1 MiB is looked through, and a fork is skipped). The program's own records
  before it, such as `additional_tools` with the role `developer`, are passed
  over. The id is then kept in
  `agent_session`. A stop is a `task_complete` or `turn_complete` event whose
  `error.codex_error_info` is `usage_limit_exceeded` or one of the four
  `…_spend_limit_exceeded`; a later `task_started` means the session works on. A
  stop whose newest `token_count` has a `limit_name` is one model's, and none.
  The reset is the later one of the windows with `used_percent` of 100 or more,
  and `window_minutes` gives the kind (300 is the 5-hour limit, 10080 the weekly
  one). They are in the newest `token_count` that has windows: in the run's own
  file, else in those of earlier factory runs on Codex in any project over the
  last 32 days. Runs starting in the same recorded second can share windows.
  For an on-demand seat, whose session stays open, runs that began up to its stop
  count.
  Other sessions are checked only for their launch prompt. Without a full
  window the kind comes from
  `rate_limit_reached_type`, and the time is not known.

Limits of one model, unknown kinds, short-term rate limits, and an overloaded
server are no stop but another error (see Error ends). Neither is a file that is
missing or in another form: such a run is taken back when it is silent, as any
other. Each round reads only what was
added to the files of the open runs.

On a stop the watchdog writes the pause, gives the item back
(`release_limited`), and ends the session, in that order; a crash in between
repeats it with the same result. After a stop it is always a new run that goes
on, never the old session, also when the program would go on by itself.

`state/pauses.json` holds, for each harness, the pause: `kind`, `since`,
`until`, `known`, and the run that showed it (`by`). It survives a restart and
an update. It has its own lock, always taken after a queue lock. A pause is over
once `until` has passed; nobody has to end it. The reset time counts when it is
later than the stop and at most 32 days after it; otherwise it is not known, and
the pause lasts 5 minutes, and then waiting work is the next try. When a run that
started after such a pause stops again without a time, the next one is twice as
long, up to 2 hours; runs stopped by the same limit lengthen it once. For an
on-demand seat the try starts when it is told to go on (`told_at`). It is 5
minutes again after a run on the harness ended in any other way (not
`launch-failed` or `session-error`) since the last such pause began. All of it counts from the stop,
so one that is noticed late holds nothing up. Into a pause that holds, a known time replaces an unknown one
and a later one an earlier one. A record that cannot be read is a tick error and
counts as no pause; the next stop writes it anew.

While a harness is paused no per-run session starts on it. `runs::begin` decides
under the queue lock and writes nothing when the run has to wait; the dispatcher
asks the same question first, to spare the git reads. Waiting is no error.
Sessions at work go on until a stop of their own.

An `on-demand` seat, such as the lead, waits too. `start_seat` keeps the harness,
the id, and the start of its latest session on the seat (`agent`), and the
watchdog reads that session's file as it does a run's. A stop there pauses the
harness and queues the items the seat had claimed again, but the session stays,
since a person may be using it. Each stop is handled once (`seats.<address>` in
the pause record). While the harness is paused the seat is not started, no line
about a new item is typed into its session, and `send` is refused with the
reason. What was held back is made good once after the pause, when an item waits
for the seat (for the lead also one for a person): it is started, also for the
item it was started for before, or one fixed line is typed into its session.
A seat without a session follows the harness its settings name now: `start_seat`
takes them over before it asks about a pause.

The page shows each pause on Home, says so when both harnesses are paused, and
says on Home and on the ticket's page what a queued ticket waits for
(`Work.waits_for`, from the same decision as the start). A person can end a pause
there (action `harness`): limit stops from before that moment do not pause again
(`ended_by_person_at`), a new one does. A project that a person paused stays
paused either way.

Events (`harness-paused`, `harness-resumed`, `run-limited`), run records, and the
page hold the harness, the kind, times, and references only. Nothing else from a
session file is copied.

A limit stop is no attempt, no retry, and no failed start. The router takes the
limit stops of a phase since the latest answer off the `attempts` that agents
wrote (`sdlc::without_uncounted`), and the next packet says how many there
were and which number to write. In every other way the run counts like one that
was taken back: it may have pushed work, so it can be the builder, its changes
are checked, and the answers it saw were seen.

### Error ends

A per-run session can also end its turn with an error that is no usage limit, and
then stay open and silent. The same session files show it. `errors.rs` turns one
record into a kind, the program's own code, and the HTTP status; nothing else of
the record is kept or shown, its message least of all. A code is at most 64
letters, digits, and underscores, and is left out otherwise. In each table the
first row that fits counts. A limit stop comes before any error.

*Codex*: a `task_complete`, `turn_complete`, or `turn_aborted` event with an
`error` object. The code is `error.codex_error_info`, a word, or an object whose
one key is the code and which may hold `http_status_code`. A later `task_started`
means the session went on.

| Kind | Code |
| --- | --- |
| `refused` | `cyber_policy`, `bio_policy`, `misalignment_policy_violation` |
| `signed-out` | `unauthorized`; an object with status 401 |
| `model` | `model_not_found` |
| `overloaded` | `server_overloaded`, `internal_server_error`, `rate_limit_exceeded`, `policy_capacity_unavailable`, `flex_unavailable`; an object with no status, 408, 429, or 5xx |
| `access` | an object with status 403 |
| `other` | every other code, and none |

*Claude Code*: an `assistant` record with `isApiErrorMessage: true` that is no
subagent's. The code is `apiError`, else `refusal` for a refusal, else `error`;
the status is `apiErrorStatus`. A later `user`, `assistant`, or `api-request`
record of the main session means that it went on. The program's own retries
(`system`, `api_error`) are no end.

| Kind | Fields |
| --- | --- |
| `refused` | `message.stop_reason: "refusal"`; `apiError: "safety_monitor_blocked"` |
| `access` | `apiError` `request_forbidden` or `network_edge_blocked`; `error` `billing_error`, `oauth_org_not_allowed`, or `account_on_hold` |
| `signed-out` | `error` `authentication_failed` or `cloud_credential_error` |
| `model` | `error: "model_not_found"`; `apiError` `model_not_allowed` or `model_requires_usage_credits` |
| `overloaded` | `error` `server_error` or `overloaded`; `error: "rate_limit"` without `apiError`; `apiError` `request_timeout`, `stream_idle_timeout`, `no_response`, or `computer_slept` |
| `other` | everything else |

Only `cyber_policy` and `no_credential` were seen in real use. The other shapes
come from offline runs of Claude Code 2.1.358 and Codex 0.179.0, or from their
source and documentation (see `docs/sdlc/t-35/spec.md`).

An error counts once its record is 20 seconds old and the session has not gone
on; until then the watchdog passes the item over, also when the session is gone.
Then it gives the item back (`release_failed`) and ends the session, in that
order; a crash in between repeats it with the same result.

How an error end counts. Access errors are in the column "No try used":

| Where | No try used | Another error |
| --- | --- | --- |
| Tries of the step: the factory's count, the page, and the used-up tries that make a merge need a person | not counted | counted |
| `attempts` that agents write | taken off, and the next packet names the number to write | stays |
| `retry_model` and `retry_effort` | no retry | a retry |
| Six failed starts in a row | ends the row, like a limit stop | the same |
| Who built, what a step changed, which answers were seen | counted, like a run that was taken back | the same |
| A pause without a known time, which grows until a run ended in another way | changes nothing | the same |

What comes next is decided by `runs::next_step` from the run records, each time
the dispatcher looks at the item, and the reservation and the page ask the same.
Nothing is scheduled or kept beside the records, so a restart changes nothing.
All counts are for the same work (see Fallback).

| Kind | Uses a try | Next run | A person is asked |
| --- | --- | --- | --- |
| `overloaded` | no | the same harness, after the wait | at the upper limit |
| `signed-out`, `model`, `access` | no | the other harness at once, if it may take over | at once, if it may not |
| `refused` | no | once more, unchanged: the other harness at once if it may take over, else the same one after the wait | after the second refusal |
| `other` | yes | as after a run that was taken back; a harness that had the error only after the wait | when the tries are used up |

- A harness *may take over* when the seat has it beside the one in question, it
  is not the builder's for a judge, not paused, and not out, and, for a build,
  every judge has a harness besides it.
- After `signed-out`, `model`, or `access` a harness is *out*: it is not started
  again for the same work, so two harnesses do not hand the work back and forth.
  When the other one is only paused, a person is asked right after such an error,
  since signing in may be quicker; a pause that comes later is waited for.
- The wait is 1 minute after the first error end of the same work, twice as long
  after each further one, and at most 30 minutes. It counts from the end of the
  latest run, and only holds on a harness whose latest run of the work was an
  error end. After the 12th error end, of any kind, a person is asked.
- A pause at a usage limit holds as always, but never leads to a harness that is
  out.

The dispatcher asks (`Why::SessionErrors`), also while the seat is full. A ticket
is held, after the router has looked at what the run pushed; work without a
ticket goes to the person itself (`queue::ask_instead`), and starts anew, with
all its tries, when the person hands it back to the seat. Which runs came before
that follows from their claim numbers (`settled_claims`), not from times, which
are in whole seconds. An item that names an issue elsewhere (`tickets::is_external`:
the factory has no record of that ticket) is work without a ticket here. Once an
error ended a run of its phase, its own runs count and not those of the phase
(`runs::phase_of`), since no answer can be recorded for it. Its card has
`external: true`, and the page shows the command for the item and no answer field.
  For external and ticketless work, corrective advice tells the person to
  hand the item back to its seat. At the attempt cap the brief keeps the
  cap details and includes the card's error explanation.
  When the tries are used up in another way, a
row with an error end has the same reason. It names the step, each harness with
its kinds, codes, and counts, and what helps. For a refusal that is the page on
which the provider says how to request access; both addresses are fixed in
`errors.rs`.

The page shows an error end in the run list, with its kind, code, HTTP status,
and whether it used a try. Home and the ticket's page say after which error a
queued ticket waits, and when its next run starts (`Work.waits_after`).

On-demand seats and seats that keep one session are left out: a person may be
using that session and sees the error there.

A `session-error` whose record does not say which error it was counts as another
error. Just before a run starts, `sdlc::refresh_attempts` brings what its packet
says about attempts up to date, since a run that pushed nothing leaves the packet
as it was. The packet never says why earlier runs are no attempts: nothing the
factory writes for the next run names a refusal or suggests other words.

## 9. Tickets and the SDLC contract

### Local tickets

Stored in `$FACTORY_HOME/instances/<instance>/tickets/`:

- `<id>.md` — issue text, quoted as data; the only place agents read it;
- `<id>.json` — metadata: id, title, state, category, repo path, timestamps,
  queue item, queued phase, last route key, answer-pending flag,
  `answers_recorded`, `parent` (the ticket it was split from),
  `base_branch` (pinned at intake), history;
- `<id>.answers/<n>.md` — the answer inbox (see Answers).

IDs are `t-1`, `t-2`, ...; references are `T-1`, `T-2`, ...; `#1` and `1`
normalize to `t-1`. The next number is reserved in `.next` under the lock
`.next.lock` (an OS-held `FileLock`), so concurrent `factory add` calls never
share an id.

Ticket states: `proposed`, `needs-triage`, `needs-info`, `ready-for-agent`, `in-progress`,
`ready-for-human`, `blocked`, `done`, `wontfix`.

`factory add`:

1. Resolves the repository (the instance's directory, the parent's
   repository for `--parent`, or `--repo`) to the canonical root of its git
   repository: the dispatcher later uses it from another directory, and a
   subdirectory would change what a diff covers. Pins `base_branch` and
   records `parent`. The base is the parent's, or `trusted_base`: the
   remote's default branch, or the `base_branch` that branch's own config
   names. The checkout's config is used only without an `origin`. A ticket
   branch (`t-<n>`) is never accepted as a base; a remote that cannot be read
   fails the command.
2. Writes the title/body to `<id>.md` (never into queue or events).
3. Creates the ticket JSON in `needs-triage`.
4. Creates one triage queue item for the seat with member/role `triage`, with
   summary `Triage T-1` and `body_file` pointing at the ticket file.
5. Emits `ticket-created` with reference only.
   A ticket an agent files (`FACTORY_SEAT` or `FACTORY_RUN` set) is
   `proposed` instead and gets no triage item: finished tickets must not
   breed new ones without a person. Children that an accepted split names in
   `split_into` are the parent's own work: the router moves them to
   `needs-triage` just before it closes the parent (`release_children`). A
   child in another repository, a child of a ticket that was itself released
   this way, and a child the split leaves out wait for a person.
   A person approves with `factory ticket state <ref> needs-triage` or
   declines with `wontfix`. Until then, and after a decline, the router stops
   before it reads the branch, no runnable queue item is created, claimed or
   started, answers and `ship-check` are refused, and no agent can change the
   state. Declining withdraws queued work. An approved ticket starts with triage
   and define: a status its branch carried before its first triage run, a
   question for a person included, does not route (`sdlc::standing`); a result a triage run pushed itself does, as on
   any ticket. One reopened after a decline is dispatched afresh. The board and `factory status`
   list proposals apart from questions, since the lead cannot answer them.
6. Warns (stderr, `warning` in JSON) when the base branch's gate policy is
   missing, unreadable, or names no check.

Triage seats set `category` and `state` with `factory ticket category` and
`factory ticket state`; those commands clear the last route key so the next
`advance` routes from the new state. A seat process (`FACTORY_SEAT` set)
changes a ticket's state only as the run (`--run`) that holds a claim on
that ticket; it
never sets `done` (only the router closes, with proof); `needs-triage` and
`wontfix` need the triage claim, and `wontfix` also needs the ticket in
`needs-triage`, no delivery run on record, and the reason in `--note`.

### Project config

`docs/sdlc/config.json`, parsed as `ProjectConfig` with factory defaults:

```json
{
  "base_branch": "main",
  "artifact_dir": "docs/sdlc",
  "tracker": "local",
  "commands": {"typecheck": "...", "lint": "...", "test": "..."},
  "gates": {"define": "auto", "merge": "auto"},
  "limits": {"max_attempts": 3, "stale_minutes": 30, "run_minutes": 90},
  "autonomy": {
    "answers": "auto",
    "human_risks": ["high"],
    "max_answers_per_phase": 3
  },
  "verify_skill": null,
  "protected_paths": []
}
```

The policy that judges a ticket is this file **as the ticket's base branch
holds it** (`sdlc::ticket_config`): the base pinned at intake, read at the
base head. A seat working in the checkout cannot loosen its own checks by
editing the checkout's copy. A base without the file gets the defaults (and
the gate fails closed); only a directory that is not a git repository
(plain-file mode) uses the checkout's copy.

`factory init` detects commands (package.json scripts with lockfile package
manager, Cargo, Makefile targets, pyproject pytest), writes the file if absent,
and never commits. If the file exists, it validates and leaves it unchanged.
`gates.define` and `gates.merge` default to `auto`: clean work continues without
a person. Routine human gates are answered by the factory under
`factory-human`. A person's choice on the page wins over `gates.merge`.

### status.json

Path `<artifact_dir>/<ticket-id>/status.json` on the ticket branch. The router
(`advance`, `route`, the hub tick) reads it with `read_ticket_status`. Only
pushed work counts; an unpushed worktree is never read:

1. With an `origin`: `git ls-remote` for `<ticket-id>`, then `git fetch
   origin +refs/heads/<id>:refs/remotes/origin/<id>` with
   `GIT_TERMINAL_PROMPT=0`, SSH batch mode, null stdin, and a 20 second limit.
   A branch the remote no longer has deletes the stale remote ref and reads
   as absent, unless ship was cleared: then the last head the router saw
   (`refs/factory/<instance>/<id>`) is read, since a merge may delete it; a failed `ls-remote` or fetch is `unavailable` (never the last
   fetched ref). With `fetch=false` (the dispatcher fetched this tick) the
   remote ref is read as is.
2. A git repository with no `origin`: the local branch `<ticket-id>`.
3. A directory that is not a git repository: `<repo>/<artifact_dir>/<ticket-id>/status.json`
   as a plain file. It has no head, so the factory gate cannot pass it
   (verify, ship, and closing route to a person).
4. A directory with `.git` whose probe fails is `unavailable`.

A branch is resolved to one commit before reading, so the text and its time
match. A path missing at that commit is "no status yet"; a read that fails
(git error or timeout, unreadable file) is `unavailable`, and `advance` then
returns `waiting` and changes nothing, so a transient failure never looks like
a fresh ticket and re-queues define.

The main checkout normally stays on the base branch, so its working tree alone
never sees a phase finish. It moves only before a triage run (see Checkout
update), and nothing that routes or judges reads its files. The read also returns the commit it read at
(`head`), which the gate, scope, and closure checks key on. The dispatcher
fetches each repository once per tick (`+refs/heads/*:refs/remotes/origin/*`)
and then reads without fetching. Every git read is prompt-free, limited to
20 seconds, and to 64 MiB of output.
Fields:

- `ticket`, `phase`, `status` (`running`, `pass`, `fail`, `blocked`), `next`
  (phase, `human`, `done`);
- `summary`, `artifact`;
- `attempts` map of phase to started runs;
- `run` (id, agent, model, timestamps, extra);
- `findings` (id, severity, title, evidence, open);
- `questions` (id, question, recommendation, why_human);
- `answers_consumed`: how many inbox answers this status has read;
- `risk` (`low`, `medium`, `high`): from define, verify, and review. The factory
  keeps every value a finished phase pushed (`merges/<ticket>/risk.json`);
- `outside` (define): each criterion, with the names of the programs, services, file
  formats, and data outside the repository that it rests on, such as
  `{"AC1": ["Codex session files"], "AC2": []}`. The factory keeps the one of the
  define pass it accepted last (`merges/<ticket>/outside.json`);
- `proofs` (verify; review only weakens it): how each criterion was proven, such as
  `{"AC1": {"how": "stand-in", "why": "..."}, "AC2": {"how": "real"}}`, with `real`,
  `real-data`, or `stand-in`. The factory keeps it with the verdict. Both fields are
  read from `extra`: in another form they say nothing, and the status stays
  readable (see What was not tried for real);
- `pull_request` (ship): its address; the page links only `https://` ones;
- `merged_sha` (ship, closing): the commit on the base branch that
  `factory merge` printed;
- `split_into` (define, closing): the child ticket ids;
- unknown fields are preserved through `extra`.

The phase contract, claim/takeover rules, artifact directory contents, and
routing table are bundled in the skills `factory-sdlc-contract` and
`factory-guide`.

### Checkout update

Triage reads the code in the project's checkout, so each start of a triage run
first brings it up to the remote base commit (`checkout::before_triage`). A
start is a claim of a triage ticket item that was queued or blocked
(`factory queue claim`), or the dispatcher's launch of one, before it reserves
the item. A repeated claim of an item already held, and every other phase,
leaves the checkout alone. So do ticket worktrees.

The base is the ticket's base branch. The update fetches it and runs
`git merge --ff-only --no-overwrite-ignore`, and nothing else changes the
checkout. It is not moved when it is on another branch or detached, has staged
or unstaged changes to tracked files, has commits the remote base does not
have, has a merge, rebase, cherry-pick, or revert in progress, when the
fast-forward would overwrite an untracked or ignored file, or when git fails.
A held lock on `HEAD` or the base branch is checked before the merge, because
git finds it only after writing the files.

git writes the files, then the index, then the branch, and a failing filter, a
file that cannot be written, or the time limit can stop it between them. The
factory repairs nothing: it keeps no record of the files, puts nothing back,
and deletes nothing. A failed update can leave changed, missing, or untracked
files, or staged changes, that a person must tidy. Triage still runs, with the
note that names the commit to read, and later updates skip a checkout with
uncommitted changes to tracked files.

With no `origin`, or a directory that is not a git repository, nothing
happens.

Unless the checkout is then on the base branch at the freshly fetched commit,
the triage packet ends with a `## Checkout may be behind` section: a fixed
reason, `origin/<base>`, and the commit to read with
`git show <commit>:<path>`. When the remote cannot be read or the base cannot
be resolved, the commit is the last fetched one, marked as possibly stale, or
the section says none is known. It holds no git output and no issue text. Each
start replaces the section. An item whose task is only the ticket file gets
`packets/<id>-triage.md` naming that file; the ticket file is never written.
`factory queue claim` prints `packet: <path>` when there is a note.

The update never fails, blocks, or counts against a triage run. It takes at
most 60 seconds: every git command in it has a time limit, asks nothing, and
runs no repository hook. It ignores inherited Git variables that select a
repository, work tree, index, objects, or refs (`GIT_DIR` and the like), so it
reads and moves only the ticket's checkout; transport settings are kept. Each
runs in a session with no controlling terminal,
so an inherited `GIT_SSH_COMMAND` is still used but cannot ask a host key or
passphrase question. One update runs at a time per instance.

### Router and advance

`route_status(status, config, ticket_state, answer_pending)`:

- No status:
  - `needs-triage` → triage;
  - `proposed` → waiting for approval, `wontfix` → closed (decided before the
    branch is read);
  - `needs-info` → waiting on reporter;
  - `ready-for-human` / `blocked` → human;
  - `done` / `wontfix` → done;
  - otherwise → define.
- `running`: same phase with `takeover`, unless attempts reached the cap
  (then human, attempt-cap).
- `blocked` or `next == human`:
  - if an answer is pending (the router has not dispatched since it was
    recorded, or the ticket's `answers_recorded` exceeds the status's
    `answers_consumed`: counts, not file times), resume the blocked phase;
  - `needs-info` waits on the reporter;
  - otherwise human.
- `pass` / `fail`: resolve `next` (or the default for that phase/status). The
  transition must be in the contract's routing table (`allowed_next`):

  | phase | pass | fail |
  | --- | --- | --- |
  | triage | define | — |
  | define | plan, done | — |
  | plan | build | define |
  | build | verify | build (the gate's red route), plan, define |
  | verify | review | build |
  | review | ship | build |
  | ship | done | build, verify, plan |

  The completion check (§8, Queue) applies this same rule (`finished_step`):
  one list of routed statuses, one table, one default `next`.

  Anything else (a skipped phase, `done` from a failed or unfinished phase)
  routes to human with reason `invalid transition`; `human` is always allowed.
  Attempts for the next phase at or above `max_attempts` route to human with
  reason `attempt-cap`, unless an answer is pending.
- Unknown status, unknown next, or invalid running phase routes to human with
  an explicit reason.

`proof::check` then compares the route with what the factory can see itself
(`advance` and `route` both apply it):

- **Identity.** A status whose `ticket` names another ticket, or a finished
  (`pass`/`fail`) status that names no ticket, → human. `status` is compared
  lowercased. A status whose `answers_consumed` exceeds the ticket's
  `answers_recorded` acknowledges answers that do not exist → human.
- **Live runs.** A `running` status while the run it names (or the phase's
  latest run) is still open is `waiting`; a phase route while that phase has
  a live run is returned as is, without the attempt cap: live work is never
  interrupted, and the cap is checked when a new run would be admitted.
- **Scope**, when a phase finished (`pass`/`fail`) and the route is a phase or
  `done`. The range starts where the phase's latest unbroken series of runs
  started (runs with no other phase between them, launch failures aside), so
  a retry cannot hide what a blocked or dead run before it pushed; an
  agent-written run id is not used.
  The changed paths are a diff (`-z`,
  NUL-delimited) from an expected tree to the head: the run's `start_sha`
  (else the fork point with the base branch), and when the base moved since
  that fork, the `git merge-tree --write-tree --merge-base` of the start with
  the new base, so merging or rebasing onto the base is not charged to the
  phase. A path that merge conflicts on always counts as changed. A branch
  that shares no history with the base → human (`history`). Any
  `protected_paths` entry (prefix, or one `*`), or another
  ticket's `<artifact_dir>/<id>/`, → human (`scope`). Phases other than
  build and ship (triage included) may change only their own
  `<artifact_dir>/<id>/`.
  A result of any phase needs a run of that phase on record, and only that
  run may report it (any edit to `status.json` since a run of another phase
  started is that run's doing): when the ticket's latest run is of another phase and
  the result was not there at its start, it is a violation. Once the branch
  was merged, the base is read as it was before that merge, so a phase's own
  commits never pass for others' work; when a phase before ship is found on
  the base already, the base recorded at its start (`base_sha`) is used. A
  start commit that is gone, or shares no history with the base → human. Git
  evidence that cannot be read routes to `waiting` ("evidence unavailable"),
  never to a pass.
- **A judge**, when the route is verify or review and no run of that phase is
  live: no harness may judge the latest build, or it is not known which one
  built it (`runs::no_judge`) → human (`no-judge`), before any run and before
  the attempt cap. The reason names the role, the harness, and the build run,
  or the record to repair.
- **Factory gate**, when the route is verify, ship, or `done` from ship, and
  the status came from a commit: a green gate record under the current
  policy on the head, or on a commit with the same code (`git diff --quiet
  <gate> <head> -- ':(top)' ':(top,literal,exclude)<artifact_dir>/<id>'`),
  lets it through; a status with no head (plain-file mode) → human; a red
  record whose failed check is `gate-error` (the gate itself could not run,
  see Deterministic gate) or `policy` (the base branch's policy is not the
  ticket's to fix) → human; another red record routes to build (`factory gate
  red at <oid> (<check>)`; the packet names the log and carries a
  `Factory route:` directive on its own line,
  which makes build due for that head whatever `next` says); no record
  yields the route **gate**, which the dispatcher runs (see Deterministic
  gate).
- **Verdicts**, when the route is ship, and when ship closes. `advance`
  records each accepted verify or review pass in
  `verdicts/<ticket>/<phase>.json` (`oid`, `run`, time, `proofs` as the judge pushed
  it, and for review `after`: the commit of the verify pass it followed); a fail
  removes it. While the verify receipt is missing or cannot be read, a review pass is not
  recorded, and the earlier review receipt and clearance are removed: what it weakened
  would be lost. The next `advance` that can read the receipt records it, as long as
  that review's status is still the head; otherwise review judges again.
  A pass with an open `blocker`/`major` finding is no pass: from verify the
  ticket goes to build. A judge's result is final once its run ended
  (its digest is read as the run completes, `end_result`; completing fails
  while the branch cannot be read, and a run that pushed no result of its own
  gets none; for a run that died after its push, `<phase>-result.json` holds what was seen first): a later
  edit makes the phase due again. The author of a result is the latest run
  that started before `status.json` last changed, and from another text, so a
  retry that wrote nothing vouches for nothing, also after a rebase. While a run of the judge is open its result is
  not taken.
  A pass counts only when the router queued the item (`source`
  `sdlc-router`, which the CLI cannot set), a seat of that role ran it, and
  the run's `runtime` differs from the build's, both read from the run records
  alone; otherwise, also when either is not known → human.
  Like a gate record it is evidence about one commit, not ticket state. A
  verdict covers the head when nothing outside the ticket's artifact
  directory differs from what it judged plus a clean merge of the base; a
  conflict resolution or a later edit is not covered. A missing verdict
  before ship routes to verify, with a `Factory route:` directive that makes
  verify due. Open `blocker`/`major` findings before ship → human.
- **Clearance** (`factory ship-check <ticket>`, `sdlc::ship_check`, and again in
  `factory merge`). It says that a commit is proven, and allows no merge. Ship
  asks inside its own run. The pushed head must contain the
  current base head, keep ship's scope, have no open blocker or major
  finding, pass the factory gate (run now, holding the lease with
  heartbeats), and be covered by both verdicts. Everything is read again
  under the ticket lock after the gate. The commit is then recorded in
  `verdicts/<ticket>/cleared.json` (`oid`, `base`, and `person`: whether its
  merge needed one then; records of an earlier version lack it); a judge's fail
  removes it.
  It is decided while the ticket is not yet on the base; a branch that
  already landed is never cleared afterwards. Asking again checks everything
  again: an earlier clearance proves a merge that happened, it never allows
  a new one. An agent asks as the open run of the item the router queued for
  ship, on a ship seat; that is checked again under the queue lock as the
  clearance is written. For a cleared branch that landed, the answer is `merged`.
- **Merge** (`merging::judge`, see Who approves a merge). When ship is `blocked`
  for `human`, asks nothing itself, and its proven commit needs a person, the
  route is human with the cases; when no case holds any more, or an approval
  covers the commit, it is ship again.
- **Triage's lane**, before any status exists, and for an agent's proposal
  also while its status is triage's or no later phase has run: a branch that
  changes more than its own artifacts, or a protected path, → human (`lane`).
  The scope check sees only what changed since triage started, and a
  proposal's branch may hold code from before. The answer
  accepts exactly the head that was asked about (the item's `head`, kept as
  `accepted_head`).
- **Closure**, when the route is `done` from a status: `ticket` must match;
  no open `blocker`/`major` finding; no unread answer (`answers_recorded`
  greater than `answers_consumed`; the finished phase is queued again to read
  it, and does not merge again). Ship closes only gated code that was
  cleared, once it is on the base branch (after fetching it; a failed
  fetch with an `origin` is no proof). Either the ticket's commits landed
  there, nothing but its own artifacts came after, and the merge is the plain
  merge of them (one that drops or edits the change proves nothing); or
  `merged_sha` is a base commit made after the branch forked whose content
  equals the head's on every path the branch changed outside its own artifact
  directory, or, for an artifact-only ticket, on its artifacts (a squash or
  rebase merge), and that holds nothing beyond a plain merge of the head into
  the base from before the ticket's first change there, searched from the
  base ship was cleared on. A path that a commit of the ticket changed and a
  later one restored counts as changed there, and none of these paths may have
  changed on the base after `merged_sha`, unless the merge step recorded that
  commit: so a rebase is judged at its end. Define closes only with `split_into` listing ticket ids
  (strings) of tickets filed with `factory add --parent <this ticket>`.
  Otherwise → human (`closure unproven: ...`), or `waiting` while the ship run
  is still open. Git history that cannot be read is an error, never a "no".
- **Attempts**: a phase route whose factory-counted runs since the latest
  answer reached `max_attempts` → human (`attempt-cap`), including a build
  that a red gate at closure asks for. A new answer resets
  it, so the agent-written count cannot hide runs.

`advance_ticket(instance, ticket, force)`:

0. Take the ticket lock `tickets/.<id>.advance.lock` (`tickets::lock_ticket`,
   an OS-held `FileLock`; 120 s wait). The hub tick and a seat's `factory advance`
   may run together; the lock makes the open-item check, item creation, and
   ticket save one step. `factory add` (ticket plus its triage item), ticket
   state and category edits, and answer recording hold the same lock.
1. Load instance and ticket, refresh the base branch (a failed fetch is
   `waiting`; the dispatcher fetched it this tick), then load project config, `status.json` raw text (see
   `read_ticket_status`), and detect malformed JSON.
2. Compute the route and a route key from raw status, ticket state, pending
   answer flag, and route identity. An answer is pending when the status's
   `answers_consumed` is below the ticket's `answers_recorded`; with no
   status, the ticket's `answer_pending` flag decides. A `blocked` status of
   phase `triage` with an answer pending routes to triage (the reporter
   replied). A ticket `hold` (set by `escalate_ticket`, e.g. the watchdog's
   "stalled", and by a route `no-judge`) names a generation, a hash of the raw status, the branch head,
   and `answers_recorded`; while the generation matches, the route stays
   human, and any new status, push, or answer clears it. So a judge that got a
   harness starts after the answer, and an answer without one asks again.
3. Withdraw queued work the route no longer wants: for done and human, every
   queued work item of the ticket; for a phase, items of other phases, and
   the same phase's item too when the route key changed (its packet is
   stale), except the item queued for exactly this decision by a dispatch
   that crashed before the ticket was saved. A phase route waits (`waiting`) while a seat holds a claim on the
   ticket in another phase: one phase runs at a time.
4. Handle route:
   - **done**: close open human items for the ticket (`factory`), set ticket
     state `done`, clear queued phase, emit `done` once;
   - **waiting**: return `waiting`, no queue change;
   - **gate**: withdraw the ticket's queued work (it rested on a gate that
     no longer covers the head) and return `gate-pending` with the head; nothing is queued for a
     seat;
   - **human**: reuse an open human item that asks the same (its `basis`:
     reason, questions, and summary);
     one that asks something else is closed as replaced; otherwise write a brief
     packet with reason, repo, artifact/status paths, questions with
     recommendations, and the `queue leave` command with the item's id, write
     the question's record (see Questions to a person), create one `T-<n> needs a person` human item, set ticket
     `ready-for-human`, emit `needs-you`, and nudge the lead if live;
   - **triage**: with an answer pending, supersede a `blocked` triage item
     whose packet did not carry it, and withdraw a queued one that misses
     a later reply (a reply that came while triage ran makes triage due again
     even from `needs-info`). `sdlc::standing` says what a pushed status is
     worth, for the tick, `factory route`, claims, and the completion check:
     - *routes*: what the ticket's latest run pushed itself, when that is a
       triage run that ended (launches that failed do not count, and `running`
       is no result), and every status not set aside below. A question for a
       person wins over `ready-for-agent` set by the same run: the ticket is
       `ready-for-human` while the question is open, and a reply to it goes to
       triage;
     - *unfinished*: the open triage run wrote it and it would be set aside
       if it were old. The router waits and records nothing, since the run may
       still correct it;
     - *set aside*: a triage question that was there when a later run started,
       once the ticket is `ready-for-agent`; one settled after its run by a
       person's `ready-for-agent`, or by a reply the run's packet did not hold
       and that was there when the run made the ticket ready (the state event
       keeps the number of `answers`; a later reply goes to triage); what a proposal's branch held
       before triage, a question included (one the first triage run did not
       start from is the ticket's own); and the result of a proposal a person sent back to
       `needs-triage`. Its digest is kept as the ticket's `void_status` until
       another status is pushed, and the next packet says so on a
       `Factory route:` line;
     - *only started*: set aside too, but a proposal's latest triage run ended
       on its own `running` status. Where define would be due, triage is due
       again and the ticket is `needs-triage`, unless a person made it ready.
       The new packet lists the replies that run was given;
     reuse an open triage item; otherwise write `packets/<id>-triage.md`
     listing the ticket file and the reporter replies triage has not seen
     (from `max(answers_triaged, answers_consumed)`), create `Triage T-<n>`
     with that packet, set `answers_triaged` to what a finished triage run
     was given or a status acknowledged (sending is not reading), and clear
     answer-pending (triage takes the reply, one generation at a time);
   - **phase**:
     - close `blocked` items of the ticket's other phases as superseded: they
       get a fresh packet when their phase is due again;
     - with an answer pending, close a `blocked` item for the same ticket and
       phase as superseded (its packet predates the answer) and continue;
     - reuse an open item for the same ticket and phase;
     - if `force` is false, no blocked item was just superseded, and the route
       key equals the last route key, return `already-queued` with reason "no
       new status" (prevents loops when a seat completes an item without
       updating status). The key stored on dispatch uses the ticket state after
       dispatch (`in-progress`), so an unchanged status is recognised;
     - an item with the same dedup key (`phase:<route key>`) already in the
       queue is reused; when it is already closed, the route key is saved and
       `already-queued` is returned (the dispatch was replayed);
     - otherwise write a task packet (paths, skill names, route, takeover and
       answer notes, the unread answer files from the inbox with the
       `answers_consumed` value to set, gate notes, the branch head it was
       routed at, rules including
       `factory heartbeat`, done condition; no issue text), create the queue
       item for the role's seat (with `answers_delivered`, the answers its
       packet listed, which the run records as `answers_seen`), set ticket
       state `in-progress`, store queue
       item and route key, clear answer-pending, emit `step-queued`, and nudge
       the seat if live.

Outcomes: `queued`, `already-queued`, `waiting`, `gate-pending`, `human`,
`done`. `escalate_ticket(reason)` runs the same steps with a forced human
route (the watchdog's "stalled").

`route_for_ticket` performs the read-only version for `factory route`. With
`--json` it prints the status as read, without `outside` and `proofs`: ids of
criteria and reasons are not part of a route (see What was not tried for real).

### Who approves a merge

`merging.rs` decides whether a proven ticket is merged without a person.

**The choice.** `merging.json` holds what a person chose for the project: `ask`
or `proven`, with who and when. Without one, `gates.merge` on the base branch
decides: `auto` is `proven`, `human` is `ask`. Anything else, a file that is
missing or cannot be read, and a choice that cannot be read are `ask`, and the page
says why. `ask` for the project also counts for a ticket whose base is another
repository; `proven` does not, there that repository's file decides. A
repository that holds this program's own source always asks, and choosing
`proven` for it is refused.

A change takes `merge.lock`, so it waits for a merge under way (up to 180
seconds; a merge command has 60) and names its ticket. Once it is confirmed, no
merge starts under the old choice. A command whose merge step died is stopped
first. Each change writes one `merging-changed` event. Tickets that already wait
follow at the next dispatcher round.

**The cases.** `judge` lists every one that holds, each with the paths, risks,
phases, or criteria it is about:

| Case | Holds when |
| --- | --- |
| `every-merge` | `ask` is in effect |
| `human-risk` | a recorded risk is in `autonomy.human_risks` |
| `no-risk` | no finished phase recorded one, or one is not `low`, `medium`, or `high` |
| `stand-in` | a criterion counts as proven with a stand-in only, or it is not on record what the ticket rests on outside (see below) |
| `protected-path` | the change touches a `protected_paths` entry |
| `policy-file` | the change touches `docs/sdlc/config.json` |
| `tries` | a phase had `limits.max_attempts` or more runs since a person last answered or approved; failed starts and the lead's answers do not count |
| `changed` | an approval given for the ticket does not cover the commit, whatever else holds |
| `cannot-tell` | one of these cannot be read or decided |

The policy is always the base branch's. Commits are compared with their submodules,
also when the repository tells git to ignore those.

**What was not tried for real.** `outside.rs` takes the list define wrote and the record
of the verify pass that covers the commit:

| The list | What counts as proven with a stand-in only |
| --- | --- |
| names something outside | every criterion in the list or in verify's record, unless verify says `real` or `real-data` and review does not say `stand-in` |
| says that nothing is outside (`{}`, or only empty lists) | a criterion for which verify or review says `stand-in` |
| is not said (missing, or in another form) | the ticket as a whole, and each criterion for which verify or review says `stand-in` |

Review can only weaken, and only the verify pass it followed (`after`). A later verify
pass replaces both. What plan, build, or ship writes in these fields is never read. The
case is about one line for each such criterion with its reason, one line for all
that verify said nothing about, and one when the list is not said. Agents wrote
the names and reasons, so each is put on one line and cut (40 and 300 characters).
The ticket's page shows them from the verify pass accepted last, and after the merge
as `merged.json` has them, until verify passes again; `ship-check` lists them
too. A ticket closed without `merged.json` shows none.
Those lines are in `factory api` for the ticket and its question, on the page, and in
what `ship-check` and `merge` print. Events, queue items and their files, routes, and
the board have the fixed words of the case only. The factory opens no real data for
this and does not check that a record is true.

**The approval.** The router asks once per commit, with one human item that
names the cases; its `merge` field holds the commit. Ship asks nothing itself. The
lead is not woken for it, and `factory answer --factory` is refused. Only the
action `approve-merge` approves, for the open question and the commit it shows. The
record goes to `approvals.json`, then an answer that starts ship; one that was
written before a crash is finished by the next advance. An approval covers a later commit
that differs only by a clean merge of the base and the ticket's own artifacts.
For another commit the person is asked again, and the card says that the
code changed. An approval settles only that question: one that ship asks itself, in
`questions`, comes first and waits for its own answer. An approval given before the
ticket was cancelled no longer counts once the ticket is reopened: each keeps how often the ticket had been cancelled by then
(`declines`), and stays on record. A person's answer in words closes the question and goes to ship; it
approves nothing, so the question comes back when ship stops for it again.

**The merge step.** `factory merge <ticket> -- <command>`, inside ship's run:

1. settles what an earlier step left (`step.json`): the base says whether it
   merged;
2. runs the gate if the head has no green record;
3. takes `merge.lock`, then the ticket lock, and proves the head as `ship-check`
   does. It reads the answer files again first, so one saved just before a crash
   counts, and refuses while an answer is unread or a question is open, or when
   the saved answers cannot be read;
4. ends with exit code 3 when a case holds and no approval covers the commit.
   Otherwise it refuses a command that is not about the checked commit. `git push`
   must push `<commit>:refs/heads/<base>` and nothing else, with no option beyond
   output, `--atomic` and the hook switch, so it can never force. `gh pr merge` needs
   `--match-head-commit <commit>`. Any other command (`sh -c`, `env`, a git alias)
   must name that commit in full and no other, and is refused when `push` or
   `send-pack` is written anywhere in it, also inside a name or across line breaks.
   What a script file does is not looked at;
5. takes the queue lock, refuses if a question was opened meanwhile, writes
   `step.json`, and lets go of the lock once the command starts. The command runs
   in its own session without input for at most 60 seconds. Then it reads the base,
   whatever the command said;
6. writes `merged.json` when the base has the commit (as it is, squashed, or
   rebased), and removes `step.json`. After a squash or rebase, the base must
   then hold the checked content on every path the ticket's commits touched: the
   end of a replay counts, not a commit on the way.

A step that died is settled by the next `factory merge`, advance, or change of
the choice, so nothing is merged twice and nothing merged is lost. A merge that
altered the change is no proof and goes to a person, as at closure. Locks are always taken in
the order `merge.lock`, ticket, queue; `advance` never takes `merge.lock`.

**The mark.** `merged.json` keeps how the ticket was merged: `approved` (by whom and
when), `alone` (without a person), or `outside` (proven, but not merged by the
step, and with no approval), with the choice, cases, checks, runs, risks, and open minor
findings as they were then. It is written once, by the step or at closure, with one
`merged` event. Tickets the earlier version cleared get none. The approver's
name is in these records and on the page only, never on the branch or the pull
request.

### Answers

`factory answer <ticket> [--factory] [--question ITEM] [--author NAME] "<text>"`:

0. Among seat processes (`FACTORY_SEAT` set) only the lead may answer, and
   only for the factory (`--factory`); a person's answer comes from a person
   or the operator. `--question` names the human item that was read; it is
   refused when that item is not open. The lead has to give it. The answer
   file records it, and only that item is closed; an answer that names none
   closes every open one. An answer to another item while the router's own
   question is open is context: it is delivered later, and the blocked work
   keeps waiting (`answers_released`).
1. Writes the next inbox file, `tickets/<id>.answers/<n>.md` under the
   instance (never into a repository checkout), and sets the ticket's
   `answers_recorded` to `n`. `n` is one more than the larger of
   `answers_recorded` and the highest file present. The file appears complete
   or not at all and is never overwritten; one left by a crash before the
   ticket save is counted by the next advance (`reconcile_answers`). Steps 1
   to 3 hold the ticket lock, so no later question is closed by the answer:
   - person: `## Answer <n>: <author> at <time>` and
     `<!-- factory:human-answer -->`, followed by the words verbatim;
   - factory: `## Answer <n>: The factory, for the operator (<author>) at
     <time>` and `<!-- factory:answered -->`.
2. Sets ticket `answer_pending`, clears the last route key, and moves
   `ready-for-human`/`blocked` to `in-progress` and `needs-info` to
   `needs-triage` (the reporter replied; triage owns the next step). A
   ticket the factory held while it was in triage goes back to
   `needs-triage`. Infrastructure gate failures count per answer (the count
   and the `gate-error` record name it), so the gate runs again.
3. Closes the human queue items that were open, as `operator` (or
   `factory`). Their ids are saved with the count (`closing`), so a crash
   between the two is finished by the next advance.
   These router-side closes use `Authority::Factory` and skip seat custody,
   so a seat's `answer --factory` or a supersede can close them; closes a
   caller asks for directly use `Authority::Caller`.
4. Calls `advance_ticket` so the blocked phase is queued again.
5. Emits `answer-recorded` with reference and author kind only.

An answer the lead gives for the factory to a question whether to merge is
refused; a person's answer to it is an answer, not an approval.

The next task packet lists the unread inbox files (`answers_consumed + 1
..= answers_recorded`) by absolute path and the `answers_consumed` value to
write. The phase copies what it uses into `answers.md` on the ticket branch.
An answer is pending until a pushed status acknowledges it, so an answer
that arrives while a phase runs is not lost. A newer answer resets the
blocked phase in the phase contract and is relayed verbatim. The lead seat answers routine blocks from written authority and
records them as the factory's; a person's answer always wins.

### Deterministic gate

Two gates share the command runner (`sdlc::run_one_command`): each command
runs as `sh -c` (behind `isolation.wrapper` when set) in its own process
group, stdin null, output to a log; on timeout (`limits.run_minutes`, minimum
1) the whole group is killed, and a failed kill is written to the log.

**The factory gate** (`gate.rs`) is the one the router trusts. Before verify
and before ship, `advance` returns `gate-pending` until a record exists for
the head (or a code-equivalent commit). The dispatcher then runs
`gate::run_job(ticket, head)` on its own thread (`serve --once` runs it
inline), under `gates/<ticket>/.lock`, which also covers counting errors and
publishing the record. A lock held by another process means busy: nothing is
counted and the next tick asks again.

1. Read the policy from the ticket's base branch: fetch `<base>` (a failed
   fetch with an `origin` is a job error, see 4), then
   `<base-head>:docs/sdlc/config.json`. The ticket branch's copy and the
   checkout's copy are never used. A missing or unreadable policy, or one
   with no `typecheck`, `lint`, or `test` command, fails closed (failed
   check `policy`).
2. Reconcile a previous job: `gates/<ticket>/job.json` (`pid`, `pgid`,
   `worktree`) left by a dispatcher that died names a check still running;
   its process group is killed and its worktree removed. Then check out the
   exact head as a detached worktree in a path unique to the job,
   `gate-worktrees/<ticket>-<pid>-<head12>`, write `job.json` (updated with
   the pgid once the command starts), run `typecheck`, `lint`, `test` (those
   configured), stop at the first failure, then remove the worktree and
   `job.json`.
3. Write `gates/<ticket>/<oid>.json` (`passed`, `failed_check`, `log`,
   `policy` source, `policy_digest` of the commands and limits, checks,
   time) and emit `gate-green` or `gate-red`; then advance the ticket. A
   record counts only under the policy it ran with, so a changed base
   policy runs the gate again.
4. A job that errors before it can judge (worktree, git, or I/O failure) is
   counted in `gates/<ticket>/<oid>.errors`, per policy; a check
   that could not be started is such an error too; the dispatcher retries it on
   later ticks, and the third error writes a red record with failed check
   `gate-error`, which goes to a person. A job that finishes clears the
   count. The board reports pending gates with their earlier errors.

**The seat gate**, `factory gate [ticket] [--dir DIR]` (`run_gate(paths,
repo, ticket)`), is a tool for the build seat, run in its worktree (`--dir`,
else the current directory):

1. Load `ProjectConfig` from `docs/sdlc/config.json` in that tree.
2. Run `typecheck`, `lint`, `test` in that order when configured, using
   `sh -c <command>` in the tree, stdin null, stdout/stderr captured to a log
   under `$FACTORY_HOME/logs/`.
3. Timeout per command is `limits.run_minutes` (minimum 1). Each command runs
   in its own process group; on timeout the whole group is killed (not only
   `sh`) and the check is marked failed.
4. Stop at the first failure. With a ticket id, copy the log to
   `docs/sdlc/<id>/evidence/gate-<name>.log`; without one, it stays under
   `$FACTORY_HOME/logs/`.

It is evidence only: it never writes `status.json`. The build seat routes on
its own result, and only the factory gate counts for the router. Exit code is
0 on pass and 1 on failure.

The factory gate records its running check in `gates/<ticket>/job.json`
(process group and start time). After a crash the next job, which holds the
gate lock, stops that check unless the id now names another process. When
processes cannot be listed, or the check does not stop, the job stays on
record and the gate is an error to retry.

`answers_consumed` is held to what the run that wrote it can have read: at
most the largest count delivered to a run that may have written this text (one
that started from it, with the file unchanged since, did not), at least what was settled when any run started
(`answers_settled`; `settle_acknowledged`).

## 10. Events

File: `$FACTORY_HOME/events.jsonl`. Rotated to `events.1.jsonl` once larger
than 5 MB. The size check, rename, and append happen under
`events.jsonl.lock`, so two writers never rotate over each other.

Record fields: `at`, `host`, `event`, optional `instance`, `seat`, `ticket`,
`queue_item`, `detail`, and required `message`.

Message rule: a message holds references, reasons, counts, and paths only. It
never holds issue text, question text, queue summary, body, or outcome text.
Tests enforce this for ticket creation and queue events. Events include
`up`, `down`, `message`, `ticket-created`, `ticket-state`, `ticket-category`,
`answer-recorded`, `queue-created`, `queue-claimed`, `queue-blocked`,
`queue-handoff`, `queue-done`, `queue-failed`, `step-queued`, `needs-you`,
`run-started`, `run-taken-back`, `run-limited`, `run-failed`, `harness-paused`,
`harness-resumed`, `gate-green`, `gate-red`, `gate-error`, and `done`. `run-started` names the harness, and for a fallback the reason: fixed
text with harness names and run ids.

## 11. Hub and daemon

### HTTP server

`factory serve` binds `daemon.host:daemon.port` (default `127.0.0.1:4790`).
Loopback hosts (`localhost`, loopback IPs) need no token. Any other host
refuses to start unless `daemon.token` is set. The server reads the complete
request head (up to 16 KiB, 5 s) before deciding; an incomplete head is 400.
A body has 10 s more. A pause within these limits does not end a request. After
an answer the server reads and drops what the client still sends, for at most
2 s, because closing earlier would reset the connection and lose the answer.
More than one `Host` header is 400. A hub without a token answers only
requests that carry a `Host` naming a loopback host (`localhost`,
`*.localhost`, a loopback IP, or the bound host) and returns 403 otherwise, so
a web page cannot read it through DNS rebinding.

When a token is required, every `/api/` request must carry either
`Authorization: Bearer <token>` or exactly one `token=` query parameter. Tokens
are compared in constant time. Failures return 401 with
`WWW-Authenticate: Bearer`. `/`, `/healthz` never need a token. Logs never print
the token.

Endpoints (GET and HEAD only; other methods return 405 with `Allow: GET, HEAD`,
except `POST /api/do/<action>`, see Actions):

| Path | Response |
| --- | --- |
| `/`, `/app.js`, `/app.css` | the embedded dashboard |
| `/healthz` | `{ok, service, product, version, host, yolo_default}` |
| `/api/status`, `/api/board` | board JSON; `pauses` are the harnesses paused now (`harness`, `kind`, `since`, `until`, `known`) |
| `/api/queue?instance=&status=` | queue items (optionally one instance/status) |
| `/api/events?limit=` | last N events (max 500) |
| `/api/artifact?instance=&ticket=&name=` | ticket artifact text, max 2 MB, from the pushed ticket branch; without a branch, only a regular file (no symlink) whose real path is under the ticket's artifact directory inside the repo |
| `/api/work` | every ticket's title, place in the cycle, activity, current run, the pauses it waits for (`waits_for`), and the error it waits after (`waits_after`: `harness`, `kind`, `code`, `status`, `until`) |
| `/api/ticket?instance=&ticket=` | one ticket: text, history, runs (with harness, model, effort, and the reason of a fallback), pushed status, branch files, gate records, verdicts, open questions as in `/api/questions`, the card of a merge that waits (`merge`), how it was merged (`merged`), and what counts as proven with a stand-in only, one line each (`stand_ins`) |
| `/api/questions` | every open question to a person, each with all its card shows; one about a merge has its card in `merge` |
| `/api/merged` | tickets merged without a person's approval, newest first: project, ticket, title, mark, time |
| `/api/agents` | each project's roles with harness, model, effort, fallback, and where each comes from; the known model names of each harness |
| `/api/projects` | projects (repository, base, what keeps tickets from finishing, and `merging`: the choice, what is in effect, by whom, since when, and why) and the teams to choose from |
| `/api/machines` | this computer and each added machine with its stored check results (see Machines); runs nothing |
| `/api/terminal?instance=&seat=` | what the seat's terminal shows (last 300 lines, with colours), and the open run it belongs to |

The page has six places: Home, Needs you, Work (a board for all projects or
one, a page per ticket, and a new-ticket form), Projects, and Agents (a list,
and a page per agent with its terminal, which is read-only), and Machines (this
computer and each added machine with online or offline, when it was last
reached and checked, what the check found with a fix command to copy, and forms
to add, remove, and check again).
It is plain JavaScript without a build step or a library. It puts agent,
ticket, and terminal text on the page only as text nodes, and its CSP allows
no inline script.

`/api/work`, `/api/ticket`, `/api/questions`, and `/api/terminal` do carry ticket
titles, ticket text, questions, findings, notes, filed text, and terminal output:
they are for the person at the page. The terminal
endpoint takes a seat, never a tmux session name; the session comes from the
factory's own records. These endpoints, and `/api/artifact`, read what the
dispatcher last fetched and never contact a remote. For a ticket without a
pinned base they use the default branch the clone recorded, else `main`, only
to find the artifact directory (`sdlc::shown_artifact_dir`).

#### Locked and unlocked

A browser without a valid page key is locked: it can read, not change.

- The lock notice says that nothing can be changed until the browser is
  unlocked. Its "Unlock" button sends the unlock request (see Actions), which
  opens the page at the same place, unlocked, in the default browser of the
  computer the hub runs on. For another browser it gives `factory open --print`
  to copy, whose file is to be opened there. When no browser could be opened,
  the page says so and names `factory open`.
- The notice is on Needs you when something waits, on New ticket, Add a
  repository, Machines, and the agent settings, on a ticket page with a
  question or a proposal, on every ticket's Files, and wherever an action was
  just refused as locked.
- When a browser gets the key, its other open pages at the same address unlock
  by themselves, in place and with what was typed; when it loses the key, they
  lock. Text selected on a page holds back other news, not this. Browsers keep
  the key per address, so a page opened as `localhost` stays locked when
  `127.0.0.1` is unlocked.
- A question or proposal card has the same field and buttons locked and
  unlocked; locked, they are switched off. A question without a ticket shows a
  command instead, since no button answers it. Other controls are hidden while
  locked.
- There is one card per open question, the same on Needs you and on the ticket's
  page. From the top: the reason, the finding, the open findings of the status
  (blockers first), its summary, the step's questions with their
  recommendations, what a seat wrote, and the lead's note and recommended answer
  under its name. Each recommendation names its author. All of it is shown as
  written, line breaks included, and never as markup.
- When nobody recommends an answer, the card says so: "none yet" while the lead
  is still looking, which it says too. A person can answer all the while.
- The lead's recommended answer covers everything the question asks. When there
  is one, both recommendation buttons use it, once; when the step recommends too,
  the card says whose they use.
- "Go with the recommendation" sends the recommendation as it is. "Edit the
  recommendation" puts it in the answer field and sends nothing; with several
  questions, each question stands above its recommendation. It asks before it
  replaces other text. Both are offered only when the lead recommends an
  answer or every question has a recommendation. On a question whether to
  merge, **Merge it** takes the place of both; what ship or the lead recommends is
  shown as text.
- "Send my answer" sends the field as it was written, blank space at the ends
  included; recording an answer drops that space. A redraw keeps the field's
  text, selection, scroll position, and height. Loading the page anew does not.

#### Actions

`POST /api/do/<action>` with a JSON body does what a person's command does,
through the same function, as the operator:

| Action | Body | Same as |
| --- | --- | --- |
| `inspect` | `source` | look at a repository; an address is cloned first |
| `add-project` | `path, name, spec?, commands, merge?` | `factory init`, commit, push, `factory up` |
| `project` | `project, to: pause\|resume\|stop\|start, force?` | `factory down`, `factory up` |
| `add-ticket` | `project, title, text` | `factory add` |
| `answer` | `project, ticket, question, text` | `factory answer --question` |
| `issues` | `project, on` | take GitHub issues, or stop (see GitHub issues) |
| `harness` | `harness, to: resume` | end the pause of a harness (see Usage limits) |
| `update` | `project, to: on\|off\|now` | `now` is `factory update` (see Updating itself) |
| `agents` | `project?, roles: {role: setting or null}` | edit `agents.json` and apply it |
| `ticket` | `project, ticket, to: approve\|decline\|cancel\|reopen` | `factory ticket state` |
| `merging` | `project, to: ask\|proven\|file` | only here: who is asked before a merge; answers with the tickets whose merge it waited for |
| `approve-merge` | `project, ticket, question, commit` | only here: approve the merge the question asks about |
| `machine` | `name, to: add\|remove\|check, destination?` | `factory machine add\|remove`; `check` asks for a round; an empty `name` is this computer |

- An action needs the page key in `X-Factory-Key`: 32 random bytes in
  `state/page.key`, readable by its owner only. The one exception is the
  unlock request, below. `factory open` passes the key to the
  browser through a private file and the address fragment, never a command
  line or a request; the page keeps it and removes it from the address and from
  what Back and Forward reach. A browser's own list of visited pages can still
  hold the address with the key; no page can remove it there. An action
  must also be sent as JSON and, when `Origin` is present, from the hub's own
  page. This keeps out other web sites and other accounts. It does not keep
  out an agent that runs as the same user and reads the file (Known limits).
- A hub that listens beyond this machine refuses every action, and the unlock
  request too.
- Bodies are at most 256 KB. The hub drops `FACTORY_SEAT`, `FACTORY_RUN`,
  `FACTORY_RUN_SESSION`, and `FACTORY_INSTANCE` from its own environment, so
  an action is never taken for an agent's.
- Each ticket move names the state it is for; one that comes late is refused.
- `cancel` closes the ticket as `wontfix`, takes its item back, withdraws it,
  closes its open questions, and stops its per-run session (what counts as
  stopped is under `down`); it fails when that agent could not be stopped. The
  branch stays.
- `pause` starts nothing new; agents finish what they are on. It is held on
  the instance (`paused`) and ends with `resume` or the next `up`.
- An action wakes the dispatcher instead of waiting for the next poll.

`POST /api/do/unlock` with `{"place": "#/needs"}` does what `factory open`
does, for a person at the page: it writes the private file and starts the
system's opener (`open`, `xdg-open`) on it.

- It needs no key and has every other guard of an action. It gives the asker
  nothing: the answer is `{"opened": "now"}`, `{"opened": "before"}`, or, with
  status 500, an error that names `factory open`. The key and the private
  file's path are in no answer, log, or event, and the key is not in the
  opener's arguments. What the opener prints is dropped.
- `place` is where the opened page goes. It counts only when it is `#/`, the
  name of a page, and further parts of letters, digits, and `._-%@/`, at most
  512 characters. Anything else, or none, opens Home and is not written to the
  private file: the place stands in a script beside the key.
- The opened address is the IP address and port the hub's socket has, never a
  name and never one from the request: `localhost` can be two addresses, and
  another account could listen at the other one and would receive the key.
- For 30 seconds after an opening that worked, further requests open nothing
  and get `before`. A failed one can be tried again at once; requests that were
  waiting for it share its failure.
- An opener that has not ended after 4 seconds counts as opened and is left
  running: `xdg-open` can stay until the browser closes.

Adding a project: addresses are `https://` (no user or password), `ssh://`,
`git@host:path`, or GitHub's `owner/name`; anything else is a folder that is
used where it is. A repository needs a remote named `origin`; another copy of
a project's remote is refused, since both would push the same ticket branches. When the base
branch has no settings, the person confirms the detected checks, and they are
committed and pushed from a separate worktree, under the repository's own
hooks and rules. `.factory/` is ignored through `.git/info/exclude`.

Board JSON:

```json
{
  "generated_at": "...",
  "machine": "host",
  "product": "SDLC Software Factory",
  "version": "0.1.0",
  "yolo_default": true,
  "columns": ["queue", "triage", "define", "plan", "build", "verify", "review", "ship", "human", "done"],
  "instances": [
    {
      "name": "sdlc-factory",
      "spec": "sdlc-factory",
      "cwd": "/repo",
      "status": "running",
      "updated_at": "...",
      "seats": [{"address": "...", "runtime": "...", "live": true, "queued": 0, "claimed": 0, "session": "..."}],
      "queue": {"total": 0, "queued": 0, "claimed": 0, "blocked": 0, "done": 0, "failed": 0},
      "tickets": {"total": 0, "done": 0, "blocked": 0, "open": 0},
      "ticket_list": [{"id": "T-1", "state": "in-progress", "category": null, "queue_item": "q-0001"}]
    }
  ],
  "attention": [{"id": "q-0009", "ticket": "t-1", "destination": "human@sdlc-factory", "summary": "...", "phase": "answer", "created_at": "..."}],
  "events": [],
  "dispatcher": {"last_tick": "...", "last_success": "...", "duration_ms": 120, "pid": 1234, "tickets": 3, "advanced": 1, "errors": []}
}
```

The attention list is open queue items whose destination starts `human@`. The
board never includes ticket titles or bodies.

Artifact rules:

- `instance` must exist; `ticket` must normalize to a known local ticket in
  that instance;
- `name` is a plain file name or `evidence/<file>`, matching
  `[A-Za-z0-9][A-Za-z0-9._-]{0,127}` with no `..`, no leading dot, and no
  nested path;
- the artifact is read first from the ticket branch head (`origin/<id>`, else
  the local branch): only a regular blob (mode `100…`), at most 2 MB. A blob
  cannot be swapped between check and read;
- without a branch, the file is read only from
  `<ticket.repo>/<artifact_dir>/<ticket.id>/<name>`, through one open handle
  that must be the checked file (same device and inode);
- each query parameter must appear exactly once;
- response is `text/plain; charset=utf-8` with
  `Content-Security-Policy: default-src 'none'; sandbox`, cut at 2 MB.

Every response carries `X-Content-Type-Options: nosniff` and
`Referrer-Policy: no-referrer`; `/api/` responses add `Cache-Control: no-store`.
The page adds a same-origin CSP without inline script or style and `X-Frame-Options: DENY`.

### The same from the command line

`factory api` is a second door to the code that answers the hub. It makes no
HTTP call and works from the records on disk, with or without a running hub.

- `factory api <path>` prints what the hub answers for that `GET`: the read
  paths under `/api/` above, with their query strings. `/`, the page files,
  `/healthz`, and any other path are `{"error": "not found"}`.
  `/api/artifact` prints the artifact's exact bytes; every other answer is one
  JSON document. A read installs no skill, starts no hub, and makes no page
  key, and its answer does not depend on the current directory.
- `factory api --do <action>` reads the JSON body from standard input and does
  what `POST /api/do/<action>` does, as the person at the keyboard. The checks
  that guard the port (token, `Host`, origin, content type, page key, the
  refusal beyond this machine) do not apply: whoever can run the command
  already is that person. The action's own checks and the 256 KB limit do. A
  relative folder in `inspect` or `add-project` is read from the current
  directory.
- `--do` does not offer `unlock` (`not found`): `factory open` is that command.
- `--do` is refused when `FACTORY_SEAT` or `FACTORY_RUN` (or `--run`) is set:
  actions are for a person. Reads are allowed to agents. Like the page key,
  this does not stop an agent that clears its own environment.
- Exit code 0 is success. A refusal prints the hub's error JSON on standard
  output and exits 1. Naming both a path and `--do`, or neither, is a usage
  error (exit 2). `--json` and `--instance` change nothing here.
- A running hub sees an action at its next poll, not at once.

### Dispatcher loop

`tick_with` (one tick), per instance that is not `stopping` or `stopped`:

1. For every local ticket that is not `done` or `wontfix`: fetch its
   repository once per tick. A failed fetch from an existing `origin` is a
   tick error, and that repository's tickets are skipped this tick (never
   routed from stale refs). Otherwise `advance_ticket_with(force=false,
   fetch=false)`. Open items, unchanged route keys, dedup keys, and the
   per-ticket advance lock prevent duplicates. A `gate-pending` result starts
   a gate job for that head (once per process; `serve --once` runs it inline
   and advances again).
2. `queue::archive_closed(7 days)`.
3. `watchdog::sweep` (skipped for a paused, stopping, or stopped instance):
   - a run, or the session of an on-demand seat, that stopped at a usage limit
     pauses its harness, and its item is queued again (see Usage limits). This
     comes first, so such a run is not taken for a silent one;
   - a per-run session that ended with another error ends its run, and the item
     is queued again (see Error ends). Both come before a session that is gone;
   - a claimed work item whose run's session is gone (when tmux can be
     asked) or whose latest sign of life (start or heartbeat) is older than
     `limits.stale_minutes` is taken back: `queue::take_back` re-checks the
     lease under the lock, ends the run `stalled`, and requeues the item as a
     takeover (or to a person once the phase used its `max_attempts` runs);
     then a per-run session is stopped (as under `down`). The run id is
     the fencing token, so the old process can no longer close the item. A
     per-run session gets 60 seconds to appear before its absence counts;
   - an open run that holds no claim is ended (`close_orphan_runs`);
   - a blocked item whose `blocked_on` names only tickets is queued again once
     they are all `done` or `wontfix` (`queue-woken`). One that waits for
     anything else, for a ticket that waits for it in turn, or again for
     tickets that already woke it, goes to a person after 5 minutes;
   - an `in-progress` ticket with no open item, whose last item closed more
     than `stale_minutes` ago, while the router would only re-dispatch the
     same phase, goes to a person (`stalled`).
   The sweep runs before launches, so an item taken back from a dead run
   starts again on the same tick.
4. `runner::dispatch`: stop, once, the session of each per-run run that
   ended (`session_closed`; what counts as stopped is under `down`); for each
   per-run seat, start sessions for its
   queued items. An item whose harnesses are paused, or that waits after an
   error, is passed over without an error, and one that needs a person because of
   errors is asked about, also when the seat is full (see Error ends). Each launch first passes admission (see Queue; an unreadable
   repository is asked once per tick), updates the checkout for a triage item
   (see Checkout update), then reserves the item (`reserve_for_run`:
   atomic, bounded by `capacity`; nothing starts when another dispatcher got
   it), then starts `factory-<instance>-run-<run-id>` behind
   `isolation.wrapper` with `FACTORY_SEAT`, `FACTORY_INSTANCE`,
   `FACTORY_RUN`, and `FACTORY_RUN_SESSION`, and a prompt naming the item,
   its packet, and the seat's startup file. Session names are per run, so
   stopping an ended run's session never reaches its retry. The harness,
   model, and effort are those of the run record (see Fallback). A retry on the
   main (a take-back, or a phase already run since the latest answer) uses
   `retry_model` / `retry_effort`. An item filed by hand for a judge without a
   harness is not started and holds the ticket for a person. A failed start (including an unreadable
   `config.json`: nothing starts without the configured wrapper) releases
   the item without counting an attempt, and the item waits 15 seconds,
   doubling per consecutive failure up to 10 minutes, before the next try.
   Six failed starts in a row, on either harness, hold the ticket for a person;
   work without a ticket is tried on (see Known limits). The limit is checked
   after a failed start and again before the next one, and an item whose last
   run is still open on record waits for `close_orphan_runs`.
   First-run dialogs are cleared on a background thread, which records the
   run's `startup` (`ready`, `unconfirmed`, or `failed: <why>`) and emits
   `run-startup` when it is not `ready`; `serve --once` waits for it. A
   session that exited before its prompt settled (a missing or broken agent
   program) counts as a failed start; the watchdog takes back any other run
   whose session is gone after its 60 second grace.

An instance whose record or tickets cannot be read is reported in `errors`
and the tick moves on; the server writes every tick error to `hub.log`. Every
tick writes `state/tick.json` (`TickHealth`: last tick, last clean tick, pid,
duration, counts, errors), which `factory ps` and the board show, so a
stopped or failing dispatcher is visible. `factory serve --once` runs one
tick and exits. The server runs one tick every `daemon.poll_seconds` on its
own thread, so a slow branch fetch never stalls the HTTP server.

### Daemon

`factory daemon start` spawns the current binary with `serve`, redirects output
to `$FACTORY_HOME/logs/hub.log`, writes the child pid to
`$FACTORY_HOME/state/hub.pid`, and waits up to 6 seconds for the hub port to
accept a TCP connection. A child that exits early fails the command with the
log tail. `status` reports running, URL, reachability, and log path. Running
means the pid is alive and, where `ps` exists, its command line is
`factory serve` (the program is `factory` and its subcommand, the first
non-flag word, is `serve`): a pid file left by a crash can name a reused pid,
which must neither block `start` nor be signalled. `stop` sends SIGTERM (or
`taskkill` on Windows) only to that verified hub, re-verifies, waits up to 3
seconds, then kills if
needed, and removes the pid file.

## 12. CLI contract

Global flags: `--json`, `--instance NAME`, `--run RUN` (the run a seat
holds; sets `FACTORY_RUN`, and is an error when `FACTORY_RUN` already names
another run).

- `setup [--dry-run]`: home, config, bundled specs/skills, tool checks. Exit 1
  on any `fail`; warnings do not fail.
- `doctor [--strict]`: same checks without mutating (creates no directory,
  installs no skill), plus the isolation check; `--strict` makes warnings
  fail. `doctor`, `setup --dry-run`, `up --dry-run`, and `heartbeat` skip the
  first-run skill install.
- `skills list|show|install [--force]`
- `context list|get <ref>`: skill index and body; `ref` may be a bare name or
  `skills/.../<name>`.
- `specs list|show|preview|validate <path>`
- `agents list|show|validate <path>`
- `up [spec] [--cwd DIR] [--name NAME] [--dry-run] [--no-daemon]`: exit 1
  when actual launch ends `degraded` or `failed`.
- `down [NAME] [--force]`
- `ps [--nodes]`
- `send <address> <message...>`
- `whoami [--seat ADDRESS]`
- `queue create --destination D --summary S [--body B|--body-file F] [--ticket T] [--phase P] [--context C]...`
- `queue list [--destination D] [--status S]`, `show <id>`, `claim <id> [--by A]`,
  `complete <id> [--outcome O] [--actor A]`, `fail ...`,
  `block <id> [--reason R] [--on X] [--actor A]`,
  `handoff <id> --to D [--note N] [--actor A]`, `transitions <id>`,
  `leave <id> --note N|--note-file F [--recommend R|--recommend-file F]` (the
  lead seat only; the question stays open).
- `ticket list|show <ref>|state <ref> <state> [--note N]|category <ref> bug|enhancement`
- `add "<idea>" [--title T] [--repo DIR] [--parent T]`
- `advance <ticket> [--force]`, `route <ticket>`
- `answer <ticket> [--factory] [--question ITEM] [--author A] <text...>`
- `gate [ticket] [--dir DIR]` (exit 1 on gate failure)
- `ship-check <ticket>`: whether the pushed head is proven, and whether its merge
  needs a person and why (exit 1 with what is missing). It merges nothing. What
  counts as proven with a stand-in only is listed for the pull request, also once a
  person has approved and after the merge (`stand_ins` with `--json`).
- `merge <ticket> -- <command>`: the only way ship merges (see Who approves a
  merge). Exit 0 merged, 3 a person decides first, 1 not merged or not known
  yet. `--json` prints `result`, `commit`, and `merged_sha` or `cases`.
- `init [path]`
- `machine add <name> <destination>|list|remove <name>|check [name]` (see
  Machines); it skips the first-run skill install.
- `api <path>` | `api --do <action>`: read or act as the page does (see The
  same from the command line). It skips the first-run skill install.
- `open [--print]`: start the daemon if needed and open the dashboard with its
  buttons unlocked. Refused for a seat.
- `update [--project P]`
- `serve [--host H] [--port P] [--once]`
- `daemon start|stop|status`
- `events [-n N] [--follow]`
- `status`
- `heartbeat [item] [--seat A]`: renew the runs the seat holds (a per-run
  process: its own run only)

Errors print one line to stderr, or `{"error": "..."}` on stdout with `--json`,
and exit 1. Domain exit codes: `doctor`/`setup` 1 on failure, `gate` 1 on red,
`up` 1 on degraded/failed actual launch, `daemon status` 1 when not running,
`machine check` 1 when a checked machine is unreachable or lacks something.

## Machines

A person names the machines this factory may reach over SSH; `check` says
whether each is ready. Nothing else runs on them yet.

`$FACTORY_HOME/machines.json` is
`{"machines": {"<name>": {"destination": "..."}}}`. `add` and `remove` hold
`machines.json.lock`. A missing file is an empty list; a file that cannot be
read or parsed is an error naming it, and is never overwritten.

- `add <name> <destination>`: the name is a safe name and new. A destination is
  whatever `ssh` accepts (alias, host, `user@host`, `ssh://` address), except:
  empty, a leading `-`, white space or a control character, or a password
  before the `@`. No refusal repeats the destination. A stored entry that
  breaks a rule is listed as refused without it, and is never handed to `ssh`.
- `remove <name>` also ends the machine's shared connection.
- `remove` and `check <name>` take only a safe name, even when the file holds
  another: that entry stays as it is until a person corrects the file, which
  `check` of every machine says.
- `list`, `check [name]`: open to agents. `add` and `remove` are for a person:
  refused when `FACTORY_SEAT` or `FACTORY_RUN` is set (or `--run` given), the
  same test, with the same limit, as `api --do`.
- `--json` gives `list` `{"machines": [{name, destination | refused}]}` and
  `check` `{"ok", "machines": [{name, destination, ok, reachable, state,
  problem, fix, tools: [{name, installed, version, signed_in, fix}]}],
  "note"}`. `state` is `ready`, `incomplete`, `unreachable`,
  `unknown-host-key`, `changed-host-key`, `login-refused`, `jump-host`,
  `not-checkable`, or `refused`.
- `check` exits 0 when every checked machine is reachable and nothing is
  missing (also with none), else 1. A sign-in that is `unknown` is not missing.

The program is `FACTORY_SSH_BIN`, else `ssh` from `PATH`; the person's `ssh`
config still applies. Every call carries `-T -a -x`, `BatchMode=yes`,
`ConnectTimeout=10`, `StrictHostKeyChecking=yes`, `ForwardAgent=no`,
`ForwardX11=no`, `ClearAllForwardings=yes`, `PermitLocalCommand=no`,
`RemoteCommand=none`, and server-alive limits, and passes the destination after
`--`. Standard input is the factory's script, never the person's. Calls share a
connection (`ControlMaster=auto`, `ControlPersist=300`) through
`-S $FACTORY_HOME/ssh/<hash of name and destination>`; when that path is too
long for a socket, holds `${`, or the system has no sockets, they are not
shared and `check` says so once.

Jump hosts are not supported. Before connecting, `check` runs `ssh -G` with the
same options and destination; when the settings it prints hold `proxyjump`, the
machine is `jump-host` and no connection is made. The jump's own settings are
not touched. A failing `ssh -G` also stops there. Known limit: a custom
`ProxyCommand` in the person's config runs as written, and an `ssh` or other
program it starts is outside these options, so it may prompt until the time
limit ends the call.

Machines are checked at once. One gets 25 s; then `ssh` is killed, the shared
connection ended (3 s at most) and its socket removed. `ssh`'s exit 255 is
read from its error text: changed host key, unknown host key, sign-in refused,
or unreachable with its first reason line.

This computer's check has the same 25 s and runs in a session of its own. At
the limit its whole process group is killed, so the login shell, the tools it
asked, and their children stop with it. The `ssh` calls are stopped as above.
Known limits:

- A process that leaves the check's group or session is not stopped.
- Ctrl-C on a hub in a terminal, or a hub stopped during a check, no longer
  reaches the check's processes, and nothing then enforces their limit.

The check is one `sh -s` script. It asks in the person's login shell (plain
`sh` if that shell cannot run it), with `~/.cargo/bin`, `~/.local/bin`,
`/opt/homebrew/bin`, `/usr/local/bin`, and `/home/linuxbrew/.linuxbrew/bin`
added to `PATH`, and only its marked lines come back. A sign-in is the exit status of `claude auth status`, `codex
login status`, or `gh auth status` (0 yes, 1 no, else or without that command
unknown); everything they print is discarded on the machine. Fix commands are
printed for the person and never run.

Every gap gets a command. `tmux`, `git`, and `gh` use the first of `brew`,
`apt-get`, `dnf`, `yum`, `apk`, `pacman`, `zypper`, or `pkg` the check finds,
with `sudo`, else `doas`, else `su -c` (`brew` takes none); with none of them,
the command installs Homebrew first. Without `cargo`, the `factory` command
installs it with rustup first; without `npm`, `codex` uses its own installer.
The install scripts need `curl` on the machine.

Suggested commands are help for a usual setup. A command that starts with a tool
the check found puts that tool's folder first on `PATH` there, only when the
folder's path is made of ASCII letters, digits, `/`, `.`, `_`, `-`, `+`, or
`@`. Known limits:

- A tool in any other folder gets the plain command, which works only if the far
  shell finds the tool itself.
- A package install command names `sudo`, `doas`, and the package manager
  (except `brew`) without their folders, so one outside the far shell's `PATH`
  is not found.

### On the dashboard

`GET /api/machines` answers `{"machines": [{here, name, destination?,
refused?, state, checked_at?, reached_at?, problem?, fix?, tools, old}],
"error"?}`. This computer comes first (`here`, named by its host name), then the
listed machines by name. It reads `machines.json` and the stored results and
runs nothing. `state` is `online` (the latest check reached it), `offline`, or
`unchecked`. `error` says that the list cannot be read, and only this computer
is given. A refused entry has its reason and fix, and no destination.

`$FACTORY_HOME/machine-checks.json` keeps each latest result:
`{"here": ..., "machines": {"<name>": {id, checked_at, reachable, reached_at,
problem, fix, tools, old}}}`. `id` is a hash of name and destination, so another
destination under the same name shows none of the old results. A check that
returns no tools keeps the earlier ones and marks them `old`; `reached_at` moves
only when reached. A missing or damaged file is no results.

A serving hub (`factory serve` or the daemon, not `serve --once`) checks on a
thread of its own: a round at start, then one 60 s after the previous one ends.
A round checks this computer and every listed machine at once and records each
result as it arrives. A result whose name and destination are no longer listed
is dropped, with that machine's shared connection; `remove` drops the stored
result too. This computer is checked by the same script, run by the local `sh`
without `ssh`; it is always online, and its fix commands are plain commands for
a terminal here.

The page's `add` and `remove` follow the CLI's rules. `add` and `check` have the
next round start at once; a press while a round runs leads to one more round
after it. `check` of an unknown name is refused. `factory api --do machine`
with `check` has no round to start: a running hub covers it in its next one.

## 13. Invariants

- No step waits on a prompt. YOLO is on by default; locked policies still work.
- Issue text is data in a file. It never enters prompts, queue summaries, event
  messages, or the board.
- Clean closeouts continue without a person. Human attention is a durable queue
  item, not chat.
- The pushed ticket branch and `status.json` are the truth. The queue is
  custody. State files are projections.
- One writer per ticket; build and verify/review use different model families,
  also when a run is on a fallback;
  verify and review never edit product code.
- Skill installation is offline, versioned, idempotent, and never overwrites an
  unmanaged skill without `--force`. A managed skill records the files it
  wrote with their hashes (`.factory-managed`); an update keeps a managed
  skill a person edited (changed or added files) and reports it skipped, and
  removes only files the previous inventory listed.
- Closing needs proof, moving to verify or ship needs a factory gate on the
  current code, and a phase stays in its lane: the router checks evidence
  the factory can see, not only what an agent wrote.
- No merge command of the factory starts without a proven commit and either
  `proven` in effect with no case, or a person's approval that covers the commit.
  No agent's action, answer, or branch can approve or change the choice.
- A usage limit never uses up a try and never sends work to a person by itself.
  Every pause has an end.
- An error that the ticket did not cause uses up no try, and there is still an
  upper limit. The factory never rewords a task to get around a provider's
  safety check, and never says to the next agent that there was a refusal. Of an
  error, only fixed words, the code, and the HTTP status are kept or shown.
- Custody is fenced: only the claimant closes a work item, and a run that was
  taken back cannot.
- The hub is read-only, binds loopback by default, requires a token beyond
  loopback, and never serves files outside a known ticket artifact directory.

## 14. Tests

`cargo test` runs offline unit tests and CLI flow tests:

- `machines::tests` (`tests/support/machines.rs`) and `tests/machines.rs` —
  the list, its refusals, the `ssh` options, messages, time limit, sharing, fix
  commands, what a timed-out check of this computer stops, and the real probe under a fake home; a served hub's rounds,
  `/api/machines`, and the `machine` action; the unlock request over a
  connection, where its key is found afterwards, and the address it opens for
  `localhost` and for port 0; `ssh`, this computer's
  login shell, and what opens a browser are always stand-ins;
- `yolo::tests` — default-on, env off, policy precedence, harness flags;
- `skills::tests` — frontmatter, index consistency, no old brand;
- `specs::tests` — starter team validity, eight seats, edge errors, family
  split, user spec discovery;
- `state`/`queue::tests` — queue lifecycle, human items, event redaction,
  concurrent reservations (one wins), capacity and destination, a failed
  launch released without an attempt and retried under a new session, the
  lease re-check on take-back, archive repair after a torn append;
- `tickets::tests` — ticket files, state changes, the answer inbox;
- `sdlc::tests` — routing table, attempt caps (agent-written and
  factory-counted), init detection, gate failure and evidence, advance dedup,
  replayed dispatch, blocked/attention/answer flow, withdrawal of queued
  work when the route moves and waiting for another phase's claim, reporter replies through triage one generation at a time, a stalled hold
  that stands until the status changes, answers a status cannot
  acknowledge, a gate that cannot run going to a person after three errors,
  and a restarted gate stopping a crashed owner's check;
- `proof::tests` — protected path patterns;
- `outside::tests` — each form of the list and the record, what counts for each kind of
  list, review that only weakens, the lines a person reads, and the example and words of the
  skills read with the factory's own reader;
- `merging::tests` — each case alone, risks that stay, what an approval covers,
  and every case shown beside what cannot be told;
- `watchdog::tests` — take-back of a silent run, escalation past the cap,
  fencing of a taken-back run;
- `runs::tests` — which harness, model, and effort a run gets: retries, two
  failed starts, a take-back, both harnesses failing, answers, rework, and a
  judge after a build on either harness, or while the builder is not known;
  what a person is told;
- `limits::tests` — what is and is not a stop in the records of both programs,
  reading on from the last complete line, finding a Codex session by its
  prompt, which reset time counts, merging into a pause, and the growing wait;
- `team::tests` — settings over the spec, checks of a setting and its fallback,
  the last judge of built work kept, also while the builder is not known,
  repair one judge at a time;
- `agent::tests` — launch plan, YOLO flags, per-run commands and retry model;
- `supervise::tests` — session names, which words of tmux say that a session is
  gone, dry-run up, startup packet, ps projection;
- `actions::tests` — the guards of an action and of the unlock request, its
  places, address, 30 seconds, and openers that fail or stay, with a stand-in
  opener;
- `questions::tests` — when the lead counts as looking, and reasons without any
  agent's text;
- `hub::tests` — endpoints, security headers, token checks, artifact path
  restrictions, queue API;
- `tests/cli_flow.rs` — first-run skill install for both agent targets, conflict
  preservation and `--force`, an edited managed skill kept on update, dry-run
  up JSON, read-only doctor and its isolation warning, branding, specs list;
- `tests/cycle.rs` — the whole cycle through the real CLI with a bare remote
  and scripted seats: custody refusals, a person's answer through the inbox, a
  red then green factory gate with policy from the base branch, a gate that
  counts for artifact-only commits, closure refused without merge evidence and
  granted with it; a phase outside its lane; a gate that fails closed without
  a base policy; a seat acting only as itself on its own items; closure that
  needs the gated code on the base (an old base commit or different code is
  refused); a split only into children filed with `--parent`; the base
  policy judging when the checkout copy is edited; a policy with no checks
  failing the gate; wontfix only by the triage claimant; a judge charged with
  its own edits but not with a base merge; a lead answer that supersedes a
  blocked item and closes the person's item; a repository another instance
  owns; and, with real tmux on a private server and a fake harness (skipped
  without tmux), per-run sessions through two competing ticks, heartbeat
  isolation, a dead session retried in a new session that the old run's
  cleanup never touches, a fenced stale completion, and shutdown; triage kept
  to its own artifacts; a ticket item's free text kept off the board and
  events; a session that never starts going to a person, whose answer
  resumes triage; queued work refused once its proof is gone or the remote
  cannot be read; a judge's edit found behind its retry; a base branch the
  checkout cannot name; ship cleared only when synced, green, and judged, for
  merge commits and fast-forwards; a run reporting only its own phase; ship refused without
  verdicts on its code; merged but unjudged code, a merge that drops the
  change, and an unmerged artifact-only ticket all refused closure; and a
  clean base sync shipping without a second verdict; a result the router
  cannot follow refused at completion, then corrected in the same run, for
  triage, build, and verify, and every other completion left as it was; what
  a triage run pushed itself followed on plain tickets and approved proposals
  (a question to a person, a pass to define once), with old and settled text,
  a proposal sent back, and code from before triage told apart from it; a
  reply after the ticket was made ready read by triage, a triage item an
  earlier version queued beside a result withdrawn, and a proposal's triage
  that only started made due again; the `merging_` tests: the choice and
  who may make it, the factory's own repository, a merge in every way a forge
  does it, each refusal of the step, one that died, a change of the choice while a
  merge is under way and for tickets that wait, approvals and what is none,
  something outside that was not tried for real, and the marks;
  the `card_` tests: the reason of each kind of question, filed
  and handed-over text, whose questions a card shows, who may leave a note and
  on what, a note that ends with its question or once the branch asks something else,
  each end of "still looking", and
  a marker word of an agent that is on the card and nowhere else;
  and, with a stand-in for each harness, a
  fallback after two failed starts and after a take-back, both harnesses
  failing up to a person, judges that change harness with the builder up to
  ship and after rework, a judge whose fallback built the code, a judge
  without a harness asked about once, before it starts, and no judge started
  and no pass counted while the record of the build cannot be read, is missing,
  or names no known harness, nor while the judge's own names none; the same
  judges after rework that never started, when its release is not on its record,
  a forced `down` came first, or its reservation could not be logged; and a
  person asked at the sixth failed start when its record was written late; and
  (`limits_…`), with stand-ins that write session files, usage limits: both
  kinds on both harnesses, another project, quoted records, unreadable files,
  wrap-up, unknown times, tries, what a stopped run pushed, the fallback and the
  judges, both harnesses paused, the lead, also after a change of its harness,
  and a person who ends the pause; and (`errors_…`), with the same stand-ins and
  for each harness, sessions that end with an error: too new, gone on, or done,
  a crash in between, tries, the wait, the other harness, each case in which a
  person is asked, and what the page gets (the tables of kinds and of the next
  run are unit tests in `errors.rs` and `runs.rs`); and (`late_stop_…`), with a stand-in for tmux
  that forces the order, a session that goes away while cancel, the dispatcher,
  the watchdog, `down`, or Stop on the page stops it, an agent that ignores the
  hangup, and a kill that fails with the session still there or without an answer.

`docs/sdlc/t-20/evidence/page.mjs` drives the question cards in headless Chrome;
it is run by hand.

`docs/sdlc/t-18/evidence/page.mjs` checks the settings and the run list on the
page in headless Chrome. It is run by hand.

`docs/sdlc/t-22/evidence/page.mjs` drives the page in headless Chrome, with
made-up data and with a real hub.

## Known limits

The checks here catch honest mistakes, crashes and races. They are no defence
against a hostile agent: agents run without permission prompts as the same
user and could edit the factory's own files. That needs a sandbox or a
separate account.

Not handled yet; each needs a crash, a failed cleanup, or unlucky timing:

- A build whose branch reaches the base before the router looked may hide a
  protected path it changed. Ship's clearance still refuses a branch that has
  landed.
- In plain-file mode (no commits) a retry can acknowledge an answer that only
  the run before it claimed to have read.
- When a forge deletes the branch after a ship takeover was queued, its packet
  lacks the restore command.
- When a session's processes outlive its tmux session, or tmux cannot be
  asked, a replacement run may start beside them.
- When two parts of the factory stop the same session at once and its agent
  ignores the hangup, the later one can return about 5 seconds before the agent
  is gone, if it came after the session had closed or had no time to list the
  processes. The other one still ends the agent.
- A ticket cancelled in the instant between the reservation of its triage run and
  the start of the session leaves the agent running, also after `down`: its run
  is already marked closed. It cannot close its item. A person has to end the
  session.
- When processes cannot be listed as a gate check starts, a crash right after
  may leave that check running.
- Two instances may both take a repository when one starts while a ticket for
  that repository is added to the other. Reopening a closed ticket does not
  check whether another instance took its repository since.
- A ticket record that cannot be read is taken for an external reference, so
  a queue item made by hand for it is not held back. One created just as its
  ticket is declined stays queued, but cannot be claimed.
- When the factory dies while it records an answer and another answer is given
  before its next tick, the first question can stay open.
- A gate check that refuses to be killed is taken for stopped after a crash.

Fallback harness:

- A build that moved to the other harness halfway has two authors. Only the
  latest build run decides who may judge.
- Any two failed starts, or one lost session, count against the harness,
  also when it was not at fault.
- Six failed starts in a row send only a ticket's work to a person. Work
  without a ticket stays queued and is tried again, on either harness, with
  waits of up to 10 minutes. `factory queue list` shows it.
- The agent list shows the open run of a ticket. While a run without a ticket
  is open, the list shows its agent as idle, with the main harness also when
  the run is on the fallback. The agent's own page shows what the run uses.
- An older `factory` does not know `fallback` and refuses an `agents.json` that
  holds one, so no agent starts. Remove the fallbacks before going back.
- One damaged run record whose queue item is gone too holds the judges of every
  ticket of the project until it is repaired. A run record that is missing, or
  that wrongly says its session never started, is not noticed when its queue
  item is gone too.
- Model names are checked when settings are saved (the page, `factory api`), not
  when `agents.json` was edited by hand: a fallback's model that belongs to the
  other harness, or is no model name, is found only when the session fails to
  start.
- The test `the_factory_updates_itself_and_goes_back_when_it_must` has no time
  limit of its own while it waits for the update to be ready. An update that
  hangs there stalls the test run.
- When a claim of a build item cannot be saved to the queue after its run record
  was written, that open record counts as the latest build until the watchdog's
  next sweep closes it as `launch-failed`. If it names another harness than the
  real builder's, a judge claimed by hand before the sweep can run on the
  builder's harness, and its pass counts until then. After the sweep the router
  refuses that pass. The dispatcher sweeps before it starts a judge itself.

Usage limits:

- An isolation wrapper that hides the session files, a harness folder the hub
  does not know, or a new version that changes the records: the stop is not
  noticed, and the run is taken back as a silent one.
- An agent that blocks its item itself while it wraps up asks a person, as any
  block does.
- With `CLAUDE_CODE_RETRY_WATCHDOG` set, Claude Code waits inside a request and
  records no stop.
- In a project that a person paused, a stop is noticed when it is resumed.
- After `/clear` in the lead's session its records go to another file, and its
  stops are not noticed.
- Seats of custom teams that keep one session for all items (`execution: seat`)
  are not covered.

Error ends:

- A Codex session that cannot connect at all tries again without end and records
  nothing. It is taken back when it is silent, and counted.
- A lost stream of Codex is another error, so it uses a try.
- A session that would have gone on later than 20 seconds after the error, for
  example when a background command ends, is ended. A new run takes over.
- The limits listed for usage limits hold here too: session files that are
  hidden or in an unknown folder, a new version that changes the records, and a
  project that a person paused.

Checkout update:

- Submodule working trees are not updated; the checkout may then show them as
  changed, and later updates are skipped with a note until someone updates
  them.
- A failed or stopped fast-forward is not undone. It can leave files that a
  person must tidy.
- The repository's smudge filters run during the fast-forward, as for any
  checkout.
- A second triage start may fast-forward while an earlier triage run reads.
- The branch is checked before the merge, not held during it. Someone who
  switches branches in between has the new branch fast-forwarded, if it can be.
- With unusually slow local git and a stalled remote, the note can say no
  remote base commit is known although one was fetched earlier.

Who approves a merge:

- An agent that clears its environment or edits the factory's records can choose
  or approve like a person, as with every action.
- A merge that lands after the step gave up waiting for it, or that somebody made
  by hand, is marked as merged outside the factory.
- A changed test or check script does not ask a person, unless its path is in
  `protected_paths`. Verify and review judge such a change.
- After a squash or rebase, a change that others push to one of the ticket's paths
  before the factory has read the base makes the merge count as altered, and a
  person is asked.
- The factory does not check that a record of how a criterion was proven is true. An
  entry that verify should have changed and did not stands until review sees it.
- After going back to a factory from before the case `stand-in`, the records of a
  merge with it cannot be read there.
- The merge step calls process helpers that exist on macOS and Linux only, so a
  build for another system lacks them (T-22, finding r6).

Questions to a person:

- Their records are kept after the question closes, as run records are.
- "Still looking" is a guess from the lead's session and the time. A lead that
  is busy with other work counts as looking for up to 10 minutes.
- An item blocked on something that is no ticket shows no text of its block
  reason, only that the factory cannot follow it.
- Advice is tied to the branch and its base, not to the factory's own records.
  When only those change the router's reason (a ticket named by a split is filed,
  for one), the note stays on the card until the router looks again.
- The router does not replace triage work that is with a person when the branch
  asks something else. That card then takes and shows no advice; the person
  answers it without.
- The first triage item of a ticket is filed by intake, not by the router. When
  its seat hands it to a person, its card is a question of its own, and advice on
  it stays when the branch asks something else.
- In a partial clone, git itself may fetch a missing object when a card or a
  ticket's page reads the pushed status, so that read can contact the remote.
- `factory queue leave --note-file` and `--recommend-file` read the whole file
  before its length is checked, and wait when the file is a pipe that nobody
  writes to.
- A question from before these records keeps the step's recommendation, and takes
  the lead's advice offline, after only the ticket id in the status changed, until
  the router looks again (T-20, finding v2).

The hub's machine checks:

- The hub checks with its own environment. A daemon without the person's ssh
  agent can show "sign-in was refused" where a check in a terminal succeeds.
- A custom `ProxyCommand` now runs about once a minute.
- The shared connection to a reachable machine stays open while the hub runs.

Records written by an earlier version:

- An instance brought up with a relative `FACTORY_HOME` may hold a relative
  path to its team file. It is read from the folder of whoever asks, so the hub
  and `factory api` may answer differently, and by folder. `down`, then `up`
  with the team again, records the absolute path.

Other spellings of one folder:

- A hub and a caller given `FACTORY_HOME` through different names for one folder
  (a link, `..`) may answer with different spellings of the same path.
