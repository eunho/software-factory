# T-2 independent review

**Pass — route to Ship.** One minor finding remains open. With seat FACTORY_* and GIT_* variables unset, review ran `cargo test` with tmux installed. It exited 0 with 173 passes including the page test, none failed or ignored.

Reviewed pushed head `9c4287a4e134678be680dd0fd8ad8a8ad0551499` against `405ec6307f7b32ebc1a3d6372990b0e433572950`. Both Build slices were authored by the Claude seat. Review ran under Codex.

## Evidence and axes

- **Correctness — pass.** The shell propagates either failure at `docs/sdlc/config.json:6`. Running the configured lint string through `sh -c` exited 0. With a temporary cargo stub returning 17 for fmt and success otherwise, the same shell command returned 17 and printed only `fmt --check`. In `tests/cycle.rs:3039-3052` a monotonic timer checks elapsed time after failed loopback connections. The test still requires a 403 response after connecting. Hub cleanup kills and waits for the child on unwind.
- **Scope — pass.** `git diff origin/main...9c4287a -- . ':!docs/sdlc/t-2'` changes only the lint string and startup wait permitted by revised AC4. The shared 15-second helper, test command, gates and limits are unchanged.
- **Security — pass with r1.** The command is literal, with no ticket input, new dependencies or additional privileges. The test retains loopback binding. One evidence file includes local metadata.
- **Tests — pass.** `git diff --exit-code 77104ba 9c4287a -- . ':!docs/sdlc/t-2'` exited 0. Verify's [three locked runs](evidence/ac1-ac2-ac6.log) cover this code, each with 108 unit, 5 CLI and 60 cycle passes. [Negative controls](evidence/ac3-ac5.log) show fmt success followed by lint exit 101 for needless_return, and page test exit 101 after 60.045736916s without a listener. These results support keeping b1 closed.
- **Simplicity — pass.** One local loop keeps the longer budget and elapsed-time diagnostic specific to first startup. No shared API changed.

## Finding

**r1 — minor — Local home path in retained output** (open: true). `docs/sdlc/t-2/evidence/gate-test.log:2` records the absolute working directory including a local account name. This exposes machine-specific information to readers and violates the phase contract for public artifacts. Normalize the cwd to `.` while preserving the failure output. No credential was apparent.

## Residual risk

The routing gate takes its policy from base, so enforcement on subsequent tickets still depends on merge. Future toolchains may introduce warnings. The startup threshold is checked between connection attempts, so scheduling and socket delays can extend elapsed time beyond 60 seconds.
