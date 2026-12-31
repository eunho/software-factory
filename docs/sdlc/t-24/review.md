# T-24 independent review

**Pass with two open minor findings. Route to Ship.** All seven previous findings
stay closed. The two timing cases below need overlapping work, leave custody and
attempts intact, and meet the minor threshold in AGENTS.md.

Run `q-0326-r1` on Codex reviewed `8ab47d1...a7aa184` under [answers 1 and 2](answers.md).
The latest build and the fixes were on Claude Code. Review changed only ticket
artifacts. The earlier review is preserved at `5d4df24`.

## Findings

### r4 · minor · Two dispatchers can tell a live lead to resume twice

Open. AC11. In `src/runner.rs:115-130` each dispatcher checks `is_to_tell`
before it takes the pause lock. In `src/limits.rs:859-874`, `told` clears the
flag under lock but succeeds even if the other dispatcher already cleared it.
Both then type the same line into the same session.

Reproduced with the candidate CLI, a private home and tmux server, one live
on-demand lead running a stand-in, one queued human item, an expired pause and
`seats[lead].to_tell` true. Hold an exclusive file lock on `state/pauses.lock`,
start the indicated number of `factory --json serve --once` processes, release
the lock after 1.5 seconds, then count new occurrences of
`no longer holds work back` with `tmux capture-pane -p -J`. Restore the
pending flag before each trial.

| Dispatchers | New messages | Tick errors | Final flag |
| --- | --- | --- | --- |
| 1 | 1 | none | false |
| 2 | 2 | none | false |
| 2 | 2 | none | false |

This requires a second dispatcher at the same instant. The extra reminder can
prompt redundant work but creates no second claim or session. Check the pause
and consume the pending flag in one locked operation. Only the caller that cleared
the flag should send. Add a concurrent case beside `tests/cycle.rs:7388`.

### r5 · minor · A completion in the first second of a pause can be missed

Open. AC5. The v1 fix covers the **start** of the next run. The other comparison
in `src/limits.rs:969-984` checks a whole-second run **end** against the full
precision of the previous stop. `src/runs.rs:819` writes the end with
`src/util.rs:55-56`. A second run finishing just after that stop can therefore
look too early to reset the delay.

In a private home, a synthetic Claude stop was at `04:46:59.010Z`. A separate
`factory --json queue complete q-0001` ran between `04:46:59.059Z` and
`04:46:59.205Z` and stored `done` at `04:46:59Z`. With that record and the
five-minute pause, I simulated another run starting at `04:52:01Z`, gave it a
structured refusal without a reset time and ran `factory --json serve --once`.
The item appeared in `limited` but the delay grew to **10 minutes**. In a separate three-way
fixture, no completion, a completion in the same second and one in the next
second yielded **10, 10 and 5 minutes**, respectively.

This can lengthen a bounded wait when two sessions end within the same second.
Keep finer completion timestamps or define a consistent whole-second comparison
for recovery, and test it with overlapping runs.

## Prior findings and merge

| ID | Disposition and evidence |
| --- | --- |
| r1 | Closed. `src/limits.rs:277-313` passes over developer tool declarations and takes only user messages before the agent's first record. Both stand-ins include `additional_tools`. The unit test at line 1386 excludes quotes, later prompts, tool calls and forks. The real lookup below independently confirms the fix. |
| r2 | Closed. `src/limits.rs:1029-1044` uses the later of the session start and the last applicable resume notification. `tests/cycle.rs:7464` checks 5, 10 and 20 minutes in one retained session. |
| r3 | Closed. `src/supervise.rs:1368-1392` refreshes settings before asking about the next launch. `tests/cycle.rs:7485` checks switches in both directions. Live sessions keep their own runtime. |
| v1 | Closed. `src/limits.rs:939,1525-1540` compares starts and pause ends in whole seconds and exercises a fractional end. See r5 for the separate recovery case. |
| v2 | Closed. `src/limits.rs:614-615,644-645` bounds earlier runs by the lead's stop or a per-run session's start. `tests/cycle.rs:7515` supplies a full window from a run begun while the lead was open. |
| v3 | Closed. `tests/cycle.rs:7555` proves a clean retry cannot hide a stopped judge's product edit. `src/sdlc.rs:4486-4491` keeps both acknowledged answers. The builder test at `src/runs.rs:1752-1759` keeps authorship and excludes the attempt. |
| v4 | Closed. `git merge-base --is-ancestor origin/main HEAD` exited 0. `git show --remerge-diff 110243d` shows both imports in runner and watchdog, both API entries, the question helpers and route comment, and both test groups with the T-24 constant renamed to `LEAD_SEAT`. |

## Five review axes

- **Correctness passes with r4 and r5.** The watchdog recognizes stops before
  counting stalls. Requeue checks the run ID and records a distinct history
  note for orphan recovery. Dispatch checks for an old session and respects
  barred judges and builds that would leave no judge. Both routing paths
  discount limit stops while proof retains the run history. A suppressed lead
  nudge returns before T-20 records notification (`src/supervise.rs:1459-1470`).
- **Scope passes.** The merge preserves T-20. Only T-24 artifacts changed
  after `110243d`. No dependency, policy, bundled skill or spec change.
- **Security passes.** The readers inspect structured records and keep session
  references, times and kinds. Quotes and tool results cannot set a stop.
  The resume action uses the existing page-key and CLI agent checks.
- **Tests pass with gaps for the two timing cases.** Tests assert actual
  session lifetime, queue outcomes, attempt counts, scope and resume refusals.
  No earlier assertions were weakened. The [post-merge browser and hub
  evidence](evidence/verify-live.txt) covers the locked and unlocked page,
  restart and replacement after reset.
- **Simplicity passes.** Format parsing stays in `limits.rs`. Dispatch and
  the dashboard share the harness decision. The separate notification read
  and write can be combined as described in r4.

## Checks and remaining uncertainty

- Review ran `cargo test` with tmux available. All 398 tests passed (177 library,
  12 CLI, 191 cycle, 18 machine), with zero failures or ignored tests.
- Verify judged `c6a355d`. `git diff --exit-code 110243d HEAD -- . ':!docs/sdlc/t-24'`
  exited 0 on the review claim. [Verify's suite](evidence/verify-suite.txt)
  covers this code.
- `python3 docs/sdlc/t-24/evidence/inventory.py` found no missing names
  among 350 and 361 distinct zero-argument functions on the two parents.
- `sh docs/sdlc/t-24/evidence/lookup.sh` passed. **135 completed Codex runs,
  135 distinct sessions, 30 stops, 22 known resets**, up from 134 runs in
  Verify. It read real session files and wrote IDs only to copied records.
- `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`
  exited 0. `git diff --check` passed for source, tests and DESIGN. The
  ticket quotation and two earlier evidence lines retain trailing spaces.

No live provider limit was induced. Window-only Codex stops rely on stand-ins.
A changed session format or a hidden file can still leave a stop undetected.
