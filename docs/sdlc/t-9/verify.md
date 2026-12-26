# T-9 independent verification, attempt 2

**Fail. Return to Build.** Candidate `fbaf88fdc060181543f5160941d7dbe454c7280e`, run `q-0095-r1`. The claim changed only status. No answers supplied.

## Findings

**v3 · major · open — Failed checkout can remove or partially replace tracked files.** [filter.log](evidence/filter.log) reproduces this on a clean clone with one tracked file. A required smudge filter exits unsuccessfully while Git writes the new version. Claim succeeds with a warning. HEAD and the indexed blob stay old, but the working file is missing. [claims.log](evidence/claims.log) records a second case (`readonly`) where an unwritable destination for the later file leaves the earlier one changed. [timing.log](evidence/timing.log) shows the same mixed checkout after a filter timeout.

At `src/checkout.rs:229–238`, recovery requires the index to match the target. Git can change working files before committing the index. The resulting checkout can no longer build if a required file disappears, and subsequent updates skip the dirty tree. The old blob remains recoverable. This violates AC3 and AC4f even without a timeout or concurrent writer. Protect the pre-update files through failures before index publication, preserving independent edits and untracked files. Test a failing required filter and a failed second write with before/after snapshots and a clean retry.

- **v1 closed.** The held branch lock now leaves both copies old. The HEAD lock and late reflog failure tests also pass, including successful retry. See claims.log and recheck.log.
- **v2 closed.** Under a pseudo-terminal the inherited SSH recorder retains its identity argument but cannot open /dev/tty. It reports `tty=no terminal=0 ask=never`. The session isolation test passes. No live SSH login was attempted.

## Proof plan and results

Run cargo test with inherited FACTORY_* and GIT_* variables cleared, including the private tmux dispatcher and offline bare-remote tests. Drive the debug CLI in isolated two-clone fixtures and inspect the design. Commands and output are in [evidence](evidence/). Probe arrays show HEAD, branch, indexed content and working content. Exit zero means triage claimed the item. Compare the values to judge preservation.

| Criterion | Verdict | Evidence |
| --- | --- | --- |
| AC1 | Pass | claims.log merged reaches the pushed merge with new content and no warning |
| AC2 | Pass | recheck.log covers post-queue merge, dispatch, retry, reply, approval, claim and define exclusion |
| AC3 | Fail | filter.log and claims.log readonly show mutation without branch movement |
| AC4 | Fail | recheck.log covers a–e and lock cases. claims.log adds operation markers. directory.log preserves ignored directory contents. Failure before index publication violates f in all three v3 cases |
| AC5 | Pass | recheck.log checks retained unrelated untracked content after update |
| AC6 | Pass | recheck.log covers absent origin and plain directory |
| AC7 | Pass | claims.log shows fixed reasons and full IDs. recheck.log checks git show content and excludes title and raw errors |
| AC8 | Pass | claims.log unresolved base, timing.log stale ref and recheck.log unreachable with and without cached ref |
| AC9 | Pass | timing.log bounds a 75 s fetch stall to 20.32 s and slow write to 21.02 s. claims.log SSH recorder and recheck.log hook and session tests. No live credential service tested |
| AC10 | Pass | claims.log dirty at target, merged and ahead. recheck.log covers other branch |
| AC11 | Pass | recheck.log checks repeated starts and removal of the warning on recovery |
| AC12 | Pass | recheck.log checks dispatcher prompt, packet path, ticket reference and unchanged ticket bytes on retry |
| AC13 | Pass | recheck.log full cargo test including tests/cycle.rs checkout coverage with local bare remotes |
| AC14 | Pass | design.log covers trigger, exclusions, note, bound and main checkout wording. The failure guarantee exceeds observed behavior in v3 |
