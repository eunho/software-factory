---
name: factory-guide
description: >-
  Routes a piece of work to the right factory skill and explains how the SDLC
  seat cycle connects. Use when starting a session or ticket, or when unsure
  which skill applies.
allowed-tools: Bash(factory:*)
---

# Factory Guide

The factory covers one cycle:

```
triage → define → plan → build → gate → verify → review → ship
```

## The cycle

| Phase | Skill | Produces | Typical seat |
| --- | --- | --- | --- |
| intake | `factory-triage` | ticket brief and state | `intake-triage` |
| define | `factory-define` | `spec.md` | `delivery-define` |
| plan | `factory-plan` | `plan.md` | `delivery-plan` |
| build | `factory-build` | code, tests, `build.md` | `delivery-build` |
| verify | `factory-verify` | `verify.md`, evidence | `assurance-verify` |
| review | `factory-review` | `review.md` | `assurance-review` |
| ship | `factory-ship` | pull request, `ship.md` | `delivery-ship` |

Every phase follows `factory-sdlc-contract`: where artifacts live, the
`status.json` each run writes, and how a result routes onward.

To coordinate the whole cycle, follow `factory-sdlc` as the `control-lead` seat.
To run one phase, claim its queue item and follow its skill.

## Supporting skills

| When the work involves | Use |
| --- | --- |
| a new or unsorted ticket, labels, queue states | `factory-triage` |
| an open decision, an ambiguity, a step only a person can do | `factory-decide` |
| when to involve a person at all | `factory-human` |
| queue handoff, claim, complete, block, human attention | `factory-queue` |
| branches, worktrees, commits, conflicts | `factory-git` |
| authoring or changing seats, pods, specs, guidance | `factory-architect`, `factory-specs` |
| seat identity, startup content, messages | `factory-seats`, `agent-startup` |
| starting, stopping, inspecting a factory | `factory-lifecycle` |
| a cycle that looped or needed a person mid-way | `factory-retro` |
| requirements, planning, review craft | `requirements-writer`, `plan-review`, `review-team` |
| implementation and proof craft | `test-driven-development`, `systematic-debugging`, `verification-before-completion` |

## Entry points

- **New ticket**: `factory-triage`, then `factory-advance` through define.
- **Ticket to deliver**: start at define, even when it looks ready.
- **Bug report**: define; make the repro the first criterion; build follows
  `systematic-debugging`.
- **Approved spec**: plan.
- **Open findings**: build, with the findings in `status.json`.
- **A branch already built**: verify, then review.
- **A question with no code to write**: answer in the ticket record or follow
  `factory-decide`.

## Rules that span every skill

1. **Evidence over claims.** Done means a command ran and its output is on
   record.
2. **Author and judge differ.** The context that wrote the code does not verify
   or review it, and runs on a different model family.
3. **The bar only moves up.** No weakened test, suppression, or relaxed
   criterion.
4. **Decide reversible things; escalate the rest.** One batch, with a
   recommendation, only when truly stuck.
5. **Stay in scope.** Everything else becomes a follow-up.
6. **No prompt waits.** Every agent runs with permission bypass.
