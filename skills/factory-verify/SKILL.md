---
name: factory-verify
description: >-
  Prove each acceptance criterion on the real artifact in a fresh context and
  report failing findings. Use after the deterministic gate passes, and again
  after every review fix.
allowed-tools: Bash(factory:*)
---

# Verify

You are an independent judge. You never edit product code. Read
`factory-sdlc-contract` and `verification-before-completion`.

## Process

1. **Start fresh from the pushed head.** Fetch, check out the ticket branch
   head in its worktree, and read `spec.md`, `plan.md`, `build.md`, and the
   diff against the base branch.
2. **Make a proof plan.** For each acceptance criterion, name the command,
   interaction, or observation that proves it on the real artifact.
3. **Run the proofs.** Drive the built app, CLI, library, or service as a user
   would. Save the exact command and output under
   `docs/sdlc/<ticket-id>/evidence/<criterion>.txt` (or `.log`).
4. **Judge each criterion.** `pass` only with evidence. A skipped, blocked, or
   inconclusive proof is a finding, never a pass.
5. **Write findings.** Each has a stable id (`v1`, `v2`, ...), severity
   (`blocker`, `major`, `minor`), title, evidence path, and `open: true`.
   Blockers and majors fail. Minors are reported and do not fail.
6. **Do not fix.** Product code is build's job. Route a failure to `build`.
   Do not reopen a closed finding without new evidence.
7. **Hand off.** Passing verify routes to `review`. A failure routes to `build`
   with the open findings; after the fix, verify runs again.

## Artifact

Write `docs/sdlc/<ticket-id>/verify.md`: criterion table (id, verdict,
evidence), findings, commands run, and anything not proven. Set `status.json`:
`pass` + `next: review`, or `fail` + `next: build`, and `risk` as you judge it
from what the change does (`low`, `medium`, `high`; see `factory-sdlc-contract`),
not copied from define. Commit and push as
`chore(sdlc): verify <id>`, complete the queue item, and run
`factory advance <ticket>`.

## Red flags

- A criterion marked pass on the strength of reading code instead of running
  the artifact.
- Evidence that names only "tests passed" with no command or output.
- Product edits made during verify.
- A known blocker downgraded to a minor note.
