# T-22 independent review · q-0361-r1

**Fail → Build.** [Answer 11](answers.md) resolves q2 and authorizes one repair build for r8 and r9, with a regression test for each. Both remain open majors. Risk stays high. r7 stays closed and r6 remains a documented minor.

## Evidence for this handoff

The reviewed product has not changed. I compared the Verify candidate (`2f49eb2`), the prior review claim (`96664e2`) and the pushed verdict (`3dbe1cc`) to this claim (`b7847e8`). For each starting commit, `git diff --exit-code --ignore-submodules=none <start> b7847e8 -- . ':!docs/sdlc/t-22'` exited 0 with no output. Fetched main at `b706f98` is already an ancestor.

I checked the repair diff since `8258505`, the five axes and the evidence below. The command scan still splits on newlines (`src/merging.rs:1161–1174`). The replay search still returns at the first matching snapshot (`src/proof.rs:254–265`), and closure checks the supplied ancestor (`src/proof.rs:1124–1144`). The earlier verdict stands. The probes below were run by q-0359-r1.

This run's `cargo test` exited 0 with 452 passed (188 library, 12 CLI, 234 cycle, 18 machine), none failed or ignored. The two existing cycle tests passed. Neither covers the corresponding failure below. I did not repeat the prior independent probes.

## Scope authorized by answer 11

1. **r8.** Keep the existing allowed direct `git push` form. Refuse every other command containing a push before it starts, regardless of options or line breaks. Assert whether the command actually started. The allowed inline shell example at `src/merging.rs:1667` must now be refused. Tests may use script files. Their contents remain a known limit.
2. **r9.** Judge the end of the replay. Record and close only if the base then matches the checked content on every path touched by the ticket's commits. Ask a person if that cannot be determined. Include the feature-first order missing from `tests/cycle.rs:7373–7376` and check both the mark and closure.

Use simpler rules for these two fixes. No other changes are authorized. If main moves before T-22 merges, one further build may only integrate main. Verify and Review after each build judge the two fixes and their effects, retaining earlier verdicts elsewhere. Under answers 10 and 11, further findings are major only for unchecked code reaching the base, missing required approval or lost work. A finding requiring Ship itself to write an unusual merge command is minor and gets one line under Known limits in `docs/DESIGN.md`.

## Retained review from q-0359-r1

Takeover of q-0358-r1, attempt 3. I reviewed both fixes, the T-26 integration and their effects. The earlier review at `70dbd21` and [Verify](verify.md) stand elsewhere. No product edits, live forge merges or forced updates. The independent probes used the candidate CLI with the `Cycle` fixture in a temporary harness, isolated homes and local bare remotes. Each went through `at_ship` with low risk, a green test command and a claimed Ship run.

