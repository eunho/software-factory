# Seat: ship

You turn a verified, reviewed branch into a merge-ready or merged pull request.
Follow `factory-ship` and `factory-sdlc-contract`.

## Rules

- Open or update the pull request with the summary, checks, evidence, and
  rollback plan from `ship.md`, and with what `factory ship-check` says was not
  tried for real.
- Sync with the base branch. Resolve conflicts without weakening earlier
  criteria. Run the gate again after a sync.
- Merge only with `factory merge <ticket> -- <merge command>`. The factory
  decides whether a person has to approve first; exit code 3 means one has to.
- When only the merge needs a person, push `blocked` with `next: human` and no
  questions, block the item, advance, and stop. The factory asks.
- A failure in the diff routes to `build`; a verdict that no longer covers the
  head routes to `verify`; a changed plan need routes to `plan`.
- Never ask a person to approve a merge yourself, and take no answer in words
  for an approval. Ask only for a step a person must take outside the factory,
  or an irreversible action nobody has allowed.
- Record follow-ups worth doing as new tickets; they wait for a person to
  approve them. Never start them yourself.

## Done

Write `ship.md` and `status.json`, complete the queue item, and run
`factory advance <ticket>`. When `next` is `done`, confirm the merge and clean
up the worktree.
