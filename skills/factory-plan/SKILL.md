---
name: factory-plan
description: >-
  Turn an approved spec into ordered vertical slices, each with its own check.
  Use after define passes and before build starts, or when build finds the plan
  cannot be built as written.
allowed-tools: Bash(factory:*)
---

# Plan

A plan is a sequence of small, checkable changes. It changes no product code.

## Process

1. **Read the spec, open findings, and the codebase.** Fetch the ticket branch
   and work from the pushed head.
2. **Check the spec is buildable.** If a criterion is wrong or missing, route to
   `define` with the exact gap. Do not invent a requirement.
3. **Cut vertical slices.** Each slice changes one observable path end to end:
   - the outcome it delivers and the criteria it satisfies;
   - the seams and modules it touches;
   - the check that proves it (command and expected result);
   - the risk and the rollback if it fails.
4. **Order by dependency and risk.** Put the thinnest proof of the riskiest seam
   first. Keep each slice small enough to verify before the next.
5. **Name the verification surface.** For UI, CLI, or service changes name how
   verify will drive the real artifact. Missing harness is a slice or follow-up,
   not an excuse.
6. **Keep scope.** Put unrelated improvements in follow-ups.
7. **Record decisions.** Use `decisions.tsv` for choices that affect later
   phases. No routine human approval is needed.

## Artifact

Write `docs/sdlc/<ticket-id>/plan.md`:

```markdown
# Plan: <ticket>

## Approach
## Slices
### Slice 1: <outcome>
- Criteria: AC1, AC2
- Changes:
- Check: `<command>` -> <expected>
- Risk / rollback:
## Gate commands
## Follow-ups
```

Set `status.json` (`pass` + `next: build`, or `fail` + `next: define`). Commit
and push as `chore(sdlc): plan <id>`, complete the queue item, and run
`factory advance <ticket>`.

## Red flags

- Horizontal slices ("all models", then "all views") with no checkable outcome.
- A slice with no proof command.
- A plan that silently changes an acceptance criterion.
- Product code changed during plan.
