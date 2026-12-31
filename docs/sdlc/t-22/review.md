# T-22 review · q-0318-r1

**Fail → Build.** Answer 6 limits this takeover to checking whether the branch
merges cleanly. Correctness, scope, security, tests and simplicity remain
unjudged pending the integrated branch.

## r1 · Major · T-22 conflicts with main

**Open.** The branch cannot merge cleanly after T-18 (`f47765e`) and T-20
(`8ab47d1`) landed. On the routed ticket head and the fetched base,
`git merge-tree --write-tree --name-only e932bc2503dcf05d1ff577da2a636a806cad36ae 8ab47d1b0df126743715a418b02aa0a9ed79cbd7`
exited 1. Git reported `CONFLICT (content)` in all ten paths below.
The takeover commit `f9b2e6d` produced the same conflicts.

- `docs/DESIGN.md`
- `src/cli.rs`, `src/proof.rs`, `src/queue.rs`, `src/runs.rs`, `src/sdlc.rs`, `src/tickets.rs`
- `src/web/app.css`, `src/web/app.js`
- `tests/cycle.rs`

## Handoff

Under [answer 6](answers.md), Build merges `origin/main` into `t-22`, preserving
both sides' behavior and tests. Its only additional change is one line under
Known limits in `docs/DESIGN.md` for T-20 v2 from `docs/sdlc/t-20/status.json`.
The prior Verify pass covers the pre-merge code. Verify and Review must each
judge the entire integrated ticket under the repository rules.

## Pre-merge test record

`cargo test` exited 101 with 300 passes and one connection reset in
`unlock_over_a_connection` at `tests/machines.rs:501`.
`cargo test --test machines -- --test-threads=1` passed all 18 on retry.
The cause of the reset is unconfirmed.
