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
| `src/tickets.rs` | local tickets, ticket files, answers |
| `src/sdlc.rs` | project config, `status.json`, routing, advance, gate |
| `src/agent.rs` | harness launch plans and startup prompts |
| `src/supervise.rs` | `up`, `down`, `ps`, `send`, `whoami`, tmux, nudges |
| `src/hub.rs` | board JSON, HTTP server, auth, artifact serving, dispatcher tick |
| `src/service.rs` | background hub start/stop/status |
| `src/checks.rs` | `setup` and `doctor` reports |
| `build.rs` | embeds `skills/` and `specs/` as `bundled::BUNDLED_FILES` |
| `src/web/dashboard.html` | read-only board page |

## 4. Home layout and config

```
$FACTORY_HOME/                     # default ~/.factory
  config.json                      # optional UserConfig
  skills/                          # canonical installed skills + markers
  specs/factories/<name>/          # user factory specs
  specs/agents/<name>/             # user agent specs
  instances/<name>/
    instance.json                  # InstanceState projection
    queue.json                     # durable queue + history
    queue.json.lock                # short-lived lock file
    tickets/                       # <id>.json, <id>.md, .next
    packets/                       # task and attention packets (paths only)
  logs/                            # gate logs, hub.log
  state/hub.pid                    # daemon pid
  events.jsonl                     # append-only event stream
```

`UserConfig` (`config.json`):

```json
{
  "daemon": {
    "host": "127.0.0.1",
    "port": 4790,
    "token": null,
    "poll_seconds": 15
  }
}
```

Environment variables:

| Variable | Meaning |
| --- | --- |
| `FACTORY_HOME` | state directory; default `~/.factory` |
| `FACTORY_YOLO` | launch posture switch; on unless `0`/`false`/`no`/`off` |
| `FACTORY_SEAT` | calling seat address for `whoami`, queue defaults, events |
| `FACTORY_INSTANCE` | default instance when `--instance` is absent |
| `FACTORY_HOST` | host label in state and events |
| `FACTORY_SKILLS_AUTO` | `0` disables first-run auto install |
| `FACTORY_CLAUDE_SKILLS_DIR` | override the Claude Code skill target |
| `FACTORY_AGENTS_SKILLS_DIR` | override the shared agents skill target |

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
version and covers every bundled skill.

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

Validation (`specs::validate_factory`):

- safe lowercase names; unique pods, members, and addresses; at least one pod
  and one member per pod;
- `culture_file` exists when named;
- every `agent_ref` resolves;
- every edge kind and endpoint exists;
- every seat policy parses;
- every profile exists, every named skill exists, every guidance file exists
  and is non-empty;
- when build and verify/review seats exist, their runtimes differ. The starter
  team uses Claude Code for build and Codex for verify and review.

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
`assurance` (verify, review). `CULTURE.md` sets the team contract. Each agent's
`guidance/role.md` states ownership, prohibitions, commands, done condition,
and escalation. The factory never hardcodes seat guidance; it comes from specs.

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
| `claude-code` | `--dangerously-skip-permissions` | `--permission-mode acceptEdits` |
| `codex` | `-s danger-full-access` | `-s workspace-write` |

Claude launches also set `CLAUDE_CODE_DISABLE_ALTERNATE_SCREEN=1`. A model is
passed only when configured (`--model` for Claude, `-m` for Codex). The binary
program is `claude` or `codex`; missing binaries are reported by `doctor` and
by a failed launch.

### `factory up`

1. Resolve cwd, load and validate the factory spec.
2. Check that an existing instance with the same name is not running.
3. Resolve every seat (runtime, skills, guidance).
4. Build each launch plan and startup packet in memory.
5. `--dry-run` returns the plan without writing files, installing state, or
   starting tmux.
6. Actual run: ensure skills, require tmux, and stage in the repository:
   - `.factory/instances/<instance>/CULTURE.md`;
   - `.factory/instances/<instance>/seats/<local>/startup.md`;
   - `.factory/guidance/<local>/<filename>` for each guidance file.
