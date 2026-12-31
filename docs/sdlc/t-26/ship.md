# T-26 · Concurrent tmux stops

[Ticket](https://github.com/eunho/software-factory/blob/t-26/docs/sdlc/t-26/ticket.md) · [Verification and logs](https://github.com/eunho/software-factory/blob/t-26/docs/sdlc/t-26/verify.md) · [Review](https://github.com/eunho/software-factory/blob/t-26/docs/sdlc/t-26/review.md)

Cancel and the dispatcher could both try to stop one session. The second caller reported failure even after a successful cancellation. After a failed kill, the supervisor now checks the exact session again. Confirmed absence still requires waiting for listed processes. A live session or persistent uncertainty preserves the original error.

## Evidence

Claude Opus 5.6 built the change. GPT-6 Verify passed all eleven criteria and GPT-6.3 Astra Review passed all five axes with one minor finding. Evidence files are under `docs/sdlc/t-26/evidence/`.

| Criteria | Result | Evidence |
| --- | --- | --- |
| AC1–3 | Cancel returned 200 in both server layouts, on independent exit and with alternate diagnostics | forced.log, orders.log |
| AC4–5 | Dispatcher and watchdog closed runs, watchdog requeued work and both shutdown paths released claims | forced.log, orders.log |
| AC6 | Agent gone at response after 6.150 seconds | timing.log |
| AC7–8 | Live and unverifiable sessions retained errors | forced.log, orders.log |
| AC9 | Nine expected failures and four controls on base, all 13 passed on candidate | baseline.log, forced.log |
| AC10 | Original page assertions unchanged, 40/40 passed at concurrency 20 | compare.log, page.log |
| AC11 | Design updated, lint clean and 412 tests passed | compare.log, lint.log, suite.log |

The factory gate passed `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` at `6b83808`. Only T-26 artifacts changed since. Verification used macOS and tmux 3.8a. Linux remains untested.

## Rollback and follow-ups

Revert the merged PR through a rollback PR, then rerun lint and tests. This restores the race. No record migration is needed.

Three proposals await separate approval. T-31 covers triage starting after cancellation, T-32 covers cleanup when the first lookup is unavailable and T-33 covers minor r1, where one slow tmux client can exceed the two-second retry window. Concurrent callers can only wait for processes they managed to list.

## Merge

The branch includes main at `f42352a`. The human merge gate requires approval. Recommend approval and a fresh ship-check immediately before merging the exact cleared head.

[PR #35](https://github.com/eunho/software-factory/pull/35) is open and unmerged. GitHub reported it mergeable. `factory ship-check T-26` cleared the running head `9972315a016d76260cf3bc7b30af35545f6d54d7` using the retained gate. That clearance does not authorize a later merge. No approval was recorded for T-26.

Ship also ran `cargo test` with TMUX unset. Exit 0, 412 passed (178 + 12 + 204 + 18), zero failed or ignored.
