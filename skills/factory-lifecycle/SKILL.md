---
name: factory-lifecycle
description: >-
  Start, stop, inspect, and recover a factory instance. Use for up, down, ps,
  serve, daemon commands, and when a recorded state disagrees with tmux.
allowed-tools: Bash(factory:*)
---

# Factory Lifecycle

## Commands

```bash
factory setup                 # check tools, install bundled skills, make home
factory up [sdlc-factory] [--cwd DIR] [--name NAME] [--dry-run]
factory ps [--nodes] [--json]
factory down [NAME] [--force]
factory send <seat@instance> "message"
factory serve [--port 4790]   # read-only hub and dispatcher loop
factory daemon start|stop|status
```

`factory up` with no spec launches the bundled `sdlc-factory` team in the
current directory. On first use it installs the bundled skills into the
Claude Code and Codex skill folders. It never downloads anything.

## What up does

1. Loads and validates the factory spec and every agent spec it references.
2. Seeds the bundled skills (once per version).
3. Stages each seat's startup packet under
   `.factory/instances/<name>/seats/<seat>/startup.md` and copies guidance to
   `.factory/guidance/<seat>/`.
4. Starts one tmux session per seat with the harness in the repository cwd.
   Every harness starts with permission bypass (YOLO on by default).
5. Writes `~/.factory/instances/<name>/instance.json` with seat sessions and
   status. This is a projection, not the source of truth.

If a seat cannot start, `up` reports the failed seat and the reason. It does
not pretend the instance is healthy. `--dry-run` prints the planned commands
and stages nothing.

## Truth and recovery

- tmux is the runtime truth. `instance.json` is a projection. `ps` reports
  what it can verify and marks stale records.
- `down` stops the tmux sessions and keeps the queue and tickets. `down
  --force` is required when a seat has a live claimed item; it drops that
  custody visibly.
- `factory up` on an existing stopped instance reopens the state and starts
  fresh seat processes; seat conversations are not resumed automatically.
- A missing session for one seat is reported as `missing`, not `running`.
- `factory serve` binds loopback by default. Binding elsewhere requires
  `daemon.token` in `~/.factory/config.json`. It never exposes hidden chain of
  thought or issue text; artifacts are served only from the ticket's own
  directory.

## Failure handling

- **tmux missing**: install tmux or run `up --dry-run` to inspect the plan.
- **agent binary missing**: install and log in to Claude Code or Codex.
- **auth expired**: this is an environment problem, not ticket work. Fix or
  tell a person.
- **port in use**: choose another `--port` or stop the other hub.
- **queue stopped moving**: check `ps`, then `queue list --status blocked`,
  then the lead seat.

## Verification

- [ ] `ps` shows each seat as running only when its tmux session exists.
- [ ] `down` stops only the named instance's sessions.
- [ ] `serve` refuses a non-loopback bind without a token.
- [ ] Startup packets contain guidance and file paths, never issue text.
