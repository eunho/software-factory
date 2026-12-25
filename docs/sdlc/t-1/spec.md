# Fix the existing cargo clippy warnings without changing behavior

## Problem
On base `a0f06ae`, `cargo clippy --all-targets --locked` (Rust 1.100.0) reports 12 library warnings, repeated as duplicates for the library test build. The noise hides new warnings from maintainers. The factory gate does not run clippy.

| Lint | Count | Where |
| --- | --- | --- |
| `needless_return` | 6 | `src/sdlc.rs` (advance results) |
| `needless_update` | 2 | `src/sdlc.rs` (`NewEvent` literals) |
| `if_same_then_else` | 2 | `src/sdlc.rs` (command detection), `src/tickets.rs` (`ticket_file_path`) |
| `collapsible_if` | 1 | `src/skills.rs` (skill index check) |
| `large_enum_variant` | 1 | `src/state.rs` (`ResolvedDestination`) |

## Outcome
Clippy finishes with no warnings, and the factory behaves exactly as before.

## Acceptance criteria
- AC1: `cargo clippy --all-targets --locked` on the ticket head, with the installed stable toolchain, exits 0 and prints no warnings. Base `a0f06ae` with the same toolchain shows the 12 above (repro).
- AC2: `cargo test --locked` exits 0. The diff against base removes, skips, ignores, or weakens no test.
- AC3: `cargo fmt --check` exits 0.
- AC4: The diff adds no `#[allow(...)]` (or `#![allow]`, `#[expect]`, lint table, or lint flag) unless the fix would make the code worse, in which case a comment next to it says why.
- AC5: `Cargo.toml`, `Cargo.lock`, `build.rs`, `docs/DESIGN.md`, `docs/sdlc/config.json`, `skills/`, and `specs/` are unchanged.

## Must stay the same
- Command detection: for npm, pnpm, yarn, and bun repositories, the detected `typecheck`, `lint`, `test`, and `install` commands are identical.
- `factory advance` results: same fields and values, and the same events emitted, on every path.
- Destination resolution: seat and human addresses resolve, claim, and notify as before, with the same errors.
- Ticket files keep the path `<tickets dir>/<id>.md`.
- The bundled skill index check reports the same errors for the same input.
- CLI output and help, files on disk, and serialized shapes.

## Non-goals
- Adding clippy to the gate, CI, or `docs/sdlc/config.json`.
- Warnings from other toolchains, or from non-default lint groups such as `pedantic`.
- Unrelated refactoring or cleanup.

## Decisions and assumptions
| Decision | Why | Authority |
| --- | --- | --- |
| "No warnings" means the installed stable toolchain (Rust 1.100.0). | The ticket names no version. | factory default |
| Boxing the large `ResolvedDestination` variant and updating callers is allowed. | It changes an internal Rust type, not the CLI or a file format. | factory default |
| Public Rust signatures other than that variant stay as they are. | Smallest change that clears the warnings. | factory default |
| Behavior preservation is proved by the existing tests plus diff inspection; new tests are optional. | The ticket is a lint cleanup. | factory default |
| Verify runs clippy itself. | The gate runs only fmt and test. | `docs/sdlc/config.json` |

## Open questions
None.

## Follow-ups
- Consider adding `cargo clippy --all-targets --locked -- -D warnings` to the gate on the base branch, so warnings do not return.
