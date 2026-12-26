# T-8 independent review · q-0082-r1

**Fail → Build, then Verify again.** Reviewed pushed head `84dc1d626bcd759f7604d6d6652405ad2e94daa6` against `origin/main` at `d4db31e`. Verify covers this code. The diff from its candidate `17ac03a` through the routed head is empty outside this ticket's artifacts.

## r5 · major · The newline test can run host sign-in tools

**Open: true.** At `tests/support/machines.rs:432-444`, the new test clears the environment but puts the fixture folder and both system binary directories on PATH. Only codex is stubbed. The test runs the entire probe. At `src/machines.rs:389-398,403-425,437-444`, that probe finds programs on PATH and runs their version or sign-in commands. A normal system install of gh in /usr/bin therefore gets real auth calls during cargo test. This violates the offline test isolation required by `plan.md:9-10,95`. The test only checks the suggested command and can pass despite the extra calls. Answer 5 accepts limits on suggestions. This finding concerns what runs during tests.

Offline reproduction with the built binary:

1. In a temporary home, use FACTORY_SSH_BIN to return success for -G and capture stdin for the probe. Add a fixture destination and run machine check. Replace only the captured script's PATH assignment with `PATH="$PATH":/nonexistent` to match the test's probe argument.
2. Create the test's executable codex fixture in a directory containing a newline. Run the script via /bin/sh -c with a cleared environment, SHELL=/nonexistent and PATH set to that directory followed by /usr/bin:/bin. Output included `@factory@ tool git /usr/bin/git` and `@factory@ version git git version 2.54.0 (Apple Git-157)`.
3. Insert a temporary directory simulating a system tools directory before /usr/bin. Put a gh recorder there that logs its arguments and prints `gh auth status`. It recorded `auth status --help` followed by `auth status`. The report said `@factory@ auth gh yes`. No live gh account or network request was used in this reproduction.

Reuse the isolated utility directory at `tests/support/machines.rs:512-521` with only sh, cat, uname, head and grep. Give the newline fixture a temporary HOME and restrict PATH to its folder and that utility directory. Keep the plain-command assertion and verify the probe finds only the intended fixture among the six tools.

## Axes

- **Correctness passes.** Mutations lock the list, stored destinations are checked before use, and settings and probe timeouts both close the shared connection. v1–v4 remain closed. The updated folder rule and fallback match revised AC8. r3 and r4 remain closed as accepted limits under answers 5–6.
- **Scope passes.** Changes outside T-8 are confined to README, DESIGN, CLI dispatch, module registration, machines and its two test files. No dependency, gate or other ticket edits.
- **Security.** Product checks pass within the documented boundary. Strict batch options and option termination apply across calls. Sign-in output is discarded remotely. r2 remains closed based on the full settings read and round7-jump.log at offsets 4560 and 91860. Custom ProxyCommand remains outside that guarantee. Test isolation fails on r5.
- **Tests fail** on r5. r1 remains closed for SSH cleanup by injected client and close assertion. The SSH recorder cannot detect local calls to unrelated programs.
- **Simplicity passes.** The ASCII folder predicate replaces byte reconstruction. The existing isolated utility setup can address r5 locally.

## Evidence and limits

Round 7 covers all 17 criteria offline, including the revised folder cases and both timeout paths. No live SSH server, actual multiplexing, credentials or installations were tested in this review.

Fresh `cargo test --locked --offline` passed 211 tests (122 library, 12 CLI, 68 cycle, 9 machine), zero failures. The ssh recorder first on PATH received no calls. `cargo run --offline -- specs preview sdlc-factory` printed `Validation: ok`.
