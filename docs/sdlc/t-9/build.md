# Build: T-9

A triage run now starts on the remote base's current code, or its packet says
the checkout may be behind and which commit to read.

## Slices
1. Claimed triage run starts on the merged code: `src/checkout.rs`, the bounded
   update scope in `src/branch.rs`, the call in `queue::claim_item`.
2. A checkout that must not move stays put: the packet note,
   `queue::set_body_file`, the `packet:` line of `factory queue claim`.
3. Every start path within the time bound: the call in `runner::launch`,
   dispatcher, reply, approval, hook, and hanging-remote tests.
4. `docs/DESIGN.md`: module map, "Checkout update", queue and dispatcher text,
   known limits.

The rework for v1 and v2 added a `git read-tree` step and `setsid`, and the
rework for v3 a record of the files the fast-forward touches, all described
under Findings. Answer 1 then removed the recovery: the `read-tree` step and
the record are gone (see "Simplification").

Each slice's tests were run and failed before its code, except the hook and
hanging-remote tests, which passed first time on the slice 1 update scope.

## Criteria and tests
Tests are in `tests/cycle.rs` (`checkout_*`) unless named otherwise.

| Criteria | Test |
| --- | --- |
| AC1, AC10 | `checkout_is_current_when_a_claimed_triage_run_starts` |
| AC2 | claim (above), `..._before_the_dispatcher_starts_triage` (dispatch and retry), `..._follows_a_reply_and_an_approved_proposal_but_not_a_phase` |
| AC3, AC4 a–f, AC7 | `..._left_alone`, `..._with_its_own_commits...`, `..._never_overwrites...`, `..._note_lasts_only...` (index lock) |
| AC5 | `checkout_keeps_untracked_files_it_does_not_overwrite` |
| AC6 | `checkout_without_an_origin_or_git_is_left_alone_without_a_note` |
| AC8 | `checkout_with_an_unreachable_origin_says_so` |
| AC9 | `checkout::tests::a_remote_that_hangs_costs_no_more_than_the_limit`, `checkout_update_runs_no_hook` |
| AC11, AC12 | `checkout_note_lasts_only_while_the_checkout_is_behind` |
| AC14 | `docs/DESIGN.md` |

Not tested on its own: the 55 second total (the hang test uses a 2 second
deadline) and credential or passphrase prompts.

## Beyond the plan
- `util::git_root` now goes through the bounded git helper, so base resolution
  inside an update has no unlimited git call.
- One update runs at a time per instance (`checkout.lock`), so two starts do not
  contend for the index and leave a false note.
- A git command of an update runs in its own process group, so a timeout also
  stops its helpers.

## Commands
- `factory gate T-9` -> lint pass, test pass
- `cargo run -- specs preview sdlc-factory` -> exit 0

## Findings

### v1: a failed branch update left incoming changes staged
Cause: `git merge --ff-only` writes the files and the index before it moves the
ref, so a ref failure left them ahead of HEAD. Fix, in `src/checkout.rs`:
- a held `HEAD.lock` or base ref lock now stops the update before the merge,
  with its own reason in the note;
- for a later failure (`fast_forward`), when HEAD stayed and the index holds the
  target, `git read-tree -m -u <target> <old>` takes both back. It refuses to
  discard anything changed since; it is not a reset.

Tests: `checkout_with_a_held_ref_lock_is_left_alone` and
`checkout_is_unchanged_when_the_branch_cannot_move_after_the_files` (an
unwritable branch reflog, which the lock check does not see). Both failed before
the fix, comparing HEAD, branch, index, and files.

### v2: an inherited SSH command could prompt
Cause: the update's git commands had their own process group but kept the
caller's controlling terminal. Fix, in `src/branch.rs`: each now starts in a new
session (`setsid`), which has no controlling terminal. The inherited command and
its identity options are still used.

Test: `checkout_update_leaves_an_inherited_ssh_command_no_terminal` (the SSH
command's session differs from the caller's); it failed before the fix. Also
checked with the verifier's `probe.py` under a pseudo-terminal, with the fake SSH
command also trying to open `/dev/tty`: it could not.

