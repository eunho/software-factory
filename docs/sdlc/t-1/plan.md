# Plan: T-1

## Approach
Fix each warning by hand at its source, in three slices, riskiest first. No
`cargo clippy --fix`, no `#[allow]`, no new dependency. Each slice is one
`fix:` commit and lowers the library warning count: 12 -> 11 -> 3 -> 0.

Baseline at `da8d421` (clippy 0.1.100, Rust 1.100.0): 12 library warnings and
12 test duplicates, as in the spec. `cargo fmt --check` passes.

**Run tests with the seat variables unset.** A per-run seat exports
`FACTORY_SEAT`, `FACTORY_RUN`, `FACTORY_RUN_SESSION`, and `FACTORY_INSTANCE`,
and the tests inherit them. In a seat session `cargo test --locked` fails 39
library tests on unchanged code. Unset, all pass (107 + 5 + 59). Below, `TEST`
means:

```sh
env -u FACTORY_SEAT -u FACTORY_RUN -u FACTORY_RUN_SESSION -u FACTORY_INSTANCE cargo test --locked
```

## Slices
### Slice 1: the large destination variant is boxed
- Criteria: AC1 (`large_enum_variant`), AC2, AC3
- Changes:
  - `src/state.rs`: `Seat(Box<SeatState>)`; wrap the constructors in
    `resolve_destination` in `Box::new`.
  - `src/queue.rs`, `src/supervise.rs`: adjust the matches only where the
    compiler asks (for example `*seat` where a `SeatState` is moved out). No
    other signature or logic changes.
- Check: `cargo clippy --all-targets --locked` -> 11 library warnings, no
  `large_enum_variant`; `TEST` -> exit 0.
- Risk / rollback: the only type change. The compiler finds every caller.
  Revert the commit.

### Slice 2: `advance` warnings are gone
- Criteria: AC1 (`needless_return` x6, `needless_update` x2), AC2, AC3
- Changes: `src/sdlc.rs`, the advance path only. Remove `return` and the
  trailing `;` on the six flagged `return Ok(AdvanceResult { .. });`. Remove
  `..NewEvent::default()` from the two flagged literals, which already set
  every field. Other uses of `NewEvent::default()` stay.
- Check: clippy -> 3 library warnings; `TEST` -> exit 0.
- Risk / rollback: a result falling through to later code. A tail-position
  change that did would not type-check. If removing a `return` needs any other
  restructuring, stop and keep the control flow as it is. Revert the commit.

### Slice 3: detection, ticket path, and skill index warnings are gone
- Criteria: AC1 (`if_same_then_else` x2, `collapsible_if`), AC2, AC3, AC4, AC5
- Changes:
  - `src/sdlc.rs` `detect_commands`: both branches are
    `format!("{run_prefix} {name}")`; insert that directly. Keep `pm`, which
    the `install` match uses.
  - `src/tickets.rs` `ticket_file_path`: delete the unused `extension` binding
    and `let _`. Keep the signature.
  - `src/skills.rs` index check: one `if` with
    `part.starts_with("factory-") && part != "factory-skills" && !names.contains(part)`.
    The dropped `|| part == "factory-skills"` was already excluded by the inner
    test.
- Check: clippy -> exit 0, no warnings (fix any lint newly exposed by these
  edits); `TEST` -> exit 0; `cargo fmt --check` -> exit 0.
- Risk / rollback: low. Revert the commit.

## Verification
CLI change surface: none intended. Verify should:
- run clippy, `TEST`, and `cargo fmt --check` on the head (AC1-AC3);
- `git diff origin/main...HEAD` -> no removed or ignored test, no
  `allow`/`expect`/lint setting, none of the AC5 paths changed (AC2, AC4, AC5);
- drive `factory init <tmp repo>` with base and head binaries, using a temporary
  `FACTORY_HOME` and the seat variables unset, on throwaway repos with a
  `package.json` (typecheck, lint, test scripts) and each of no lockfile,
  `package-lock.json`, `pnpm-lock.yaml`, `yarn.lock`, `bun.lock` -> identical
  detected commands.

## Gate commands
- `cargo fmt --check`
- `cargo test --locked`

The hub (`factory serve`) removes the seat variables before it runs the gate,
so the gate is not affected by the failure above. Clippy is not in the gate.

## Follow-ups
- Make the tests clear the inherited `FACTORY_*` variables, so they pass inside
  a seat session.
- Add `cargo clippy --all-targets --locked -- -D warnings` to the gate on the
  base branch.
