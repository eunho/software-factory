# T-11 ship

**Approved, merging.** `gates.merge` is `human` on the base branch; a person approved the merge (`answers.md`).

Pull request: https://github.com/eunho/software-factory/pull/16

## Checks
- The branch is level with `origin/main` (`69d8d1d`); no sync merge was needed.
- `factory ship-check T-11` on `a4c1434`: cleared.
- Verify and review: pass (Codex; build was Claude). No open blocker or major finding.
- No bundled skill, spec, or CLI help changed, so the specs preview was not run.

## Merge
Approved. Merge exactly the commit a fresh `factory ship-check T-11` clears.

## Rollback
Revert the merge commit. No stored data changes.

## Known limits
- A process that leaves the check's group or session is not stopped.
- Ctrl-C on a hub in a terminal, or a hub stopped during a check, no longer reaches the check's processes.
- r1 (minor): the group kill runs the external `kill`; if it cannot be run, only the outer shell is stopped. It needs an unusual `PATH`. Not listed in `docs/DESIGN.md`.
- r2 (minor, test only): the new test's cleanup signals saved process ids even after they have exited.
- Not tried: Linux, non-Unix builds, a live SSH host.

## Follow-ups
None filed. r1 and r2 are recorded above.

## Left for a person
Nothing.
