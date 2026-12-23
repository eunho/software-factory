---
name: factory-build
description: >-
  Implement an approved plan one verified slice at a time, fix open findings,
  and keep the branch pushed. Use during the build phase and for every rework
  round.
allowed-tools: Bash(factory:*)
---

# Build

Build is the only phase that changes product code. Use
`test-driven-development`, `systematic-debugging`, and
`verification-before-completion` when they apply.

## Process

1. **Read before writing.** Fetch and reset the ticket worktree to the pushed
   branch head. Read `spec.md`, `plan.md`, open findings from `status.json`,
   `build.md`, and `answers.md`.
2. **Fix open findings first.** For each finding, reproduce it, find the root
   cause, fix it, and record the fix in `build.md`. Set the finding's `open` to
   false only when the check passes; the next checker confirms or reopens it.
3. **Build one slice at a time.**
   - Write a failing test at a public seam (red).
   - Write the smallest implementation that passes (green).
   - Run the slice's proof command and record the output.
   - Refactor only with tests green.
   - Commit the slice and push before the next one.
4. **Keep the baseline.** Do not weaken, skip, or delete a test, add a
   suppression, or relax a criterion to reach green. A wrong criterion goes
   back to `define`; a slice that cannot be built goes back to `plan`.
5. **Run the deterministic gate.** Run `factory gate <ticket>` in your
   worktree (or the repo's `typecheck`, `lint`, and `test` commands). It
   writes the failing log under `evidence/` and never touches `status.json`.
   Red means keep working; a worker's claim of green is not the gate. The
   factory runs its own gate on the pushed head after your pass.
6. **Update heartbeats.** Push progress at least every `limits.stale_minutes`,
   updating `run.heartbeat_at`. Never leave finished work only in the worktree.

## Escalation

- If the plan cannot work: `status: fail`, `next: plan`, with evidence.
- If a criterion is wrong or missing: `status: fail`, `next: define`.
- If blocked by access, a credential, or a product call not written anywhere:
  `status: blocked`, `next: human`, with questions and recommendations.
- Never stop at an interactive prompt. Record the block and end the run.

## Artifact

Update `docs/sdlc/<ticket-id>/build.md` with slices built, commands run, and
findings fixed. Set `status.json`: `pass` + `next: verify`, or `fail` with the
right next phase. Commit and push as `chore(sdlc): build <id>`, complete the
queue item, and run `factory advance <ticket>`.

## Red flags

- A test changed to match broken code.
- A pass claimed without the gate commands run on the final tree.
- A fix that grows the change beyond the finding.
- Uncommitted or unpushed work.
