# Plan: T-2

## Approach
Two changes: extend the `lint` gate command with clippy (slice 1, built in
35dfcb0), and lengthen the one hub startup wait that turns the gate red under
load (slice 2, finding b1). No product code or doc changes. `&&` keeps a failure
of either lint command fatal, and `test` and `typecheck` stay as they are.

Build has only slice 2 left.

## Slices
### Slice 1: the gate command set fails on a clippy warning (done, 35dfcb0)
- Criteria: AC1, AC2, AC3, AC4
- Changes: `docs/sdlc/config.json`, only the `commands.lint` value:
  `"cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings"`.
  Edit that string by hand so the rest of the file stays byte for byte.
- Check (from the repository root, in the clean environment below):
  - `sh -c 'cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings'` -> exit 0 (AC1, AC2)
  - `sh -c 'cargo test --locked'` -> exit 0 (AC2)
  - `git diff origin/main -- . ':!docs/sdlc/t-2'` -> one changed line, `lint` (AC4)
  - AC3: export the committed head into a fresh temporary directory
    (`git archive HEAD | tar -x -C "$dir"`), append to the copy's `src/lib.rs`
    an empty line and `pub fn clippy_probe() -> u8 {` / `    return 1;` / `}`,
    and run the `lint` command there -> non-zero exit, output names
    `needless_return`. Never commit the probe.
- Risk / rollback: a newer stable clippy can add lints and turn the gate red
  (accepted in the spec). Revert the commit to roll back.

### Slice 2: a slow, healthy hub startup no longer fails the tests
- Criteria: AC5, AC6; rechecks AC2 and AC4 on the new head. Fixes b1.
- Changes: `tests/cycle.rs`, only `Hub::start`. Replace its
  `eventually("the hub answers", ..)` call with a local loop: take an
  `Instant` before it, try `TcpStream::connect` every 100ms, and once 60s have
  elapsed panic with a message that says the hub did not answer and prints
  `started.elapsed()`. Leave `eventually` and its six or so other uses, every
  assertion, and the child's arguments, environment, and output as they are.
- Check (clean environment below):
  - `sh -c 'cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings'` -> exit 0 (AC2)
  - `cargo test --locked`, three runs in a row on the committed head -> each
    exits 0 (AC2, AC6). A failed run restarts the count; report it, do not
    rerun until it passes by luck.
  - `git diff origin/main...HEAD -- . ':!docs/sdlc/t-2'` -> only `commands.lint`
    and the wait in `Hub::start` (AC4)
  - AC5, failure path: export the committed head into a fresh temporary
    directory, change the copy's `.arg("serve")` in `Hub::start` to
    `.arg("--version")` so nothing ever listens, and run
    `cargo test --locked --test cycle a_person_runs_a_project_from_the_page`
    there -> fails after about 60s, and the message names the hub and the time
    waited. Needs `tmux`; a `skipped:` line is not a pass. Never commit it.
- Risk / rollback: a machine loaded enough to need more than 60s still fails
  (measured worst case 16.2s, `evidence/hub-startup.txt`). Revert the commit.
  If the suite fails anywhere else, that is a new finding and outside this
  slice; the spec permits no other test change, so route to `define`.

## Clean environment for the checks
A factory seat exports `FACTORY_*` variables and `GIT_CONFIG_GLOBAL`. Run the
checks without them, or they fail for reasons unrelated to this ticket:

```sh
(for v in $(env | grep -oE '^(FACTORY|GIT)_[A-Z_]*'); do unset "$v"; done; sh -c '<command>')
```

Run `factory heartbeat` outside that subshell. The full test run takes a few
minutes.

Seen before slice 1, on head `4ea605f` with clippy 0.1.100:
- The new `lint` command exits 0.
- `cargo test --locked` exits 101 inside the seat environment and 0 in the clean
  one (108 + 5 + 60 tests pass).
- With the probe above, the `lint` command exits 101 and names `needless_return`.
  `git archive` failed until `GIT_CONFIG_GLOBAL` was unset.

## Verification surface
The command line: verify runs the checks of both slices itself (including AC3
and the AC5 failure path in throwaway copies), because the factory gate still
reads the old commands from the base branch.

## Gate commands
As configured on base: `cargo fmt --check` (`lint`), `cargo test --locked` (`test`).

## Follow-ups
- Make the tests independent of a seat's `FACTORY_*` variables and git config.
- A first-run `factory serve` installs skills before it listens; listening
  first would shorten the wait.
- `git archive` fails in a seat: the `factory-private` filter is `required` and
  its smudge step fails.
