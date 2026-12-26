# T-9 independent verification of the r1 fix

**Pass to Review.** 229 tests passed, zero failed or ignored. Two minor findings remain.

Run `q-0104-r1` tested `9f80ae521cc4acf904d1617f84858505fe520d5e` against base `860936e`. Answers 1 and 2 apply. A failed merge may leave files for manual cleanup.

## Proof plan and commands

Compare both clones before and after a real CLI claim. Check the remote commit, index, working bytes, warning and elapsed time. Exercise dispatch and retry in private tmux sessions. Check the design against those observations. Each log includes the command.

- [Suite](evidence/fifth-suite.log) ran cargo test with FACTORY_ variables removed from its environment.
- [Claims](evidence/fifth-recheck.log) used [recheck.py](evidence/recheck.py) with disposable bare remotes.
- [Isolation](evidence/fifth-isolation.log) used [two clones](evidence/fifth-isolation.py) and an [ignored directory](evidence/directory.py).
- [Switch](evidence/fifth-switch.log) and [Budget](evidence/fifth-budget.log) used [a timed branch switch](evidence/fifth-switch.py) and [delayed Git calls](evidence/budget.py).
- [Design](evidence/fifth-design.log) records the documentation diff and tmux version.

| Criterion | Verdict | Evidence |
| --- | --- | --- |
| AC1 | Pass | Claims merged a feature before add. Claim reached bb6b231 with new index and working bytes and no warning. |
| AC2 | Pass | Suite exercised advancement after queueing, claim, dispatch, retry, reply and approved proposal. The retry harness recorded the merged HEAD at launch. |
| AC3 | Pass with r2 | Claims reached the exact remote merge commit. Suite exercised refusal on divergence and Git's failure state. Switch shows the concurrency limit below. |
| AC4 | Pass | Suite compared snapshots for other branch, detached HEAD, staged and unstaged edits, local commits, merge marker and collisions. Claims added cherry-pick, revert, rebase, lock and filter stalls. Isolation preserved ignored directory contents. |
| AC5 | Pass | Suite kept notes.txt with its original bytes while advancing HEAD. |
| AC6 | Pass | Suite found no movement or warning without origin and no additional file or warning in a plain directory. |
| AC7 | Pass | Isolation read new from the exact advertised commit. Suite checked fixed reasons, ref, full ID and absence of title and Git errors. |
| AC8 | Pass with v5 | Suite exercised cached and missing refs. Claims marked the last fetch possibly stale on a stalled remote and unresolved base. |
| AC9 | Pass | Claims returned after 20.35 s for a stalled fetch and 20.69 s for a stalled filter. Budget returned after 55.38 s. Suite checked hooks and SSH session separation. |
| AC10 | Pass | Claims showed no warning on current dirty main and a warning when ahead. Suite covered other branches and current clean main. |
| AC11 | Pass | Suite found one warning over repeated locked starts and none after unlocking. |
| AC12 | Pass | Suite checked the packet path in claim output and dispatch prompt, ticket reference and unchanged ticket bytes. |
| AC13 | Pass | Offline suite uses bare remotes and covers the merge, exclusions, unrelated files, absent origin and unavailable remote. |
| AC14 | Pass | Design covers both starts, exclusions, warning contents, 60-second bound, main checkout movement and manual cleanup. |

## Findings

**r1 closed.** With and without GIT_DIR pointing at the second clone, untracked OLD survived. Both clones kept their HEAD, index entries and bytes. The packet reported local commits. Suite also checked an alternate index and combined repository selectors.

**r2 minor, open.** A switch just before the ancestry check moved other to 962c16b while main stayed at 48168f8. This requires a concurrent branch change and preserved history. Recheck the branch and HEAD immediately before merging.

**v5 minor, open.** Three delayed local lookups combined with a stalled remote exhausted the reserve for reporting a cached commit. The claim still succeeded within the limit. Read the cached ref directly without another origin lookup.

v1, v3 and v4 remain closed under answer 1. The timed filter left new working bytes with old HEAD and index and a warning. v2 remains closed on local SSH stand-in evidence. Live authentication and other platforms were outside this offline run.
