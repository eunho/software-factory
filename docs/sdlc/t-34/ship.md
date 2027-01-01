# T-34 · Show how outside dependencies were verified

[PR #38](https://github.com/eunho/software-factory/pull/38) resolves #33. Define lists outside dependencies per criterion. Verify records how it checked them and Review can downgrade that assessment. The factory now requires a person when evidence depends on a stand-in or the dependency list is unknown. The ticket, merge card and CLI explain why. Queue and route output omit the details.

## Evidence

[Verification](docs/sdlc/t-34/verify.md) maps each criterion to its logs. [Review](docs/sdlc/t-34/review.md) confirmed both major fixes and passed with two minors. Claude Opus 5.6 built the change. Separate GPT-6 runs verified and reviewed it.

| Criteria | What passed | Evidence in docs/sdlc/t-34/evidence |
| --- | --- | --- |
| AC1, AC3–6, AC8, AC17–18 | Bundled instructions, safe reads, comparison and review duties | verify-words.log |
| AC2, AC7, S3 | 656 historical statuses across 21 tickets and the new record in both key orders | verify-r1-history.log |
| AC9–12, S1–2 | Approval, receipt recovery, replacement and unchanged routing | verify-r1.log, verify-r1-check.log |
| AC13–16, S4 | Chrome and isolated hub, CLI output, privacy and local operation | verify-r1.log |
| AC19 | Regression suite, contract example and preview | verify-r1-check.log |

## Not tried for real

No stand-in-only criteria. Verify recorded 20 real and three real-data proofs. The skill checks establish written requirements. Future agent behavior and hosted PR operations were outside the verification fixtures.

## Checks and merge

The factory gate passed formatting, Clippy and locked tests on `16f451d1636db82590b7d6ad7a7329f8357c02d8`. Only T-34 artifacts changed since. Review and Ship each passed all 468 tests with `cargo test` and got `Validation: ok` from `cargo run -- specs preview sdlc-factory`. The branch includes base `5fc9d07` without a sync merge.

The first merge attempt returned 3 for project policy, high risk and the Build and Verify attempt limits. Answer 1 approved `eacec13624327b6c04532ba27e007c06b29249c1`. Only ticket artifacts changed afterward.

Ship reran `cargo test` (468 passed, zero ignored) and `cargo run -- specs preview sdlc-factory` (Validation: ok). GitHub showed no checks and a clean merge state. `factory ship-check T-34` proved `99d9148842ec93a194e2f24761169b522f8153aa` and confirmed approval covered it. `factory merge` merged PR #38 as `ed8d6aca8d820ec8de913dea809cf0ddf98a35cb`, confirmed on main. No further operator action is required for T-34.

## Rollback

Pause automatic merges. Revert the merge commit with `git revert -m 1 <merge-commit>` through a reviewed branch and redeploy the previous binary and bundled skills together. Preserve the factory records. Older binaries cannot read merge records containing the new stand-in case. Keep human review in place for affected tickets.

## Proposed follow-ups

- T-36 (r2) covers a damaged dependency list hiding a known reason. Approval remains required.
- T-37 (r3) covers post-squash ship-check failing to show saved lines. The ticket retains them and pre-merge checks work.
