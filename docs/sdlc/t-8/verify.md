# T-8 independent verification, round 2

**Fail → Build** on `9458c5fd50847c2bd312ccc6beb9ff88bac75b41`. AC3 fails when the file already contains an unsafe name.

## Findings

**v3 · major · open · AC3 — Unsafe stored names allow deletion and multiline check errors.** [Reproduction](evidence/round2-names.log) starts with one hand-written entry named `-bad` or `Bad` and a valid destination. For each, named check gives two lines including advice to remove the entry. Remove succeeds, rewrites the list to empty and calls the SSH stand-in with `-O exit`. AC3 requires exit 1, one line and unchanged bytes for an unsafe name. Scripts can lose an entry on an input they expect to be rejected.

At `src/machines.rs:189–195` remove looks up the raw key before validating the name. At `src/machines.rs:791–797` named check matches a refused record and renders a full report. Validate explicit names before lookup or mutation. For check-all, direct users to correct invalid keys in the file. Test both spellings on stored entries and assert one line, exit 1, identical bytes and no SSH calls.

- v1 confirmed closed. Each missing tool now has a command even with no manager detected. The stand-in reporting a tool named apk without a manager record exercises fallback. The suite also runs the probe with apk and pacman.
- v2 confirmed closed. Unknown leading-dash names now reach the domain error, including JSON. v3 requires an existing invalid key and occurs with uppercase names too.

## Proofs

Commands, fixtures and output are in [S, baseline and suite](evidence/round2-suite.log), [C, CLI and timing](evidence/round2-ac3-ac8-ac13.log), [P, profile and auth](evidence/round2-ac5-ac7-ac10-ac17.log), [F, fallback paths](evidence/round2-ac8-ac9.log) and [N, stored names](evidence/round2-names.log). S includes the offline locked Cargo test, preview and help. Local source and temp roots are abbreviated.

| ID | Verdict | Observation |
|---|---|---|
| AC1 | pass | S base f9aa6da rejects machine, exit 2. C empty list succeeds. |
| AC2 | pass | S list/add/remove flow, C sorted JSON, P single check document |
| AC3 | fail | N and C reproduce v3. S covers duplicates, unknown and leading-dash names absent from storage. |
| AC4 | pass | S destination refusals and hand-edited password rejection, C destination follows -- |
| AC5 | pass | S agent write refusals, P successful checks with seat, run and CLI run |
| AC6 | pass | S eight writers and malformed file preservation |
| AC7 | pass | C all and single selection, P versions, S auth states and absent tools |
| AC8 | pass | C and F fallback commands, S manager and terminal login assertions, only probe and close calls recorded |
| AC9 | pass | P noisy shell and user folders, F maps absolute fallback folders to isolated fixtures in the captured probe |
| AC10 | pass | P fake private output absent from reports and state, F remote redirections, S marker checks |
| AC11 | pass | C probe and close options, F script input, S strict batch and forwarding assertions |
| AC12 | pass | S distinct key errors, login refusal, sanitized reason and unsupported shell |
| AC13 | pass | C two 60-second delays and a complete ready machine in 25.188 seconds |
| AC14 | pass | S mode 0700 and same socket, C matching alpha path and close calls on removal and both timeouts |
| AC15 | pass | S long path unshared with one note, C space and escaped percent |
| AC16 | pass | C empty, ready, timeout and incomplete results, S mixed JSON |
| AC17 | pass | P DESIGN Machines section, S CLI help and preview |

Clean detached worktree to isolate existing unrelated edits. No product edits. SSH was simulated throughout. Sharing and closure were checked through client arguments. Live servers, jump hosts, actual sign-ins and execution of suggested installs were outside the offline proof.
