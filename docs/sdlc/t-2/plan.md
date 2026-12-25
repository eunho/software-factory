# Plan: T-2

## Approach
One line of configuration: extend the `lint` gate command with clippy. No code,
test, or doc changes. `&&` keeps a failure of either command fatal, and `test`
and `typecheck` stay as they are.

## Slices
### Slice 1: the gate command set fails on a clippy warning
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

## Clean environment for the checks
A factory seat exports `FACTORY_*` variables and `GIT_CONFIG_GLOBAL`. Run the
checks without them, or they fail for reasons unrelated to this ticket:

```sh
(for v in $(env | grep -oE '^(FACTORY|GIT)_[A-Z_]*'); do unset "$v"; done; sh -c '<command>')
```

Run `factory heartbeat` outside that subshell. The full test run takes a few
minutes.

Seen on head `4ea605f` with clippy 0.1.100:
- The new `lint` command exits 0.
- `cargo test --locked` exits 101 inside the seat environment and 0 in the clean
  one (108 + 5 + 60 tests pass).
- With the probe above, the `lint` command exits 101 and names `needless_return`.
  `git archive` failed until `GIT_CONFIG_GLOBAL` was unset.

## Verification surface
The command line: verify runs the commands above itself, because the factory
gate still reads the old commands from the base branch.

## Gate commands
As configured on base: `cargo fmt --check` (`lint`), `cargo test --locked` (`test`).

## Follow-ups
- Make the tests independent of a seat's `FACTORY_*` variables and git config.
- `git archive` fails in a seat: the `factory-private` filter is `required` and
  its smudge step fails.
