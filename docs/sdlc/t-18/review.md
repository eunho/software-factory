# T-18 independent review

**Fail and return to Build for r7.** In two disposable cycles, a failed-start
record contradicted a completed fallback build. The builder's harness ran
Review, and the router accepted its pass and queued Ship. Neither cycle
requested clearance or merged anything.

## Candidate and authority

Run `q-0249-r1` reviewed the full change from `979e77388a87b084df16f4a14e604d2e780f6416`
to `439384e2afa7224021d785eca7c1887dab09895c` under [answers 1–3](answers.md).
The previous review is in `bdb9e78`. Answer 3 resets Review to attempt one.

`factory api '/api/ticket?instance=software-factory&ticket=T-18'` showed
Build `q-0228-r1` on Claude Code, a green lint and test gate on `173ff73`
under that base policy, and Verify `q-0243-r1` on Codex from `173ff73`
through its receipt at `439384e`. At the Review claim `9a3d165`,
`git diff --exit-code 173ff73 HEAD -- . ':!docs/sdlc/t-18'` exited 0.
The [Verify evidence](verify.md) covers the candidate.

## Findings

### r7 — Major, open — A stale failed start can hide a completed build

The queue shows two failed launches, then a third claim that went from
`claimed` to `done`. The third run used Codex. A stale file with that same
run ID and `outcome = launch-failed` makes the factory treat the ticket as
having no builder. The recovery is unusual, but accepting the builder's own
pass weakens authorization for Ship. This violates AC6, S3 and answer 2.

**Cause.** `src/runs.rs:375-400` correctly includes the third claim.
At `src/runs.rs:438-456`, the lookup excludes failed starts when choosing
the builder, yet accepts any matching ID when checking for missing evidence.
The stale file satisfies the latter check and the function returns
`Ok(None)`. The dispatcher allows the main harness
(`src/runs.rs:313-325,477-482`), the verdict check accepts the pass
(`src/proof.rs:1062-1069`), and the settings check skips this ticket
(`src/team.rs:347-349`).

**Reproduction.** I compiled temporary tests outside the worktree using
the [Verify compilation method](evidence/verify-q-0243-history.sh), the
candidate CLI, local bare remotes, isolated homes, private tmux servers
and stand-in harness programs.

1. In `tests/cycle.rs:2350-2361`, let Claude Code fail to start twice.
   Before the tick that starts the third Build run, save the current queue bytes.
   Call `queue::reserve_for_run(&paths, "demo", &id, seat, 1)`, then restore
   those queue bytes. This simulates interruption between writing the run
   and saving the claim at `src/queue.rs:826-827`.
2. Call `queue::close_orphan_runs` and save the resulting run file unchanged.
   The factory closed `q-0004-r3` as `launch-failed` at this point
   (`src/queue.rs:1389-1402`). The queue still had two claims, so
   `next_run_id` returned the same ID on retry (`src/runs.rs:125-131`).
3. Use `skip_backoff` on the working copy of the orphan, tick, and finish
   Build. Restore the Claude Code program and finish Verify. Actual program
   names were `fake-codex` for Build and `fake-harness` for Verify. The
   orphan started at 18:55:31 UTC. The real third claim started at 18:55:33
   and the Build seat completed it at 18:55:45.
4. Remove the completed third run file, then restore the saved orphan byte
   for byte. Keep the queue intact. Check `factory route T-1` at each step.
   Tick with `factory serve --once --json`, then call
   `finish_run(REVIEW, "review", "pass", "ship")`. Compare routes with the
   two versions of the Build record and tick with the stale copy.

| Evidence at decision time | Observed result |
| --- | --- |
| Completed record absent | Human route naming the missing `q-0004-r3` |
| Earlier record restored | `queued:review` and `fake-codex` for `q-0006-r1` |
| Completed record restored after Review | `human: the review pass of q-0006-r1 does not count: it ran on the same model family as the build (codex)` |
| Earlier record restored again | `queued:ship` and a Review receipt for `q-0006-r1` at `b58c95d` |

A separate, simpler reproduction changed only the completed run's `outcome`
to `launch-failed` after Verify. The router again accepted a Codex Review
and wrote a receipt at `05d839f`. Both commit IDs are local to the probes.

**Correction.** Require evidence consistent with each potentially latest
Build claim. A failed-start file for a claim the queue shows completed must
produce the existing unknown-builder hold. Identify genuine failed starts
by the factory's release of that specific claim (`src/queue.rs:870-878`).
A note alone can also come from a caller's completion outcome
(`src/queue.rs:1049-1055`). Cover the disagreement before launch and
before counting a pass, including recovery and a genuine failed-start control.

### r8 — Minor, open — An unreadable failed start holds a known later build

