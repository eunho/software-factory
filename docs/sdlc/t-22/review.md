# T-22 review · q-0366-r1

**Pass → Ship.** [Answer 12](answers.md) resolves q3. Risk remains high. The two open findings are minor. r6 covers non-Unix builds. r9 remains open under the operator's decision. r8 stays closed.

## r9 · Minor · Closure after a manual rebase

Someone outside the factory must manually rebase the ticket branch, keep the feature commit, drop the cleanup commit and push the result to main. The factory can then close the ticket with a temporary file that was absent from the checked tree. The operator accepted this limit because it requires that outside intervention and main already uses the same closing check.

Ship must list r9 as a known limit in the pull request and ask the operator before merging. Answer 12 grants no merge approval or repair build. If main moves and integration requires Build, the operator allows one build solely to merge main, followed by Verify and Review of that merge.

## Evidence retained

This run records the decision only. It relies on [Verify](verify.md) at `247ba5b` and the prior review at `7073497` for all five axes. The command below exited 0 with no output. No product checks or probes were repeated.

```sh
git diff --exit-code --ignore-submodules=none 8800180 7073497 -- . ':!docs/sdlc/t-22'
```

## Prior review · q-0364-r1

The observations and axis judgments below are historical. Answer 12 supersedes the previous severity, block and repair recommendation.

## Scope and candidate

I judged only r8, r9 and their effects under answers 10 and 11. The earlier review at `952f9ff` and [Verify](verify.md) stand for unchanged behavior. The fetched base `b706f98` is an ancestor. From prior review `952f9ff` through routed head `247ba5b`, only `src/merging.rs`, `src/proof.rs`, `tests/cycle.rs` and `docs/DESIGN.md` changed outside the ticket directory. For both fix `cb963e9` and Verify's candidate `8800180`, the following comparison with the review claim exited 0 with no output.

```sh
for commit in cb963e9 8800180; do
  git diff --exit-code --ignore-submodules=none "$commit" a13f444 -- . ':!docs/sdlc/t-22'
done
```

## r9 · Prior evidence · An intermediate match still certifies an altered replay

**Reopened in q-0364-r1, open: true.** A18, A19 and A21. The outside-merge case required no merge command from Ship. The base carried a Rust file absent from the checked tree. The factory reported the ticket merged, recorded the altered base and closed the ticket without a question. This is the unchecked-code case under answers 10 and 11.

### Reproduction through the CLI

I used the candidate binary and a temporary copy of the cycle harness with isolated homes and local bare remotes. Start with `tests/cycle.rs:7499–7522`, low risk and a green test command. Keep the separate feature and temporary file commits. Commit the deletion of `tests/temporary.rs` separately as `cleanup` before Build writes its result. Run through Verify, Review and the Ship claim. Run `ship-check` and capture the pushed ticket head as `checked`.

In the fixture work clone, simulate an outside rebase that keeps the feature commit and drops the cleanup. The sequence editor removes that one line without a prompt. Push the result once by fast-forward.

```sh
feature=$(git log -1 --format=%H "$checked" -- src/feature.rs)
git checkout -q -B main "$checked"
git -c "sequence.editor=sed -i.bak '/^pick .* cleanup$/d'" rebase -i --no-ff "$feature"
git push -q origin main
git diff --name-status "$checked" main
git merge-base "$checked" main
```

| Observation | Actual result |
| --- | --- |
| First `ship-check` | Exit 0, checked `5150ef532404`, `merged: false` |
| Base after rebase | `3b8594b0aed1`, diff `A tests/temporary.rs` |
| Merge base | `f128ccd1ad07`, the original feature commit |
| Second `ship-check` | Exit 0, same checked commit, `merged: true` |
| Submit `shipped(base)`, complete Ship and tick | `done`, mark `outside`, merged `3b8594b0aed1` |

The final status named the actual tip. No false SHA, forced update, live forge or concurrent push was involved. The expected outcome is no mark and a question for a person.

### Controls and cause

