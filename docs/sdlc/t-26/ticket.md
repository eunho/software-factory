# T-26

## Ticket (quoted data)

> Investigate intermittent ticket cancellation in tests/cycle.rs a_person_runs_a_p
>
> Investigate intermittent ticket cancellation in tests/cycle.rs a_person_runs_a_project_from_the_page. During T-20 Ship at a30963a the full suite and one exact rerun returned HTTP 400 at line 4077 instead of 200 because tmux kill-session reported no server running. Two subsequent exact runs passed, as did a base probe at f47765e. Check for a race between cancellation and session exit, distinguish fixture timing from real cancellation failure, and keep the cancellation assertions.

## Brief

Triage: ready for an agent.
- Category: bug
- What is asked: find why cancelling a ticket from the page sometimes answers HTTP 400 in `a_person_runs_a_project_from_the_page`, say whether the fault is the test's or the product's, and fix it without weakening the cancellation assertions.
- Verified on base `f42352a` (tmux 3.8a, macOS):
  - It is a race in the product, not fixture timing. Cancel first ends the run on record and then stops its session. The hub's dispatcher stops the session of every ended run on each tick. Both can see the session, and the one whose `tmux kill-session` comes second gets an error for a session that is already gone.
  - Without any help, 1 of 8 consecutive runs of the exact test failed with the status assertion of `Hub::done`. Its message was not kept.
  - Forced: a `tmux` stand-in on `PATH` that holds back only the first `kill-session` of `run-q-0001-r1` for 2.5 seconds and passes everything else on. 2 of 2 runs failed with `ticket: {"error":"tmux kill-session failed: no server running on <private socket>"}`, `left: 400`, `right: 200`. The stand-in logged two callers with the same parent process, the hub: the second ended with 0, the held one with 1. Two runs without the stand-in, at the same time, passed.
  - With every `kill-session` of that run held back 1.5 seconds, cancel came first and the test passed (2 of 2), while the dispatcher got the same error. So the dispatcher can report a false error too.
  - "No server running" appears because the run's session was the last one on the test's private server. With another session left, tmux says `can't find session` and also ends with 1, so a person's normal setup has the same fault with another text.
  - By reading: stopping the session is the last step of cancel. When it fails, the ticket is already `wontfix` and its items are closed, so the page reports a failure for a cancellation that took place, and a second try is refused.
  - No other ticket, issue, or open pull request covers this. GitHub issue 31 (a tmux server for the factory alone) touches the same area but not this race.
- Where it lives: the function in the supervisor that stops a tmux session and everything it started. Its callers are cancel, the dispatcher, the watchdog's take-back, and `factory down`. The watchdog already looks again whether the session is gone, but still passes the error on. Cancel and `down` stop at the error.
- Blocked by: none. T-22 is in progress and may touch the same test file: expect a merge, not a dependency.
- Not checked:
  - A session that exits by itself between the look and the kill. By reading it takes the same path; it was not run.
  - `factory down` racing the dispatcher, and Linux.
  - The two failures during T-20 themselves: only the ticket's account of them was at hand. The error text matches.
- Assumptions:
  - A session that is gone when the kill fails counts as stopped, whoever stopped it. A kill that fails while the session is still there stays an error, and so does a tmux that cannot be asked.
  - The promise that the session's processes are gone before the call returns stays, also for the caller that came second.
  - The assertions on cancel stay as they are, with no retry in the test. A test that forces the order, as above, is added, since the plain test passes most of the time.
