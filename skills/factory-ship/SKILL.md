---
name: factory-ship
description: >-
  Prepare, sync, and merge a reviewed pull request, record rollback and
  follow-ups, and close the ticket. Use after review passes.
allowed-tools: Bash(factory:*)
---

# Ship

Ship turns a verified, reviewed branch into a merged pull request when the repo
allows automatic merge, or a merge-ready pull request held for a named reason.

## Process

1. **Read the full record.** `spec.md`, `plan.md`, `build.md`, `verify.md`,
   `review.md`, `decisions.tsv`, open findings, and `answers.md`. Fetch and
   work from the pushed branch head.
2. **Open or update the pull request.** Include:
   - what changed and why, linked to the ticket;
   - acceptance criteria and where each was proven;
   - checks run, with the gate result;
   - verification and review verdicts, and the model families;
   - rollback plan;
   - follow-ups and "left for a person" (usually none).
3. **Sync with the base branch.** Resolve conflicts without weakening earlier
   criteria. Run the gate again after a sync. If the base moved enough to
   change the plan, route to `plan`; if verdicts no longer cover the head,
   route to `verify`; if the failure is in the diff, route to `build`.
4. **Merge when authorized.** With `gates.merge: "auto"` (the factory default)
   and every required check, verdict, and gate green, merge. Do not ask a
   person to approve a clean merge.
5. **Hold only for a real reason.** Missing approval, required check that cannot
   run, unresolved risk, or a merge only a person can perform: set `blocked`,
   `next: human`, and write the exact question and recommendation. Never wait
   at a prompt.
6. **Record follow-ups.** File each follow-up as a new ticket or queue item.
   Put them in `ship.md`. Do not start them in this cycle.
7. **Finish.** On a merged pull request set `status: pass`, `next: done`.
   Clean up the worktree and local branch per `factory-git`. If the ticket was
   split at define, `next: done` means the children are filed and linked.

## Artifact

Write `docs/sdlc/<ticket-id>/ship.md`: pull request URL, checks, merge result,
rollback plan, follow-ups, and what remains for a person. Set `status.json`.
Commit and push `ship.md` and `status.json` before the merge when possible;
after merge, complete the queue item and run `factory advance <ticket>` so the
factory can close it.

## Red flags

- Merging with an open blocker or a red gate.
- A conflict resolved by dropping the other side without a check.
- A follow-up hidden in prose instead of filed.
- A human gate invented for a clean merge.
