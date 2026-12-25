# T-5 ship

**Merged.** `gates.merge` is `human`; the merge was approved (answer 5, q-0055).

Pull request: https://github.com/eunho/software-factory/pull/10

## Checks
- `origin/main` is already contained in the branch, so no sync merge was needed.
- Code outside `docs/sdlc/t-5/` is the same as `0ddcd5a`, which verify judged.
- `factory gate T-5` on `6ba9d29`: lint pass, test pass.
- Verify and review: pass (Codex; build was Claude). No open blocker or major.
- GitHub reports the pull request mergeable and clean, with no status checks configured.
- `factory ship-check T-5` cleared `098a288`.

## Merge
Merged `098a288` as `f9aa6da` with a merge commit.

## Rollback
Revert the merge commit. No data format changes.

## Open minor findings (not filed)
- r1: the update test can pass before the fake build runs.

## Follow-ups (proposed, waiting for a person)
- T-6: a bare team name can be shadowed by a file in the current directory.
- T-7: decide agent access to `factory api` reads that carry ticket text.

Not filed: reaching this command over SSH is already covered by later GitHub issues.

## Left for a person
- Nothing for this ticket. T-6 and T-7 wait for approval.
