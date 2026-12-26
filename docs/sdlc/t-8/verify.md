# T-8 independent verification, round 4

**Fail → Build.** Judged `5921b3bc8a06a5b0e81e0fe412b198b0c20c3c13` on the pushed ticket branch. The packet records a green gate. Answers 1, 2 and 4 require refusal of ProxyJump and accept the documented custom ProxyCommand limitation. Answer 4 settles answer 3. The T-1 diff against origin/main is empty.

## Open findings

- **r2 · major · ProxyJump can be missed in large settings output.** [Offline configuration comparison](evidence/round4-jump.log). The ordinary configuration was refused before connection. Adding 900 SendEnv entries moved the same `proxyjump relay` line to byte 91853 in successful system `ssh -G` output. The stand-in then received a connection request. No connection was made. At src/machines.rs:369 the reader keeps only 65536 bytes, and :800 checks that prefix as if complete. Scan the full settings stream within the deadline or refuse incomplete output before connecting. Include a late ProxyJump regression.
- **r3 · major · Long discovered paths break sign-in commands.** [Shell replay](evidence/round4-login.log). The literal dollar sign works in a short folder. With a 349-character folder the same probe found Codex signed out, but the printed fix exited 127. Restoring the discovered directory ran the fixture successfully. At src/machines.rs:471 the path is shortened to 300 characters before :530–545 takes its parent. Preserve the full path for command construction and test the printed command with nested directories.
- **v4 · major · Settings timeout leaves an existing shared connection behind.** [Two consecutive checks](evidence/round4-timeout.log). After a ready result, the next settings lookup timed out in 25.057 seconds. No close call followed and the simulated socket remained. The return at src/machines.rs:795 omits the bounded cleanup used at :827. Apply the same cleanup to both timeout paths and assert close plus socket removal after a stalled second lookup.

All 208 tests passed and preview validated. r1 stays closed. The PATH recorder received zero calls and the injected close assertion in `every_call_is_batch_strict_shared_and_ends_options_before_the_destination` passed. v1–v3 remain closed.

## Criterion evidence

Each link includes the commands and combined output. The suite log omits local PATH expansion and abbreviates private paths. The fixture scripts run from the repository root in a fresh temporary directory.

| Criterion | Verdict | Observation |
|---|---|---|
| AC1 | pass | [Suite](evidence/round4-suite.log) baseline f9aa6da rejects machine. [CLI](evidence/round4-ac3-ac8-ac13.log) empty list succeeds. |
| AC2 | pass | Suite list round trip and sorted JSON, mixed check JSON and named [probe](evidence/round4-ac5-ac7-ac10-ac17.log). |
| AC3 | pass | [Stored names](evidence/round4-names.log) exit 1, identical bytes, zero calls. Suite checks one line, duplicates and unknown names. |
| AC4 | pass | Suite rejects bad destinations and hand edits without disclosing passwords. CLI records option termination. |
| AC5 | pass | Suite refuses writes. Probe succeeds with seat, run and explicit run flag. |
| AC6 | pass | Suite concurrent writers and broken JSON. [Read error](evidence/round4-socket.log) names file and preserves data. |
| AC7 | pass | CLI checks all and one. Probe shows versions. Suite exercises all sign-in states and absent tools. |
| AC8 | fail | r3. Package and short-path cases pass, including [fallback commands](evidence/round4-ac8-ac9.log). |
| AC9 | pass | Probe uses noisy login, cargo and local directories. Fallback substitutes isolated paths for both absolute directories. |
| AC10 | pass | Probe marker absent in reports and state. Suite checks remote output. Fallback captures status redirection. |
| AC11 | fail | r2. CLI shows strict batch options, disabled forwarding and time limits on direct calls. |
| AC12 | pass | Suite each_failure_to_connect_has_its_own_message covers both key errors, denied login and sanitized reason. |
| AC13 | pass | CLI returns two timeouts and a ready machine together in 25.064 seconds. Settings timeout also bounded. |
| AC14 | fail | v4. [Socket fixture](evidence/round4-socket.log) records creation, reuse and removal. Suite checks mode 0700. CLI closes both stalled probes. |
| AC15 | pass | Socket fixture uses spaces and percent. Suite verifies long-path fallback and single note. |
| AC16 | pass | CLI empty and ready succeed, incomplete and timeout exit 1. Suite mixed report fails. |
| AC17 | pass | Suite captures help, preview and DESIGN covering storage, agent restrictions, commands, exits, options and stand-in. |

No live server, actual multiplexed connection, account login or installation was exercised. Only offline configuration expansion used the system SSH client.
