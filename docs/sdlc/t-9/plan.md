# Plan: T-9

## Approach
Run one bounded update at the start of a triage run, then write its result into
the task packet.

- **New module `src/checkout.rs`** (register in `src/lib.rs`).
  `update(repo, base, deadline) -> Option<Note>` moves the checkout.
  `before_triage(paths, instance, &item)` resolves ticket and base, calls
  `update`, and rewrites the packet. It returns no error: any failure ends as a
  note or nothing.
- **Two call sites, the only ways a run starts:**
  - `queue::claim_item`: after a successful claim of a triage ticket item that
    was not already `claimed` (queued, or blocked and resumed). The queue lock
    is not held. An idempotent re-claim by a per-run session does not update.
  - `runner::launch`: before `lock_lifecycle` and `reserve_for_run`, so the
    launch prompt gets the current `body_file` and no lock is held for up to
    60 s. If the reservation then loses, the update was harmless.
- **Bounded git.** `branch.rs` gets a thread-local update scope. Inside it
  `git_run` (so also `ticket_base` / `trusted_base` for unpinned tickets):
  - limits each command to `min(20 s, time left)` and fails at zero;
  - adds `-c core.hooksPath=/dev/null -c core.fsmonitor=false -c gc.auto=0
    -c maintenance.auto=false -c credential.interactive=false
    -c submodule.recurse=false -c fetch.recurseSubmodules=false`;
  - sets `GIT_ASKPASS=""`, `SSH_ASKPASS=""`, `GCM_INTERACTIVE=never`
    (`GIT_TERMINAL_PROMPT=0` and SSH batch mode are already set);
  - on timeout sends SIGTERM (`kill -TERM`, so git removes its lock files),
    then SIGKILL after a short grace;
  - never joins the stdout reader past the limit (a helper may hold the pipe).
  Behavior outside the scope is unchanged. Total deadline: 55 s, leaving margin
  under the 60 s of AC9.
- **Update order** (`has_origin` false, or not a git work tree: return nothing):
  1. resolve the base (pinned, else `trusted_base`);
  2. `fetch --quiet --no-tags origin +refs/heads/B:refs/remotes/origin/B`;
  3. stop with a reason if HEAD is not `refs/heads/B`; or `MERGE_HEAD`,
     `CHERRY_PICK_HEAD`, `REVERT_HEAD`, `rebase-merge`, `rebase-apply`, or
     `sequencer` exists (`rev-parse --git-path`); or
     `--no-optional-locks status --porcelain --untracked-files=no` is not
     empty; or HEAD is not an ancestor of the target;
  4. if HEAD differs from the target and at least 20 s remain:
     `merge --ff-only --no-autostash --no-overwrite-ignore --quiet <oid>`;
  5. **decide the note from the final state**, not from exit codes: fetched,
     on B, and HEAD == target means no note (also covers a concurrent update).
     Otherwise a note. A status read that fails means a note.
- **Note.** A section headed `## Checkout may be behind`, always last in the
  packet: one fixed reason, `origin/<base>`, the full commit id, and "read it
  with `git show <commit>:<path>` instead of the working tree". Unreachable
  remote or unresolved base: "the remote could not be read" / "the base branch
  could not be resolved", with the last fetched commit marked possibly stale, or
  "no remote base commit is known". No git output, no issue text.
- **Packet rewrite.** Every start first strips the old section, so notes never
  stack or linger. A `body_file` inside the instance's `packets/` is edited in
  place. Otherwise (the ticket file from `factory add`), and only when there is
  a note, write `packets/<id>-triage.md` that names the ticket file and the
  skill, and repoint the item (`queue::set_body_file`, under the queue lock).
  The ticket file is never written.
- `factory queue claim` prints `packet: <path>` when a note was written, since a
  seat may have read the item before claiming it; `--json` returns the updated
  item.

## Slices

