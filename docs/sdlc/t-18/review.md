# T-18 independent review

**Fail and return to Build for r10.** After a write failure, the dispatcher
mistook a released Claude Code launch for a new build. Codex had built the
unchanged ticket. The dispatcher ran both judges on Codex, accepted both
passes and queued Ship in a disposable factory.

## Candidate and authority

Run `q-0267-r1` took over from `q-0260-r1` under [answer 4](answers.md).
I read the full diff from `979e77388a87b084df16f4a14e604d2e780f6416`
to the routed head `6a30b9bce6869bef39469a9d9314ed163c428cb2`.
The previous completed review is in `cfddb29`.

Build `q-0251-r1` ran on Claude Code. The factory recorded a green lint and
test gate on `2fc741095fddf4a446fbd6ea610a72dc1d2a8e3a` under that base
policy and a Codex [Verify pass](verify.md) from `q-0253-r1` at `4935dce`.
At my claim `554e1fd`, `git diff --exit-code 2fc7410 HEAD -- . ':(exclude)docs/sdlc/t-18'`
exited 0. Those checks cover the reviewed code.

## r10 — Major, open — A released launch can let the builder approve its own work

The queue proves the rework session never started. The failed start still
displaces the actual builder and consumes a second attempt. This violates
AC6, AC7, S3 and S7. The write failure is unusual, but accepting both
verdicts from the author's model family weakens authorization for Ship.
The queue and both relevant Build records remained readable during recovery.

### Reproduction and controls

