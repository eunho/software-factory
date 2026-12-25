# T-8 independent review

**Fail → Build, then Verify again.** Reviewed pushed head `25e590ffcec2cfd9258141943b5090859c2af3cf` against `f9aa6da`. The diff from Verify's candidate `dc5b777` is confined to this ticket's artifacts. Build used Claude and this review used Codex. The checks for v1–v3 still cover their fixes.

## Findings

### r1 · major · The test calls the system SSH client during cleanup

Open: true. Tests fail the ticket's stand-in requirement. In `tests/support/machines.rs:101-129`, both checks inject the fake client. The final remove instead reaches `Ssh::from_env()` at `src/machines.rs:205-206`. The test environment clears inherited factory overrides. Close ignores failure, so this escapes the assertions.

I put an executable named `ssh` first on PATH that logged its arguments and exited 1. Running `cargo test --offline --lib every_call_is_batch_strict_shared` gave 1 passed and the PATH recorder received one call ending in `-O exit -- good`. An ordinary run can invoke the host client and process personal SSH configuration. This does not establish a network connection occurred. Move the close assertion to the binary fixture with its explicit stand-in, or inject the same client through remove. Require the fake to record the matching close and the PATH recorder to stay empty.

### r2 · major · A jump host can still ask for input

Open: true. AC11 and the no-prompt invariant apply to the connection. `src/machines.rs:284-309` sets options on the destination client. The exception at `docs/DESIGN.md:1620-1622` leaves the relay governed by separate settings. In an isolated config, set ProxyJump relay for example and set BatchMode no and StrictHostKeyChecking ask for relay. Offline `ssh -G -vv -F <config>` with the check options and `-- example 'sh -s'` showed:

```
Setting implicit ProxyCommand from ProxyJump: ssh -F <config> -vv -W '[%h]:%p' relay
batchmode yes
stricthostkeychecking true
```

`ssh -G -F <config> -W example:22 relay` gave `batchmode no` and `stricthostkeychecking ask`. A relay may prompt before reaching the target. The outer timeout cannot guarantee unattended authentication. Enforce batch and strict policy for each jump while preserving aliases and ports, or refuse a route whose policy cannot be enforced before connecting. Cover the relay separately with offline fixtures.

### r3 · major · A printed sign-in fix loses the executable's location

Open: true. AC8 fails at `src/machines.rs:528-537,630-636`. A discovered directory containing a literal dollar sign is discarded. The expectation at `tests/support/machines.rs:263-267` explicitly accepts the resulting bare command.

A stand-in reported an installed Codex under a temporary `tools$local/codex` with auth no. JSON returned `ssh -t example 'codex login --device-auth'`. Passing this through a fake ssh that runs its third argument with POSIX sh and a minimal non-login PATH gave exit 127, `codex: command not found`. Adding the discovered folder to PATH returned 0 and printed the fixture marker. Quote the directory as literal shell data when composing the remote PATH, then quote the whole command for the local shell. Test execution against a harmless fixture outside the default PATH.

## Axes and limits

- **Correctness fails** on r3. The named and all-machine paths validate stored entries and preserve sorted reports. Nonblank run markers follow the existing agent predicate. An empty run string is treated as absent, consistent with api actions.
- **Scope passes.** The changes cover the command, module, tests and documentation. No dependency, hub, gate or unrelated tracked change appears in the branch diff.
- **Security fails** on r2. Direct calls terminate options and disable forwarding. The probe discards status output remotely.
- **Tests fail** on r1. Recorded argv, simulated reuse and shell syntax alone missed the three failures.
- **Simplicity passes.** Shared destination checks, command construction and report rendering keep the CLI thin.

All targeted reproductions used stand-ins or offline config expansion. No live relay, real account, install or persistent SSH session was exercised deliberately. The initial suite ran before the cleanup issue was isolated. Unrelated T-1 checkout differences are excluded.

Fresh `cargo test --offline --locked` reported 206 passed (117 library, 12 CLI, 68 cycle, 9 machines), zero failed. `cargo run --offline -- specs preview sdlc-factory` printed `Validation: ok`.
