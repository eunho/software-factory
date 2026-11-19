# Ship gh-3

- Pull request [#12](https://github.com/eunho/software-factory/pull/12), checked at 2a76bc733b2966c287364cf2b8acd72bab86d85d before publishing this ship record.
- State is merge-ready for a human. GitHub reported OPEN, MERGEABLE and CLEAN, with no auto-merge request, merge queue entry, review threads or changes requested. The check rollup was empty and the branch endpoint showed no required status checks.
- Verify and review passed. The diffs from their recorded heads 81cb56b and 7ea2f6b through ship touch only docs/sdlc/gh-3. The operator accepted moving r16 to #11 in answers.md.
- Current base is 3cdc6b5. After fetch, git log HEAD..origin/main returned no commits. The main PR listing showed #1, which is already part of the base and delivered the Python functionality that M1 ports in parallel. There were no competing open main PRs. git rebase origin/main reported that gh-3 was up to date; git range-diff showed the same commits.
- README already documents the parallel CLI. DESIGN records the contract, ADRs 0001–0003 are accepted, and there is no project changelog.

## Gate results

- Ship ran bash scripts/test.sh at 092f153 on Windows Git Bash. Exit 0; Node reported 111 tests, 108 passed, 0 failed and 3 skipped. Python skipped because fcntl is unavailable.
- Ship ran bash scripts/test.sh at 092f153 in WSL Ubuntu from a clean Git archive with core.autocrlf=false. Exit 0; Node reported 111 tests, 108 passed, 0 failed and 3 skipped. Python ran 213 tests and printed OK (skipped=1). The first archive used Windows CRLF conversion and bash could not parse the gate; the clean LF archive corrected the test setup.
- Verify independently recorded passing Windows Git Bash and WSL Ubuntu gates in [verify.md](verify.md), including the same platform skips. Review records its Windows result in [review.md](review.md).

## Rollback

Revert the merge or squash commit if the Node CLI regresses shared-home interoperability or the dual-suite gate disrupts the Python path. Resume using bin/factory. There is no migration or feature flag. A revert keeps project registrations and pause changes already written to the shared home. Reverse unintended settings changes through the Python CLI.

## Left for a human

- Merge PR #12 into main.

## Follow-ups

- r2 Compare native output on Windows code pages 932 and 949.
- r4 Observe the string notify command launch in the test.
- r5 Assert literal 5,000,000 and 5,000,001 byte rotation boundaries.
- r6 Observe child termination after the notify timeout.
- r7 Require own-key lookup for commands and project subcommands.
- r10 Point the decision record to the existing gate evidence.
- r11 Assert empty-ledger behavior from one CLI invocation.
- r12 Handle rotation between pathname inspection and open.
- r14 Assert successful project update before checking permissions.
- r15 Consolidate the malformed-config redaction assertions.
- r16 is tracked in [#11](https://github.com/eunho/software-factory/issues/11), blocked by #3.
