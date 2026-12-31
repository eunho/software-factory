# T-24 shipment

[PR #32](https://github.com/eunho/software-factory/pull/32) addresses
[issue #26](https://github.com/eunho/software-factory/issues/26). A usage stop
pauses launches across projects on the affected harness and preserves attempts.
Eligible work can use a fallback. The dashboard explains the wait and lets an
operator end it.

## Merge decision

[Human answer 3](answers.md) approves PR #32 after fresh clearance with
r4 and r5 open as minor findings. No further operator action is required.
Run q-0331-r1 repeated `cargo test` with 398 passes and no failures or
ignored tests. After fetching main, `factory ship-check T-24` returned
`cleared 552060604adceb5794cfeb0a9a99d1f9b70c27e3: merge exactly this commit`.
GitHub merged that commit as `f42352aa978410980b277faada4d62008f137c7e`.
Ship fetched main and verified the second parent and identical trees.

## Checks

- Ship ran `cargo test`. All 398 passed (177 library, 12 CLI, 191 cycle,
  18 machine), with zero failures and zero ignored.

- Main 8ab47d1 is an ancestor through 110243d. The factory gate passed at
  c6a355d for formatting, locked Clippy with warnings denied and locked tests.
  Ship found no differences outside this ticket's directory since that gate.
- Claude Code built the fixes and integrated main. Codex [Verify](verify.md)
  passed AC1–20 and S1–9. [Browser and restart checks](evidence/verify-live.txt)
  and the [isolated update](evidence/verify-update.txt) cover recovery.
  Codex [Review](review.md) passed with seven findings closed and two minors
  open. It matched 135 of 135 completed Codex runs to distinct sessions.
  No live provider limit was induced.
- GitHub reported MERGEABLE and `factory ship-check T-24` cleared
  2e8f53a430736dbdee4e2ea922293ca71a80c893. This records the check only.
  Later Ship commits change ticket records alone.

## Known limits and follow-ups

- The operator declined T-28. No new ticket will be filed for r4 (concurrent dispatchers can repeat a lead reminder) and r5
  (a completion in the first second of a pause can prolong the next wait).
  Neither changes custody or attempt counts.
- T-29 extends coverage to persistent seats.
- T-30 checks window-only Codex detection when a real example becomes
  available. Current proof uses stand-ins.

## Rollback

Drain retries, revert the merged PR through a reviewed PR against main and
redeploy the prior build. Preserve pause records and run history. Check live
session ownership before dispatch resumes because the old build ignores pauses.
