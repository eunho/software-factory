# T-22 independent review · q-0355-r1

**Fail → Build.** [Answer 10](answers.md) resolves q1. The person authorized one repair build. Both existing majors remain open. Risk stays high. r6 remains a documented minor.

The previous five-axis verdict stands. `git diff --exit-code 6d67c1d c9028b3 -- . ':!docs/sdlc/t-22'` exited 0 with no output. The pushed review at `e4fab0d` and this claim have the same product code as Verify examined. I checked the early return in `src/proof.rs:244–261`, the option filtering in `src/merging.rs:1139–1148` and the two test gaps below. The reproduction results below belong to q-0350-r1.

This run’s `cargo test` exited 0. All 436 tests passed (187 library, 12 CLI, 219 cycle and 18 machine). The suite omits the two cases below. I did not repeat the prior probes.

## Authorized handoff

1. Build first merges `origin/main`, preserving both sides' behavior and tests. T-26 landed at `b706f98`. The common ancestor is `f42352a`. A preview with `git merge-tree --write-tree --name-only c9028b3 b706f98` exited 0 with no conflicts. Integration remains with Build.
2. Fix only r7 and r8, with a regression test for each. For r7, recognize a completed rebase with the checked final tree even after temporary edits, including recovery after a command error. Keep rejecting altered results. For r8, refuse any option or refspec that could force a base update before launching the command. Test whether it started.
3. Verify and Review judge those fixes, the integration and their effects. Earlier verdicts stand elsewhere. If main moves again before T-22 merges, one further build may only integrate main, followed by the same checks.

For those checks, a new finding is major only if unchecked code can reach the base, a required approval can be skipped or work can be lost. Record other findings, including needless questions, as minor in this ticket or in Known limits.

## Retained review from q-0350-r1

This takeover repeated all five axes on `078439d` from main `f42352a`. The claim is `65d7a26`. Main is an ancestor. Verify passed at `85849a0` on the code of `6d67c1d`. The following check exited 0 with no output.

```sh
git diff --exit-code 6d67c1d 65d7a26 -- . ':!docs/sdlc/t-22'
```

### Findings

