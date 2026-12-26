# T-9

## Ticket (quoted data)

> Bring the project's checkout up to date before triage
>
> From https://github.com/eunho/software-factory/issues/11
>
> After a ticket is merged, the project's checkout stays on the old `main`. Triage reads the code there, so the next ticket is judged against code from before the merge until a person pulls.
>
> **Wanted**
>
> - Before a triage run starts, the factory brings the project's checkout up to date with its base branch on the remote, by fast-forward only.
>
> **Done when**
>
> - After a merge, the next ticket's triage sees the merged code without a person's help.
> - The checkout is left exactly as it is when it is on another branch, has uncommitted changes, has commits the remote does not have, or has no remote. Untracked files are never overwritten or removed.
> - When it cannot be brought up to date, triage still runs, and its task packet says that the checkout may be behind and names the remote base commit to read instead.
> - It never waits on a prompt, and a remote that cannot be reached delays triage by a bounded time only.
> - Tests cover a merge followed by a new ticket, and each case that is left alone. `docs/DESIGN.md` is updated.
>
> **Not now:** the worktrees of tickets.

## Brief

Triage: ready for an agent.
- Category: enhancement
- What is asked: before a triage run starts, fast-forward the project's checkout to its base branch on the remote; when that is not safe or possible, leave the checkout alone, still run triage, and say in the task packet that it may be behind and which remote base commit to read.
- Verified on base `860936e`:
  - A search of `src` for git `pull`, `ff-only`, and `--ff` finds no code that moves the project's checkout. The router's fetches only update refs.
  - `docs/DESIGN.md` says the main checkout normally stays on the base branch and that the router reads fetched refs, so the working tree stays old until someone pulls.
  - The open and closed GitHub issues and the local tickets show no duplicate or rejection of this request.
- Where it lives: triage dispatch and task packet writing, the prompt-free bounded git helpers used by the router, and `docs/DESIGN.md`.
- Blocked by: none.
- Not checked: a live merge followed by a new ticket (confirmed from code and design text only).
- Assumptions:
  - The base branch is resolved the way the factory already resolves it.
  - Untracked files alone do not count as uncommitted changes; the update is skipped if it would overwrite one.
  - Ignored files are untracked files too: a plain fast-forward can overwrite them, so the update must protect them.
  - A detached head counts as being on another branch.
  - A checkout already level with the remote base needs no note in the packet.
  - Ticket worktrees are out of scope.
