# T-10 ship

**Merge-ready, held for approval.** `gates.merge` is `human` on the base branch.

Pull request: https://github.com/eunho/software-factory/pull/15

## Checks
- The branch is level with `origin/main` (`638c4f7`); no sync merge was needed.
- `factory ship-check T-10` on `75e24c7`: cleared.
- `cargo run --locked -- specs preview sdlc-factory`: `Validation: ok`.
- Verify and review: pass (Codex; build was Claude). No open blocker or major finding.
- GitHub reports the pull request mergeable and clean, with no status checks configured.

## Merge
Not merged. After approval, run `factory ship-check T-10` again and merge exactly the commit it clears.

## Rollback
Revert the merge commit. `$FACTORY_HOME/machine-checks.json` is left unused and can be deleted.

## Known limits
- v1 (minor): checks within the same second show the same check time.
- r1 (minor): a timed-out local check can leave its login shell or tool running and overlap the next one. A permanently stuck tool could leave processes behind each round. Not listed in `docs/DESIGN.md`.
- Not tested against a live SSH host.

## Follow-ups
- T-11 (proposed): stop leftover processes after a timed-out local check (r1).

## Left for a person
Approve the merge of pull request 15.
