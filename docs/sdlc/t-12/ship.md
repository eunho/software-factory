# T-12 ship

**Merge-ready, held for approval.** `gates.merge` is `human` on the base branch.

Pull request: https://github.com/eunho/software-factory/pull/17

## Checks
- The branch is level with `origin/main` (`69d8d1d`); no sync merge was needed.
- `factory ship-check T-12` on `8218ffb`: cleared.
- Verify and review: pass (Codex; build was Claude). No open blocker or major finding.
- All ten acceptance criteria are proven in `verify.md`.

## Merge
Not merged. After approval, run `factory ship-check T-12` again and merge exactly the commit it clears.

## Rollback
Revert the merge commit. No data or file format changes.

## Known limits
- r2 (minor): if the first of the two status reads in a verify or review completion fails and the second succeeds, an invalid result is recorded without the check. The router still rejects it.
- The router, unchanged here, still sets aside two kinds of fresh triage result on an approved or ready ticket (`build.md`).

## Follow-ups
- T-13 (proposed): use one status read for judge completion (r2).
- T-14 (proposed): keep fresh triage requests for a person in the router.
- Not filed: other content checks of `status.json` (the ticket put them out of scope).

## Left for a person
Approve the merge of pull request 17.
