---
name: factory-ship
description: >-
  Prepare, sync, and merge a reviewed pull request, record rollback and
  follow-ups, and close the ticket. Use after review passes.
allowed-tools: Bash(factory:*)
---

# Ship

Ship turns a verified, reviewed branch into a merged pull request, or into a
merge-ready one that waits for a person. The factory decides which: it knows what
the project's person chose and when a person is asked in any case.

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
   - what was not tried for real: the lines `factory ship-check` prints for the pull
     request, when it prints any (step 4);
   - follow-ups and "left for a person" (usually none).

   Put its address in `pull_request` in `status.json`: the factory shows it
   beside the question whether to merge.
3. **Sync with the base branch.** Keep `status: running` until the merge is
   done. Merge the base into the ticket branch, resolve conflicts without
   weakening earlier criteria, and push. If the base moved enough to change
   the plan, route to `plan`. The verify and review verdicts cover the judged
   code plus a clean merge of the base. After a conflict resolution or any
   other code edit they do not: set `status: fail`, `next: verify`, and stop.
4. **Merge with `factory merge`, and in no other way.** First run
   `factory ship-check <ticket>` (with `--run <run>` unless `FACTORY_RUN` is
   set). It gates the pushed head as the factory does, says whether the ticket is
   proven, and whether its merge needs a person and why. It can take as long as
   the checks; if your tool stops waiting, run it again. It merges nothing and
   allows no merge. When it prints lines "for the pull request", put them there
   as they are, under "Not tried for real", before you merge or stop for a person; they are
   printed also once a person has approved. Then give the merge command to the factory:

   ```bash
   factory merge <ticket> -- gh pr merge <number> --squash --match-head-commit <commit>
   ```

   Use the merge method of the repository. `<commit>` is the full id that
   `ship-check` printed: a command that does not name exactly that commit is not
   started, so tie it as `--match-head-commit` does. Without pull
   requests the command is the push that `factory-git` names. The command has
   60 seconds and no input, so it must not wait for checks or ask anything:
   wait for the forge's own checks before. The factory checks the commit again,
   runs the command only when nothing is missing, and reads the base afterwards.

   | Exit code | Meaning | Do |
   | --- | --- | --- |
   | 0 | merged, now or before; it prints `merged_sha` | go to step 7 |
   | 3 | proven, but a person decides; the command was not run | step 5 |
   | 1 | not merged, or not known yet | what it says: merge the base again, push `status: fail` with the `next` it names, or run it again. It never merges twice |
5. **When only the merge needs a person, ask nothing yourself.** Push
   `status: blocked`, `next: human`, and **no** `questions`, block the queue
   item, run `factory advance <ticket>`, and stop. The factory asks, with the
   reasons and the proof. When the person approves, a new ship run starts: it
   takes in the base if that moved and runs `factory merge` again. The approval
   covers the same code and a clean merge of the base into it; do not change
   anything else. An answer in words is no approval: do what it asks for.
   For any other reason to stop (a required check that cannot run, a review the
   forge demands, a merge only a person can perform) set `blocked`,
   `next: human`, and write the exact question and recommendation. Never wait
   at a prompt.
6. **Record follow-ups.** File what is worth a person's attention with
   `factory add "<idea>" --repo <the ticket's repository>`, and list it in `ship.md`. It is `proposed`: it waits until a
   person approves it. Do not file cosmetic leftovers; name them in `ship.md`.
7. **Finish.** On a merged pull request set `status: pass`, `next: done`, and
   `merged_sha` to the one `factory merge` printed. The factory closes the
   ticket only when its gate is green on the head, it was proven, and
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

- Merging without `factory merge`: the ticket is then marked as merged outside
  the factory, with no approval on record.
- A question of your own for a merge the factory asks about.
- An approver's name in the pull request or on the branch. It stays in the
  factory's records.
- A merge, or a stop for a person, while the pull request does not say what was not
  tried for real.
- A conflict resolved by dropping the other side without a check.
- A follow-up hidden in prose instead of filed.
- A human gate invented for a clean merge.
