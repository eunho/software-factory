# Ship T-17

[PR #23](https://github.com/eunho/software-factory/pull/23) is open against
`main`. The base policy requires an operator merge. The operator authorized Ship to obtain fresh clearance and merge the cleared head.

- Base `2ca069f123b1bf466f4437170552e28ba4f9bce4` was already an ancestor.
  The routed head's product diff against verified candidate `747b8fd` was empty.
- The candidate gate was green. `factory ship-check T-17` cleared
  `146bc84d9742751ae4d064e6abaeb45b339655cf` while Ship was running.
  Resume Ship and obtain fresh clearance for the current head before merging.
- [Verify](verify.md) passed AC1–AC21. [Review](review.md) passed with minor r5
  open. A focused settings list can delay relocking until blur, and the hub
  rejects a keyless save. Build used the Sonnet seat. Verify and Review used
  Codex GPT-6.
- Verification used headless Chrome on macOS and stand-in openers.
  System openers, Linux and other browsers were outside scope.

T-19 is proposed for the separate `factory open` destination selection.
Finding r5 remains documented in the review.

For rollback after merge, revert the PR through a new PR and run the base
gate. Keep the remote ticket branch available for Factory closeout.

## Operator authorization

[Answer 1](answers.md) authorizes Ship to merge the freshly cleared PR head and retain the ticket branch for closeout.

## Merge result

Fresh factory ship-check passed and cleared 8cecdfba18818b69a88ab9f838cc45bbffd1e6af.
PR #23 merged that head as 979e77388a87b084df16f4a14e604d2e780f6416 on main. The merge tree matches
the cleared head. Factory closeout retains the remote ticket branch.
No operator action remains.
