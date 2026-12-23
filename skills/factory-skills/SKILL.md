---
name: factory-skills
description: >-
  Start here when operating SDLC Software Factory. Index of bundled skills for
  queue work, seats, specs, the SDLC phase cycle, verification, review, human
  escalation, architecture, and recovery. Use when unsure which skill applies.
allowed-tools: Bash(factory:*)
---

# Factory skills — the index

You are inside **SDLC Software Factory**. Skills are small operating documents:
the name and description are always visible, and the body loads when the moment
matches. This file is the map. Every skill is bundled with the factory binary
and installed automatically for Claude Code and Codex on first run. Do not
install skills from the network.

## Load a skill

Use the CLI so the text always matches the running binary:

```bash
factory skills list
factory skills show factory-sdlc
factory context get factory-define
```

Seat guidance lives in the factory workspace and names the skills the seat
needs. Read the body when the task matches; do not preload everything.

## Start of every seat

1. `factory whoami --json` — your seat address, factory instance, and queue
   depth.
2. `factory queue list --destination <your-seat> --status queued` — your work.
3. Read your guidance file and load the phase skill named by the queue item.
4. Claim the item with `factory queue claim <id> --by <your-seat>` before work,
   and pass the `run` it prints as `--run <run>` when you close, block, hand
   off, or renew it.

## The SDLC cycle

| Phase | Skill | Produces | Typical seat |
| --- | --- | --- | --- |
| intake | `factory-triage` | ticket brief and state | `intake-triage` |
| define | `factory-define` | `spec.md` | `delivery-define` |
| plan | `factory-plan` | `plan.md` | `delivery-plan` |
| build | `factory-build` | code, tests, `build.md` | `delivery-build` |
| verify | `factory-verify` | `verify.md`, evidence | `assurance-verify` |
| review | `factory-review` | `review.md` | `assurance-review` |
| ship | `factory-ship` | pull request, `ship.md` | `delivery-ship` |

`docs/sdlc/<ticket-id>/status.json` on the pushed ticket branch is the truth.
The cycle contract is `factory-sdlc-contract`. The autonomous team policy is
`factory-sdlc`.

## Core skills

- **factory-skills** — this index.
- **factory-sdlc** — how the autonomous factory works; seats, automation, and
  the rare human touch.
- **factory-sdlc-contract** — artifacts, `status.json`, claims, routing, limits.
- **factory-guide** — pick the next skill for a piece of work.
- **factory-queue** — durable handoffs, claim, complete, block, human attention.
- **factory-human** — when and how to reach a person; default is auto-continue.
- **factory-decide** — decide reversible choices; escalate in one batch.
- **factory-git** — worktrees, branches, commits, conflicts, push guard.
- **factory-architect** — author or change seats, pods, specs, and guidance.
- **factory-specs** — factory, agent, and workflow spec format and validation.
- **factory-seats** — stable seat identity, startup content, messages.
- **factory-lifecycle** — `up`, `down`, `ps`, `serve`, restart truth.
- **factory-retro** — turn repeated failures into checks and tickets.
- **agent-startup** — how a seat becomes useful after launch.

## Phase skills

- **factory-triage**, **factory-define**, **factory-plan**, **factory-build**,
  **factory-verify**, **factory-review**, **factory-ship**.

## Pod handbooks

- **orchestration-team** — lead seat: keep work moving, do not do the work.
- **development-team** — design, plan, and build together.
- **review-team** — independent verification and review.
- **oversight-team** — observe boundaries and route findings.

## Craft skills

- Product: **requirements-writer**, **backlog-capture**, **plan-review**,
  **exec-summary**, **office-hours**, **context-builder**, **ui-mockup**.
- Engineering: **test-driven-development**, **systematic-debugging**,
  **verification-before-completion**, **agent-browser**, **frontend-design**,
  **dogfood**, **context-engineering**.

## Rules that never change

- Issue text reaches an agent only as a file, never pasted into a prompt.
- Event messages and queue summaries never carry issue text.
- Every agent runs with its permission-bypass posture. No step waits at a
  prompt.
- Never edit a bundled skill to fix a ticket. Fix the ticket.
