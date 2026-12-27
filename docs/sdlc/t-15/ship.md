# T-15 Ship

The dashboard explains the browser lock and makes disabled settings visually distinct. Both model controls list known names and support custom names while preserving draft values across redraws. The design contract documents the new controls. [Issue #18](https://github.com/eunho/software-factory/issues/18)

| Criteria | Evidence |
| --- | --- |
| AC1–AC3 | Independent Chrome checks of lock notices, disabled styling, and 4.84:1 minimum text contrast |
| AC4–AC12 | 42 retained browser checks plus independent Chrome probes for model selection, drafts, Save, and name widths |
| AC13–AC14 | Captured request bodies at both scopes and the design contract diff |
| AC15 | Formatting, Clippy, and 244 locked tests passed in retained gate evidence |

The [Verify report](verify.md) records the criterion-by-criterion results and fixture limits. Verify and [Review](review.md) passed on Codex, independent of the Claude Code build. Review retained two minors covering duplicate “same” labels for a custom name and horizontal scroll reset on narrow tables. Review also recorded a transient Machines test reset that passed on rerun.

The factory gate was green at `be238cac0bb0a9cfe1cf4ae447f8075b3c0640e6`. The ticket branch already contains base `1ddbd9553bea21132a9ae3286edfccd426539fc5`. Ship changed ticket artifacts only. `factory ship-check T-15` cleared `978561a62f20b00b958bde38286c7fc8be1b977c` during the initial Ship run.

## Merge and rollback

The operator approved PR #20 in [answer 001](answers.md). Ship-check cleared pushed head `95947fd89fab15fffc8e6eacf0b575cb4474eb5e`. GitHub merged that head into main as `ae897fa12cbfe9667793194a8c9686d57afd2415`. If rollback is needed after merge, revert the merge commit on main and run the configured lint and test checks before rebuilding the binary.

## Follow-ups

Review records both minor UI findings and the existing draft cleanup limits. No follow-up tickets were opened during Ship.

Pull request [#20](https://github.com/eunho/software-factory/pull/20). Merged. No operator action remains.
