---
name: factory-seats
description: >-
  Use when addressing a seat, reading your own identity, sending a message, or
  ensuring a seat has the guidance, skills, and queue it needs. Covers stable
  seat addresses and startup content.
allowed-tools: Bash(factory:*)
---

# Seats

A seat is a stable role and address in a factory, such as
`delivery-build@sdlc-factory`. The process in the seat can restart; its
identity, guidance, and queue survive.

## Address

`<pod>-<member>@<instance>`

- Instance: the running factory name (default from the spec).
- Pod and member: from `factory.yaml`.
- A unique member name (`delivery-build`, or `build` when unique) is accepted
  as a short address.
- `human@<instance>` is the person's attention queue.

## Identity

```bash
factory whoami --json
```

Reports seat address, instance, cwd, queue counts for the seat, and whether the
seat's tmux session is live. Seat processes get `FACTORY_SEAT` and
`FACTORY_INSTANCE` in their environment; `--instance` selects explicitly.

## Startup content

Every seat gets, before its first task:

1. **Guidance** — `guidance/role.md`: ownership, prohibitions, commands, done
   condition, escalation.
2. **Culture** — the factory's `CULTURE.md`.
3. **Skills** — the profile's `uses.skills`, installed and loadable with
   `factory skills show <name>`.
4. **Startup packet** — `.factory/instances/<name>/seats/<seat>/startup.md`,
   which points to the three items above and to the queue.

A seat must read its startup packet after boot and on every restart. It must not
rely on a previous conversation for state; the queue and the ticket branch hold
state.

## Sending a message

```bash
factory send delivery-build@sdlc-factory "Queue item q-12 is ready."
```

`send` types into the seat's tmux session. It is a nudge, not custody. If the
session is missing, the command fails; create or reopen the seat instead. For
work or handoff, create or move a queue item.

## Changing seats in a live factory

- Add capacity only for a named bottleneck.
- Adding a seat does not assign work automatically. Give it a startup packet
  (restart or relaunch) and a queue item.
- When removing a seat, first move its claimed items to another owner or the
  lead. Never leave a claimed item on a removed seat.
- Update edges and workflow references when a seat id changes.

## Failure modes

1. A new seat has a tmux session but no guidance or skills and produces generic
   work.
2. A handoff names a seat that no longer exists.
3. A claimed queue item is stranded on a stopped seat.
4. A seat relies on pane history instead of the queue and artifacts.