I used the candidate binary and the [realTicket fixture](evidence/page.mjs#L326) with separate temporary homes, work clones and local bare remotes. I used `serve --once` to dispatch between phases, automatic merging, low risk and a green test command. Each case went through both judges and a claimed Ship run with running status. Commit prefixes below identify these runs only.

#### r7 · Major · Rebase recovery rejects a clean final tree

**Open.** A14, A18 and the supported rebase method. In `src/proof.rs:244–261`, landing detection looks only at commits touching the paths that differ in the final change. It returns at the first matching snapshot, even if the full comparison calls that snapshot altered. A later cleanup of a temporary file has no net diff, so the search misses it entirely. At `src/merging.rs:966–970,1063–1069` the step record is removed and Ship is sent to a person. A retry reaches the same comparison at lines 1031–1040.

Reproduce with two ordinary Build commits. Add the finished source, its permanent test and a temporary test scaffold in the first. Delete just the scaffold in the second. Pass Build, Verify and Review. In Ship, take the full OID from `factory ship-check T-1`. Use the rebase stand-in from `tests/cycle.rs:6939`, adding `-x` to ensure fresh commit IDs. With the work clone on the base, the merge command receives that OID as `$1` and runs the following.

```sh
git cherry-pick -x --allow-empty main..$1 && git push -q origin main && exit 7
```

The bare remote received the whole series. The command deliberately reported an error after the push. I retried with a marker command taking the same OID.

```text
ship-check 25aa7d178ac1  person=false
dcad507 build              adds tests/temporary.rs with the permanent files
1ffb9dc remove scaffold    deletes tests/temporary.rs
13c4038 ship               final main
git diff --name-only 25aa7d178ac1 main    (empty)
merge exit 1, retry exit 1, retry command started false
"merged_sha dcad507715dd changed tests/temporary.rs beyond merging the ticket branch"
step.json absent, merged.json absent
```

A command that exited successfully after the same replay also produced factory exit 1 and no mark (checked `ffac2669aa71`, final main `6cb45d8b06c3`, empty diff). Without the scaffold commits the control returned `merged` and wrote the mark. The combined driver timed out after printing both comparisons. The separate exit-7 and retry driver completed.

This breaks normal rebase delivery after a multi-commit edit and leaves a successful merge without its proof record. Check the full candidate tree at the end of the replay before declaring it altered. Include commits that restore temporary edits and retain rejection of genuinely altered merges. Add a regression for both command outcomes, the mark, retry and closure.

#### r8 · Major · The direct push check accepts force options

**Open.** The spec at lines 185–188 requires a non-forced push. `src/merging.rs:1139–1148` discards every option after `push` while validating. Lines 1099–1110 check the refspec alone. Lines 1060–1061 and 1195–1208 release the original arguments. A correct OID does not protect work another writer adds to the base between proof and push. A forced update can discard that work. Concurrent base advancement is normal and the impact is potential data loss.

To test launch without making a forced update, I used an executable named `git` in a temporary directory, passed by absolute path **only** as the merge command. It logged its arguments and exited 1. The factory's own proof and base reads used real Git. With `FACTORY_MERGE_SECONDS=1` and checked commit `2d08a92f913368f98c6df07478aae5da9dbc242e`, the observations were as follows.

| Arguments after the recorder | Launched |
| --- | --- |
| `push --quiet origin HEAD:refs/heads/main` | No |
| `push --force origin <checked>:refs/heads/main` | Yes |
| `push -f origin <checked>:refs/heads/main` | Yes |
| `push --quiet origin <checked>:refs/heads/main` | Yes |

All four calls exited 1. Only the first said the command was refused. The recorder saw the other three argument lists verbatim. The base stayed at `f3c98926c76d`. No force push was performed.

Construct the supported fast-forward push from the checked OID and base, or validate the options as well as the refspec and reject any form that can force the update. Extend the stale-command test at `tests/cycle.rs:7580` with a recorder so an unsuccessful command cannot be mistaken for a refusal.

#### r6 · Minor · Non-Unix process support

**Open, accepted limit under answer 8.** `src/merging.rs:907,1207,1252` calls Unix-only helpers at `src/gate.rs:469–470` and `src/branch.rs:91–92`. DESIGN now records the limitation. Static assessment only.

### Five axes

| Axis | Verdict | Evidence |
| --- | --- | --- |
| Correctness | Fail | r7. I also traced answer recovery, cancellation, question handling, the final custody check and mark persistence. |
| Scope | Pass | The 32 files outside the ticket cover runtime, tests, dashboard and guidance. The answer-8 commit `7642048` addresses r2–r5, their regressions and r6 documentation. The base policy is unchanged. |
| Security | Fail | r8. The review also covered the action and seat checks, fixed event summaries, approval attribution, question/commit binding and rendering of agent text. |
| Tests | Gaps | Existing tests retain base assertions. The rebase fixture never restores a temporary path. The push tests reject a leading plus and stale sources but omit force flags with the right source. |
| Simplicity | Pass | Verdicts and approvals share the clean-merge comparison. Both card locations use the same payload. The direct push parser can be narrowed as part of r8. |

### Prior findings and evidence

r1 stays closed by ancestry. Answer 5 retired v1–v4 and the check-file tracer. The v5–v7 regressions and [answer and question probes](evidence/q342-probes.log) plus the [cancellation retry](evidence/q342-cancel.log) cover the three earlier holds. The first cancellation probe had a fetch error. The fixes reconcile saved answers under the ticket lock, check questions again under the queue lock and filter approvals by cancellation count.

r2–r5 stay closed for their original cases. The direct stale source is refused, gitlink comparisons include hidden submodules, a separate Ship question stays open and changed code asks again after a tries reset. See `tests/cycle.rs:7580,7613,7649,7706` and [Verify's rerun](evidence/q342-retry.log). r8 concerns a valid source with unsafe push semantics.

[Verify's first suite](evidence/q342-tests.log) failed one limits test. Its isolated retry and full rerun passed. [Verify's page and lint log](evidence/q342-page.log) records 68 passing browser checks, formatting and Clippy. I did not repeat the browser checks, merge on a live forge, run self-update or edit product code. The factory cannot infer what an arbitrary wrapper does with the supplied OID.

My fresh `cargo test --locked` exited 0. All 436 tests passed (187 library, 12 CLI, 219 cycle, 18 machine), including the earlier regression cases. None failed or were ignored. `cargo run --locked -- specs preview sdlc-factory` exited 0 and printed the starter team.
