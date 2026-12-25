# T-1 independent review

Reviewed pushed head `12d68eb` against `origin/main` at `a0f06ae`.
`git diff --exit-code ab300fd HEAD -- . ':!docs/sdlc/t-1'` exited 0 at
review claim `9d167f2`. Verify's candidate and this review have identical
product code. The zero-context product diff also matched [AC4](evidence/ac4.log).

## Five axes

- **Correctness.** The six results in `advance_ticket_locked` remain the final
  expressions of their arms with identical fields. The two queued events
  specify all seven fields of the derived-default type (`src/state.rs:421`).
  No lock, early exit, emission or nudge moved. Both seat lookups box the same
  clone and `src/supervise.rs:1352` moves it back out. Human routing, address
  matching and ambiguity errors are unchanged.
- **Scope.** Only the five planned Rust files and this ticket's artifacts
  changed. No dependency, policy, CLI definition, serialization, spec, skill
  content, lint control or design change.
- **Security.** Script names still come from the fixed list at
  `src/sdlc.rs:468`. Both prior branches formatted the same prefix and name.
  Ticket paths still delegate to the same helper with the same ID
  (`src/tickets.rs:167`). No new command execution or input boundary.
- **Tests.** No test edits or weaker assertions. Verify's [CLI comparisons](evidence/detection.log)
  checked expected commands and complete config equality for six lockfile
  cases including both Bun names. [AC1](evidence/ac1.log) shows 12 baseline
  warnings with the same installed toolchain used on the candidate.
- **Simplicity.** The direct command insertion and path helper remove dead
  choices. The combined index predicate at `src/skills.rs:156` still excludes
  the index itself and reports missing prefixed names. Boxing is confined
  to the large variant.

## Residual risk

The spec explicitly permits boxing. The variant is publicly reachable
(`src/lib.rs:22`, `src/state.rs:293-294`), so downstream Rust callers that
construct it directly need `Box::new`. External consumers were not tested.
The CLI and persisted formats do not expose the enum. Event parity was
assessed by diff and suite coverage without replaying every route separately.

## Independent checks and verdict

With the four seat variables unset for Cargo per plan, installed rustc
1.100.1 gave exit 0 for `cargo fmt --check` and
`cargo clippy --all-targets --locked` with no warnings.
`cargo test --quiet` exited 0 with 107 unit, 5 CLI and 59 cycle tests
passed, none failed or ignored. The installed patch version differs from
the spec's 1.100.0 reference. Verify also ran the locked suite.

**Pass.** No findings on any axis. Route to Ship.
