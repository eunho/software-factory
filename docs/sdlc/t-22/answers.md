# Answers: T-22

## Answer 1, to question q-0220

Source: the factory's answer inbox, `001.md`; a person, 2026-12-28T05:53:31Z.

> Allow one more build: fix v3 (resolve symlinks from the base tree, count link and target
> as check files, and ask a person when a path cannot be resolved). This also covers the
> verify and review that follow.

Source: factory answer inbox `002.md`.

<!-- factory:question q-0232 -->
## Answer 2: The factory, for the operator at 2026-12-28T06:49:51Z

<!-- factory:answered -->

Run the verify that follows the build you were allowed, and the review after it. Authority: the person's answer 1 to q-0220 (2026-12-28T05:53:31Z): 'This also covers the verify and review that follow.' Build q-0224-r1 reports v3 fixed, and v1, v2 and v3 are recorded closed. This covers no further build.

Source: factory answer inbox `003.md`.

<!-- factory:question q-0239 -->
## Answer 3: the operator at 2026-12-28T18:42:31Z

<!-- factory:human-answer -->

Run verify again on the pushed build. The earlier tries stopped because of the Codex usage limit, which has reset; they judged nothing. This also covers the review that follows.

Source: factory answer inbox `004.md`.

<!-- factory:question q-0272 -->
## Answer 4: The factory, for the operator at 2026-12-29T09:50:47Z

<!-- factory:answered -->

Run verify again on the pushed build, and the review after it. Authority: the person's answer 3 to q-0239 (2026-12-28T18:42:31Z): 'Run verify again on the pushed build. The earlier tries stopped because of the Codex usage limit... they judged nothing. This also covers the review that follows.' The tries since then (q-0245, q-0254, q-0264) also stopped without a verdict while Codex was out of credits; Codex runs are completing again. This covers no further build.

Source: factory answer inbox `005.md`.

<!-- factory:question q-0283 -->
## Answer 5: a person at 2026-12-29T16:39:24Z

<!-- factory:human-answer -->

Allow one more build, to make this smaller. Remove the tracing of check files: checkfiles.rs, the check_files setting, and what depends on them. With "Merge it when it is proven", a person is asked when the ticket changes the policy file or a path in the project's protected_paths, and in the other cases of the spec. A6, A7 and A14 are changed to that; v4 no longer applies. State under Known limits in docs/DESIGN.md that a changed test or check script does not ask a person unless its path is protected. Everything else stays. This also covers the verify and review that follow.

Source: factory answer inbox `006.md`.

## Answer 6: a person at 2026-12-31T01:56:26Z

<!-- factory:human-answer -->

T-18 and T-20 are merged and conflict with this branch, so do not review yet: end the review run as fail with next build and one finding, that the branch conflicts with main. Build then merges origin/main into the branch and resolves the conflicts, keeping what both sides do and test, and adds one line under Known limits in docs/DESIGN.md for T-20's open finding v2 (docs/sdlc/t-20/status.json). It adds nothing else. The verify and review that follow judge the whole ticket as it is after the merge, since no review has given a verdict on it yet. Judge findings by the AGENTS.md rules. This answer covers one build, one verify, and one review.

Source: factory answer inbox `007.md`.

<!-- factory:question q-0329 -->
## Answer 7: a person at 2026-12-31T05:32:25Z

<!-- factory:human-answer -->

Yes. Allow one more build that fixes only v5, v6 and v7, each with a regression test. The merge step reads the saved answers again before it decides, checks for open questions once more right before the merge command starts, and does not accept an approval given before the ticket was cancelled. If main has moved by then, for example because T-24 was merged, the build first merges origin/main and resolves the conflicts, keeping what both sides do and test. If main moves again before T-22 is merged, one further build may do only that merge. Nothing else is added. This also covers the verify and review that follow each of these builds. Judge findings by the AGENTS.md rules.

Source: factory answer inbox `008.md`.

<!-- factory:question q-0337 -->
## Answer 8: a person at 2026-12-31T12:01:33Z

<!-- factory:human-answer -->