### v3: a failed fast-forward could remove or partly replace tracked files
Cause: git writes working files before it publishes the index, and the
recovery for v1 ran only when the index held the target. A failing filter, an
unwritable destination, or the time limit stops git before that. Fix, in
`src/checkout.rs` (`fast_forward`):
- before the merge, record what every path in `git diff-tree` of the
  fast-forward holds (bytes, mode, or link); no record, no merge;
- when HEAD stayed, take the index back with `git read-tree -m -i` if it holds
  the target, then put back each path that is missing or holds the target's
  content or the start of it. Other content is an independent edit and stays.
  Untracked files are never removed;
- nothing is read or written through a symlink, so a link that the merge turns
  into a directory cannot lead the restore out of the checkout.

Tests, each comparing files and `git status` before and after, then a clean
retry: `checkout_is_unchanged_when_a_required_filter_fails`,
`..._when_a_later_file_cannot_be_written`,
`..._when_changed_shapes_cannot_be_committed`,
`checkout_keeps_an_edit_made_while_the_fast_forward_failed`, and
`checkout::tests::a_fast_forward_stopped_at_the_limit_changes_nothing`. All but
the edit test failed before the code (the edit test guards the restore). Also
rerun: the verifier's filter probe and `recheck.py readonly slow`; HEAD, index,
and files stayed old.

Left as known limits (`docs/DESIGN.md`): a filtered file cut off partly
written, a path that cannot be written back, and the record's memory use.
The plan's "killed mid-write" limit no longer applies otherwise.

`factory gate T-9` after the fix: lint pass, test pass.
`cargo run -- specs preview sdlc-factory`: exit 0.

## Simplification (answer 1, closes v1, v3, v4)
By human decision (`answers.md`), a failed `git merge --ff-only` is left as git
left it. `fast_forward` in `src/checkout.rs` now only runs the merge; the file
record, the index take-back, and the restore and delete code are removed. The
checks before the merge stay, including the held ref lock check. Spec AC3 and
AC4 are narrowed, and `docs/DESIGN.md` records that a failed update can leave
files a person must tidy. Parts of the v1 and v3 text above describe removed
code.

Removed tests: the branch-move failure, required filter, unwritable
destination, kept edit, changed shapes, and stopped-at-the-limit tests. Added:
`checkout_is_left_as_git_left_it_when_the_fast_forward_fails`, which uses v4's
late untracked file. It failed before the code (the file was deleted). It also
covers AC4f: the note on the failed start and on the next one. No test now
stops a merge at the time limit.

- v1, v3: the files a failed update leaves are now allowed by AC4f.
- v4: no code deletes a file.

`factory gate T-9`: lint pass, test pass.
`cargo run -- specs preview sdlc-factory`: exit 0.

## Review round (r1)

### r1: inherited Git paths could overwrite untracked data
Cause: `git -C <repo>` still obeys `GIT_DIR`, `GIT_INDEX_FILE`, and the other
repository selectors, so an update could check one repository's index and refs
against another's files. Fix, in `src/branch.rs` (`git_run`): inside the update
scope, which covers base resolution, those variables (`REPOSITORY_ENV`) are
removed. SSH and configuration variables stay.

Test: `checkout_update_ignores_inherited_repository_selectors` (two clones;
`GIT_DIR` alone, an alternate index, and `GIT_DIR` with the work tree, common
directory, object directory, and namespace). It failed before the fix on the
first case.

r2 and v5 are minor and stay open as known limits in `docs/DESIGN.md`.

`factory gate T-9` on 6d9825f: lint pass, test pass. `cargo test --locked`:
123, 12, 85, and 9 passed, none failed.
`cargo run -- specs preview sdlc-factory`: exit 0.

## Follow-ups
- Git fetches outside the checkout update (the router's) still run an inherited
  `GIT_SSH_COMMAND` with the caller's terminal. This predates T-9.
