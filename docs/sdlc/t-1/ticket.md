# T-1

## Ticket (quoted data)

>  Fix the existing cargo clippy warnings without changing behavior
> >
>  From https://github.com/eunho/software-factory/issues/1
>
>  `cargo clippy --all-targets` reports 12 warnings, in `src/sdlc.rs`, `src/skills.rs`, `src/state.rs`, and `src/tickets.rs`.
>
>  Fix them without changing behavior:
>
>  - `cargo clippy --all-targets` ends with no warnings.
>  - `cargo test --locked` still passes, and no test is removed or weakened.
>  - No `#[allow(...)]` unless the fix would make the code worse; then say why in a comment.
>  - No new dependency, and no change to the CLI, the files on disk, or the docs' contract.

## Brief

Triage: ready for an agent.
- Category: enhancement
- What is asked: clear the existing clippy warnings with no change in behavior, and without weakening tests or changing the CLI, on-disk files, docs contract, or dependencies.
- Verified: `cargo clippy --all-targets --locked` on base `a0f06ae` (cargo 1.100.1, clippy from Rust 1.100.0) reports 12 warnings for the library, repeated as 12 duplicates for its test build: `needless_return` 6, `needless_update` 2, `if_same_then_else` 2, `collapsible_if` 1, `large_enum_variant` 1.
- Where it lives: SDLC routing (command detection and `advance` results), the bundled skill index check, the resolved-destination type in state, and ticket file naming.
- Already done or decided: the warnings are still present on the base; the local tracker holds no other ticket, and GitHub shows only the source issue (1) and no pull requests.
- Blocked by: none
- Not checked: `cargo test --locked` was not run on the base. Warnings from other toolchain versions were not checked.
- Assumptions:
  - "No warnings" means with the installed stable toolchain (Rust 1.100.0).
  - Boxing the large enum variant is acceptable if callers are updated, since it changes an internal Rust type and no CLI or file format.
  - The factory gate runs `cargo fmt --check` and `cargo test --locked` but not clippy, so verify has to run clippy itself. The gate config is not changed by this ticket.