Go with the recommendation: Yes. Allow one more build that fixes only r2, r3, r4 and r5, each with a regression test, and the verify and review that follow. The merge command must name exactly the checked commit, or it is not started. Submodule changes always count when the factory compares commits. An approval settles only the merge question it was given for. Code that changed after an approval always asks you again. r6 (minor, systems other than macOS and Linux) becomes one line under Known limits. If main moves before the merge, one further build may do only that merge.

Source: factory answer inbox `009.md`.

<!-- factory:question q-0341 -->
## Answer 9: The factory, for the operator at 2026-12-31T12:20:45Z

<!-- factory:answered -->

Run the verify that follows the build of human answer 8, and the review after it. Authority: the person's answer 8 to q-0337 (2026-12-31T12:01:33Z): 'Allow one more build that fixes only r2, r3, r4 and r5, each with a regression test, and the verify and review that follow.' Build q-0338-r1 used that build. The verify runs counted against the limit all started before answer 8, so its verify has not been used. The factory gate still has to pass on the pushed head first. This covers no further build beyond answer 8, which allows one more only to merge main if main moves. If verify or review fails, it goes back to the person.

Source: factory answer inbox `010.md`.

<!-- factory:question q-0353 -->
## Answer 10: eunho at 2026-12-31T18:34:45Z

<!-- factory:human-answer -->

Yes. Allow one more build that fixes only r7 and r8, each with a regression test. r8: a merge command that pushes to the base is refused before it starts when any option or refspec could force the update. r7: a completed rebase whose final tree is the checked one counts as a faithful merge, also when earlier commits added and removed temporary files; a merge that really changed something is still refused. T-26 is merged: the build first merges origin/main and resolves any conflicts, keeping what both sides do and test. Nothing else is added. If main moves again before T-22 is merged, one further build may do only that merge.
The verify and the review that follow judge these two fixes, the merge of main, and what they changed, and rely on the earlier verdicts for the rest. Stopping rule for this ticket: a further finding is major only when unchecked code can reach the base, a merge can go through without an approval it needs, or work can be lost. Everything else, also a needless question to a person, is minor and becomes one line under Known limits in docs/DESIGN.md or stays in the ticket's record. This covers the verify and review after each of these builds.

Source: factory answer inbox `011.md`.

<!-- factory:question q-0360 -->
## Answer 11: eunho at 2026-12-31T22:45:14Z

<!-- factory:human-answer -->

Yes. Allow one more build that fixes only r8 and r9, each with a regression test, by simpler rules instead of more cases. r8: a push to the base is started only as a direct `git push` in the form that is allowed now. Any other command whose text contains a push, for example through `sh -c`, `env` or an alias, is refused before it starts, whatever its options or line breaks. What a script file does inside stays a known limit, and tests may use script files. r9: after a rebase, the end of the replay counts, not the first commit that matches. The merge is recorded and the ticket closed only when the base then holds the checked content on every path the ticket's commits touched. When the factory cannot tell, it asks a person. Nothing else is added. If main moves before T-22 is merged, one further build may do only that merge.
The verify and the review that follow each of these builds judge only these two fixes and what they changed, and rely on the earlier verdicts for the rest. The stopping rule of answer 10 stays, with one addition: a finding that needs ship itself to write an unusual merge command is minor and becomes one line under Known limits in docs/DESIGN.md.

Source: factory answer inbox `012.md`.

<!-- factory:question q-0365 -->
## Answer 12: eunho at 2026-12-31T23:54:11Z

<!-- factory:human-answer -->

Go with the recommendation: No further build. Treat r9 as minor: what is left of it needs someone outside the factory to rebase the ticket branch by hand, drop a commit and push it to main, and the same closing check is in main today. It stays open as a minor finding in the ticket's record. Run review once more only to record this: set r9 to minor, judge nothing again, rely on the earlier verdicts, and end as pass with next ship. Ship then goes on as usual, lists r9 in the pull request as a known limit, and asks me before the merge. If main moves before T-22 is merged and that needs a build, one further build may do only that merge, with the verify and review of that merge.

Source: factory answer inbox `013.md`.

<!-- factory:question q-0368 -->
## Answer 13: eunho at 2027-01-01T06:13:34Z

<!-- factory:human-answer -->

Approved. Merge pull request 37 with a normal merge commit after fresh clearance, with r6 and r9 open as minor findings.
