# T-8 independent review · q-0085-r1

**Pass. Route to Ship.** No open findings. Reviewed pushed head `462182af0c7d8e7f6956fa7208b14dccc19a940b` against base `d4db31e`. Verify round 8 covers the same code and tests. `git diff --exit-code ee8a25d 462182a -- ':!docs/sdlc/t-8'` exited 0.

## r5 closed

Since the previous review, only `tests/support/machines.rs` changed outside the ticket artifacts. Lines 84–98 build a directory containing only sh, cat, uname, head and grep. Lines 448–470 clear the environment, set a temporary HOME and restrict PATH to the newline fixture and that directory. The test now requires exactly codex in the discovered tools and retains the plain sign-in command assertion.

The [round 8 control](evidence/round8-isolation.log) recorded both gh calls when a simulated system directory was available. The corrected fixture produced only the codex record and no calls to gh. This addresses the cause of r5.

## Five axes

- **Correctness passes.** List mutations lock the read and write together. Named operations check safety before lookup. Parallel checks share one time budget per machine across settings and probe, with bounded cleanup on both timeout paths (`src/machines.rs:786–835`). The [timeout replay](evidence/round8-timeout.log) confirms closure after stalled settings. v1–v4 stay closed.
- **Scope passes.** The seven changed paths outside T-8 cover README, DESIGN, CLI, module registration, machines and two test files. No dependency, gate or other ticket changes. Answers 1 and 5 govern jump refusal and revised AC8.
- **Security passes.** All calls use common strict batch options and terminate option parsing. Settings are read in full before connecting. The [jump replay](evidence/round8-jump.log) covers a late ProxyJump beyond 64 KiB. Sign-in output is discarded remotely at `src/machines.rs:423`. r2 stays closed.
- **Tests pass.** The public CLI tests check refusal, persistence, concurrent writers, JSON and exit codes. The module tests exercise the probe and inject a stand-in for shared connection cleanup (r1). The r5 assertion adds coverage without dropping the original command check.
- **Simplicity passes.** Both probe fixtures reuse the same utility directory helper. The production folder predicate implements the operator's ASCII rule without byte reconstruction.

## Residual limits

r3 and r4 remain closed as accepted limits under answers 5 and 6. Unusual tool folders and package helpers outside PATH can require manual command adjustment. A custom ProxyCommand can start programs outside the client's policy. Offline checks do not establish live SSH behavior, actual socket reuse, account access or successful installation.

## Fresh checks

`cargo test --offline --locked` passed 211 tests (122 library, 12 CLI, 68 cycle, 9 machine), zero failures or ignored tests. The newline fixture passed and the unexpected SSH recorder first on PATH received no calls. `cargo run --offline -- specs preview sdlc-factory` printed `Validation: ok`.
