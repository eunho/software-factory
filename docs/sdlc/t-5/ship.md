# T-5 ship

**Held for a person.** `gates.merge` is `human` in `docs/sdlc/config.json` on the base branch.

Pull request: https://github.com/eunho/software-factory/pull/10

## Checks
- `origin/main` is already contained in the branch, so no sync merge was needed.
- Code outside `docs/sdlc/t-5/` is the same as `0ddcd5a`, which verify judged.
- `factory gate T-5` on `6ba9d29`: lint pass, test pass.
- Verify and review: pass (Codex; build was Claude). No open blocker or major.
- GitHub reports the pull request mergeable and clean, with no status checks configured.
- `factory ship-check` was not run: a clearance is good for a merge right away, and none is allowed yet.

## Merge
Not merged. After approval, the next ship run syncs with the base, runs `factory ship-check T-5`, and merges the cleared commit. A merge made by hand has no clearance, so the ticket would not close.

## Rollback
Revert the merge commit. No data format changes.

## Open minor findings (not filed)
- r1: the update test can pass before the fake build runs.

## Follow-ups (proposed, waiting for a person)
- T-6: a bare team name can be shadowed by a file in the current directory.
- T-7: decide agent access to `factory api` reads that carry ticket text.

Not filed: reaching this command over SSH is already covered by later GitHub issues.

## Left for a person
- Approve the merge of the pull request.
