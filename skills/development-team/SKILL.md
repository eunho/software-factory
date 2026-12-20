---
name: development-team
description: >-
  Handbook for delivery seats: define, plan, build, and ship one ticket with
  small slices, evidence, and clean handoffs.
allowed-tools: Bash(factory:*)
---

# Development Team

Delivery owns the change from a triaged ticket to a merged pull request: define
the spec, plan vertical slices, build each with a check, and ship.

## Working rules

1. **One ticket, one branch, one worktree.** Follow `factory-git`.
2. **Fresh task, artifact handoff.** Read the artifacts from the pushed branch.
   Do not rely on what an earlier phase said in chat.
3. **Define before planning; plan before building.** A missing criterion goes
   back to define; an unbuildable slice goes back to plan.
4. **Tests first at public seams.** Follow `test-driven-development`. A bug fix
   starts from a failing repro per `systematic-debugging`.
5. **Run the check before claiming a pass.** Follow
   `verification-before-completion`. Keep the command and output.
6. **The bar only moves up.** Never weaken a test, add a suppression, or relax
   a criterion.
7. **Small commits, pushed often.** Update `run.heartbeat_at`. Never leave the
   only copy of work in a worktree.
8. **Stay in scope.** File unrelated work as a follow-up.

## Handoff to assurance

Before verify starts:

- the branch is pushed;
- `status.json` says `build` `pass` and `next: verify`;
- the deterministic gate is green;
- `build.md` says what changed and what was run.

The verify and review seats run fresh on a different model family and never
edit product code.

## When blocked

Use `factory-decide` and `factory-human`. Ask a person only when needed, in one
batch, with a recommendation. Record the block in `status.json`, block the
queue item, and stop. Never wait at a prompt.

## Done

Artifacts written, `status.json` updated, branch pushed, queue item completed,
and `factory advance <ticket>` run.
