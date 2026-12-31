# T-22 independent review · q-0335-r1

**Fail → Build. High risk.** The merge step controls writes to the base. The probes below show how unproven code and protected changes reached disposable base branches. No product files were edited.

I reviewed the integrated change from `f42352a` to the routed head `98f05ee` under answers 5–7. Main is an ancestor. Verify's `0f6fe6a` and the review claim `89a9487` have identical trees outside `docs/sdlc/t-22/` (`git diff --exit-code 0f6fe6a 89a9487 -- . ':!docs/sdlc/t-22'` exited 0). The takeover repeats all axes.

## Findings

These are independent CLI probes using the candidate binary and the `realTicket` fixture from [page.mjs](evidence/page.mjs). Each used its own home, clones and bare remote. The commit prefixes below identify the observed runs and will differ on replay. For r2, r3 and r5 I used `serve --once` between phases and disabled background dispatch. An earlier r5 setup with a polling hub stopped on an extra open question before reaching approval. The r4 pair used the live fixture hub. All pushes were ordinary fast-forwards or merge commits. All approvals and merges took place inside the fixtures.

### r2 · Major · A14 allows a stale push to write unproven code to the base

**Open.** `src/merging.rs:1028–1043,1097–1106,1126–1136` proves the current pushed head, then releases the supplied command unchanged. The command's target commit is independent of that proof. The base read at lines 919–951 happens after the write.

Reproduce on a low-risk ticket with automatic merging. In Build, push an intermediate commit with `// unfinished` in `src/thing.rs`, then finish the file and pass Build, Verify and Review on the finished code. As the claimed Ship run, push running status, run `factory ship-check T-1`, then use the documented bare-remote form from the work clone with the earlier commit by mistake.

```text
ship-check proved ccaeb23b5807   pub fn thing() {}
factory merge T-1 -- git push origin 5a8cb41975fdd04130bad14a19f8e48fc34941cd:refs/heads/main
exit 1   "result": "not-merged"
remote main before 08e5c1615e81
remote main after  5a8cb41975fd   // unfinished
```

This is an ordinary stale argument in the supported push form. It requires neither force nor editing factory records. Bind the push source to the proven OID before release. Construct or validate the commit argument for supported forge commands too. Test that a mismatched OID leaves the remote unchanged. Keep the post-command read for recovery.

### r3 · Major · A6 misses a protected submodule update

**Open.** `src/merging.rs:595–612,648–652` uses `branch::changed_paths` at `src/branch.rs:558–562`. This shared diff honors submodule display settings, so both the earlier lane check and the merge decision can miss a tracked change.

On the base set `protected_paths` to `["vendor"]`, merge to `auto`, and track a mode 160000 entry at `vendor`. In its existing `.gitmodules` section set `ignore = all`. During the fixture's low-risk Build, update the gitlink with `git update-index --cacheinfo 160000,<new-commit>,vendor` alongside the usual source edit. Leave the policy and submodule settings unchanged. Run through both judges and Ship.

```text
git diff --name-only --no-renames origin/main origin/t-1 --
docs/sdlc/t-1/status.json
src/thing.rs
tests/thing.rs
Adding --ignore-submodules=none also listed vendor.
factory merge exited 0, merged_sha cec7f4f1eef5
git ls-tree main vendor on the bare remote
before  160000 commit 4e17616d5241
after   160000 commit be67292e20a8
```

Control with only the submodule setting changed to `ignore = none` stopped at Build with `build changed protected path vendor (protected: vendor)`.

The unusual setup weakens an explicit protection, making it major under AGENTS.md. Force complete tree comparisons with `--ignore-submodules=none` for scope, approval, gate equivalence and landing checks. Test that the protected gitlink stops the ticket before the merge command.

### r4 · Major · An earlier approval suppresses a new Ship question

**Open.** `src/proof.rs:845–853,881–901` defers to Ship's own questions only when the covering approval is absent. The previous clearance still says a person was needed. With an approval the router sets `resumed`, and `src/sdlc.rs:2628–2648` completes the new blocked item as superseded.

With the file set to human, let Ship stop at exit 3 and approve the card over the isolated hub (HTTP 200). Claim the next Ship run and acknowledge answer 1 in running status. Before a new ship-check, push blocked Ship status with `next: human`, `answers_consumed: 1` and a new question asking which release to use. Block the item and advance.

```text
q-0009 ship done    superseded: what it waited for is over; a new item carries it
q-0010 ship queued  the merge needs no person any more
/api/questions      {"questions":[]}
```

