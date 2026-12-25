# T-8 build

## Built

- `src/machines.rs`: the list, the `ssh` runner, the probe, the report.
- `factory machine add|list|remove|check` (`src/cli.rs`), outside the first-run
  skill install.
- `tests/machines.rs` (through the binary) and `tests/support/machines.rs`
  (module tests). `ssh` and every probed tool are stand-ins.
- `docs/DESIGN.md` ("Machines", module map, home layout, CLI contract, tests)
  and `README.md`.

## Slices

Slice 1 is its own commit. Slices 2 to 4 landed together in one commit, and
slice 5's documentation with it: the report and fix commands are what `check`
returns, so splitting them added no checkable state. Tests were written with
the code; a failing run before the code was not recorded.

## Commands

Run on the final product code:

- `factory gate t-8`: lint pass, test pass.
- `cargo test --locked`: all suites pass (116 library, 68 cycle, 12 CLI flow,
  7 machine flow, 0 failed).
- `cargo run -- specs preview sdlc-factory`: `Validation: ok`.
- `cargo run -- --help`: lists `machine`.
- `ssh -G` (offline, the real client) with the factory's options: parses them,
  accepts an `ssh://` destination, and reads `%%` in the socket path as `%`
  with spaces kept.

## For verify and review

- A `ProxyJump` host is reached by a second `ssh` that does not inherit
  `BatchMode` or the host key setting. Written as a known limit in
  `docs/DESIGN.md`.
- No check was run against a real SSH server.
- The ticket worktree held uncommitted edits to `docs/sdlc/t-1/` before this
  run. They are not part of this branch and were left as found.

## Findings fixed

None were open.
