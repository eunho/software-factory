# Add clippy to the gate

## Problem
The factory gate on base `405ec63` runs `cargo fmt --check` and `cargo test --locked`. It does not run clippy, so maintainers can merge new warnings. T-1 cleared the existing ones and left this as its follow-up.

The gate's `test` step also fails under load, on code this ticket did not change: `a_person_runs_a_project_from_the_page` gives a first-run `factory serve` 15s to answer, and startup was measured at up to 16.2s while the rest of the suite ran (`evidence/hub-startup.txt`, finding b1). T-2 cannot pass its gate until that wait is long enough.

## Outcome
Once this ticket is merged, the factory gate fails on any clippy warning, and a slow but healthy hub startup no longer turns it red.

## Acceptance criteria
- AC1: `docs/sdlc/config.json` on the ticket head has `cargo clippy --all-targets --locked -- -D warnings` in one of the gate commands (`typecheck`, `lint`, or `test`), written so that its non-zero exit makes that command fail.
- AC2: Every configured gate command, run as `sh -c "<command>"` from the root of a checkout of the ticket head, exits 0.
- AC3: In a throwaway copy of the ticket head with one deliberate clippy warning added (for example a `needless_return`, formatted so `cargo fmt --check` passes), the command from AC1's slot exits non-zero and its output names the lint. The warning is not committed.
- AC4: Apart from `docs/sdlc/t-2/`, the diff against base changes only `docs/sdlc/config.json`, there only `commands`, and `tests/cycle.rs`, there only the wait for the hub to answer in `Hub::start`.
- AC5: In `tests/cycle.rs`, `Hub::start` waits at least 60s for the hub to answer. A hub that never answers still fails the test after a bounded wait, with a message saying the hub did not answer and the time actually waited.
- AC6: `cargo test --locked` exits 0 in three consecutive full-suite runs on the ticket head.

## Must stay the same
- `cargo fmt --check` and `cargo test --locked` still run in the gate, and either one failing still fails it.
- `gates`, `limits`, `autonomy`, `tracker`, `base_branch`, `artifact_dir`, `verify_skill`, and `protected_paths` in `config.json`.
- Product code, bundled skills and specs, and `docs/DESIGN.md`.
- Every test and assertion. No test is skipped, ignored, retried, or serialized.
- Every other wait in the tests, including the 15s limit of `eventually`.
- The command detection that writes a new config for other repositories.

## Non-goals
- Adding clippy to CI, git hooks, or `AGENTS.md`.
- Changing what `factory` detects or writes as default commands.
- Pinning a Rust toolchain.
- Making `factory serve` start faster or listen before it installs skills.
- Raising other test timeouts.
- Extra lint groups such as `pedantic`.

## Decisions and assumptions
| Decision | Why | Authority |
| --- | --- | --- |
| Preferred slot is `lint`: `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`. Another slot that meets AC1 is acceptable. | Clippy is a lint, and `&&` keeps both failures fatal. | factory default |
| The ticket authorizes changing `commands` on its branch. | It asks for this exact check. It raises the bar and leaves `gates` and `limits` alone. | ticket, factory default |
| Build may edit `docs/sdlc/config.json`. | It is not in a ticket directory, `protected_paths` is empty, and build is not confined to its own directory. | `docs/DESIGN.md` (Scope), `src/proof.rs` |
| Verify runs the new command itself. | The gate reads its commands from the base branch, so this ticket's own gate still runs the old ones. | factory-sdlc-contract |
| "Warning" means the stable toolchain installed where the gate runs (clippy 0.1.100 today). A later toolchain may add lints that turn the gate red. | The repository pins no toolchain. | factory default |
| No new automated test. | The change is project configuration and one test wait. AC3 and AC6 prove them. | factory default |
| Lengthen the hub startup wait to 60s; this replaces the earlier rule of no test change. | The 15s is a harness wait, not a promised startup time. The hub was alive and error-free when it ran out (max measured 16.2s), and 60s leaves margin. Every assertion stays. | factory default |
| Checks run by a seat unset its `FACTORY_*` and `GIT_*` variables. | With them set, tests fail for reasons unrelated to this ticket (`plan.md`, `build.md`). | factory default |
| A person merges. | `gates.merge` is `human`. | `docs/sdlc/config.json` |

## Open questions
None.

## Follow-ups
- After the merge, other open ticket branches are gated with clippy too. One that carries a warning routes back to build.
- Consider pinning the Rust toolchain if a toolchain upgrade turns the gate red.
- A first-run `factory serve` installs skills before it listens; listening first would shorten the wait for a person too.
- Make the tests independent of a seat's `FACTORY_*` variables and git config.
