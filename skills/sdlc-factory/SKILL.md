---
name: sdlc-factory
description: The conversational front door to the software factory (the `factory` command). Use when the user wants to give the factory an idea or a bug, asks what the factory is doing or what needs them, wants to approve a spec or answer a parked ticket, pause or resume the factory, read a ticket's spec, plan or evidence, or change which agent, model or effort runs a step.
---

# SDLC Factory

## Overview

The software factory turns labeled issues into merged pull requests. It runs
on its own (`factory serve`), one fresh agent per phase, using the `sdlc-*`
skills. A person approves each spec; everything after that is unattended.

In this session you are the person's front door: you file ideas, report what
the factory is doing, and carry the person's answers back to it. You never do
a phase's work yourself.

The command is `factory` (the repo's `bin/factory`; if it is not on PATH, ask
where the checkout is). `factory project list` names the projects.

## File an idea

```
factory add "<the idea, in the user's words>" --project <name> [--title "<short title>"]
```

- One idea per issue, in the user's words verbatim: add nothing of your own.
  Ask which project when there are several.
- Give the user the URL it prints. Triage runs next and may ask questions on
  the issue (it then shows as `needs-info`).
- An existing issue joins the queue when it gets the queue label (`factory`
  by default); you may add it with `gh issue edit <n> --add-label factory`
  only when the user asks.

## Report status

```
factory status          # counts per column, what runs, what needs the user
factory status --json   # the full board
factory ledger --project <name> [--ticket <id>]   # runs and cost
```

Report plainly: what runs (project, ticket, step, model), what waits for the
user, and whether the factory is paused, draining its budget, or stopped by
the breaker. While `factory serve` runs, the board is at `http://127.0.0.1:4790/`.

## What needs the user

`factory status` lists each waiting ticket with its reason, its questions
and recommendations, and the issue URL. Reasons: `spec-approval`, `question`,
`attempt-cap`, `budget`, `merge`, `error`, and `needs-info` (triage asked).

1. Show the user each question with its recommendation exactly as written.
   For a spec approval, offer to show `spec.md` (see below) before they decide.
2. Wait for the user's decision. Never approve or answer on your own.
3. Post it:

```
factory approve <project> <issue>                       # posts "approved": accepts every recommendation
factory approve <project> <issue> "<the user's words>"  # any other answer, e.g. "q1: JSON; q2: as recommended"
```

- Relay the user's words verbatim. Never paraphrase, summarize, merge, or
  "improve" a decision, and never add your own. If the answer is ambiguous,
  ask the user, then post what they say.
- The answer reaches the ticket branch as `answers.md` on the factory's next
  poll, and the blocked phase runs again.
- For `merge`: the pull request waits for a person to merge it. Tell the user;
  do not merge it yourself unless they explicitly ask you to.
- For `budget` or `error`: explain the reason from the status, and post a
  reply only with the user's instruction.

## Pause and resume

```
factory pause    # nothing new starts; running steps finish
factory resume   # lifts the pause and clears a tripped breaker
```

Before `resume` after a breaker, tell the user its reason (from `factory
status`) and check that the cause is fixed (`factory doctor`).

## Read a ticket's artifacts

Artifacts live on the pushed ticket branch, never in a local working tree:

```
git -C <project checkout> fetch origin
git -C <project checkout> show origin/<ticket-id>:docs/sdlc/<ticket-id>/spec.md
```

Files: `ticket.md`, `spec.md`, `plan.md`, `build.md`, `verify.md`,
`review.md`, `ship.md`, `decisions.tsv`, `answers.md`, `status.json`,
`evidence/<file>`. Read them; do not check the branch out or edit them.

## Change which agent, model or effort runs a step

1. Edit `~/.factory/config.json` (or `$FACTORY_HOME/config.json`). Global:
   `"steps": {"build": {"agent": "claude", "model": "...", "effort": "high"}}`.
   One project only: the same under `"projects": {"<name>": {"steps": {...}}}`.
   Per risk: `"risk_overrides": {"high": {"review": {"effort": "xhigh"}}}`.
   Keep the other keys of the file as they are.
2. Confirm with `factory steps` (add `--project <name>`, `--risk low|medium|high`,
   `--attempt 2` to see escalation) and run `factory doctor`.
3. `verify` and `review` must run on a different model family than `build`;
   `factory doctor` fails when they do not, and the factory refuses to start.
   The running daemon picks the change up at its next poll.

## Hard rules

- Never do a phase's work in this session for a factory ticket: no spec,
  plan, code, verification, review, or pull request. The factory dispatches
  those, each in a fresh agent.
- Never edit `status.json` or anything under `docs/sdlc/<ticket-id>/`, and
  never commit or push to a ticket branch.
- Never merge a pull request by hand unless the user explicitly asks.
- Never invoke `sdlc-orchestrate` or start phase agents for a factory ticket.
- Never answer a question or approve a spec without the user's decision, and
  never put words in their answer that they did not say.
- Touch `~/.factory/state` only through `factory pause` and `factory resume`.
