# T-9 independent review

**Fail → Build → Verify.** Reviewed origin/main...09f2bbf. Git diff from Verify's a6f7a0c to 09f2bbf shows only T-9 artifacts. Answers 1 and 2 apply. No recovery is requested.

## Findings

### r1 · major · inherited Git paths can overwrite untracked data · open: true

At src/branch.rs:116–145, Git inherits repository selectors despite -C. With GIT_DIR alone, Git used another clone's index and refs with the ticket's working files. Both the safety checks and merge at src/checkout.rs:192–222 used that combination. This was a successful fast-forward outside AC3/AC4c,e, so the failed-update exception does not apply. The unusual environment qualifies as major because local bytes can be lost.

Reproduce in disposable clones using evidence/recheck.py's ordinary publish('new') path. After add and publish, clone repo into other, set other's origin to the same bare remote, then in repo run `git rm --cached file` and commit the deletion. Leave file on disk. With its original bytes, setting only GIT_DIR to the absolute other/.git for the claim changed untracked file from old to new. To distinguish uncommitted bytes, set other's .git/info/attributes to `file filter=normalize`, configure its filter.normalize.clean to `tr A-Z a-z`, and write OLD without newline in repo/file. Run `factory queue claim q-0001 --by intake-triage@demo` in the fixture with that same GIT_DIR. Clear it before inspecting both repositories.

- Before and after, repo showed `?? file` and HEAD b0132f716956791cf7c86419a007c792c25912cc. OLD became new. Other showed a modified file. Claim exited 0 without a packet line.
- Fresh control without GIT_DIR kept OLD and reported local commits. A different-length edit also triggered the dirty check. With both GIT_DIR and GIT_WORK_TREE pointing to other, the other clone updated instead and triage saw stale code without warning.

Clear repository-local Git environment overrides for every update command, including base resolution, preserving transport settings. Test isolation across two repositories, including alternate index and worktree selectors, and assert bytes, refs and warning.

### r2 · minor · branch switch during checks moves another branch · open: true

src/checkout.rs:255 checks the branch before status and ancestry at line 307. The merge at line 195 acts on whichever branch is then current. In the same fixture, a PATH wrapper ran real Git with `-C <repo> switch -qc other` immediately before forwarding the merge-base --is-ancestor call. Claim advanced other from a0f9eefb to 0ebb7d7e and printed “the fast-forward did not complete”. The control updated main. This needs a timed concurrent switch and preserved history. Recheck branch and original HEAD immediately before merging, skip on change and document residual concurrency risk.

## Axes and limits

- Correctness fails on r1. r2 and Verify's v5 remain minor. The delayed lookup in evidence/fourth-budget.log lost the cached ID after 55.4 seconds.
- Scope matches the triage entry points, shared Git helper, design and tests. No dependency or skill changes. v1, v3 and v4 stay closed under answer 1. Failed merges can require manual cleanup.
- Security fails on repository isolation in r1. Session separation and disabled hooks address terminal and hook exposure. v2 stays closed based on the local SSH stand-in. No live authentication tested.
- Tests exercised claim, dispatch, retries, collisions and failure notes. Fresh cargo test --quiet with FACTORY_ and GIT_ overrides removed exited 0 with 123 + 12 + 84 + 9 passed, zero failed or ignored. This clean environment omits r1. Add both regression cases.
- Simplicity passes. The bounded scope reuses Git reads and restores the prior deadline on drop. The merge delegates writes to Git without a second recovery mechanism.
