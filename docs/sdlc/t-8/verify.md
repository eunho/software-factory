# T-8 independent verification, round 5

**Fail → Build.** AC8 failed on pushed candidate `a5062cfd2eeba6aa0f3405f380fc92b8d378f01a`. The packet records a green gate. Answers 1–4 apply, including refusal of ProxyJump and the documented custom ProxyCommand limit. The T-1 diff against origin/main is empty.

## r3 · major · The sign-in command can run a different executable

[Two-directory replay](evidence/round5-tab.log) confirms the limitation noted in build.md and shows a silent wrong-program result. The login shell finds Codex under `tools<TAB>local` (byte 09). Only that fixture reports signed out. The JSON fix puts `toolslocal` on PATH. Running it with a stand-in for ssh prints `different fixture login --device-auth` and succeeds. Using the discovered directory prints `fixture login --device-auth`. A person following the fix can start a login with a program the check never examined.

At src/machines.rs lines 447–449 and 474, display cleanup deletes the tab before lines 535–554 construct the command. Preserve the path losslessly through the probe and shell quoting, with a printable representation that reconstructs the exact directory. Test the generated command with both directories present and assert which executable runs. The [long and dollar-sign cases](evidence/round5-login.log) now pass at 38 and 356 characters. Reopened r3 on the new evidence.

## Other findings

- r1 remains closed. The suite's PATH recorder received no SSH calls and the injected client assertion covers removal.
- r2 remains closed. [Offline ssh -G](evidence/round5-jump.log) reported ProxyJump at offsets 4560 and 91860. Both checks refused before any connection request.
- v4 remains closed. [Stalled settings lookup](evidence/round5-timeout.log) after a ready check took 25.170 seconds, issued `-O exit` and left the socket folder empty.
- v1–v3 remain closed. Fallback installers, leading dashes and unsafe stored names passed their regression checks.

## Commands and results

[Suite](evidence/round5-suite.log) includes the locked offline build and tests, preview, help, design section and baseline build. [CLI](evidence/round5-ac3-ac8-ac13.log) exercises mixed checks. [Probe](evidence/round5-ac5-ac7-ac10-ac17.log) runs the received script with isolated tools. Logs contain the scripts and combined output. All 209 tests passed and preview validated. Local PATH expansion and trailing whitespace are omitted.

| Criterion | Verdict | Evidence |
|---|---|---|
| AC1 | pass | Suite baseline f9aa6da rejects machine. CLI lists no machines successfully. |
| AC2 | pass | Suite round trip, sorted list and JSON. Probe shows named check JSON. |
| AC3 | pass | [Stored names](evidence/round5-names.log) exit 1 without writes or calls. Suite covers duplicates, unknowns and single-line errors. |
| AC4 | pass | Suite rejects unsafe destinations including hand edits and suppresses passwords. CLI logs option termination. |
| AC5 | pass | Suite refuses mutations. Probe permits reads with seat, run and explicit run flag. |
| AC6 | pass | Suite concurrent adds and broken file. [Read failure](evidence/round5-socket.log) names file and preserves data. |
| AC7 | pass | CLI all and named checks. Probe versions and suite yes, no, unknown and missing states. |
| AC8 | fail | r3 above. [Fallback commands](evidence/round5-ac8-ac9.log) and suite package cases pass. |
| AC9 | pass | Probe finds login, cargo and local tools despite shell noise. Fallback fixture substitutes isolated absolute directories. |
| AC10 | pass | Probe reports and state omit private marker. Suite checks remote output. Captured script redirects status output. |
| AC11 | pass | CLI logs strict batch, timeout and forwarding options. Suite checks settings and probe arguments. See r2. |
| AC12 | pass | Suite each_failure_to_connect_has_its_own_message distinguishes both host key errors, login denial and sanitized failure. |
| AC13 | pass | CLI reports two timeouts and one ready result in 25.201 seconds. |
| AC14 | pass | [Socket fixture](evidence/round5-socket.log) records creation, reuse and close. Suite checks mode 0700. CLI closes both stalled probes. See v4. |
| AC15 | pass | Socket fixture uses spaces and percent. Suite checks long-path fallback with one note. |
| AC16 | pass | CLI empty and ready checks succeed. Timeouts and missing tools exit 1. |
| AC17 | pass | Suite captures machine help and DESIGN coverage of module behavior, storage, options, agent restrictions, exits and stand-in. |

Only offline configuration expansion used the system SSH client. No live server, actual multiplexing, real sign-in or installation was tested.
