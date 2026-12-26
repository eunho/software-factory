# T-8 independent review, q-0077-r1

**Fail → Build, then Verify again.** Reviewed pushed head `e9ab5c5daa79682c1a653cab321a1f3cbe5e2cf5` against `origin/main` at `3ef9bb4` under answers 1–4. Verify's candidate `cd89328` differs only in this ticket's artifacts.

## r4 · major · Package install commands lose the discovered executable paths

Open: true. AC8 fails. At `src/machines.rs:602-608,613-648`, the non-brew branches use the names of the privilege helper and package manager and pass no program path to `remote`. The probe can find both in folders unavailable to the non-login shell that runs the fix. This also contradicts the PATH guarantee in DESIGN's Machines section. The existing test at `tests/support/machines.rs:665-671` puts doas and apk under the fake user's .local/bin and explicitly expects a command that drops that directory.

I reproduced this offline through the binary.

1. Give the SSH stand-in a successful empty settings response. Run the received script under `env -i` with a temporary HOME, SHELL=/nonexistent and a PATH containing only sh, cat, grep, head, uname and od. Omit the three host-wide fallback directories from the received PATH line for isolation. Put executable fixtures named doas and apk in the fake ~/.local/bin. Leave tmux absent.
2. Run `factory machine check --json`. The tmux fix is `ssh -t example 'doas apk add tmux'`. The same command results with a canned report containing the two absolute tool paths, pm apk and end.
3. Pass the command through a local ssh stand-in running its third argument with /bin/sh and the original minimal PATH. Result **127**, `doas: command not found`. Invoking the fixture helper and manager by their discovered absolute paths returned 0 and printed `helper` then `fixture add tmux`. No privileged operation ran.

Preserve both discovered locations with shell-safe quoting, including the manager passed through the helper, which can reset PATH. Exercise the printed command with harmless fixtures in separate directories outside the default PATH and assert the intended helper and manager run with the right arguments.

## Axes

- **Correctness fails** on r4. List mutations share the file lock, named operations validate before lookup, and both settings and probe timeouts invoke cleanup. v1–v4 remain closed for their original reproductions.
- **Scope passes.** Outside this ticket the diff contains only README, DESIGN, the CLI and module registration, the machine implementation and its two test files. No T-1, dependency or gate changes.
- **Security passes within the authorized scope.** The same SSH options and destination apply to settings and probe. r2 stays closed. The late jump test and round6-jump.log cover ProxyJump beyond 64 KiB. Custom ProxyCommand remains the documented exception in answer 1. Sign-in output is discarded remotely.
- **Tests fail** on the expectation in r4. r1 stays closed. The removal test now injects the client and observes its close. r3 stays closed. Executable fixtures cover literal shell characters, long and nonprinting paths, and a look-alike executable for sign-in commands.
- **Simplicity passes.** The CLI delegates storage, checks and formatting to the module. The existing path handling provides a place to address r4 without a second probe.

## Validation and residual risk

The round 6 evidence addresses all 17 criteria on unchanged product code. Its package tests missed r4. No live SSH server, real multiplexing, account login or package installation was tested in this review.

Fresh `cargo test --locked --offline` passed 211 tests (122 library, 12 CLI, 68 cycle, 9 machines), zero failures. A recording ssh first on PATH received no calls. `cargo run --offline -- specs preview sdlc-factory` printed `Validation: ok`.
