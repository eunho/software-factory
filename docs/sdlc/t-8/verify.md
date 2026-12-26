# T-8 independent verification, round 8

Candidate `ee8a25dc1f4eecc0b0ac2139ebc2e39a2c6173e5` · run `q-0084-r1` · base `d4db31e`

**Pass. Route to Review.** All 17 criteria passed offline. No open findings. The packet records a green gate. Since the preceding verification, only `tests/support/machines.rs` changed outside the ticket artifacts.

## r5 isolation check

The [control and replay](evidence/round8-isolation.log) captured the candidate's script and used the newline test's fallback path. The capture stub only saved stdin, so its initial check reported “not checkable” as expected. With a simulated system directory available, fake gh recorded both `auth status --help` and `auth status`. With the corrected fixture and five utility links, only fake codex appeared and the recorder stayed silent. The [targeted test and suite](evidence/round8-suite.log) passed the exact tool-set and plain-command assertions at tests/support/machines.rs lines 466–470. r5 stays closed.

## Acceptance evidence

Each linked log includes the command, script and combined output. Run from the ticket root with fresh scratch paths and an empty base directory for the archive. Logs omit expanded local PATH traces, mask the repository owner, abbreviate local paths and trim trailing whitespace.

| Criterion | Verdict | Observation |
|---|---|---|
| AC1 | Pass | [Suite](evidence/round8-suite.log) built f9aa6da and captured the unknown subcommand. [CLI](evidence/round8-ac3-ac8-ac13.log) succeeded with an empty list. |
| AC2 | Pass | [List](evidence/round8-errors.log) shows persistence, sorted text and JSON, and removal. [Probe](evidence/round8-ac5-ac7-ac10-ac17.log) shows matching check results. |
| AC3 | Pass | [Names](evidence/round8-names.log) shows one-line refusals, exit 1, unchanged files and no calls. Suite covers duplicates and unknown names. |
| AC4 | Pass | Suite refused invalid destinations including edited entries and suppressed password text. CLI recorded option termination across settings, probe and close. |
| AC5 | Pass | Suite refused mutations and allowed listing. Probe succeeded with each of the three agent indicators. |
| AC6 | Pass | List retained both concurrent writes. [File and socket](evidence/round8-socket.log) preserved unreadable state. Suite preserved malformed files. |
| AC7 | Pass | CLI distinguished all from named checks. Probe and suite covered versions, absence and all three sign-in states. |
| AC8 | Pass | [Folders](evidence/round8-paths.log) verified the allowed prefix and six plain-command cases. [Fallback](evidence/round8-ac8-ac9.log) and suite covered installers, package choices and terminal commands. |
| AC9 | Pass | Probe found login, cargo and local tools despite a greeting. Fallback found both versions in fixture equivalents of the absolute search directories. |
| AC10 | Pass | Probe returned no private marker in output or state. Suite checked remote output. Fallback captured the status stream redirections. |
| AC11 | Pass | CLI and suite confirmed batch, strict trust, time limit, forwarding restrictions and script input. [Jump](evidence/round8-jump.log) refused ProxyJump at offsets 4560 and 91860 before connecting. |
| AC12 | Pass | List distinguished unknown key, changed key, denied login and sanitized first-line connection failure. |
| AC13 | Pass | CLI returned a complete ready result alongside two stalled probes in 25.526 seconds. |
| AC14 | Pass | File and socket recorded creation, reuse and close. Suite checked 0700 and finite persistence. CLI closed both delayed calls. [Settings timeout](evidence/round8-timeout.log) closed the prior connection after 25.295 seconds and left no socket. |
| AC15 | Pass | File and socket exercised space and percent. Suite verified unshared operation and one notice for long homes. |
| AC16 | Pass | CLI succeeded empty and ready, then returned 1 on gaps and timeouts. |
| AC17 | Pass | Suite captured help and the Machines section. docs/DESIGN.md lines 76 and 90 map the module and state. |

## Coverage and limits

The offline suite passed 211 tests with no calls to the unexpected SSH recorder. The bundled spec preview validated. v1–v4 and r1–r2 remain closed on the fallback, refusal, cleanup and jump proofs above. Answer 1 governs jump hosts. Under answers 5 and 6, r3 and r4 remain accepted limits. Plain suggestions and package commands may depend on the remote PATH.

Only offline configuration expansion used system SSH. Stand-ins simulated transport and multiplexing. Live hosts, custom ProxyCommand behavior, real accounts and installations were outside these checks.
