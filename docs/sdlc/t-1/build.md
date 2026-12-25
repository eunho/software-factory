# Build: T-1

## Slices
1. Box `ResolvedDestination::Seat` (`src/state.rs`, one match in
   `src/supervise.rs` now moves out with `*seat`). Library warnings 12 -> 11.
2. `advance`: drop six `return`s and two no-op `..NewEvent::default()`
   (`src/sdlc.rs`). `cargo fmt` also reflowed the `Waiting` and `Gate` match
   arms into expression form. 11 -> 3.
3. Collapse the identical command branches (`src/sdlc.rs`), delete the unused
   `extension` binding (`src/tickets.rs`), and merge the nested `if` in the
   skill index check (`src/skills.rs`). 3 -> 0.

No `#[allow]`, no new dependency, no test changed. Findings: none open.

## Checks on the final tree
- `cargo clippy --all-targets --locked`: exit 0, no warnings.
- `cargo fmt --check`: exit 0.
- `cargo test --locked` with `FACTORY_SEAT`, `FACTORY_RUN`,
  `FACTORY_RUN_SESSION`, and `FACTORY_INSTANCE` unset: 107 + 5 + 59 passed,
  0 failed, 0 ignored.
- `factory gate t-1` (same variables unset): lint pass, test pass.

Not run here: the plan's base/head `factory init` command-detection comparison,
which belongs to verify.
