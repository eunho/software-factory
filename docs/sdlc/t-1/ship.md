# T-1 ship

**Held for a person.** `gates.merge` is `human` in `docs/sdlc/config.json` on the base branch.

Pull request: https://github.com/eunho/software-factory/pull/2

## Checks
- Base `a0f06ae` had not moved, so no sync merge was needed.
- Factory gate: green at `ab300fd`; only this artifact directory changed after it.
- On `41d5152`, with the `FACTORY_SEAT`, `FACTORY_RUN`, `FACTORY_RUN_SESSION`, and `FACTORY_INSTANCE` variables unset: `cargo fmt --check` exit 0; `cargo clippy --all-targets --locked` exit 0, no warnings; `cargo test --locked` exit 0 (107 + 5 + 59 passed); `cargo run -- specs preview sdlc-factory` exit 0.
- Verify and review: pass, no open findings.
- `factory ship-check` was not run: a clearance is good for a merge right away, and none is allowed yet.

## Merge
Not merged. After approval, the next ship run syncs with the base, runs `factory ship-check t-1`, and merges the cleared commit. A merge made by hand has no clearance, so the ticket would not close.

## Rollback
Revert the merge commit. No on-disk format changes.

## Follow-ups (proposed, waiting for a person)
- T-2: add clippy to the factory gate.
- T-3: make tests pass inside a seat session.

## Left for a person
Approve the merge of PR 2.