I compiled temporary extensions of `tests/cycle.rs` outside the worktree
using [Verify's compilation method](evidence/verify-q-0243-history.sh).
Each cycle used the candidate CLI, a local bare remote, isolated factory
state, a private tmux server and stand-in programs. A tick is
`factory serve --once --json`.

1. Give Build a Codex fallback and both Codex judges a Claude Code fallback.
   Use `Cycle::new` with the fixture base test `test -f src/b.rs`. As in
   `tests/cycle.rs:2350-2364`, move `fake-harness` aside, skip the delays
   after two failed starts, and finish Build on `fake-codex` (`q-0004-r3`).
   The fixture writes `src/a.rs`. Leave Claude Code unavailable.
2. Tick. The red gate queues rework. The Claude Code record `q-0005-r1`
   says `failed: tmux session exited during startup`, has no end time and
   has no program start marker.
3. For the next tick only, set the disposable instance's `runs` directory
   mode to `0555`, then restore its original permissions. The CLI reports
   errors creating run files for `q-0005-r1` and `q-0005-r2`. The first record stays unchanged.
   `factory queue show q-0005 --json` shows a factory transition from
   `claimed` to `queued` with note `run q-0005-r1 did not start`.
4. Restore the program. In the disposable base only, use `push_main` to
   correct the test to `test -f src/a.rs`. Assert that `origin/t-1` is
   unchanged. Tick to recheck the gate and withdraw obsolete rework. Read
   `runs::attempts` for Build, check each judge with `started_with`, submit
   passes via `finish_run` and tick after each. Inspect both verdict files.

| Release of q-0005-r1 | Recovered outcome | Build attempts | Verify and Review programs | Verdicts and route |
| --- | --- | ---: | --- | --- |
| Normal write | `launch-failed` | 1 | Both `fake-harness` | Verify `f352ddd`, Review `9ffd159`, `queued:ship` |
| Write error in step 3 | `done` | 2 | Both `fake-codex` | Verify `84a7060`, Review `d4bc672`, `queued:ship` |
| Simulated interruption before the run write | `stalled` | 2 | Both `fake-codex` | Verify `589887c`, Review `ed5dafb`, `queued:ship` |

The clean control named `codex built the code (run q-0004-r3)` as both
judges' fallback reason. The write error needed no substitution of the
rework record. In the interruption control I restored its pre-release bytes
after the queue write and called `queue::close_orphan_runs` while the item
was still queued. After each Codex pass I temporarily restored only the
completed release record. `factory route T-1 --json` then rejected
`q-0006-r1` (Verify) and `q-0007-r1` (Review) with
`it ran on the same model family as the build (codex)`. Restoring the
recovered record let each pass count. The commit IDs in the table come
from local verdict receipts. No probe requested clearance or merged.

### Cause and recommended regression

- `src/queue.rs:879-887` persists the release before ending the run.
  `close_orphan_runs` at `src/queue.rs:1397-1411` misses the recorded
  release. It uses the item's current state, including `done` after
  withdrawal (`src/queue.rs:1451-1459`). `src/runs.rs:681-690` counts the
  result as an attempt.
- `src/runs.rs:428-443,457-475` selects the last record whose outcome
  differs from `launch-failed`. It consults the release when checking for
  conflicting evidence, but the released run is already the selected
  builder. This contradicts `docs/DESIGN.md:840-849`. Launch selection
  (`src/runs.rs:313-319,503`) and verdict authorization
  (`src/proof.rs:1061-1069`) both trust that selection. Settings also use
  the lookup at `src/team.rs:347`.
- Exclude proven releases before choosing the latest builder or comparing
  older claims. Recover that run as `launch-failed` using the exact
  `queue::is_release` match (`src/queue.rs:849-856`), even after withdrawal.
  Extend `src/runs.rs:1619-1627` with a readable, still-open record and
  exercise recovery on either side of withdrawal. Assert one attempt,
  Claude Code for both judges and no receipt for either Codex pass.

## Earlier findings

[Verify's history log](evidence/verify-q-0253-history.log) and the candidate
tests at `tests/cycle.rs:2497-2618` cover the builder holds and repairs.

- **r1, major, closed.** An unreadable latest build held Review. Three ticks
  produced one question and zero Review starts.
- **r2, minor, closed.** A legacy record without a harness prevented a receipt.
- **r3, minor, open.** Hand edits bypass the settings action's model check
  (`src/team.rs:71-76,127-139,392-400,511-521`).
- **r4, minor, open.** The update test still relies on the updater's deadline
  (`tests/cycle.rs:4474-4481`).
- **r5, major, closed.** A missing completed Build record held launch and verdict.
- **r6, major, closed.** Blank and unsupported harnesses fail the lookup.
- **r7, major, closed.** A completed claim paired with a failed-start record
  now holds both launch and verdict. In r10 the queue proves a release.
- **r8, minor, closed.** Two unreadable released records left the subsequent
  Codex build identifiable. Verify used Claude Code.
- **r9, minor, closed.** Chrome linked the terminal's run to the right ticket
  in both work orders (`src/web/app.js:571-576`).
- **v1 and v2, minor, open.** [Verify's live hub log](evidence/verify-q-0253-browser.log)
  records a seventh non-ticket launch and the list/detail discrepancy.
  Answers 1 and 2 retain these and r3 and r4 as documented limits
  (`docs/DESIGN.md:2104-2122`).

## Review axes

- **Correctness fails.** Retry and rework selection work in the ordinary
  cycles. Recovery in r10 changes the builder and the attempt count.
- **Scope passes.** Answer 1 covers the base merge and hub and update fixes.
  The port helper is test-only. The diff from `979e773` to `6a30b9b` leaves
  `Cargo.toml`, `Cargo.lock`, `specs` and `skills` unchanged.
- **Security fails.** Both same-family passes counted in r10. The fallback
  retains the launch policy, wrapper and argument quoting. The dashboard
  renders the new run fields as text.
- **Tests have a gap.** The cycles check actual commands and verdicts. The
  released-record test covers a completed write and malformed JSON. Add
  the interrupted write with the program and receipt assertions above.
- **Simplicity passes.** Reserving the choice once keeps launch and record
  aligned. Keep the release decision shared across recovery and lookup.

## Independent checks and limits

| Command | Result |
| --- | --- |
| `cargo fmt --check` | Exit 0 |
| `cargo clippy --all-targets --locked -- -D warnings` | Exit 0 |
| `cargo test --locked` | 309 passed, 0 failed, 0 ignored. 158 library, 12 CLI, 121 cycle and 18 machines. All test names matched Verify’s log. |
| `cargo run --locked -- specs preview sdlc-factory` | `Validation: ok` |
| `node docs/sdlc/t-18/evidence/page.mjs src/web` | 35 checks, `all passed` |

The three additional cycles observed routing separately from Cargo. Chrome
used fixtures for my checks. I reviewed Verify's live hub evidence. No live
provider outage, credit exhaustion or interactive dialog was tested.

Return to Build for r10, then run the factory gate and Verify again before
Review. The four accepted minors do not block handoff.
