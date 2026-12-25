# T-5 independent review · q-0053-r1

Reviewed pushed head `32dfa6512cb5c046b99c75b7ad9adbb8e9419cb2` against
`origin/main` at `ed39fc5`. Verify judged `0ddcd5a`.
`git diff --exit-code 0ddcd5a HEAD -- . ':(exclude)docs/sdlc/t-5'`
exited 0 with no output after the review claim. Answers 3 and 4 apply.

## Axes

- **Correctness**. The CLI routes reads through the hub and writes the raw
  body, adding a newline only for JSON. Both entry points share action
  dispatch, error mapping and the size limit. The guard precedes stdin.
  Recorded team names and project-relative agents now resolve consistently.
  The latest [probes](evidence/q-0052/probe.log) confirm the role counts,
  absolute manifest and linked-home comparisons. Keep v1 through v4 closed.
- **Scope**. The diff outside T-5 covers the CLI, shared handlers, team and
  home resolution, tests and docs. Answer 3 authorizes the global refusal of
  relative factory homes. No new transport, dependency or gate change.
- **Security**. HTTP still checks the caller before entering the shared
  action function. The local guard uses the existing seat/run convention
  and checks the explicit run flag. Reads reuse artifact containment.
  The environment guard prevents accidents only.
- **Tests**. The real hub comparisons cover ten reads, exact artifact bytes,
  four action families and refused mutations. Existing assertions remain.
  See r1 for a gap in the asynchronous update test.
- **Simplicity**. One route table and one action dispatcher remain. The
  agent path adjustment is shared by recorded team reads and project starts.
  Direct up retains its caller-relative behavior.

## Finding

**r1 · minor · open: true · Update test can pass before the fake build runs.**
In `tests/cycle.rs:3682-3696`, absence of the finished marker at command
return and any later update error satisfy the test. An early worker error
before invoking slow-cargo also meets both conditions. Require the finished
marker alongside the final error and assert the command succeeded. This is
a coverage gap. The worker redirects both streams to the log in
`src/update.rs:197-198`.

## Independent checks

With scratch homes and stdin held open, a Python subprocess probe called
`factory api --do project` with a trailing nonblank `--run`, then with
`FACTORY_SEAT`. Both exited 1 before EOF with the person-only JSON error.
With neither marker, writing 262145 spaces without closing stdin produced
exit 1 and the JSON error `too long`. All three left stderr and the scratch
directory empty.

With inherited seat and Git overrides cleared, `cargo test` passed 109
library, 12 CLI and 68 cycle tests with zero failures. `tmux -V` reported
3.8a. With a scratch home, `cargo run -- specs preview sdlc-factory`
printed `Validation: ok`. Formatting and Clippy are covered by
[Verify's retained log](evidence/q-0052/ac15.log).

## Verdict and residual risk

Pass to Ship with one minor and no major or blocker. Answer 3 accepts
different spellings of the same folder. Legacy relative team records
remain outside coverage. A team launched by direct up from another
directory can resolve a relative agent differently from a project restart.
