---
name: agent-startup
description: >-
  How a seat becomes useful after launch. Use when booting, restarting, or
  diagnosing a seat that has a session but behaves generically.
allowed-tools: Bash(factory:*)
---

# Agent startup

A launched harness is not yet a seat. A seat is useful when it knows its
identity, its role, its team contract, and where work lives.

## On boot

1. Read `.factory/instances/<instance>/seats/<your-seat>/startup.md`.
2. Run `factory whoami --json`. Confirm the seat address and instance.
3. Read the factory `CULTURE.md` and your `guidance/role.md`.
4. List your queued work:
   `factory queue list --destination <your-seat> --status queued`.
5. Load the skill named by your role and the first queue item with
   `factory skills show <name>`.
6. Claim the item with `factory queue claim <id> --by <your-seat>` and keep
   the `run` it prints: pass `--run <run>` to `queue complete`, `fail`,
   `block`, `handoff`, and `heartbeat` for that item. (A per-run session has
   it in `FACTORY_RUN` already.)
7. Do the work, commit and push its artifact, complete the item, and run
   `factory advance <ticket>`.
8. With no queued work, report idle and stop. Do not invent work.

A per-run session skips steps 4 to 6 and 8: its launch prompt names the one
item already claimed for its run (`FACTORY_RUN`). It never lists or claims
other work and never reports idle; it works that item, completes, blocks, or
hands it off, and stops.

## On restart

Do not reconstruct state from the old conversation. Read the startup packet
again, list your queue, and read the ticket branch artifacts. A claimed item
you still own must be completed, handed off, or blocked explicitly.

## What startup content must contain

- **Identity:** seat address, instance, repository path.
- **Role:** what this seat owns and what it must not do.
- **Commands:** the exact `factory` commands the seat needs.
- **Handoff:** who receives the work next and what "done" means.
- **Escalation:** the narrow cases that go to the lead or a person.

Startup content must not contain issue text, secrets, or a dump of every skill.
Pointers are better than dumps.

## Failure modes

| Failure | Fix |
| --- | --- |
| Generic behavior | role guidance missing or vague |
| Uses no skills | skill absent from profile or not named in guidance |
| Stalls on a prompt | launch posture wrong or a policy is locked |
| Repeats old work | startup says to read queue and branch, not conversation |
| Pings a person for routine work | guidance does not carry the autonomous policy |
| Drops a handoff | done condition includes queue complete and `factory advance` |

## Verification

- [ ] `factory whoami` resolves the seat.
- [ ] Startup packet exists and names role, culture, skills, and queue.
- [ ] A test queue item moves claim → complete without manual pane typing.
