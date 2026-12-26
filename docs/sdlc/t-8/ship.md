# T-8 ship

**Held for a person.** `gates.merge` is `human` in `docs/sdlc/config.json` on the base branch.

Pull request: https://github.com/eunho/software-factory/pull/12

## Checks
- Merged `origin/main` (`d4db31e`, `AGENTS.md` only) into the branch without conflicts: `fedebe2`.
- Outside `docs/sdlc/t-8/`, the only change since `ee8a25d`, which verify judged, is that base merge.
- `factory gate t-8` on `fedebe2`: lint pass, test pass.
- `cargo run --locked -- specs preview sdlc-factory`: `Validation: ok`.
- Verify and review: pass (Codex; build was Claude). No open findings.
- GitHub reports the pull request mergeable and clean, with no status checks configured.
- `factory ship-check` was not run: a clearance is good for a merge right away, and none is allowed yet.

## Merge
Not merged. After approval, the next ship run syncs with the base, runs `factory ship-check T-8`, and merges the cleared commit. A merge made by hand has no clearance, so the ticket would not close.

## Rollback
Revert the merge commit. No existing data changes; `machines.json` and `ssh/` under the factory home are new and left unused.

## Known limits
- A destination whose `ssh` settings use `ProxyJump` is refused (answer 1). This narrows the spec's line that the person's jump hosts still apply.
- A custom `ProxyCommand` can start programs outside the factory's `ssh` options.
- Suggested commands are for a usual setup (answers 5 and 6).
- No check was run against a real SSH server, account, or install. A macOS machine may report `claude` signed out over SSH if its login keychain is locked.

## Follow-ups
None filed. The page, remote projects, and remote actions are already GitHub issues #7 to #9.

## Left for a person
- Approve the merge of the pull request.
