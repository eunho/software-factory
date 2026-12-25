# T-8 independent verification

**Fail → Build** at `57f8253217f89a52d981b76397e662717a5803fd`. The two deviations below reproduce outside the test suite.

## Open findings

- **v1 · major · AC8 · Missing tools get no runnable fix** (open). With no brew, apt-get or dnf, `src/machines.rs:547` prints “install git with that machine's package manager” and similar advice for tmux and gh. This leaves users without the promised commands. The plan mentions the fallback, but AC8 still requires a command. Detect additional managers and supply actionable, quoted commands for the remaining gaps. Replace the test that accepts generic prose with command assertions. See [CLI output](evidence/ac3-ac8-ac13.log) and [executed probe](evidence/ac8-ac9.log).
- **v2 · major · AC3 · Unsafe names bypass the one-line error contract** (open). `machine check -bad` and `machine remove -bad` both print multiline usage and exit 2. The same name on add exits 1 with one line. Scripts cannot rely on the specified exit code. Handle leading hyphens on these positionals at `src/cli.rs:374-376` while preserving valid options. Test both commands for exit 1, one line and unchanged bytes. See [CLI output](evidence/ac3-ac8-ac13.log).

## Proofs

The logs include commands, fixtures and combined output. S = [suite and baseline](evidence/suite.log), C = [CLI and clock](evidence/ac3-ac8-ac13.log), P = [profile and auth](evidence/ac5-ac7-ac10-ac17.log), F = [fallback paths](evidence/ac8-ac9.log).

| ID | Verdict | Evidence |
|---|---|---|
| AC1 | pass | S base f9aa6da rejects machine with exit 2. C empty list succeeds. |
| AC2 | pass | S machine_list_add_and_remove and machine_check_reports_and_exits_by_what_is_missing, C sorted JSON, P check JSON |
| AC3 | fail | C v2. S machine_refusals_change_nothing covers ordinary invalid names, duplicates and unknown names. |
| AC4 | pass | S refusal and hand-edit tests, C all logged destinations follow -- |
| AC5 | pass | S machine_agents_read_but_do_not_change, P successful checks in all three agent contexts |
| AC6 | pass | S machine_file_survives_two_writers_and_is_never_overwritten_when_broken exercises eight writers and damaged input |
| AC7 | pass | C all and single selection, P versions and sign-ins, S probe and absent-tool assertions |
| AC8 | fail | C and F v1. S each_gap_has_its_command_and_unknown_is_not_a_gap covers supported managers and login commands. |
| AC9 | pass | P noisy profile, cargo and local folders. F captures the actual script and maps the two absolute directories to isolated fixtures before running it. |
| AC10 | pass | P fake status stdout and stderr absent from results and persisted state, F captured probe discards both streams and opens no credential files, S marker assertions |
| AC11 | pass | C check and close argv, F script stdin, S every_call_is_batch_strict_shared_and_ends_options_before_the_destination |
| AC12 | pass | S each_failure_to_connect_has_its_own_message exercises both key cases, refused login, sanitized failure and missing shell |
| AC13 | pass | C two 60-second stand-ins and a complete ready result in 25.115 s, exit 1 |
| AC14 | pass | S private directory and matching socket, C repeated alpha socket and -O exit for both timeouts and remove |
| AC15 | pass | S long path fallback and single note, C space and escaped percent |
| AC16 | pass | C empty, ready, timeout and incomplete exits, P ready JSON, S mixed results |
| AC17 | pass | P DESIGN Machines section, S help and preview |

Tests used detached snapshots to isolate existing T-1 edits. No product changes. SSH was simulated throughout. Socket reuse and closure were judged at the client invocation boundary. Live server behavior, jump-host settings and real accounts remain untested.