I also varied the start of the replay in the feature-first case at `tests/cycle.rs:7387–7494`. Replay with `cherry-pick -x --allow-empty` from either the old base or the original feature commit. For altered cases retain the temporary file when replaying the deletion, as in `leaves-last`. Try closing those on the first feature SHA, as the test does. Use the returned SHA for the clean control.

| Replay | Checked → base | Merge step | After closure attempt |
| --- | --- | --- | --- |
| All commits replayed, file left | `692eace1e56e` → `5ca2527df6df` | Exit 1, no mark | `ready-for-human`, no mark |
| Feature retained, file left | `5120b8b799e0` → `235a7f0d9ff7` | Exit 1, no mark | `done`, marked `outside` at `8ec02dfc4b07` |
| Feature retained, file removed | `acecae37a497` → `29fecd6c45d6` | Exit 0, empty diff | `done`, marked `alone` at cleanup `08d7ed73177f` |

The step's new end check works at `src/proof.rs:260–280`. Closure can skip it.

1. `landed` at `src/proof.rs:319–329` looks for a status at the common ancestor and a net difference confined to ticket notes from there to the ticket head. Adding and removing a file cancels out in that comparison. The shared feature commit meets both conditions.
2. `prove` at lines 140–143 therefore reports merged. At lines 1128–1130, `merge_evidence` accepts `faithful_merge` for that ancestor before checking the replay at lines 1158–1171. The ancestor lies directly on the base line, so lines 1239–1242 accept it.
3. At `src/merging.rs:825–845`, `mark_closed` falls back to the submitted SHA even when `landing` says the result was altered.

Require proof that the cleared commit actually landed before treating a shared ancestor as the full integration. For a rewritten suffix, apply the same end-of-replay check to Ship's result and closure. Preserve the recorded-step exception for later independent edits. An altered result must never become an outside mark. Cover both base-tip and intermediate claims with the shared feature commit, plus a clean control.

## r8 · Closed

The original continued push is refused. The direct option and refspec checks remain in `src/merging.rs:1100–1115`. The wrapper check at lines 1131–1133 and 1162–1170 now removes quotes, line breaks and backslashes before looking for push text. The change to the previously allowed inline push and the move to per-call script files in the fixture follow answer 11.

In a separate run using the recorder approach from [Verify](evidence/q363-probe.sh), I passed the same checked refspec to three commands. Both an `env` wrapper and a shell push split with a backslash, newline and quotes returned 1 with “was not run” and no marker. A direct `git push --atomic --porcelain --no-progress` reached the recorder. It returned 1 by design and created the marker. No merge mark was written.

## Five axes

| Axis | Judgment | Basis |
| --- | --- | --- |
| Correctness | Fail | The step detects the altered suffix. Ship's check and the router still accept the shared ancestor in r9. |
| Scope | Pass | The four changed files implement and explain the two repairs. No policy, dependency or unrelated product change. |
| Security | Fail | r8's launch checks held. In r9 the factory attests to unchecked content after an outside rebase. |
| Tests | Gap | The recorder checks actual launch. The new outside replay test replays the entire series and misses the shared feature commit. |
| Simplicity | Concern | The text check is simpler. Two different ways of deciding whether the ticket landed disagree on the same history. Share that decision. |

## Checks and limits

My fresh `cargo test` exited 0. All 453 tests passed (188 library, 12 CLI, 235 cycle, 18 machine), with none ignored. These include both changed replay tests and the push recorder. `cargo run -- specs preview sdlc-factory` exited 0 with `Validation: ok`. The independent cases above are separate from the repository suite.

[Verify's suite](evidence/q363-tests.log) reports 453 passed, none ignored. Its [probe](evidence/q363-probe.log) changed a permanent file after replaying the entire series. Both records cover this product.

r6 remains an accepted open minor for non-Unix builds, documented in `docs/DESIGN.md` under Known limits. All earlier dispositions except r9 stand. A name containing push text can trigger a refusal. Script contents were outside this check. Unrelated changes on the same paths before observation can require a person. I did not repeat browser checks or contact a live forge for the probes.
