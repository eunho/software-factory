# Answers: T-20

## Answer 1: a person, 2026-12-28T05:53:27Z, question q-0218

Source: the factory's answer inbox, `tickets/t-20.answers/001.md`.

> Allow one more build: fix r1 (give both hub test fixtures the quiet shell) and r2 (refuse and withhold lead advice when the question has changed, also when the refresh fails). Record r3 and r4 under Known limits in docs/DESIGN.md. This also covers the verify and review that follow.

## Answer 2, 2026-12-28T18:42:27Z, question q-0241

Source: the factory's answer inbox, `tickets/t-20.answers/002.md` (human).

> Run verify again on the pushed build. The earlier tries stopped because of the Codex usage limit, which has reset; they judged nothing. This also covers the review that follows.

## Answer 3, 2026-12-28T23:44:43Z, question q-0256

Source is the human answer in the factory inbox, `tickets/t-20.answers/003.md`.

> Run review again on the verified build. The earlier tries stopped because of the Codex usage limit, which has reset; they judged nothing.

## Answer 4, 2026-12-29T16:39:29Z

Source is the human answer in `tickets/t-20.answers/004.md`.

> A rule was added to AGENTS.md on main: a finding that needs two independent failures at once is minor, also for security, unless someone without access to this computer account can cause it. Judge open and new findings by it. Add no further handling for such cases; record them under Known limits in docs/DESIGN.md.

## Answer 5, 2026-12-29T21:38:00Z, question q-0290

Source is the human answer in `tickets/t-20.answers/005.md`.

> Run one more review on the verified build. Judge only what changed since the last review that gave a verdict, and whether its findings are closed. Judge findings by the AGENTS.md rule named in answer 4.

## Answer 6, 2026-12-30T23:51:46Z, question q-0300

Source is the human answer in `tickets/t-20.answers/006.md`.

> T-18 is merged and conflicts with this branch, so do not review yet: end this run as fail with next build and one finding, that the branch conflicts with main. Build then merges origin/main into the branch and resolves the conflicts (docs/DESIGN.md, src/runner.rs, and any other), keeping what both sides do and test, and adds nothing else. The verify and review that follow judge the merge and what changed since the last review that gave a verdict, and rely on the earlier verdicts for the rest. Judge findings by the AGENTS.md rules. This answer covers one build, one verify, and one review.

## Answer 7, 2026-12-31T01:46:19Z, question q-0313

Source is the human answer in `tickets/t-20.answers/007.md`.

> Approved. Merge pull request 30 after fresh clearance. Propose no ticket for v2: T-27 is declined and T-22 adds that line to Known limits.
