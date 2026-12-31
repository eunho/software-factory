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

[PR #35](https://github.com/eunho/software-factory/pull/35) includes main at `f42352a`. [Human answer 1](https://github.com/eunho/software-factory/blob/t-26/docs/sdlc/t-26/answers.md) authorized merging after fresh clearance with minor r1 open. No further action is required from the operator.

The previous Ship run passed `cargo test` with TMUX unset. All 412 tests passed.

Run `q-0354-r1` repeated `cargo test` with TMUX unset on `5dd820f`. All 412 passed (178 + 12 + 204 + 18), including the page test and 13 forced stop cases. Zero failed or ignored.

`factory ship-check T-26` cleared `5dd820fcb6a85613b51db4c07efcafce5ecf32aa` using the retained gate. Ship merged that exact head with `--match-head-commit`. GitHub reported MERGED at [b706f98](https://github.com/eunho/software-factory/commit/b706f98fda5746101de4073ea66b75c298ba0117). The fetched main commit has parents `f42352a` and `5dd820f`. Its tree matches the cleared head (`git diff --exit-code` returned 0).
