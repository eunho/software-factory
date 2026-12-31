# T-20 shipment

[PR #30](https://github.com/eunho/software-factory/pull/30) is open against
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
and GitHub reported PR #30 mergeable at that commit. Later commits on the
branch hold only this record and the status.

## Merge result

Not merged. `gates.merge` is `human` in main's docs/sdlc/config.json, and no
recorded answer authorizes this merge. After approval, Ship fetches main,
obtains fresh clearance and merges exactly the cleared commit. The remote
branch t-20 stays until the factory closes the ticket.

## Limits and follow-ups

- r3 and r4 are listed under Known limits in docs/DESIGN.md. Partial clones may fetch missing
  objects. Use small regular files for lead inputs to avoid waiting on pipes
  or loading oversized files.
- v2 affects legacy questions before routing after a ticket identity change.
  Step advice may persist and a failed refresh can also allow a stale write.
  Reconnect and advance before using the recommendation. Answer 4 asked for
  such findings to be listed under Known limits, and v2 is not. Adding it here
  would change a file the verdicts cover and send the branch back to Verify,
  so T-27 (proposed) adds it after the merge.
- T-21 was split. T-22 covers which merges need a person. A dedicated no-judge sentence is a wording
  refinement. Both views already show the general reason and exact finding.
  Old question records can follow future run retention work. Neither is filed.

## Rollback

Revert the merge through a new PR and rerun the base gate. Restore the
previous binary and matching bundled guidance together. Preserve queue and
question records and check that pending questions can still be answered.

## Left for a person

Authorize or decline the merge of PR #30.
