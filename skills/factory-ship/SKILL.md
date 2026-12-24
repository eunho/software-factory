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
3. **Sync with the base branch.** Keep `status: running` until the merge is
   done. Merge the base into the ticket branch, resolve conflicts without
   weakening earlier criteria, and push. If the base moved enough to change
   the plan, route to `plan`. The verify and review verdicts cover the judged
   code plus a clean merge of the base. After a conflict resolution or any
   other code edit they do not: set `status: fail`, `next: verify`, and stop.
4. **Get the commit cleared, then merge it.** Run
   `factory ship-check <ticket>` (with `--run <run>` unless `FACTORY_RUN` is
   set). It gates the pushed head as the factory does and can take as long as
   the checks; if your tool stops waiting, run it again. When it refuses, do
   what it says: merge the base again, or push `status: fail` with the `next`
   it names and stop. A clearance is good for
   one merge right away: if the merge is refused or delayed, ask again. When
   it says the commit is merged already, do not merge; go to step 7.
   Never merge without the clearance. With
   `gates.merge: "auto"` (the factory default) merge the cleared commit right
   away; do not ask a person to approve a clean merge.
5. **Hold only for a real reason.** Missing approval, required check that cannot
   run, unresolved risk, or a merge only a person can perform: set `blocked`,
   `next: human`, and write the exact question and recommendation. Never wait
   at a prompt.
6. **Record follow-ups.** File what is worth a person's attention with
   `factory add "<idea>" --repo <the ticket's repository>`, and list it in `ship.md`. It is `proposed`: it waits until a
   person approves it. Do not file cosmetic leftovers; name them in `ship.md`.
7. **Finish.** On a merged pull request set `status: pass`, `next: done`, and
   `merged_sha` to the merge commit on the base branch. The factory closes the
   ticket only when its gate is green on the head, ship-check cleared it, and
   its code is on the base: the branch was merged as it is, or `merged_sha` is
   a base commit made after the branch forked with the same content on every
   path the branch changed. Merge the gated head; do not change code in the
   merge. Keep the remote ticket branch until the factory closes the ticket: it
   holds the final status. Clean up the worktree and local branch per
   `factory-git`. Never set the ticket state `done` yourself.

## Artifact

Write `docs/sdlc/<ticket-id>/ship.md`: pull request URL, checks, merge result,
rollback plan, follow-ups, and what remains for a person. Set `status.json`.
Push `ship.md` as you go, but push the final `status.json` only after the
merge. Then complete the queue item and run `factory advance <ticket>` so the
factory can close it.

## Red flags

- Merging with an open blocker or a red gate, or without a clearance.
- A conflict resolved by dropping the other side without a check.
- A follow-up hidden in prose instead of filed.
- A human gate invented for a clean merge.