7. Save `InstanceState` with seats `starting`.
8. For each seat: `tmux new-session -d -s <session> -c <cwd> <command>`, wait
   900 ms, then send the startup prompt with `tmux send-keys -l` and Enter.
9. Mark each seat `running` or `failed`; instance status is `running` when all
   succeed, `degraded` when some fail, `failed` when none start.
10. Emit `up`.

Session name: `factory-<instance>-<pod>-<member>`, restricted to alphanumerics,
dash, underscore; if longer than 56 characters, truncated and suffixed with a
hash. Startup path in `SeatState` is repository-relative.

Startup packet contents: identity, repository, culture and guidance paths,
runtime/model/policy, skill list with `factory skills show <name>`, inline role
guidance, first actions (`whoami`, queue list, claim, read packet, work, commit,
push, complete, advance), and the non-negotiable rules (issue text as data, no
prompt waits, autonomous default, pushed branch is truth). It contains no issue
text.

### tmux truth

`ps` calls `tmux has-session` per seat when tmux is available. A seat is `live`
only when its session exists. When tmux is missing, the report says so and
`live` is false; the recorded status is shown separately. `instance.json` is a
projection, never proof.

`down`:

- refuses when claimed queue items exist unless `--force`;
- `--force` releases claimed items by handing them back to the same destination
  as queued, naming `operator` and a note, so dropped custody is visible;
- kills each live session and marks seats and instance `stopped`;
- keeps queue, tickets, packets, and events.

`send` resolves the seat, requires a live tmux session, and types the message
plus Enter. It is a nudge, not custody. `nudge_item` is a best-effort short
message naming a queue item; it returns false when tmux or the session is
absent and never fails the caller.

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

- Mutations take a short exclusive lock (`queue.json.lock`, `create_new`, 5 s
  wait) and write atomically through a temp file and rename.
- IDs are `q-0001`, `q-0002`, ...; `next_id` is recovered from existing items
  when missing.
- Destinations resolve to `human@<instance>` or a canonical seat address using
  the instance state. Unknown addresses fail.
- `claim` accepts `queued` or `blocked`, rejects closed items, rejects a second
  different claimant, and is idempotent for the same claimant. Human attention
  items cannot be claimed.
- `complete` / `fail` close any open item. For normal work the expected order
  is claim then complete; for a human item, `answer` resolves it as `operator`.
- `block` records reason and blocker without closing the item.
- `handoff` changes destination, sets status `queued`, clears claimant and
  block fields, and appends history. Handoff can target another seat or
  `human`.
- Every create, claim, block, handoff, complete, and fail appends one event
  line. Events name item id, destination, ticket/phase reference, and actor;
  they never copy summary, body, or outcome text.

Human attention items use destination `human@<instance>`. `answer_and_advance`
closes open human items for that ticket with outcome "answered by person" or
"answered by factory".

## 9. Tickets and the SDLC contract

### Local tickets

Stored in `$FACTORY_HOME/instances/<instance>/tickets/`:

- `<id>.md` — issue text, quoted as data; the only place agents read it;
- `<id>.json` — metadata: id, title, state, category, repo path, timestamps,
  queue item, queued phase, last route key, answer-pending flag, history.

IDs are `t-1`, `t-2`, ...; references are `T-1`, `T-2`, ...; `#1` and `1`
normalize to `t-1`.

Ticket states: `needs-triage`, `needs-info`, `ready-for-agent`, `in-progress`,
`ready-for-human`, `blocked`, `done`, `wontfix`.

`factory add`:

1. Resolves the repository (git root or explicit `--repo`).
2. Writes the title/body to `<id>.md` (never into queue or events).
3. Creates the ticket JSON in `needs-triage`.
4. Creates one triage queue item for the seat with member/role `triage`, with
   summary `Triage T-1` and `body_file` pointing at the ticket file.
5. Emits `ticket-created` with reference only.

Triage seats set `category` and `state` with `factory ticket category` and
`factory ticket state`; those commands clear the last route key so the next
`advance` routes from the new state.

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

