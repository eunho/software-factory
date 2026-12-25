# T-2 verification

Pass on `77104bab00d608404a3746914cb4e8b640eeb67a` against base `405ec6307f7b32ebc1a3d6372990b0e433572950`. Route to review.

| Criterion | Verdict | Observation | Evidence |
| --- | --- | --- | --- |
| AC1 | Pass | Lint chains formatting and the specified Clippy invocation with &&. Both failures propagate. | [Config and run](evidence/ac1-ac2-ac6.log) |
| AC2 | Pass | Both configured commands exited 0 under sh -c. | [Commands](evidence/ac1-ac2-ac6.log) |
| AC3 | Pass | Formatted probe passed fmt, then lint exited 101 naming needless_return. | [Probe](evidence/ac3-ac5.log) |
| AC4 | Pass | Outside T-2 only commands.lint and the Hub::start wait changed. | [Complete external diff](evidence/ac4.log) |
| AC5 | Pass | With serve replaced by --version in the export, the page test exited 101 with “the hub did not answer after 60.045736916s”. The real page test passed three times. | [Timeout](evidence/ac3-ac5.log), [normal runs](evidence/ac1-ac2-ac6.log) |
| AC6 | Pass | Three consecutive cargo test --locked runs exited 0, each with 108 unit, 5 CLI and 60 cycle tests passing and none ignored. | [Full output](evidence/ac1-ac2-ac6.log) |

## Method and limits

Used a clean detached checkout to exclude unrelated local T-1 changes. Unset FACTORY_* and GIT_* for probes and tests per plan. Logs include scripts and combined output with temporary root normalized to $d. With sha set to the candidate, used `git worktree add --detach "$d/clean" "$sha"`, ran the first script there with sh and the negative controls from the ticket worktree with sh -x in a disposable archive. Restored the exported library before the timeout control.

Ran `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings` directly from the candidate configuration because the routing gate still uses base policy. Post-merge operation was outside this run.

## Findings

No new findings or unproven criteria. The timeout control and three full passes confirm b1 stays closed.
