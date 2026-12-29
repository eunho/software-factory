# T-18 independent review

**Fail. Return to Build for r11 and r12.** In two repeatable cases the
factory credited rework to a harness that never ran it. The actual builder's
harness then ran Verify and Review. Both passes counted and Ship queued.
The prior release fix (r10) holds. A separate retry limit defect (r13) is minor.

## Candidate and coverage

I reviewed the full diff from merge base `979e77388a87b084df16f4a14e604d2e780f6416`
to routed head `a40392663904e843ea0e178cd6853a2ed8fa19b8` under
[answers 1–4](answers.md). The previous review is in `d7eace6`.
Build ran on Claude Code (`q-0270-r1`). The factory's lint and test receipt
covers `8e020e5f1324ac149f985f79f27db1f01759165e` under `main@979e773`.
The [Verify pass](verify.md) at the routed head records Codex run `q-0276-r1`.
At my Review claim `6555ef0` (Codex, `q-0279-r1`),
`git diff --exit-code 8e020e5 HEAD -- . ':(exclude)docs/sdlc/t-18'` exited 0.

## Independent reproduction

I compiled temporary extensions of `tests/cycle.rs` outside the worktree
using [Verify's method](evidence/verify-q-0276.sh). Each used the candidate
CLI, a bare local remote, isolated factory state, private tmux and stand-in
executables. One tick runs `factory serve --once --json`.

1. Start with `tests/cycle.rs:2393-2426`. Use per-run seats and save the
   project settings via `factory api --do agents` so they survive a restart.
   Build uses Claude Code with Codex fallback. Both judges use the reverse.
2. Gate on `test -f src/b.rs`. Move `fake-harness` aside for two Build starts,
   skipping delays with `skip_backoff`. Confirm `fake-codex` started for
   `q-0004-r3`. Use `finish_run` to push `src/a.rs` and complete Build.
   Tick for a red gate and rework `q-0005`, varying startup as below.
3. Confirm the rework claim has no tmux session or executable marker. Restore
   the program and permissions. Correct only the base test to `test -f src/a.rs`
   via `push_main`. Tick to withdraw the obsolete rework. Assert the ticket
   ref stayed unchanged and the rework marker is still absent.
4. Check `runs::attempts`, both programs with `started_with`, and both run
   records. Submit each pass with `finish_run`, tick and check the receipt
   names the dispatched run. The table shows receipt commit prefixes
   for Verify `q-0006-r1` and Review `q-0007-r1`. All four cycles
   reached `queued:ship` with zero questions. None requested clearance or merged.

| Rework handling | Outcome | Build attempts | Both judges | Verify / Review receipts |
| --- | --- | ---: | --- | --- |
| Watchdog release | `launch-failed` | 1 | `fake-harness` | `fd4d8ee` / `75cf6b5` |
| Release then restart | `launch-failed` | 1 | `fake-harness` | `9c8acba` / `603f5b1` |
| Restart before release (r11) | `handoff` | 2 | `fake-codex` | `b8e6abb` / `d867c9b` |
| Event append fails (r12) | `stalled` | 2 | `fake-codex` | `84ad464` / `0291bfd` |

Both controls named `codex built the code (run q-0004-r3)` as the fallback
reason. I reproduced r11 and r12 twice each. The repeat needed no edits to the
rework or judge records. In the first runs I also temporarily changed only the
rework outcome to `launch-failed` after each pass. `factory route T-1 --json`
then held each verdict because the queue lacked a release. I restored the
original bytes before advancing.

## r11 — Major, open — Forced shutdown credits a failed start as Build

Leave Claude Code unavailable for rework. Its record says
`failed: tmux session exited during startup`. With the session already gone,
restore the executable and run `factory down demo --force` before another tick.
Confirm `released_claims` contains `q-0005`, then run
`factory up sdlc-factory --name demo --cwd <fixture-repo> --no-daemon`.
In the matched control, tick once before the same restart so the watchdog
can release the claim. Only the early shutdown lets Codex judge itself.

`src/supervise.rs:1064-1079,1095-1111` stops sessions and hands off every
remaining claim. `src/queue.rs:1196-1216` records an operator handoff, losing
the distinction made by `src/watchdog.rs:120-135,194-205`. Identify confirmed
failed starts before killing live sessions. Use the guarded release for those
claims, preserve real handoffs and hold if the builder is uncertain. Test both
restart orders and a live handoff.

## r12 — Major, open — An event write failure credits an unlaunched reservation

Pause dispatch for the red gate tick using `set_paused(true)`. Confirm rework
is queued, unpause, restore Claude Code and make only the fixture's
`events.jsonl` read-only (`0444`) for one tick. The CLI reports an open error
for that file on `q-0005` and `runs_started=[]`. The claim persists with
`startup=null`. Restore permissions and correct the base check. After 61 seconds,
the next tick reports `waiting:verify` and `taken_back=["q-0005"]`. Tick again
to withdraw rework and launch Verify.

`src/queue.rs:826-841` saves the run and claim before the fallible append
(`src/state.rs:563-569`). The error exits `src/runner.rs:389-392` before
command creation or release at lines 405–415. After the grace period
`src/watchdog.rs:44-75,137-150` and `src/queue.rs:1265-1306` treat the
reservation as a lost session. On this pre-launch error, release the exact
claim before returning the error. Keep genuine lost sessions distinct and
hold if it is unclear whether a session launched. Test a failed append with
a writable queue and run directory.

### Why both are major

Neither path writes the factory release required by `src/queue.rs:849-856`.
`src/runs.rs:431-440,683-698` therefore selects the never-started Claude Code
run as builder and counts it as an attempt. Selection at `src/runs.rs:313-319`
and verdict checks at `src/proof.rs:471-474,1061-1069` trust the same wrong
identity. The triggers are unusual, but both weaken authorization by accepting
the author's own passes (AC6, AC7, S3) and charge an extra attempt (S7).
Assert one real attempt, independent judge programs and refusal of both Codex
verdicts. If the author cannot be determined, hold under answer 2.

## r13 — Minor, open — Recovery misses the sixth failed start on a ticket

Use the ticketed Build cycle in `tests/cycle.rs:2765-2796` with both stand-ins
unavailable. For the tick releasing `q-0004-r6` only, set the fixture's
`runs` directory to `0555`. The CLI reports create errors for runs 6 and 7.
The queue records `run q-0004-r6 did not start`, but record 6 stays open.
Restore permissions and tick. All six records now say `launch-failed`
(Claude Code twice, Codex twice, Claude Code twice), with zero human items.
Restore only Codex, call `skip_backoff` on run 6 and tick. The CLI starts
`q-0004-r7` on Codex with `startup="ready"`, a live session, an executable
marker and still zero human items. The ordinary six-failure test passed.

`src/queue.rs:886-887` commits the release before the failed record write.
The error skips the limit check at `src/watchdog.rs:122-134`. Recovery at
`src/queue.rs:1406-1425` repairs the outcome only. The next dispatch checks
the delay but never reapplies the cap before launch
(`src/runner.rs:207-219,284-309,338-359`). Recheck the ticket limit after
recovery and before retry. Assert one question with the two harness counts
and no seventh start. This breaks AC4 after an unusual write failure. The
extra retry alone is minor. Answer 1 exempts only work without a ticket.

## Previous findings

The [Verify recheck](evidence/verify-q-0276-recheck.log) and the current
cycles at `tests/cycle.rs:2381-2454,2573-2702` cover the history cases.

- **r1, major, closed.** An unreadable completed Build held Review once across three ticks.
- **r2, minor, closed.** A legacy Build record without a harness prevented a verdict receipt.
- **r3, minor, open.** Hand editing settings bypasses model checks on save
  (`src/team.rs:71-76,127-139,392-400,511-521`).
- **r4, minor, open.** The update test relies on the updater's deadline
  (`tests/cycle.rs:4550-4557`).
- **r5, major, closed.** Removing the last Build record held launch and verdict.
- **r6, major, closed.** Blank and unsupported harness names fail the lookup.
- **r7, major, closed.** A completed claim with a contradictory failed-start record held both decisions.
- **r8, minor, closed.** Two unreadable released starts left the later builder identifiable.
- **r9, minor, closed.** Chrome linked the terminal to its ticket in both orders
  (`src/web/app.js:571-576`).
- **r10, major, closed.** Both recovery orders preserved the builder after a
  recorded release. Verify also confirmed one attempt and refused both Codex
  passes. Neither r11 nor r12 records that release.
- **v1 and v2, minor, open.** [Prior hub evidence](evidence/verify-q-0253-browser.log)
  shows retries past six and an idle list entry for non-ticket work. Answers
  1 and 2 retain these and r3 and r4 in `docs/DESIGN.md:2106-2124`.

## Review axes

- **Correctness fails.** Ordinary fallback, recovery of recorded releases and
  rework selection pass. The three failures above affect identity or limits.
- **Scope passes.** Answer 1 covers the base merge and hub and updater fixes.
  The port helper is test-only. The diff leaves dependencies, bundled specs
  and skills unchanged.
- **Security fails.** r11 and r12 let the author approve its work. The
  fallback keeps the isolation wrapper, launch policy and argument quoting.
  The page renders the new fields as text.
- **Tests have gaps.** The cycles check real commands and receipts. Extend
  them across both pre-release failures and recovery at the exact cap.
  The accepted timeout gap remains r4.
- **Simplicity passes.** Reserving the choice once keeps the command and
  record aligned. Reuse the factory's guarded release and builder lookup.

## Checks and residual risk

| Independent command | Result |
| --- | --- |
| `cargo fmt --check` | Exit 0 |
| `cargo clippy --all-targets --locked -- -D warnings` | Exit 0 |
| `cargo test --locked` | 312 passed, 0 failed, 0 ignored. 159 library, 12 CLI, 123 cycle, 18 machines. All names matched [Verify's log](evidence/verify-q-0276-cargo.log). |
| `cargo run --locked -- specs preview sdlc-factory` | `Validation: ok` |
| `node docs/sdlc/t-18/evidence/page.mjs src/web` | 35 checks, `all passed` |

The extra cycles ran separately. Chrome used fixtures. I read Verify's
[live hub results](evidence/verify-q-0276-browser.log). I did not exercise
live provider outages, credit exhaustion or interactive dialogs. Build also
records that routing can count an open release until the recovery tick ends
and that older misclassified records may still consume attempts.

Return to Build for r11 and r12, then gate, Verify and Review again.
