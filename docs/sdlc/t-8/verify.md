# T-8 independent verification, round 6

**Pass → Review.** Verified pushed head `cd89328035f013b72539c77c93f5d50906a7bffa` for q-0076-r1. The packet reports a green gate. Answers 1–4 apply. No open findings or changes to product files. The diff against origin/main contains no T-1 files.

## Regression checks

- **r3** stays closed. In the [two-directory replay](evidence/round6-tab.log), the generated command reconstructs the tab as `\011` and prints `fixture login --device-auth`, matching the directly invoked program. The look-alike program would print `different fixture`. The [long path replay](evidence/round6-login.log) and [combined case](evidence/round6-mixed.log) also ran the correct fixture, including a 339-byte directory with UTF-8, percent, dollar, apostrophe and tab bytes.
- **r1** stays closed. The suite's PATH recorder saw no SSH calls. The removal test observed `-O exit` through the injected client.
- **r2** stays closed. [Offline configuration expansion](evidence/round6-jump.log) put ProxyJump at offsets 4560 and 91860. Both checks exited 1 before any connection request. The design records the custom ProxyCommand limitation required by answer 1.
- **v4** stays closed. The [stalled settings lookup](evidence/round6-timeout.log) after a ready result took 25.046 seconds, issued `-O exit` and left the socket directory empty.
- **v1–v3** stay closed. Fallback installers, leading dashes and unsafe stored names passed their regression checks.

## Commands and results

[Suite](evidence/round6-suite.log) includes the locked offline build and tests, preview, help, design section and baseline build. [CLI](evidence/round6-ac3-ac8-ac13.log) exercises mixed checks. [Probe](evidence/round6-ac5-ac7-ac10-ac17.log) runs the received script with isolated tools. Logs contain the scripts and combined output. All 211 tests passed and preview validated. Replayed the previous fixtures in fresh temporary directories. Logs omit local PATH expansions and trailing whitespace and abbreviate the home directory.

| Criterion | Verdict | Evidence |
|---|---|---|
| AC1 | pass | Suite baseline f9aa6da rejects machine. CLI lists no machines successfully. |
| AC2 | pass | Suite round trip, sorted list and JSON. Probe shows named check JSON. |
| AC3 | pass | [Stored names](evidence/round6-names.log) exit 1 without writes or calls. Suite covers duplicates, unknowns and single-line errors. |
| AC4 | pass | Suite rejects unsafe destinations including hand edits and suppresses passwords. CLI logs option termination. |
| AC5 | pass | Suite refuses mutations. Probe permits reads with seat, run and explicit run flag. |
| AC6 | pass | Suite concurrent adds and broken file. [Read failure](evidence/round6-socket.log) names file and preserves data. |
| AC7 | pass | CLI all and named checks. Probe versions and suite yes, no, unknown and missing states. |
| AC8 | pass | Sign-in replay above. [Fallback commands](evidence/round6-ac8-ac9.log) and suite package cases pass. |
| AC9 | pass | Probe finds login, cargo and local tools despite shell noise. Fallback fixture substitutes isolated absolute directories. |
| AC10 | pass | Probe reports and state omit private marker. Suite checks remote output. Captured script redirects status output. |
| AC11 | pass | CLI logs strict batch, timeout and forwarding options. Suite checks settings and probe arguments. See r2. |
| AC12 | pass | Suite each_failure_to_connect_has_its_own_message distinguishes both host key errors, login denial and sanitized failure. |
| AC13 | pass | CLI reports two timeouts and one ready result in 25.048 seconds. |
| AC14 | pass | [Socket fixture](evidence/round6-socket.log) records creation, reuse and close. Suite checks mode 0700. CLI closes both stalled probes. See v4. |
| AC15 | pass | Socket fixture uses spaces and percent. Suite checks long-path fallback with one note. |
| AC16 | pass | CLI empty and ready checks succeed. Timeouts and missing tools exit 1. |
| AC17 | pass | Suite captures machine help and DESIGN coverage of module behavior, storage, options, agent restrictions, exits and stand-in. |

Only offline configuration expansion used the system SSH client. No live server, actual multiplexing, real sign-in or installation was tested.
