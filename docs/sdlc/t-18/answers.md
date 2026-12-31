# T-18 answers

## Answer 1: human, 2026-12-27T22:13:10Z
Source: factory answer inbox, `001.md`, for the question of queue item q-0180.

Allow one more build, and the verify and review that follow. AC4 is changed: its limit of six failed starts, then a person, counts for a ticket's work only. Work without a ticket keeps today's behaviour. That makes v1 minor: do not add code for v1 or v2, record both under Known limits in docs/DESIGN.md. In the same build, merge the current origin/main (T-17 is merged) into the branch and resolve the conflicts in docs/DESIGN.md and tests/machines.rs, keeping what both sides say and test. Keep the two fixes in src/update.rs and src/hub.rs.

## Answer 2: human, 2026-12-28T05:53:18Z
Source: factory answer inbox, `002.md`, for the question of queue item q-0213.

Allow one more build: fix r1 and r2 (when the latest builder cannot be determined, hold instead of judging). Record r3 and r4 under Known limits in docs/DESIGN.md. This also covers the verify and review that follow.

## Answer 3: human, 2026-12-28T18:42:22Z
Source: factory answer inbox, `003.md`, q-0240.

Run verify again on the pushed build. The earlier tries stopped because of the Codex usage limit, which has reset; they judged nothing. This also covers the review that follows.

## Answer 4: human, 2026-12-29T04:46:30Z
Source: factory answer inbox, `004.md`, q-0266.

<!-- factory:human-answer -->

Run review again on the verified build. The earlier tries stopped because of the Codex usage limit, which has reset; they judged nothing.

## Answer 5, human, 2026-12-29T16:39:26Z
Source: factory answer inbox, `005.md`.

<!-- factory:human-answer -->

A rule was added to AGENTS.md on main: a finding that needs two independent failures at once is minor, also for security, unless someone without access to this computer account can cause it. Judge open and new findings by it. By it r11 and r12 are minor: keep a fix that is already pushed and passes, otherwise record them under Known limits in docs/DESIGN.md. Add no further handling for such cases.

## Answer 6, human, 2026-12-29T21:37:54Z
Source: factory answer inbox, `006.md`, q-0291.

<!-- factory:human-answer -->

Treat r14 as minor: it needs a failed queue write and hand claims inside one sweep. Allow one build that only records it under Known limits in docs/DESIGN.md; change no product code and no tests. The verify and review that follow judge only what changed since 56b1e2b, the head of the last review, and rely on the earlier verdicts for the rest. Judge findings by the AGENTS.md rules.

## Answer 7: human, 2026-12-30T23:44:21Z
Source: factory answer inbox, `007.md`, q-0303.

<!-- factory:human-answer -->

Go with the recommendation: approved. Merge pull request 29.