`factory init` detects commands (package.json scripts with lockfile package
manager, Cargo, Makefile targets, pyproject pytest), writes the file if absent,
and never commits. If the file exists, it validates and leaves it unchanged.
`gates.define` and `gates.merge` default to `auto`: clean work continues without
a person. Routine human gates are answered by the factory under
`factory-human`.

### status.json

Located at `<repo>/<artifact_dir>/<ticket-id>/status.json`. Fields:

- `ticket`, `phase`, `status` (`running`, `pass`, `fail`, `blocked`), `next`
  (phase, `human`, `done`);
- `summary`, `artifact`;
- `attempts` map of phase to started runs;
- `run` (id, agent, model, host, timestamps, extra);
- `findings` (id, severity, title, evidence, open);
- `questions` (id, question, recommendation, why_human);
- unknown fields are preserved through `extra`.

The phase contract, claim/takeover rules, artifact directory contents, and
routing table are bundled in the skills `factory-sdlc-contract` and
`factory-guide`.

### Router and advance

`route_status(status, config, ticket_state, answer_pending)`:

- No status:
  - `needs-triage` → triage;
  - `needs-info` → waiting on reporter;
  - `ready-for-human` / `blocked` → human;
  - `done` / `wontfix` → done;
  - otherwise → define.
- `running`: same phase with `takeover`, unless attempts reached the cap
  (then human, attempt-cap).
- `next == done` → done.
- `blocked` or `next == human`:
  - if an answer is pending (flag set, or `answers.md` is newer than
    `status.json`), resume the blocked phase;
  - `needs-info` waits on the reporter;
  - otherwise human.
- `pass` / `fail`: resolve `next` (or the default for that phase/status). The
  next phase must be one of the six phases or triage. Attempts for the next
  phase at or above `max_attempts` route to human with reason `attempt-cap`,
  unless an answer is pending.
- Unknown status, unknown next, or invalid running phase routes to human with
  an explicit reason.

`advance_ticket(instance, ticket, force)`:

1. Load instance, ticket, project config, `status.json` raw text, and detect
   malformed JSON.
2. Compute the route and a route key from raw status, ticket state, pending
   answer flag, and route identity.
3. Handle route:
   - **done**: set ticket state `done`, clear queued phase, emit `done` once;
   - **waiting**: return `waiting`, no queue change;
   - **human**: reuse an open human item if present; otherwise write a brief
     packet with reason, repo, artifact/status paths, and questions with
     recommendations, create one `T-<n> needs a person` human item, set ticket
     `ready-for-human`, emit `needs-you`, and nudge the lead if live;
   - **triage**: reuse an open triage item; otherwise create `Triage T-<n>`
     pointing at the ticket file;
   - **phase**:
     - reuse an open item for the same ticket and phase;
     - if `force` is false and the route key equals the last route key, return
       `already-queued` with reason "no new status" (prevents loops when a seat
       completes an item without updating status);
     - otherwise write a task packet (paths, skill names, route, takeover and
       answer notes, rules, done condition; no issue text), create the queue
       item for the role's seat, set ticket state `in-progress`, store queue
       item and route key, clear answer-pending, emit `step-queued`, and nudge
       the seat if live.

Outcomes: `queued`, `already-queued`, `waiting`, `human`, `done`.

`route_for_ticket` performs the read-only version for `factory route`.

### Answers

`factory answer <ticket> [--factory] [--author NAME] "<text>"`:

1. Appends to `<repo>/<artifact_dir>/<ticket-id>/answers.md`:
   - person: `## <author> at <time>` and `<!-- factory:human-answer -->`,
     followed by the words verbatim;
   - factory: `## The factory, for the operator (<author>) at <time>` and
     `<!-- factory:answered -->`.
2. Sets ticket `answer_pending`, clears the last route key, and moves
   `ready-for-human`/`blocked` to `in-progress`.
3. Closes open human queue items for the ticket as `operator`.
4. Calls `advance_ticket` so the blocked phase is queued again.
5. Emits `answer-recorded` with reference and author kind only.

