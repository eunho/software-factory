# T-9 ship

**Merged.** `gates.merge` is `human`; approved in answer 3.

Pull request: https://github.com/eunho/software-factory/pull/13

## Checks
- The branch is level with `origin/main` (`860936e`); no sync merge was needed.
- `factory ship-check T-9` on `3982ab3`: cleared.
- `cargo run --locked -- specs preview sdlc-factory`: `Validation: ok`.
- Verify and review: pass (Codex; build was Claude). No open blocker or major finding.
- GitHub reports the pull request mergeable and clean, with no status checks configured.

## Merge
Merged at 2026-12-26T10:44:12Z as `638c4f745957018633f5883a29577d5ef65a3d33`, from the cleared commit `3982ab3`.

## Rollback
Revert the merge commit. No stored data changes; `checkout.lock` in the instance state is left unused. Checkouts already fast-forwarded stay at the newer commit.

## Known limits
- A failed `git merge --ff-only` is not undone and can leave files that a person must tidy (answer 1).
- r2 (minor): a branch switch during the checks can fast-forward the newly selected branch.
- v5 (minor): very slow local git calls plus a stalled fetch can leave the note without the cached commit id.
- r3 (minor): an unrelated item whose body has the note's heading makes `queue claim` print a spurious `packet:` line. Not listed in `docs/DESIGN.md`.
- A fast-forward does not update submodule working trees.
- Not tested against live SSH authentication or other platforms.

## Follow-ups
None filed.

## Left for a person
Nothing.
