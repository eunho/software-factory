# T-18 answers

## Answer 1: human, 2026-12-27T22:13:10Z
Source: factory answer inbox, `001.md`, for the question of queue item q-0180.

Allow one more build, and the verify and review that follow. AC4 is changed: its limit of six failed starts, then a person, counts for a ticket's work only. Work without a ticket keeps today's behaviour. That makes v1 minor: do not add code for v1 or v2, record both under Known limits in docs/DESIGN.md. In the same build, merge the current origin/main (T-17 is merged) into the branch and resolve the conflicts in docs/DESIGN.md and tests/machines.rs, keeping what both sides say and test. Keep the two fixes in src/update.rs and src/hub.rs.
