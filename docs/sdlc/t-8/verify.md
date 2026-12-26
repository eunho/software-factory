# T-8 independent verification, round 7

**Pass → Review.** All 17 criteria passed offline. The locked offline suite passed 211 tests with no unexpected SSH invocations. The bundled spec preview validated.

Candidate `17ac03ac808f00ce8aa1b7c27a309b4aa11f3e68`, run `q-0081-r1`. The packet records a green factory gate. Answer 6 authorizes this run under answer 5. Answer 1 still requires refusal of ProxyJump.

## Proofs

Each log includes the invocation, script and combined output. The scripts run from the ticket root with isolated environments. Replay uses fresh temporary directories for fixtures from round 6. Logs omit expanded local PATH traces, abbreviate the home directory and mask the repository owner and trim trailing whitespace.

| Criterion | Verdict | Observation |
|---|---|---|
| AC1 | Pass | [Suite](evidence/round7-suite.log) builds f9aa6da and records the rejected subcommand. [CLI](evidence/round7-ac3-ac8-ac13.log) lists no machines successfully. |
| AC2 | Pass | [List and errors](evidence/round7-errors.log) shows persisted entries, sorted text and JSON, then removal. [Probe](evidence/round7-ac5-ac7-ac10-ac17.log) shows check in both formats. |
| AC3 | Pass | [Names](evidence/round7-names.log) shows one-line errors, exit 1, identical bytes and no calls. Suite covers duplicates, unsafe input and unknown names. |
| AC4 | Pass | Suite tests empty, option-like, whitespace, control and password inputs, including manually edited state. CLI records the option terminator on settings, probe and cleanup. |
| AC5 | Pass | Suite checks refused writes under all three agent indicators. Probe shows successful checks with each indicator. |
| AC6 | Pass | List and errors retains both concurrent adds. [Socket and file](evidence/round7-socket.log) shows an unreadable file preserved. Suite exercises malformed JSON. |
| AC7 | Pass | CLI checks all and one, with versions and sign-ins. Probe and suite cover installed, missing, yes, no and unknown. |
| AC8 | Pass | [Folder cases](evidence/round7-paths.log) exercise the revised rule. [Fallback](evidence/round7-ac8-ac9.log) and suite show installer and package choices. |
| AC9 | Pass | Probe finds login, cargo and local tools despite welcome text. Fallback redirects the two absolute search directories to isolated fixtures and finds both versions. |
| AC10 | Pass | Probe finds no private marker in state or output. Suite checks remote output. The captured script in Fallback redirects both status streams and uses exit codes. |
| AC11 | Pass | CLI and suite show strict batch options, connect limit, disabled forwarding and isolated stdin. [Jump](evidence/round7-jump.log) refuses both configurations before connecting. |
| AC12 | Pass | List and errors distinguishes unknown and changed keys, denied login and a sanitized first line with distinct guidance. |
| AC13 | Pass | CLI completes two stalled probes and a ready result in 25.053 seconds. |
| AC14 | Pass | Socket and file records creation, reuse and close. Suite checks 0700 and finite persistence. CLI closes both stalled probes. [Settings timeout](evidence/round7-timeout.log) closes the previous connection after 25.038 seconds and leaves no socket. |
| AC15 | Pass | Socket and file uses a space and percent. Suite checks one note and unshared operation for a long home. |
| AC16 | Pass | CLI succeeds empty and ready, exits 1 for missing tools or timeouts. |
| AC17 | Pass | Suite captures help and the Machines section. DESIGN.md also maps the module and state at lines 76 and 90. |

## Findings and limits

No new findings. v1–v3 remain closed on fallback, dash and stored-name tests. v4 remains closed on settings timeout. r1 is covered by the injected close assertion and PATH recorder. For r2, offline OpenSSH configuration expansion placed ProxyJump at offsets 4560 and 91860. Neither case requested a connection.

r3 and r4 remain closed as accepted limits under answers 5 and 6. The allowed folder `A9.z_-+@` ran the intended sign-in fixture. Tab, newline, space, non-ASCII, dollar and percent cases each retained the installed and signed-out states and gave the plain command. Such a command depends on the remote shell finding the tool. Package commands can likewise miss a package manager or privilege tool outside PATH.

All SSH connections and socket events were simulated. Only configuration expansion used the system SSH client offline. Live transport, custom ProxyCommand behavior, real credentials and installations were outside these proofs.
