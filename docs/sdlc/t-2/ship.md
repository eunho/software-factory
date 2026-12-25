# T-2 ship

**Merged.** `gates.merge` is `human`; the operator approved the merge (`answers.md`).

Pull request: https://github.com/eunho/software-factory/pull/4

## Checks
- The base had moved (pull request 3, T-3). It was merged into `t-2` with no conflicts, giving `a91381ba472495940d7e1331ce5488110084f806`.
- `cargo clippy --all-targets --locked -- -D warnings` on that commit: exit 0.
- `factory ship-check t-2`: cleared `a91381ba472495940d7e1331ce5488110084f806`.
- Verify and review: pass, review on a different model family from build.

## Merge
Merged the cleared commit; merge commit `5e63bf325d332864d486f481795ab58093f10a4f`. The base tree matches the cleared commit.

## Rollback
Revert the merge commit (`git revert -m 1 5e63bf3`) through a pull request. No product code or on-disk format changes.

## Findings
- r1 (minor, fixed): the local path in `evidence/gate-test.log` is replaced with `.`. Earlier pushed commits still contain it.

## Follow-ups
None filed. Worth knowing:
- Other open ticket branches are now gated with clippy.
- A first-run `factory serve` installs skills before it listens; listening first would shorten the wait for a person.
- A newer Rust toolchain may add lints that turn the gate red; pin it if that happens.

## Left for a person
Nothing.
