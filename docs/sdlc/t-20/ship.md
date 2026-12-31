# T-20 shipment

[PR #30](https://github.com/eunho/software-factory/pull/30) merged into
main for [T-20](ticket.md). Both card views explain why the question is open
and show findings and advice. Lead notes belong to one question. The person
can use or edit the recommendation. Lead authority is unchanged.

## Evidence

Main f47765e is already integrated by c903da8. Ship made no code changes.
Claude Code built the change. Codex [Verify](verify.md) and [Review](review.md)
passed the merge and handoff changes under [answer 6](answers.md), relying
on earlier checks for unchanged behavior. See Verify's AC1–24 table for
individual logs, including browser results and the AC8 and AC12 exception.

The factory gate passed at c78c717 for `cargo fmt --check`,
`cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`.
The diff from that commit outside docs/sdlc/t-20 is empty.
`factory ship-check T-20` cleared 5d73b0b72d876cea5b799562d0aa29b0aa1c8f57,
during the earlier run. Answer 7 authorized a merge after fresh clearance.

Ship also ran `cargo test` (363 passed, zero failed or ignored) and
`cargo run -- specs preview sdlc-factory` (`Validation: ok`).

## Merge result

`factory ship-check T-20` returned
`cleared fc8626b8d24f87cf75e636c1fa3bbbc483113cfe: merge exactly this commit`.
GitHub merged that exact head in [8ab47d1](https://github.com/eunho/software-factory/commit/8ab47d1b0df126743715a418b02aa0a9ed79cbd7).
After fetching main, the parents were f47765e and fc8626b.
`git diff --stat fc8626b 8ab47d1` returned no changes.

## Limits and follow-ups

- r3 and r4 are listed under Known limits in docs/DESIGN.md. Partial clones may fetch missing
  objects. Use small regular files for lead inputs to avoid waiting on pipes
  or loading oversized files.
- v2 affects legacy questions before routing after a ticket identity change.
  Step advice may persist and a failed refresh can also allow a stale write.
  Reconnect and advance before using the recommendation. Under answer 7,
  T-22 will document v2 in Known limits. T-27 was declined. No new ticket was filed.
- T-21 was split. T-22 covers which merges need a person. A dedicated no-judge sentence is a wording
  refinement. Both views already show the general reason and exact finding.
  Old question records can follow future run retention work. Neither is filed.

## Rollback

Revert the merge through a new PR and rerun the base gate. Restore the
previous binary and matching bundled guidance together. Preserve queue and
question records and check that pending questions can still be answered.

## Left for a person

None. Answer 7 satisfied the human merge gate.
