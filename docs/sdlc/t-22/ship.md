# T-22 · Project merge approval

[PR #37](https://github.com/eunho/software-factory/pull/37) · **Held for operator approval.** High risk. Answer 12 and the human merge gate on main require a decision before merge. Recommend a normal merge commit through the PR after fresh clearance of its exact head. Do not manually replay the branch.

Projects can ask on every merge or allow proven changes to merge automatically. The merge step checks the commit, policy, risk, attempts and approval before starting. The dashboard explains holds and shows merge records. The factory's own repository always asks.

## Evidence

- [T-22](ticket.md) · [Criteria](spec.md) · [Operator decisions](answers.md). Answer 5 narrows A6, A7 and A14. A changed check script alone prompts only when its path is protected.
- [Build](build.md) by Claude Opus 5.6. The spec preview passed. A CLI launch failed during concurrent checks, then all 12 CLI tests passed in isolation.
- [Verify](verify.md) passed by Codex GPT-6. Its A1–A24 table maps project settings and policy (A1–A8), approvals and enforcement (A9–A17), recovery and records (A18–A22), guidance and checks (A23–A24) to logs. The latest command and replay probes supplement retained coverage. All 453 Rust tests passed.
- [Review](review.md) passed by Codex GPT-6. Answer 12 resolved the severity of r9 without a new test run. No open major or blocker.
- Factory gate green at `8800180aac5fb12f8a36dd6f13a0180d4b7bc373` for formatting, Clippy with warnings denied and locked tests. Main `b706f98` is included. Ship found no change outside this ticket since the gate. `factory ship-check T-22` cleared `507e025` before this hold. That clearance expires during the hold.

## Known limits and follow-up

- **r9 (minor, A18/A19/A21)**. An outside manual rebase that retains the feature commit, drops cleanup and pushes to main can leave an unchecked temporary file while the factory records closure. Main already has this closing behavior. Answer 12 accepts the limit and leaves r9 open.
- **r6 (minor)**. Non-Unix builds lack process helpers. Script file contents also remain outside command validation.
- T-23 will use the approval and merge records. No additional repair build requested.

## Rollback

Pause dispatch and reconcile any in-flight merge against main. Preserve approvals, choices and merge records. Revert the merge through a reviewed PR, restore the prior runtime and bundled guidance, then confirm human gating before resuming. The older runtime does not enforce the new project choices.
