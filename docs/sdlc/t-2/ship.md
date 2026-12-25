# T-2 ship

**Held for a person.** `gates.merge` is `human` in `docs/sdlc/config.json` on the base branch.

Pull request: https://github.com/eunho/software-factory/pull/4

## Checks
- Base `405ec63` had not moved, so no sync merge was needed.
- Code is unchanged since the verified `77104ba`; later commits touch only `docs/sdlc/t-2/`.
- With the seat's `FACTORY_*` and `GIT_*` variables unset: the new `lint` command exit 0; `cargo test --locked` exit 0 (108 + 5 + 60 passed, none ignored).
- `factory gate t-2` on `68e549a` plus the restored evidence file, same clean environment: lint pass (with clippy), test pass.
- A first `factory gate` run with the seat variables set failed `test`, as `build.md` records. T-3 addresses that.
- Verify and review: pass, review on a different model family from build.
- `factory ship-check` was not run: a clearance is good for a merge right away, and none is allowed yet.

## Merge
Not merged. After approval, the next ship run syncs with the base, runs `factory ship-check t-2`, and merges the cleared commit. A merge made by hand has no clearance, so the ticket would not close.

## Rollback
Revert the merge commit. No product code or on-disk format changes.

## Findings
- r1 (minor, fixed): the local path in `evidence/gate-test.log` is replaced with `.`. Earlier pushed commits still contain it.

## Follow-ups
None filed. Worth knowing:
- After this merges, other open ticket branches are gated with clippy. T-3 merged with this branch passes clippy today.
- A first-run `factory serve` installs skills before it listens; listening first would shorten the wait for a person.
- A newer Rust toolchain may add lints that turn the gate red; pin it if that happens.

## Left for a person
- Approve the merge of the pull request.