Control with a fresh ship-check immediately before the same block kept q-0009 blocked and queued q-0010 for a person with the release question. Ship can encounter a separate decision before that check. Losing the question restarts work without an answer and breaks the normal block flow. Restrict resumption to the merge wait the approval settled. Preserve later independent questions and test both orderings (A16 and the unchanged question contract).

### r5 · Major · A11 silently merges changed code after approval resets tries

**Open.** `src/merging.rs:541–556` drops approvals that do not cover the new code. `Judged::needs_person` at lines 335–338 requires a nonempty case list. Approval resets the tries count as A13 requires, so when tries were the only case, a later code change can leave that list empty. The changed-code warning at line 457 is computed only for a card the router never creates.

1. Use automatic merging, low risk and `max_attempts: 3`. Have Verify return to Build twice, then pass both judges. The first merge exited 3 with only `tries` for Build and Verify. Approve commit `4296c2b3c74a` through `api --do approve-merge`.
2. Acknowledge answer 1, keep that count from here on and have Ship fail to Build. Replace `pub fn thing() {}` with `pub fn different() {}`. Pass Build and both judges once each. Run the merge from the next Ship claim.
3. Observed exit 0 on `89cc823584ab`, remote main `4d978b6fb7e9` with the new function. The mark had `cases: []` and `approval: null`. With a limit of two and two initial Build and Verify runs, the second post-approval Ship run itself triggered tries and masked the defect.

A11 requires asking again when the approved change is replaced. Make a prior standing approval with no covering approval a reason to ask, independent of the reset. Keep cancelled approvals out of this check. Test the full rework path under automatic merging. The unit test at `src/merging.rs:1460` always uses a human gate.

### r6 · Minor · Non-Unix builds reference unavailable functions

**Open, static review.** `src/merging.rs:888,1111,1156` unconditionally calls `gate::stop_group` and `branch::own_session`, defined only under `#[cfg(unix)]` at `src/gate.rs:469–470` and `src/branch.rs:91–92`. The regression at `tests/cycle.rs:7497–7498` also imports Unix permissions unconditionally. Guard the platform-specific implementation and test. Where the process guarantees are unavailable, refuse the command before launch. Only the native macOS target was installed. I found no requirement for routine non-Unix operation.

## Review by axis

| Axis | Result | Evidence |
| --- | --- | --- |
| Correctness | Fail | r2, r4 and r5. The command can move a different commit, a separate decision disappears, and rework can proceed without renewed approval. |
| Scope | Pass | The 32 files outside the ticket artifacts cover the runtime, page, tests, instructions and design. Main includes T-18, T-20 and T-24. The final fix after integration addresses v5–v7 with three regressions. Answer 5 retired script tracing. The protected-path rule still applies. |
| Security | Fail | r2, r3 and r5 affect authority to change the base. I also checked the action guards, answer attribution, command release under locks, event contents and rendering of agent text. |
| Tests | Coverage gaps | The suite adds CLI and hub coverage without removing base tests. The successful merge helpers target the expected branch. The path cases use ordinary files, and the waiting-question test at `tests/cycle.rs:7608` has no approval. These hide the failures above. |
| Simplicity | Minor | r6. The shared proof comparison and shared card data keep the two consumers consistent. The merge decision needs to distinguish a changed approval from an absent one. |

## Prior findings and remaining risk

r1 stays closed after integration. v1–v4 stay closed under answer 5. v5–v7 stay closed. The ticket lock now covers answer reconciliation, the queue lock covers the final question check through release, and the cancellation count filters prior approvals. See [Verify's probes](evidence/q333-probes.log) and the regressions at `tests/cycle.rs:7463,7497,7534`.

[Verify's gate](evidence/q333-gate.log) records 430 passing tests, formatting, Clippy and preview. [Verify's page log](evidence/q333-page.log) records 68 passing checks. I reviewed that evidence and used isolated CLI and hub probes. I did not repeat the browser suite, run a live forge merge or exercise self-update.

My fresh `cargo test` exited 0 with 185 library, 12 CLI, 215 cycle and 18 machine tests passing, none failed or ignored. The v5–v7 regressions all passed. `cargo run -- specs preview sdlc-factory` exited 0 and printed the starter team. These checks did not exercise the four failures above.

**Handoff.** Return to Build, then Verify and Review again after repairs. Answer 7 covers the completed repair and allows a further base integration if main moves. It grants no additional high-risk feature fixes. The four major findings remain open.
