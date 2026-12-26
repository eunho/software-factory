# T-8 ship

**Approved.** `gates.merge` is `human` on the base branch; the merge was approved in answer 7 (`answers.md`).

Pull request: https://github.com/eunho/software-factory/pull/12

## Checks
- Merged `origin/main` (`d4db31e`, `AGENTS.md` only) into the branch without conflicts: `fedebe2`.
- Outside `docs/sdlc/t-8/`, the only change since `ee8a25d`, which verify judged, is that base merge.
- `factory gate t-8` on `fedebe2`: lint pass, test pass.
- `cargo run --locked -- specs preview sdlc-factory`: `Validation: ok`.
- Verify and review: pass (Codex; build was Claude). No open findings.
- GitHub reports the pull request mergeable and clean, with no status checks configured.

## Merge
Merged. `factory ship-check T-8` cleared `40900fc`, and pull request 12 was merged as `860936e`.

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
Nothing.
