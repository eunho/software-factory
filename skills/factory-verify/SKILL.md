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
   interaction, or observation that proves it on the real artifact, and how each
   thing outside the repository that it rests on is tried. Start from
   **Outside dependencies** in the spec and `outside` in `status.json`, and look for
   what they do not name.
3. **Keep to the limits for anything outside.** They have no exception, and you ask
   nobody for a way around them:
   - Only read real data. Never change, move, or delete it.
   - Cause no costs and use up no limit: send no request that is billed or that
     counts against the usage limit of a plan, such as a prompt to a model. A free
     read, such as of a public page, is fine.
   - Send no message to anybody.
   - Change nothing outside the ticket's own test setup.
   - Look at real data only through commands that print counts, versions, and the
     names of fields and record types, never its content: what you read also goes to
     your model's provider.
   - Put no secret and no content of real data in evidence, `verify.md`, a finding, a
     reason, or a pull request.
4. **Try what is outside for real.** Within those limits run or ask the real thing, or
   let our program work on data that the real thing already wrote. Use a stand-in only
   where the limits leave no other way.
5. **Compare every stand-in with a real sample** where one exists, also the stand-ins in
   the test suite that a criterion rests on: the fields, types, order, and
   versions. A difference that makes our program behave differently is a finding,
   as severe as that effect.
6. **Run the proofs.** Drive the built app, CLI, library, or service as a user
   would. Save the exact command and output under
   `docs/sdlc/<ticket-id>/evidence/<criterion>.txt` (or `.log`).
7. **Judge each criterion.** `pass` only with evidence. A skipped, blocked, or
   inconclusive proof is a finding, never a pass. A proof with a stand-in only is a
   pass and no finding when the limits really left no other way.
8. **Record how each criterion was proven** as `proofs` in `status.json`, one entry for
   every criterion:

   ```json
   "proofs": {
     "AC1": {"how": "stand-in", "why": "Codex was replaced: a real stop would use up the limit"},
     "AC2": {"how": "real"}
   }
   ```

   `how` is `real`, `real-data`, or `stand-in`, as `factory-sdlc-contract` defines
   them; the weakest counts when a criterion rests on several outside things. `why`
   says in one sentence what was replaced and why it could not be tried. A person
   reads it, without the spec, before they approve the merge. When you keep an
   earlier verdict because its code did not change, keep its entry too.
9. **Write findings.** Each has a stable id (`v1`, `v2`, ...), severity
   (`blocker`, `major`, `minor`), title, evidence path, and `open: true`.
   Blockers and majors fail. Minors are reported and do not fail.
10. **Do not fix.** Product code is build's job. Route a failure to `build`.
    Do not reopen a closed finding without new evidence.
11. **Hand off.** Passing verify routes to `review`. A failure routes to `build`
    with the open findings; after the fix, verify runs again.

## Artifact

Write `docs/sdlc/<ticket-id>/verify.md`: criterion table (id, verdict,
evidence, how it was proven), each outside thing with how it was tried (the version
of the program, or the kind and number of real samples), findings, commands run,
and anything not proven. Set `status.json`:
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
- "All proofs used stand-ins" in prose, and nothing of it in `proofs`.
- `real` for a proof in which a fake program or a made-up file took part.
- Evidence that quotes a line of somebody's real data.
- A known blocker downgraded to a minor note.