A newer answer resets the blocked phase in the phase contract and is relayed
verbatim. The lead seat answers routine blocks from written authority and
records them as the factory's; a person's answer always wins.

### Deterministic gate

`run_gate(paths, repo, ticket)`:

1. Load `ProjectConfig` from `docs/sdlc/config.json`.
2. Run `typecheck`, `lint`, `test` in that order when configured, using
   `sh -c <command>` in the repo, stdin null, stdout/stderr captured to a log
   under `$FACTORY_HOME/logs/`.
3. Timeout per command is `limits.run_minutes` (minimum 1). On timeout kill
   the child and mark the check failed.
4. Stop at the first failure. With a ticket id, copy the log to
   `docs/sdlc/<id>/evidence/gate-<name>.log` and update `status.json`:
   - `phase: build`, `status: fail`, `next: build`;
   - `summary: "Deterministic gate failed: <command>"`;
   - replace any finding with id `gate` by a blocker finding pointing at the
     evidence path.
5. A passing gate writes nothing to the repository. Without a ticket id, a
   failed log stays under `$FACTORY_HOME/logs/`.

Exit code is 0 on pass and 1 on failure. `status.json` writes happen in the
working tree; the build seat commits and pushes them per the phase contract.

## 10. Events

File: `$FACTORY_HOME/events.jsonl`. Rotated to `events.1.jsonl` once larger
than 5 MB.

Record fields: `at`, `host`, `event`, optional `instance`, `seat`, `ticket`,
`queue_item`, `detail`, and required `message`.

Message rule: a message holds references, reasons, counts, and paths only. It
never holds issue text, question text, queue summary, body, or outcome text.
Tests enforce this for ticket creation and queue events. Events include
`up`, `down`, `message`, `ticket-created`, `ticket-state`, `ticket-category`,
`answer-recorded`, `queue-created`, `queue-claimed`, `queue-blocked`,
`queue-handoff`, `queue-done`, `queue-failed`, `step-queued`, `needs-you`,
and `done`.

## 11. Hub and daemon

### HTTP server

`factory serve` binds `daemon.host:daemon.port` (default `127.0.0.1:4790`).
Loopback hosts (`localhost`, loopback IPs) need no token. Any other host
refuses to start unless `daemon.token` is set.

When a token is required, every `/api/` request must carry either
`Authorization: Bearer <token>` or exactly one `token=` query parameter. Tokens
are compared in constant time. Failures return 401 with
`WWW-Authenticate: Bearer`. `/`, `/healthz` never need a token. Logs never print
the token.

Endpoints (GET and HEAD only; other methods return 405 with `Allow: GET, HEAD`):

| Path | Response |
| --- | --- |
| `/` | embedded dashboard HTML |
| `/healthz` | `{ok, service, product, version, host, yolo_default}` |
| `/api/status`, `/api/board` | board JSON |
| `/api/queue?instance=&status=` | queue items (optionally one instance/status) |
| `/api/events?limit=` | last N events (max 500) |
| `/api/artifact?instance=&ticket=&name=` | ticket artifact text, max 2 MB |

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
  "events": []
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
- the file is read only from `<ticket.repo>/<artifact_dir>/<ticket.id>/<name>`;
- each query parameter must appear exactly once;
- response is `text/plain; charset=utf-8` with
  `Content-Security-Policy: default-src 'none'; sandbox`, cut at 2 MB.

Every response carries `X-Content-Type-Options: nosniff` and
`Referrer-Policy: no-referrer`; `/api/` responses add `Cache-Control: no-store`.
The page adds a same-origin CSP and `X-Frame-Options: DENY`.

### Dispatcher loop

`tick_all` lists every instance and every local ticket that is not `done` or
`wontfix`, and calls `advance_ticket(force=false)`. Open items and unchanged
route keys prevent duplicates. `factory serve --once` runs one tick and exits.
The server runs one tick every `daemon.poll_seconds` while serving connections.

### Daemon

