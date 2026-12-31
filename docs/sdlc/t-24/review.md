# T-24 Review

Verdict: **fail**, back to build. One blocker (r1) and two new minor findings
(r2, r3). v1 to v3 stay open and minor.

Reviewed `f47765e...4d95911`; the base `f47765e` is `origin/main`. The code is
the same as at `78920ff`, which verify judged. Run q-0315-r1, on Claude Code.

## r1, blocker: a usage limit of Codex is never noticed

No real Codex session file is matched to its run. `src/limits.rs:299` ends the
search for the launch prompt at the first `response_item` that is not a message.
Codex 0.179.0 writes such a record before any message: `additional_tools`, with
the role `developer`. The search ends there without a prompt, and that result is
kept as final. The stop, its reset time, and the windows of earlier runs all
depend on this lookup.

| Check | As on the branch | With the search corrected |
| --- | --- | --- |
| Real session files in which the search reaches a user message | 0 of 194 | 194 of 194 |
| Past Codex runs of this factory whose file is found | 0 of 130 | 130 of 130 |
| Limit stops noticed in those runs | 0 | 29 |
| `limits_` tests, with that one record added to the stand-in | 13 of 17 pass | 17 of 17 pass |

So on Codex nothing has changed for the person who asked: the run is taken back
after `stale_minutes`, a try is used up, and the harness is not paused. AC1, AC2,
AC4, AC9, AC10, AC11, and AC15 hold only for Claude Code. This is normal use,
since the bundled team runs verify and review on Codex.

Build and verify could not see it. They used only stand-ins, and those
(`tests/cycle.rs:78`, `src/limits.rs:1379`) leave this record out.

To close it:

1. End the search only at a record of the agent's own, as `plan.md:67` and
   `docs/DESIGN.md:913` say. Pass over other `user`, `developer`, and `system`
   records, and take prompts only from messages.
2. Write the `additional_tools` record in both stand-ins, so that the tests fail
   without the fix.
3. In verify, repeat the lookup on this factory's own past Codex runs: read only,
   printing counts only.

Evidence, with the change that was tried in a scratch copy:
`evidence/r1-codex-heads.txt`. This run changed no product code.

## r2, minor: the delay does not grow while the lead's session stays open

`src/limits.rs:930` doubles the delay only for a session that started after the
last pause. For the lead that is the start of its session
(`src/limits.rs:1029`), which stays open from one pause to the next. Four stops
in a row without a reset time gave 5, 5, 5, and 5 minutes instead of 5, 10, 20,
and 40. When only the lead uses that harness, it is told to go on every 5
minutes until the limit is over. No work or try is lost. Counting from when the
lead was last told to go on would fix it. `evidence/r2-lead-delay.txt`

## r3, minor: after a change of harness, the lead follows the wrong pause

`src/runner.rs:121` asks whether the lead's harness is paused before
`src/supervise.rs:1357` takes over changed settings. Settings changed while its
session is open wait for its next start, so the old harness decides. Both cases
were reproduced:

- The old harness is paused and the new one is free: the lead is not started
  until the old pause is over.
- The new harness is paused and the old one is free: the lead is started on the
  paused one, against AC11.

It needs a change of settings during an open session, and a pause when that
session has closed. Only the lead's own items wait. Taking over the settings
before asking would fix it. `evidence/r3-switched-lead.txt`

## Findings of verify

v1, v2, and v3 are confirmed by reading the code. They stay open and minor.

## Axes

- **Correctness: fails** with r1. The Claude Code half holds on real files. Given
  its session id, the file of each of 148 past runs was found. All 4 runs that a
  limit had stalled were recognised with their reset time, and no other stalled
  or blocked run was. All 374 finished turns examined end with the record that
  AC3 relies on. `evidence/claude-real-runs.txt`. The order of steps after a
  crash, the locks, the check of the run id, the merging of pauses, the 32-day
  bound, and the judge rule were read and agree with the plan.
- **Scope: passes.** No change to skills, specs, dependencies, gates, or limits.
- **Security: passes.** Only structured fields of session files are used, and no
  text from them reaches an event, the queue, or the record of pauses. Ending a
  pause has the guards of every page action (`src/actions.rs:172` and `:196`).
- **Tests: fail** with r1, since the stand-ins differ from the program where it
  matters. Otherwise they assert on the queue, run records, sessions, and pauses,
  and no existing check was weakened.
- **Simplicity: passes.** One pure function decides on a pause. An empty `///`
  line is left over at `src/sdlc.rs:932`; remove it along the way.

## Commands on the head

| Command | Result |
| --- | --- |
| `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings` | exit 0 |
| `cargo test --locked` | exit 0; 174 + 12 + 144 + 18 = 348 passed, 0 failed, 0 ignored |

## Independence

Most of this code was judged by the model that wrote it. Build run q-0307-r1, on
Claude Code (`claude-opus-5-6`), wrote all seven slices, `4f4ca78` to `a1d2913`.
Run q-0312-r1, on Codex, took over and wrote only `14fa718` (48 lines added, 21
removed), but as the latest build run it counts as the author. Verify and this
review therefore ran on `claude-opus-5-6`. `docs/DESIGN.md` names this as a known
limit, so the rule was kept. If the next build runs on Claude Code, its judges
will be on Codex, which settles it.

## Residual risk

- All 29 real Codex stops also carry used-up credits. A stop by a full window
  alone has not been seen in a real file.
- 8 of the 29 have no reset time on record, so they get the growing delay.
- Only Codex 0.179.0 was available. A later version that changes its records can
  bring r1 back without a sign, as the known limits in `docs/DESIGN.md` say.
- No request was made to a provider, so a live limit was not tried.
