# T-8 independent verification, round 3

Candidate `dc5b77751fcf610d15f1da995eda8aa3db2b8fae`. The packet records a green factory gate for this head. Verification used a separate detached ticket worktree. No product changes. Unrelated T-1 checkout differences were excluded.

**Pass → Review.** All 17 criteria passed offline. Cargo reported 206 passes and zero failures.

## Findings

No open findings. v3 confirmed closed. Named check and remove each rejected both stored keys with exit 1 and one error line. File bytes were identical after each operation and the recorder saw zero calls. The new suite case also covers a newline and check-all repair advice. v1 and v2 remain closed. The no-manager fixture received six commands and absent leading-dash names gave single-line errors.

## Evidence

Each log includes the command, fixture and combined output. Local checkout and system temporary roots are abbreviated.

- [S — baseline, suite, help and design](evidence/round3-suite.log). Built a git archive of `f9aa6da` in a fresh /tmp/q65 for the baseline. Ran `cargo test --locked --offline` and `cargo run --offline -- specs preview sdlc-factory` on the candidate.
- [N — stored keys](evidence/round3-names.log). Replayed the prior failure with a call recorder and byte comparison.
- [C — CLI and timing](evidence/round3-ac3-ac8-ac13.log). Ran the production timeout with two stalled stand-ins.
- [P — login environment](evidence/round3-ac5-ac7-ac10-ac17.log) and [F — fallback folders](evidence/round3-ac8-ac9.log). Ran the transmitted shell probe with fixture tools. F substitutes isolated paths for the two absolute install folders.
- [R — connection lifecycle and read error](evidence/round3-socket.log). Modeled a master with a file at the decoded socket path and tested unreadable storage.

| Criterion | Verdict | Proof |
|---|---|---|
| AC1 | pass | S baseline rejects machine with exit 2. C empty list succeeds. |
| AC2 | pass | S sorted add/list/remove and mixed check JSON. P single named JSON result. |
| AC3 | pass | N stored keys, C absent and stored keys, S duplicate, unknown, newline and JSON cases. |
| AC4 | pass | S invalid destinations including hand edits and password redaction. C shows the option terminator on probe and close. |
| AC5 | pass | S write refusals and list access. P check works under seat, run and explicit run flag. |
| AC6 | pass | S eight concurrent adds and malformed file cases. R permission failure names the file and preserves contents. |
| AC7 | pass | C all and named checks. P versions. S yes, no, unknown and absent tools. |
| AC8 | pass | S package commands, quoted terminal login and no installs dispatched. C and F show fallback commands. |
| AC9 | pass | P noisy login, user cargo and local folders. F finds both absolute folder fixtures. |
| AC10 | pass | P private marker absent from reports and state. S auth output assertions. F shows remote redirection and the full probe. |
| AC11 | pass | C batch, strict, bounded and forwarding options. F captures script stdin. S checks the argument list. |
| AC12 | pass | S each_failure_to_connect_has_its_own_message distinguishes both key cases, denied login, sanitized reason and missing shell. |
| AC13 | pass | C both delays time out alongside a complete ready report in 25.054 seconds. |
| AC14 | pass | R created, reused, closed and empty directory after removal. S mode 0700. C both timeout close calls. |
| AC15 | pass | S one note and sharing disabled on long paths. R and C space and percent paths. |
| AC16 | pass | C empty and ready return success, incomplete and timed out return 1. S mixed result. |
| AC17 | pass | S help lists machine, preview validates and DESIGN covers storage, commands, exits, agent restrictions, SSH options and stand-in. |

All SSH behavior was exercised offline. Live multiplexing, jump-host policy, actual account access and running the suggested installs were outside this proof. DESIGN documents that a ProxyJump subprocess uses its own settings.
