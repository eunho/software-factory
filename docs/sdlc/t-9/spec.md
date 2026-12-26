# Bring the project's checkout up to date before triage

## Problem
After a merge, the project's checkout stays on the old base commit. Triage reads
the code in that checkout, so it judges the next ticket against code from before
the merge until a person pulls.

## Outcome
Each triage run starts on a checkout that holds the remote base branch's current
code. Where the factory must not or cannot move the checkout, triage still runs
and its task packet says which commit to read instead.

## Terms
- **Checkout**: the working tree of the ticket's repository (the one the ticket
  names, which may differ from the instance's directory).
- **Base**: the ticket's base branch, resolved as the factory resolves it today.
- **Remote base commit**: the head of the base on `origin`.
- **Current**: the checkout is on the base branch and its head is the remote base
  commit, fetched successfully for this start.
- **Note**: the lines in the triage task packet saying the checkout may be behind.

## Acceptance criteria
- AC1 (the repro): given a clean checkout on the base branch, behind `origin`
  because a ticket branch was merged there, when the next ticket's triage run
  starts, the checkout's head is the remote base commit and the merged files are
  in the working tree before the agent starts. No person acts. The packet has no
  note.
- AC2: AC1 holds for every way a triage run starts: a per-run session started by
  the dispatcher, a seat claiming the item with `factory queue claim`, the first
  triage item from `factory add` (or from approving a proposed ticket), a
  re-triage after a reply, and a retry. A remote that advanced after the item was
  queued is picked up at the start.
- AC3: the factory changes the checkout only by running a fast-forward of the
  checked-out base branch: no merge commit, rebase, reset, stash, branch
  switch, or file removal of its own, and no repair after a failed
  fast-forward.
- AC4: triage starts with a note when the checkout is behind and any of these
  holds. In a to e the checkout's head, branch, index, and working files are
  unchanged:
  - a. it is on another branch, or its head is detached;
  - b. it has staged or unstaged changes to tracked files;
  - c. it has commits the remote base does not have;
  - d. a merge, rebase, cherry-pick, or revert is in progress;
  - e. the fast-forward would overwrite an untracked file, including an ignored
    one;
  - f. the update fails for any other reason (for example an index lock held by
    another process, or a time limit). What git wrote before it failed stays as
    git left it, and may need a person to tidy it.
- AC5: untracked files that the fast-forward would not overwrite do not stop the
  update, and are still there with the same content afterward.
- AC6: with no `origin`, or for a ticket whose directory is not a git
  repository, the checkout is not touched, triage starts, and there is no note
  (there is no remote base commit to be behind).
- AC7: the note states that the checkout may be behind, a short fixed reason, and
  the remote base ref and full commit id to read instead of the working tree. It
  holds no issue text and no raw git output. The named commit can be read in the
  repository (`git show <commit>:<path>` works).
- AC8: when `origin` cannot be reached, triage still starts. The note says the
  remote could not be read and names the last fetched remote base commit, marked
  as possibly stale, or says no commit is known. The same applies when the base
  itself cannot be resolved.
- AC9: the update never waits on a prompt (credentials, passphrase, host key,
  editor), and adds at most 60 seconds to a triage start, however the remote or
  git behaves. Each git command it runs is time-limited.
- AC10: there is no note when the checkout is current, or when it is on the base
  branch at the remote base commit with local changes. Any other state after the
  attempt gets a note, including another branch or local commits ahead.
- AC11: the note reflects the latest start. A later start that finds the checkout
  current carries no earlier note, and repeated starts do not stack notes.
- AC12: the note is in the task packet the run is told to read, for every item in
  AC2. An item whose task is currently only the ticket file gets a packet that
  still names that file; the ticket file (issue text) is never written to.
- AC13: tests in `tests/` or the module tests, offline with a local bare remote,
  cover AC1 (a merge followed by a new ticket), each case of AC4 a–e, AC5, AC6,
  and AC8. `cargo test` passes.
- AC14: `docs/DESIGN.md` describes the update: when it runs, when it leaves the
  checkout alone, the note, and the time bound. Its text about the main checkout
  staying on the base branch is amended to match.

## Must stay the same
- The router, gate, and verdicts read fetched refs and pushed branches, never the
  checkout's working tree.
- Project policy is still read from the base head, not the checkout's copy.
- Runs of define, plan, build, verify, review, and ship do not update the
  checkout. Ticket worktrees are not touched.
- A failed or skipped update never fails, blocks, or delays a triage run beyond
  AC9, counts no attempt, and raises no human item.
- Triage items, queue summaries, events, and notify lines keep carrying no issue
  text. Bundled skills are unchanged. No new dependency.

## Non-goals
- Updating ticket worktrees.
- Updating the checkout at other times (on merge, on each tick, before other
  phases).
- Cleaning, stashing, or repairing a checkout the update leaves alone.
- A config switch to turn the update off.

## Decisions and assumptions
| Decision | Why | Authority |
| --- | --- | --- |
| Base is the ticket's resolved base branch | Same branch that judges the ticket | spec |
| Untracked files alone are not "uncommitted changes" | They are safe unless overwritten (AC4e, AC5) | factory default |
| Ignored files are protected like other untracked files | A plain `git merge --ff-only` overwrites them (checked with git 2.54); the ticket says untracked files are never overwritten | ticket |
| Detached head counts as another branch | Moving it is not a base-branch fast-forward | factory default |
| An operation in progress is left alone | Moving the head would disturb it | factory default |
| Repository hooks do not run during the update | An unattended update must not run code that can hang or edit files | factory default |
| No remote: no note | There is no remote base commit to name | factory default |
| Level but dirty: no note | The checkout is not behind | factory default |
| Total delay bound is 60 seconds | Fits the existing 20 second limit per git read, with fetch plus update | factory default |

## Changed by answer 1 (2026-12-26)
The recovery after a failed fast-forward is removed, and AC3 and AC4 are
narrowed to match (human answer, `answers.md`).

## Open questions
None.

## Follow-ups
- Known limit: a fast-forward does not update submodule working trees. A
  repository with submodules may then show them as changed, so later updates are
  skipped with a note until someone updates them.
- Ticket worktrees could be refreshed the same way (ticket: not now).
