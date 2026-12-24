---
name: factory-retro
description: >-
  Turn repeated cycle mistakes and human interventions into automated checks or
  follow-up tickets. Use after a ticket reaches an attempt cap, stalls, or needs
  a person mid-cycle.
allowed-tools: Bash(factory:*)
---

# Retro

A healthy cycle needs no human between triage and merge. When a cycle needed a
person, looped, or hit its attempt cap, make the same failure less likely next
time.

## When it runs

Run once per troubled ticket after it ends `done` or parked at an attempt cap,
when:

- a phase reached `limits.max_attempts`, or
- a run ended `blocked` for a reason other than define's normal spec questions.

Do not run on a clean ticket.

## Process

1. **Collect the record.** Ticket artifacts, `status.json` history, queue
   transitions, `decisions.tsv`, and the attempt counts. Read from the pushed
   branch (`git show origin/<id>:...`) if the worktree is gone.
2. **Name the failure class.** One of: unclear spec, bad plan, repeated build
   failure, gate gap, verify gap, review churn, environment, or handoff.
3. **Find the cheapest durable fix.**
   - a missing or wrong check command in `docs/sdlc/config.json`;
   - a missing test seam or verification harness;
   - a guidance gap in the seat's role file;
   - a queue or spec template gap;
   - an architecture friction that needs its own ticket.
4. **Propose concrete actions.** Each has an owner, a check, and a ticket or
   pull request that lands it. A retro that changes nothing is noise.
5. **File follow-ups.** With a GitHub tracker, file each as an issue labeled
   `factory:proposed` (or the repo's proposal label). With a local tracker,
   list them in the retro report and create tickets with
   `factory add "<idea>" --repo <the ticket's repository>`; they wait as `proposed` until a person approves them.
6. **Change no product code here.** Run in the main checkout and leave it
   clean. Deliver the report in your final message, and write it to
   `docs/sdlc/<id>/retro.md` on the ticket branch if the branch still exists.

## Report shape

```markdown
# Retro: <ticket>

## What happened
## Failure class
## Root cause
## Guardrails to add
- [ ] <change> — owner, check, landing ticket
## Architecture follow-ups
```

## Red flags

- Blaming a model or a person instead of finding a missing check.
- A vague "be more careful" action.
- Editing the repo during retro.
- Filing the same retro ticket twice.
