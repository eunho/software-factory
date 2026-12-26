# T-10 ship

**Merged.** `gates.merge` is `human` on the base branch; a person approved the merge (answer 2 in `answers.md`).

Pull request: https://github.com/eunho/software-factory/pull/15

## Checks
- The branch is level with `origin/main` (`638c4f7`); no sync merge was needed.
- `factory ship-check T-10` on `75e24c7`: cleared.
- `cargo run --locked -- specs preview sdlc-factory`: `Validation: ok`.
- Verify and review: pass (Codex; build was Claude). No open blocker or major finding.
- GitHub reports the pull request mergeable and clean, with no status checks configured.

## Merge
`factory ship-check T-10` cleared `ecf1ea9`, which was merged as `69d8d1d84a3219ac614d66285707f8edda81bd5e`.

## Rollback
Revert the merge commit. `$FACTORY_HOME/machine-checks.json` is left unused and can be deleted.

## Known limits
- v1 (minor): checks within the same second show the same check time.
- r1 (minor): a timed-out local check can leave its login shell or tool running and overlap the next one. A permanently stuck tool could leave processes behind each round. Not listed in `docs/DESIGN.md`.
- Not tested against a live SSH host.

## Follow-ups
- T-11 (proposed): stop leftover processes after a timed-out local check (r1).

## Left for a person
Nothing for the merge. T-11 waits for approval.