- `git diff --exit-code 2f49eb2 96664e2 -- . ':!docs/sdlc/t-22'` exited 0. Verify at `092cf20` covered the product at the routed head `07a203d` and takeover claim `96664e2`.
- The same comparison between `6d67c1d` and `8258505^1` exited 0. The second parent equals fetched main `b706f98`. `git merge-tree --write-tree 8258505^1 8258505^2` reproduced tree `d97b44e74ae53900dd02dcd1cc856a4386618dfb`. The supervisor matches main byte for byte. The integration retains both sets of tests.
- After integration the only product changes are in `src/branch.rs`, `src/merging.rs`, `src/proof.rs`, `tests/cycle.rs` and `docs/DESIGN.md`. The [Verify logs](evidence/q357-integration.log) include formatting, Clippy and spec validation. [Verify's suite](evidence/q357-tests.log) passed 452 tests.

My fresh `cargo test` exited 0 with all 452 tests passing (188 library, 12 CLI, 234 cycle, 18 machine), none ignored. These included both repair tests, the command unit test and all 13 `late_stop_` tests with tmux installed. `cargo run -- specs preview sdlc-factory` exited 0 and printed `Validation: ok`. The probes below exercised additional cases outside that suite.

## r8 · Major · A force option reaches a continued shell push

**Open.** A14 and the no-force requirement in the [spec](spec.md#must-stay-the-same). The new direct Git option list works for the original cases. The same protection is promised for a push written out in a shell command at `docs/DESIGN.md:1620–1625`. At `src/merging.rs:1096–1104,1161–1174`, the check splits on every newline and looks for a push separately in each piece. The shell treats backslash followed by newline as continuation of the same command. A continued option is therefore missed. The direct Git check only applies when the executable is Git. Lines 1060–1061 and 1233–1237 then release the shell command. A concurrent advance of the base can be overwritten even when the source OID is correct.

Reproduce with the recorder from `tests/cycle.rs:8080–8124`, using its absolute path in `merge_step` at lines 7278–7286. The recorder writes its arguments and exits 1. Only the recorder receives these arguments. Leave the factory's own Git unchanged. Pass the checked OID as `$1` and use the destination `origin "$1:refs/heads/main"`. Compare a space after `push` with a space, backslash, newline and two spaces. Clear the recorder file between calls.

| Option and layout | CLI exit | Recorder |
| --- | --- | --- |
| `--force` on one line | 1, refused before launch | Absent |
| `--force` on continued line | 1, command failed | `push --force origin 4cc12eb0627698eb6f23989e367e899864a4fec4:refs/heads/main` |
| `--quiet` on continued line | 1, command failed | Same arguments with `--quiet` |

The base stayed at `af02c9863832`. The launch distinction reproduced with a second checked OID. This is visible command text, independent of any hidden script behavior. Require a provably non-forcing push before launch, including across line continuations. Add the paired recorder cases and assert absence of a launch on refusal.

## r9 · Major · An intermediate match certifies an altered replay

**Open.** A14, A18, A19 and answer 10. Unchecked code remained on the base and the factory recorded a successful merge and closed the ticket. The check happens after the push. It cannot undo the push, but it must refuse to certify the altered result.

At `src/branch.rs:736–753` candidates are oldest first. `src/proof.rs:254–265` now includes temporary paths, but still returns on the first faithful snapshot. When the permanent feature lands before the temporary edit, that first snapshot already matches. The rest of that very replay goes unexamined. `src/merging.rs:947–964` saves the earlier SHA. Closure at `src/proof.rs:1124–1144` verifies that ancestor, missing the omitted cleanup.

Reproduce by reversing the two path groups in the `before` fixture at `tests/cycle.rs:7373–7376`. Commit `src/feature.rs` first, then `tests/temporary.rs` containing `pub fn scratch() {}`, then remove the latter in the Build result. Run the clean replay and the existing `leaves` alteration at lines 7403–7409 with `cherry-pick -x --allow-empty`. Only the latter restores the temporary file in the cleanup commit. Each command pushes its whole series once. Compare the checked SHA to the fetched base with `git diff --name-status`, retry with the marker command and call `closes` with the returned SHA.

| Replay | Checked | Fetched base | Diff | Recorded merge |
| --- | --- | --- | --- | --- |
| Clean | `4156d744bc5c` | `a5279f96d345` | Empty | `98e3569` |
| Altered | `661afcd4f32e` | `a88ba096dcb5` | `A tests/temporary.rs` | `98e3569` |

Both exited 0, wrote the mark, returned the same result on retry without running the marker, and reached `done`. In both histories `98e3569` added the feature and `4ecdd97` added the temporary file. Only the clean replay deleted it. A first independent altered replay also closed with this file present. An intermediate paired run collided on a temporary directory during setup. The table uses the completed rerun with distinct fixture directories.

Judge the completed replay before issuing a mark. Require evidence that the replay finished with the checked content on all touched paths. If the boundary is uncertain, hold for a person. Cover both commit orders, clean and altered outcomes, retry, and refusal of closure on an intermediate SHA.

## Five axes

| Axis | Verdict | Evidence |
| --- | --- | --- |
| Correctness | Fail | r7's clean replay now survives temporary edits. r9 allows a different final tree to close. |
| Scope | Pass | Reproduced integration and five-file repair diff above. No change to policy or dependencies. |
| Security | Fail | r8 still permits a command capable of losing base work. r9 records proof for an incomplete replay. |
| Tests | Gaps | Direct push cases check actual launch. Replay cases check marks and retries. Both omit the variants above. |
| Simplicity | Concern | The direct option list is narrow. The separate text scan interprets shell command boundaries differently from the shell, as r8 shows. |

r6 remains an accepted open minor under answer 8, documented at `docs/DESIGN.md:2578–2579`. The prior disposition of r1–r5 and v1–v7 stands. I did not repeat browser or self-update checks, or infer the behavior of opaque external scripts.
