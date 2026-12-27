# T-12 ship

[Pull request 17](https://github.com/eunho/software-factory/pull/17) merged into main as `1ddbd9553bea21132a9ae3286edfccd426539fc5`.
Operator approval is recorded in `answers.md`.

## Checks

- Synced with main at `89602733221aaaf3d66612f0aa402d6a7c0da9e2` without conflicts.
- Fresh `factory ship-check T-12` passed and cleared `629855a710341ed023d03869b7e971b8c40d5920`.
- Verify and review passed (Codex judges, Claude build). All ten criteria are mapped in `verify.md`. The sole open finding is minor.
- Confirmed the merge commit is on main and its tree matches the cleared head.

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

None.
