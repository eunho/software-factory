# T-9 independent verification after answer 2

**Pass to Review.** 228 tests passed, none failed or ignored. One minor finding remains.

Run `q-0101-r1` tested `a6f7a0c1288339df8f19678afc50216453e5e706`. Claim 2672427 recorded answer 2 and restarted the verify counter at one. Answer 1 governs AC3 and AC4f.

## Proof plan and evidence

Run the debug CLI against disposable clones and bare remotes. Compare the branch, HEAD, index, working files and packet across claims. Compare a failed update with plain Git. Exercise dispatch through the private tmux harness and inspect the design alongside the runtime results. Each transcript starts with its command.

- [Suite](evidence/fourth-suite.log) runs cargo test with inherited seat and Git overrides removed.
- [Claims](evidence/fourth-claims.log) uses [recheck.py](evidence/recheck.py) under a pseudo-terminal.
- [Late write](evidence/fourth-late.log) compares plain Git, different content and matching prefix via [late.py](evidence/late.py).
- [Directory](evidence/fourth-directory.log) tests an incoming file over an ignored directory via [directory.py](evidence/directory.py).
- [Budget](evidence/fourth-budget.log) uses [budget.py](evidence/budget.py) to delay local origin lookups around a stalled fetch.
- [Design](evidence/fourth-design.log) captures the relevant design sections and tmux version.

| Criterion | Verdict | Observation |
| --- | --- | --- |
| AC1 | Pass | Claims merged a feature before add. Claim reached the exact merge ID with new indexed and working bytes and no warning. |
| AC2 | Pass | Suite exercised post-queue advance, direct claim, dispatcher launch, retry, answer, proposal approval and define exclusion. The harness recorded HEAD on startup. |
| AC3 | Pass | Claims reached the remote ID on main. Late write matched plain Git after failure, including the modified tracked file and untracked zz. |
| AC4 | Pass | Suite compared snapshots for branch, detached, staged, unstaged, divergent, merge, untracked and ignored collisions. Claims added rebase, cherry-pick, revert and ref lock. Directory retained local data. Late write and suite verified failure warnings and the next start. |
| AC5 | Pass | Suite preserved unrelated notes.txt while reaching the merge. |
| AC6 | Pass | Suite checked unchanged HEAD without origin and a plain directory with only its original file, neither warned. |
| AC7 | Pass | Claims printed fixed reasons and full remote IDs. Suite read merged.txt by ID and checked for issue title and raw error leakage. |
| AC8 | Pass with minor v5 | Suite checked unreachable origin with and without cached commit. Claims marked the fallback ID possibly stale on unresolved base. |
| AC9 | Pass | Claims exercised stalled fetch, slow filter and inherited SSH. Budget exercised the shared deadline. Suite checked hooks and session isolation. |
| AC10 | Pass | Claims showed no warning for current clean or dirty main and a warning when ahead. Suite checked other branch. |
| AC11 | Pass | Suite repeated a locked start with one warning and cleared it after unlocking. |
| AC12 | Pass | Suite checked the packet named in the dispatch prompt and claim output, ticket reference and preserved ticket bytes. |
| AC13 | Pass | Suite ran offline bare-remote tests covering AC1, AC4a–e, AC5, AC6 and AC8. Merge represents operation in progress in the Rust suite. Claims exercised the other three markers separately. |
| AC14 | Pass | Design covers start, exclusions, warning, 60-second bound, main checkout movement and manual cleanup. |

## Findings and limits

**v5 · minor · open.** With a 17-second delay on each local origin lookup and a 75-second upload-pack stall, [Budget](evidence/fourth-budget.log) shows three delayed calls. Claim succeeded in 55.4 seconds but reported no known commit despite the initial clone. At `src/checkout.rs:173`, reading the cached commit through `src/branch.rs:463–475` checks origin again, spending the remaining local reserve. Read the known remote-tracking ref directly within that reserve. This needs unusually slow local Git as well as a stalled remote. It loses fallback guidance, leaves the checkout intact and does not block triage. With normal local Git the stalled fetch returned the stale ID in 20.35 seconds.

- v1 and v3 remain closed by answer 1. A stopped filter returned in 20.57 seconds with old HEAD and index but new working bytes. Failed updates can require manual cleanup.
- v2 remains closed. The inherited SSH recorder reported tty=no, terminal=0 and ask=never. This exercised a local stand-in, not live authentication.
- v4 remains closed. The independent witness and surviving zz both contained `notes` in the prefix case. Factory left the same changes as Git.

The delay measurements cover the tested stalls on this host. No product files changed.