In the simpler probe, the queue recorded `run q-0004-r1 did not start` and a
successful third claim. Removing only the first file still routed to Review.
Putting a single `{` in that file instead yielded
`human: the verify pass of q-0005-r1 does not count`, naming the unreadable
first run. The third record remained intact.

`src/runs.rs:424-434` treats every unreadable run of that Build item as a
possible builder before comparing claim order and releases. Apply the same
exclusions to missing and unreadable files when the queue conclusively
rules out that claim (`docs/DESIGN.md:840-846`). This requires a damaged
older record and causes an unnecessary hold.

### r9 — Minor, open — The agent page can link a fallback run to the wrong ticket

In a temporary copy of [the Chrome fixture](evidence/page.mjs), I gave
one Build seat two simultaneous ticket runs. The newer ticket T-2 was
on Claude Code with Opus. The older ticket T-1 started a later retry on
Codex. The terminal response identified that retry, `q-0009-r2`. Chrome
showed `codex · gpt-6-mini · max · fallback · shop` beside
`Working on T-2 Ticket 2` and linked to `#/work/shop/T-2`. Reversing
only the work array changed that link to T-1.

`src/dashboard.rs:131-138,243-249` orders work by ticket creation and
chooses the terminal by run start. `src/web/app.js:93-98,568-575` gets
the harness from the terminal but the ticket from the first seat match.
When the terminal names a run, match its instance and run ID for the title
and link too. This AC10 issue requires concurrent ticket work and leaves
the ticket run records intact. Both runs had tickets, outside v2's scope.

## Earlier findings

- **r1, major, closed.** Unreadable JSON for the latest Build stopped the
  route. [Verify's permission probe](evidence/verify-q-0243-history.log)
  also recorded one question over three ticks and zero Review starts.
- **r2, minor, closed.** Removing the latest builder's runtime produced
  `names no harness` and a human route.
- **r3, minor, open.** Hand-edited model names still bypass the settings
  action's check (`src/team.rs:71-76,392-400,511-521`).
- **r4, minor, open.** The update test still waits without an independent
  deadline (`tests/cycle.rs:4460-4467`).
- **r5, major, closed for the missing file.** Both probes refused the pass
  while the completed third claim had no record. The stale file in r7
  is a separate case.
- **r6, major, closed.** Empty and unsupported builder names both produced
  `names an unknown harness`. The four history cycles also exercise the
  judge's own record.
- **v1 and v2, minor, open.** [Verify's live hub log](evidence/verify-q-0243-browser.log)
  shows the seventh non-ticket start and the list/detail discrepancy.
  Answers 1 and 2 retain these and r3 and r4 as documented limits
  (`docs/DESIGN.md:2101-2118`).

## Review axes

- **Correctness fails.** Retry selection spans replacement items, resets
  for rework and uses the reserved values at launch. The builder lookup
  mishandles conflicting evidence in r7 and an earlier failure in r8.
  Concurrent work can also produce the wrong ticket link in r9.
- **Scope passes.** Answer 1 covers the base merge and the hub and update
  fixes. The port helper is test-only. `git diff --exit-code origin/main...439384e -- Cargo.toml Cargo.lock specs skills` exited 0.
- **Security fails.** The same harness built and approved the change in
  r7. The reservation still uses the existing launch policy, wrapper and
  argument quoting. The page renders the new run fields as text.
- **Tests have gaps.** The new cycles check actual programs, hold and
  recovery, and refusal of ineligible passes. They miss conflicting
  outcomes for one claim. Add the r7 regression with assertions on both
  the program launched and whether a receipt exists. The browser fixture
  should also check the ticket link with two concurrent ticket runs.
- **Simplicity passes.** Recording the choice once keeps the command
  aligned with the run. Keep the claim checks together in the shared
  builder lookup used by scheduling, settings and verdicts.

## Independent checks and limits

| Command | Result |
| --- | --- |
| `cargo fmt --check` | Exit 0 |
| `cargo clippy --all-targets --locked -- -D warnings` | Exit 0 |
| `cargo test --locked` | 307 passed, 0 failed, 0 ignored. 157 library, 12 CLI, 120 cycle, 18 machines. The test names matched Verify's log. |
| `cargo run --locked -- specs preview sdlc-factory` | `Validation: ok` |
| `node docs/sdlc/t-18/evidence/page.mjs src/web` | 33 checks, `all passed` |

The two history probes and the two-ticket browser fixture ran separately
from these checks. The interruption and restore were simulated. Chrome
used fixtures for my checks. I reviewed Verify's live hub evidence. No
live provider, credit exhaustion or interactive provider dialog was tested.

Return to Build for r7, then run the factory gate and Verify again before
Review. The six open minors do not block handoff.