`factory daemon start` spawns the current binary with `serve`, redirects output
to `$FACTORY_HOME/logs/hub.log`, writes the child pid to
`$FACTORY_HOME/state/hub.pid`, and waits up to 6 seconds for the hub port to
accept a TCP connection. A child that exits early fails the command with the
log tail. `status` reports running (pid alive), URL, reachability, and log path.
`stop` sends SIGTERM (or `taskkill` on Windows), waits up to 3 seconds, then
kills if needed, and removes the pid file.

## 12. CLI contract

Global flags: `--json`, `--instance NAME`.

- `setup [--dry-run]`: home, config, bundled specs/skills, tool checks. Exit 1
  on any `fail`; warnings do not fail.
- `doctor [--strict]`: same checks without mutating; `--strict` makes warnings
  fail.
- `skills list|show|install [--force]`
- `context list|get <ref>`: skill index and body; `ref` may be a bare name or
  `skills/.../<name>`.
- `specs list|show|preview|validate <path>`
- `agents list|show|validate <path>`
- `up [spec] [--cwd DIR] [--name NAME] [--dry-run]`: exit 1 when actual launch
  ends `degraded` or `failed`.
- `down [NAME] [--force]`
- `ps [--nodes]`
- `send <address> <message...>`
- `whoami [--seat ADDRESS]`
- `queue create --destination D --summary S [--body B|--body-file F] [--ticket T] [--phase P] [--context C]...`
- `queue list [--destination D] [--status S]`, `show <id>`, `claim <id> [--by A]`,
  `complete <id> [--outcome O] [--actor A]`, `fail ...`,
  `block <id> [--reason R] [--on X] [--actor A]`,
  `handoff <id> --to D [--note N] [--actor A]`, `transitions <id>`.
- `ticket list|show <ref>|state <ref> <state> [--note N]|category <ref> bug|enhancement`
- `add "<idea>" [--title T] [--repo DIR]`
- `advance <ticket> [--force]`, `route <ticket>`
- `answer <ticket> [--factory] [--author A] <text...>`
- `gate [ticket] [--dir DIR]` (exit 1 on gate failure)
- `init [path]`
- `serve [--host H] [--port P] [--once]`
- `daemon start|stop|status`
- `events [-n N] [--follow]`
- `status`

Errors print one line to stderr, or `{"error": "..."}` on stdout with `--json`,
and exit 1. Domain exit codes: `doctor`/`setup` 1 on failure, `gate` 1 on red,
`up` 1 on degraded/failed actual launch, `daemon status` 1 when not running.

## 13. Invariants

- No step waits on a prompt. YOLO is on by default; locked policies still work.
- Issue text is data in a file. It never enters prompts, queue summaries, event
  messages, or the board.
- Clean closeouts continue without a person. Human attention is a durable queue
  item, not chat.
- The pushed ticket branch and `status.json` are the truth. The queue is
  custody. State files are projections.
- One writer per ticket; build and verify/review use different model families;
  verify and review never edit product code.
- Skill installation is offline, versioned, idempotent, and never overwrites an
  unmanaged skill without `--force`.
- The hub is read-only, binds loopback by default, requires a token beyond
  loopback, and never serves files outside a known ticket artifact directory.

## 14. Tests

`cargo test` runs offline unit tests and CLI flow tests:

- `yolo::tests` — default-on, env off, policy precedence, harness flags;
- `skills::tests` — frontmatter, index consistency, no old brand;
- `specs::tests` — starter team validity, eight seats, edge errors, family
  split, user spec discovery;
- `state`/`queue::tests` — queue lifecycle, human items, event redaction;
- `tickets::tests` — ticket files, state changes, verbatim answers;
- `sdlc::tests` — routing table, attempt cap, init detection, gate failure and
  evidence, advance dedup, blocked/attention/answer flow;
- `agent::tests` — launch plan and YOLO flags;
- `supervise::tests` — session names, dry-run up, startup packet, ps projection;
- `hub::tests` — endpoints, security headers, token checks, artifact path
  restrictions, queue API;
- `tests/cli_flow.rs` — first-run skill install for both agent targets, conflict
  preservation and `--force`, dry-run up JSON, doctor, branding, specs list.
