---
name: factory-git
description: >-
  Branch, worktree, commit, push, and conflict rules for ticket branches. Use
  whenever touching git during a ticket or cleaning up after a merge.
allowed-tools: Bash(factory:*)
---

# Git

## The ticket branch

- Ticket id: lowercase with dashes (`T-42` → `t-42`, `GH-12` → `gh-12`).
- Branch: `<ticket-id>`.
- Worktree: a sibling directory of the main checkout named
  `<checkout-dir>.<ticket-id>`. One worktree per ticket, one writer per ticket.
- Fetch first. Work from the pushed branch head, not from memory or a local
  copy behind the remote.

```bash
git fetch origin
git worktree add ../repo.t-42 -b t-42 origin/t-42
# or, when the branch exists:
git worktree add ../repo.t-42 t-42
git -C ../repo.t-42 reset --hard origin/t-42
```

If the base branch has no ticket branch yet, create it from `origin/<base>`.
The first push of the ticket branch is the claim; a rejected push means another
run claimed first.

## Commits

- Small commits, one slice or artifact each.
- `chore(sdlc): start <phase> <id>` for a claim.
- `chore(sdlc): <phase> <id>` for a finished phase.
- `chore(sdlc): gate failed <id>` only when the factory records a failed gate.
- `fix: ...` or `feat: ...` for implementation commits.
- Never commit secrets, generated build output, or another agent's files.
- Leave untracked tool directories (`.serena/`, `.factory/`) out of commits.

## Pushing

- Push the ticket branch as a normal fast-forward.
- **Never push to the base branch.** Integrate through the pull request.
  One exception: when the remote has no pull requests (a bare repository),
  ship merges by pushing the proven commit as a plain fast-forward, through the
  factory:
  `factory merge <ticket> -- git push origin <oid>:refs/heads/<base>`. Never
  force it; a rejected push means the base moved, so sync and run it again.
- Every merge into the base goes through `factory merge`. With pull requests,
  tie it to the commit: `gh pr merge <number> --match-head-commit <oid>`.
- **Never force-push** a shared branch. If a push is rejected because another
  run took over, stop and report `superseded`; do not merge the two lines.
- If the repo has a pre-push hook, respect it. Do not delete or rewrite hooks
  to make a push pass.
- No remote configured: do not push; the single worktree is the truth, and say
  so in the artifact.

## Conflicts

1. Fetch the base branch and merge or rebase it into the ticket branch.
2. Resolve by understanding both sides; never drop the other side to silence a
   conflict.
3. Re-run the slice checks and the deterministic gate after resolution.
4. If the base moved enough to change the plan, route to `plan`; if verdicts no
   longer cover the new head, route to `verify`.

## Cleanup

After the merge:

```bash
git worktree remove ../repo.t-42      # no --force
git branch -d t-42
```

Never force-remove a dirty worktree. Report it and leave it for a person. Leave
the remote branch to the forge.

## Red flags

- A commit on the base branch.
- A force-push or a history rewrite.
- Two writers in one worktree.
- Uncommitted work cited as evidence.
