# T-24 Verify

Verdict: **pass**, with three minor findings. Judged the code at 78920ff (base
f47765e is `origin/main`). Run q-0314-r1, on Claude Code; build ran on Codex.

All proofs used stand-ins for both programs, with a private home and tmux
server. No provider request was made and no real session file was read.
"Suite" is `evidence/suite.txt`; other names are files in `evidence/`.

| Criterion | Verdict | Evidence |
| --- | --- | --- |
| AC1 | pass | Hub at the default poll time: both stops handled within 13 s, sessions gone, items queued. `live-hub.txt` |
| AC2 | pass | Both kinds on both harnesses. `records.txt`; Claude 5-hour and Codex weekly also live |
| AC3 | pass | Wrap-up, release, plain turn end: `records.txt`. Item completed during wrap-up: suite `limits_wrap_up…` |
| AC4 | pass, see v2 | Full windows, both full, empty after full: `records.txt`. Earlier run's file: suite `limits_codex_time…` |
| AC5 | pass, see v1 | 5, 10, 20, 40, 80, 120, 120 minutes, two runs together count once, back to 5 after `done`; 33 days is not known. `delay-and-fallback.txt`, `records.txt` |
| AC6 | pass | Quoted by agent and in tool results, worked on after. `records.txt`; other session, subagent: suite `limits_that_are_only_quoted…` |
| AC7 | pass | One-model limits, unknown kind, short-term, overloaded. `records.txt` |
| AC8 | pass | Nothing started live while paused; second project and session at work: suite `limits_of_…` |
| AC9 | pass | New runs 2 s and 5 s after the resets, old sessions closed, pushed work taken over. `live-hub.txt`; late stop: suite `limits_noticed_after…` |
| AC10 | pass | Suite `limits_tries_…`: three stops with a cap of two. Packet text in `live-hub.txt` |
| AC11 | pass | Suite `limits_lead_…` on real tmux; `session-id.txt` for the real program's argument order |
| AC12 to AC15 | pass | Ticket through build and verify. `delay-and-fallback.txt`; suite `limits_fallback_…` |
| AC16, AC17 | pass | Headless Chrome: both paused, unknown time, waiting ticket, run list. `page.txt` and the five images |
| AC18 | pass | Pause ended by the button; new run 1 s later; new stop paused again. No key: 403. `page.txt`; agent refused, old stop ignored: suite `limits_page…` |
| AC19 | pass | `factory daemon stop` and `start` during a pause left the record unchanged. `live-hub.txt`; damaged record: suite `limits_go_on_after…` |
| AC20 | pass, see v3 | Lint exit 0; 348 passed, 0 failed, 0 ignored. DESIGN updated |
| S1, S6 | pass | Suite `limits_that_cannot_be_read…` and the existing tests |
| S2, S4, S5, S8 | pass | Existing suite; for S5 and S8 also the diff: no request, and the sweep skips a paused project as before |
| S3 | pass | Code pushed by a limit-stopped verify run is still caught. `s3-scope.txt`; builder: suite |
| S7 | pass | Marker text from the stand-in's records is in no event, run, queue, or pause record. `live-hub.txt` |
| S9 | pass | No change under `skills/` or `specs/`. Suite |

## Findings

- **v1, minor (AC5)**: the delay does not grow when the next run starts in the
  same second in which the pause ended. `started_at` has whole seconds and the
  pause's end has fractions, so `after_stop` takes the run for one stopped
  earlier: 5 minutes again, where 10 is due. More likely after a person ends a
  pause, since the dispatcher wakes at once. The wait still ends and no try is
  lost. `evidence/v1-same-second.txt`
- **v2, minor (AC4, for a Codex lead)**: `earlier_windows` leaves out runs that
  started after the stopped session did. A lead's session is long-lived, so a
  reset time that a run recorded before the lead's stop is ignored and the pause
  is "not known". The factory then retries on the growing delay. The default
  lead is on Claude Code. `evidence/v2-lead-window.txt`
- **v3, minor (AC20)**: S3 has a test for who built the code, and none for what
  a phase changed or which answers were seen after a limit stop. The first of
  these two was proved here by hand. `evidence/s3-scope.txt`

## Commands

- `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`
- `cargo test --locked`
- `factory daemon start|stop`, `factory serve --once --json`, and
  `factory queue …` against private homes; headless Chrome on the hub's page.

## Not proven

- Real stops of the two programs. The spec records which forms were seen; a
  Codex stop by a window alone was not.
- "An update" (AC19) was shown as a hub restart by a new process, not with
  `factory update`.
- Which answers a limit-stopped run saw (S3) was judged from the unchanged
  filters, which leave out `launch-failed` only.
- The first live driver timed out: it waited for a second run of an item that
  the router had replaced by a takeover item. The times come from the run records.
