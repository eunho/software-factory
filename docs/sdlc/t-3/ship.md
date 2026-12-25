# T-3 ship

**Held for a person.** `gates.merge` is `human` in `docs/sdlc/config.json` on the base branch.

Pull request: https://github.com/eunho/software-factory/pull/3

## Checks
- Base `405ec63` had not moved, so no sync merge was needed.
- On `fea8612`: `cargo fmt --check` exit 0; `cargo test --locked` exit 0 (109 library, 6 CLI, 61 cycle; 0 failed, 0 ignored).
- `factory gate t-3`: lint pass, test pass.
- Verify and review: pass, on a different model family from build. No blockers or majors.
- `factory ship-check` was not run: a clearance is good for a merge right away, and none is allowed yet.

## Merge
Not merged. After approval, the next ship run syncs with the base, runs `factory ship-check t-3`, and merges the cleared commit. A merge made by hand has no clearance, so the ticket would not close.

## Rollback
Revert the merge commit. Test-only change; no on-disk format changes.

## Open minor findings (not filed)
- r1: a variable name with a non-UTF-8 suffix survives the cleanup.
- r2: a multi-line value can look like an extra key to the check.

## Follow-ups (proposed, waiting for a person)
- T-4: the git settings written for seats require the `factory-private` filter but give it no `smudge` command, so checking out ticket artifacts fails in a seat.

## Left for a person
- Approve the merge of the pull request.
- The local `self-update` branch still carries T-3's two triage commits (copied to `t-3` by define). Drop them there, or its pull request will include `docs/sdlc/t-3/`.