### Slice 1: a claimed triage run starts on the merged code
- Criteria: AC1, AC3, AC6, AC9 (no prompt, hooks off), AC10 (current)
- Changes: `src/checkout.rs` (fetch, preconditions, ff), `src/lib.rs`,
  `src/branch.rs` (scope), `src/queue.rs` (claim call site), `tests/cycle.rs`
- Test first: local bare remote; merge a ticket branch from a second clone;
  `factory add`; `factory queue claim`. Head equals the remote base, the merged
  file exists, the packet has no note. Repeat with no `origin` and a non-git
  directory: untouched, no note.
- Check: `cargo test --locked checkout` -> pass
- Risk / rollback: the riskiest seam (moving a user's tree). Revert the commit.

### Slice 2: a checkout that must not move stays put and triage is told
- Criteria: AC4 a–f, AC5, AC7, AC8, AC10, AC11, AC12
- Changes: note and packet rewrite in `src/checkout.rs`, `queue::set_body_file`,
  claim output in `src/cli.rs`, tests
- Test first: one case each for other branch, detached head, staged change,
  unstaged change, local commit, merge in progress, untracked overwrite,
  ignored-file overwrite, `index.lock`, unreachable `origin` (with and without a
  fetched ref), unrelated untracked file (updates, file kept). Each skip case
  compares HEAD, branch, `ls-files -s`, and file contents before and after, and
  `git show <commit>:<path>` works. Then: fix the cause, start again, no note;
  start twice while behind, one section. Ticket file bytes unchanged. No raw git
  text or ticket title in the packet.
- Check: `cargo test --locked checkout` -> pass
- Risk / rollback: rewriting a packet a router wrote; only the last section is
  touched. Revert the commit.

### Slice 3: every start path, within the time bound
- Criteria: AC2, AC9, AC13
- Changes: call in `src/runner.rs`, deadline and kill handling in
  `src/branch.rs`, tests
- Test first:
  - `tests/cycle.rs` with the existing private tmux harness: the dispatcher
    starts triage; the remote advances after queuing; the fake harness finds the
    new head and the launch prompt names the current packet.
  - Claim after a reply (router triage item), after a retry (taken back and
    requeued), after approving a proposed ticket.
  - A phase claim (define) leaves a behind checkout behind.
  - Module test with a 2 s deadline and a hanging remote
    (`remote.origin.uploadpack` pointing at a sleeping script): returns in a few
    seconds with the unreachable note.
  - A post-merge hook in the checkout does not run.
- Check: `cargo test --locked` -> pass
- Risk / rollback: a 60 s stall of one dispatcher tick with a dead remote; the
  HTTP server has its own thread. Revert the commit.

### Slice 4: design text matches
- Criteria: AC14
- Changes: `docs/DESIGN.md`: module map (`checkout.rs`), "Router and advance"
  (the paragraph on the main checkout staying on the base branch), the
  dispatcher launch step and Queue claim (when it runs, when it leaves the
  checkout alone, the note, the 60 s bound), Known limits below.
- Check: `grep -n 'Checkout may be behind' docs/DESIGN.md` -> a match;
  `cargo test --locked` -> pass
- Risk / rollback: none beyond wording.

## Verification surface
The `factory` CLI with a temporary `FACTORY_HOME`, a local bare remote, and two
clones: add, merge from the second clone, claim, then compare `git rev-parse
HEAD` and read the packet. Repeat per AC4 case. Dispatch path: the private tmux
server with a fake harness.

## Gate commands
- `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`
- `cargo test --locked`

## Follow-ups
Known limits for `docs/DESIGN.md`:
- Submodule working trees are not updated; later updates may then be skipped
  with a note.
- A fast-forward killed at the time limit while writing files (very large tree
  or slow filter) can leave the tree partly updated. The note still appears and
  nothing is reset. It starts only with at least 20 s left.
- Repository-configured smudge filters run during the fast-forward, as for any
  checkout; the time limit bounds them.
- A second triage start may fast-forward while an earlier triage run reads.

Later work: refreshing ticket worktrees (not asked).
