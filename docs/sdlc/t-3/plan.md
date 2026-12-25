# Plan: t-3

## Approach

Each test binary clears the inherited variables from its own process before
`main`, while it still has one thread. Child processes (the CLI, git, tmux,
fake harnesses) then start from a clean environment, and a test that sets a
variable on a `Command` afterwards still gets it.

One shared file, `tests/support/clean_env.rs`, holds the code. Cargo does not
treat a file in a `tests/` subfolder as its own test target. It is compiled
into all three test binaries:

- `src/lib.rs`: `#[cfg(test)] #[path = "../tests/support/clean_env.rs"] mod clean_env;`
- `tests/cli_flow.rs` and `tests/cycle.rs`: `#[path = "support/clean_env.rs"] mod clean_env;`

It removes every variable whose name starts with `FACTORY_`, plus
`GIT_CONFIG_GLOBAL`. The constructor needs no new dependency:

```rust
#[used]
#[cfg_attr(target_vendor = "apple", link_section = "__DATA,__mod_init_func")]
#[cfg_attr(not(target_vendor = "apple"), link_section = ".init_array")]
static CLEAR: extern "C" fn() = { extern "C" fn clear() { /* remove_var */ } clear };
```

A scratch `rustc --test` probe on macOS confirmed it, in debug and `-O`: an
inherited made-up `FACTORY_` variable and `GIT_CONFIG_GLOBAL` were gone in the
test and in a child `env`. The Linux section name was not run here. The repo
targets Unix, so no Windows section is planned.

Rejected: changing the environment inside tests (a race between threads);
`env_remove` in each helper (misses in-process library tests and unnamed
variables); a Cargo `runner` script (also wraps `cargo run`); Cargo `[env]`
(cannot remove variables).

## Slices

### Slice 1: tests pass with inherited seat variables and git settings
- Criteria: AC1, AC2, AC3, AC4, AC5, AC6, AC7
- Changes:
  - New `tests/support/clean_env.rs`: the constructor, with a short comment
    saying why it runs before `main`, and one test for AC4.
  - `src/lib.rs`, `tests/cli_flow.rs`, `tests/cycle.rs`: the `mod` lines only.
  - Leave the existing `env` and `env_remove` calls in the helpers alone.
- The AC4 test must not depend on the outer environment. It runs
  `std::env::current_exe()` again, filtered with `--exact` to itself, with a
  made-up `FACTORY_` variable, `GIT_CONFIG_GLOBAL`, and a marker variable
  without the `FACTORY_` prefix. With the marker set, it asserts that both are
  absent from its own environment and from a child `env`. Without the marker,
  it asserts that the rerun succeeded and its output says `1 passed`, so a
  filter that matches nothing cannot pass. The test name for `--exact` is
  `clean_env::<fn>` in all three binaries.
- Check first (red): write the test, leave the removal empty, run
  `cargo test --locked clean_env` -> fails.
- Check: `cargo test --locked` and `cargo fmt --check` -> pass, with counts of
  at least 109 library, 6 `cli_flow`, 62 `cycle` (base plus the AC4 test in
  each), none ignored. Then the seat run below -> exit 0.
- Risk / rollback: a linker could drop the constructor. The AC4 test fails if
  it does. Revert the one commit.

## Seat run (AC1, AC2, AC3, AC5)

Build in a temporary directory, from the worktree root. Run it in a subshell so
nothing leaks into the session.

```sh
(
  d=$(mktemp -d)
  printf '**/t-[0-9]*/** filter=factory-private\n' > "$d/attributes"
  git config -f "$d/gitconfig" core.attributesFile "$d/attributes"
  git config -f "$d/gitconfig" filter.factory-private.clean cat
  git config -f "$d/gitconfig" filter.factory-private.required true
  export GIT_CONFIG_GLOBAL="$d/gitconfig"
  export FACTORY_SEAT=nobody@nowhere FACTORY_RUN=q-9999-r9
  export FACTORY_RUN_SESSION=no-such-session FACTORY_INSTANCE=no-such-instance
  cargo test --locked --no-fail-fast || exit 1          # AC1

  mkdir "$d/home" "$d/claude" "$d/agents"
  export FACTORY_HOME="$d/home" FACTORY_CLAUDE_SKILLS_DIR="$d/claude"
  export FACTORY_AGENTS_SKILLS_DIR="$d/agents"
  export FACTORY_HOST=wrong-host FACTORY_YOLO=0 FACTORY_TMUX=0 FACTORY_SKILLS_AUTO=0
  export FACTORY_CLAUDE_BIN=/nonexistent FACTORY_CODEX_BIN=/nonexistent
  export FACTORY_GH_BIN=/nonexistent FACTORY_MADE_UP=1
  cargo test --locked --no-fail-fast || exit 1          # AC2
  find "$d/home" "$d/claude" "$d/agents" -mindepth 1     # AC3: prints nothing
  cargo test --locked --lib -- --exact agent::tests::NAME                 # AC5
  cargo test --locked --test cycle -- --exact a_person_runs_a_project_from_the_page  # AC5
)
```

Replace `NAME` with any one library test (`cargo test --lib -- --list`). Each
AC5 command must report `1 passed`. Before the fix the AC1 run fails.

If a test still fails only in the seat run, find which inherited value reaches
it before changing anything. A fix that needs product code or a weaker
assertion goes back to `define` or `plan`.

## Verification surface

The real artifact is the test run. The factory gate does not carry the seat
variables, so verify runs the seat run above itself.

## Gate commands

`cargo fmt --check`, `cargo test --locked`

## Follow-ups

- The product bug in the spec (the seat git filter is required and has no
  `smudge`), to be filed as its own ticket.
