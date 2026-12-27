# Ship T-14

[PR #21](https://github.com/eunho/software-factory/pull/21) is open and held for the operator merge configured on main.

- The reviewed branch already contained base `1ddbd9553bea21132a9ae3286edfccd426539fc5`. The diff outside this ticket's artifacts matches verified candidate `9038a22207fe23f81a22d71dfa009c9b75de1e4a`.
- [Verify](verify.md) passed AC1–AC10. [Review](review.md) passed with three minor findings. Both recorded 261 passing tests and clean lint checks.
- `factory ship-check T-14 --run q-0160-r1` cleared `7b3e9ec338a2002437296f19380014821c0c959b`. The hold commit adds only shipping artifacts. Refresh clearance at the current pushed head immediately before merging.
- Proposed follow-up T-16 covers v2, r4, and r5.
- To roll back after merge, revert the merge through a pull request. The answer count field is optional and older records remain readable.

The operator must merge PR #21. Afterward, Ship can record the merge SHA and close the ticket.
