# T-24

## Ticket (quoted data)

> Wait for usage limits to reset instead of using up tries
>
> From https://github.com/eunho/software-factory/issues/26
> 
> Claude Code and Codex each have usage limits that reset after some hours and after a week. An agent that reaches one goes silent. The factory takes the run for stuck after `stale_minutes`, starts it again on the same harness, and counts a try each time. After three, a person is asked, and nothing says that a limit was the reason. A weekly limit would do this to every ticket that needs that harness.
> 
> **Wanted**
> 
> - The factory notices that a run stopped because its harness reached a usage limit, and when that limit resets.
> - That harness is then paused for the whole computer until the reset. No run starts on it, and work goes on by itself afterwards.
> - A run stopped by a limit does not count as a try, and does not count as a failed start.
> - Meanwhile a role with a fallback on the other harness uses it, under the same rules as any fallback: a judge never runs on the harness that built the code. A role that may not switch waits.
> - The page says it plainly on Home and on the waiting tickets: which harness, since when, and until when.
> 
> **Done when**
> 
> - Both the limit of some hours and the weekly one are handled, for Claude Code and for Codex, each from what the program really shows or records. The define phase finds out what that is and names the source. Nothing is asked of an agent, and no request is sent to a provider only to learn the usage.
> - A session that would go on by itself after the reset and one the factory starts anew never both work on the same item. Work already pushed is kept.
> - When the reset time cannot be read, the factory tries again after a growing delay and says that the time is not known. It never waits without end.
> - A limit message that an agent merely quotes or prints, in a file or a test, does not pause a harness.
> - When both harnesses are paused, everything waits, and the page says so. No ticket goes to a person for this alone.
> - A person can end a pause on the page, for example after buying more usage.
> - The pause survives a restart of the hub and an update.
> - Tests with stand-ins cover both harnesses, both kinds of limit, an unknown reset time, the fallback, the judge rule, both paused, and quoted text. `docs/DESIGN.md` is updated.
> 
> **Not now:** slowing down before a limit is reached, choosing a harness by cost, and limits of single models.

## Brief

Triage: ready for an agent.
- Category: enhancement
- What is asked: when a harness reaches a usage limit (hours or week), the factory recognises it from what the program records, pauses that harness for the whole computer until the reset, and goes on by itself. Such a stop uses up no try. A role with a fallback uses it meanwhile, a judge never on the builder's harness; other roles wait. The page names the harness, since when, and until when, and a person can end the pause.
- Verified on base `979e773` with Claude Code 2.1.358 and Codex 0.179.0, by reading the code, this factory's run records and events, and the programs' own session records on this computer (no request was sent to a provider):
  - The claim is true for both harnesses. On 2026-12-28, 13 runs ended `stalled` after about 30 minutes each, and the session record of every one shows a limit stop: four on Claude Code (`q-0204-r1`, `q-0204-r2`, `q-0207-r1`, `q-0209-r1`) and nine on Codex (`q-0234-r1` to `q-0238-r2`). Six times a ticket went to a person as `stalled` (T-18 and T-19 twice, T-20 and T-22 once). No event names a limit.
  - The factory has no notion of a limit: the search for usage or rate limits, quotas, and resets in the source and `docs/DESIGN.md` finds nothing. A pause exists only per project, set by a person. Every run except a failed start counts as a try.
  - Claude Code writes a structured record to its session file: an assistant entry with `isApiErrorMessage: true`, `error: "rate_limit"`, `apiError: "usage_limit_reached"`, and `quotaLimits` with `rateLimitType` (`five_hour` and `seven_day` both seen) and `resetsAt` (Unix time). Text an agent quotes does not have this form.
  - Claude Code goes on by itself. After the stop it notes "set to continue automatically", and after the reset it gives itself a message to continue. `q-0209-r2` stopped at 02:23Z, went on at 02:51Z, and finished as `done`. The program's texts say it does not do so when the reset is more than 24 hours away or after repeated limit hits. A setting named `autoContinueAtUsageLimit` appears in the program.
  - Codex ends the turn with `task_complete` and `error.codex_error_info: "usage_limit_exceeded"` in its session file. Going on by itself was not seen in any of the nine runs.
  - The Codex stop has no reset time of its own. The message spoke of credits, and the last `token_count` had empty windows. The reset time was only in earlier `token_count` entries (`rate_limits.primary` for 300 minutes, `secondary` for 10080, each with `used_percent` and `resets_at`), for eight of the nine runs only in the session of an earlier run.
  - A Codex window at 100 percent is not a stop: `q-0229-r1` worked on for ten minutes after it and finished.
  - No other local ticket, GitHub issue, or pull request covers or rejects this. T-18 names "noticing sooner that a harness has no credit" and "remembering across work that a harness is down" as non-goals, so the two do not overlap.
- Where it lives: the dispatcher's launch decision and failed-start count, the watchdog's take-back, attempt counting and run records, how a session is started (to tie it to its session file), a new record for the whole computer, the hub's actions, Home and the ticket page of the dashboard, and `docs/DESIGN.md`.
- Blocked by: T-18 (in verify), which adds the fallback, the judge rule for each run, and the harness on each run record. Define can start now against its branch; plan and build need it merged. T-20 and T-22 are also open and may touch the same page and document: expect merges, not dependencies.
- Not checked:
  - A weekly stop on Codex, and a Codex stop on an account without credits in play: no example was found here. The program holds other texts ("You've hit your usage limit", "Try again at").
  - What a session shows when it starts while the limit is already reached, beyond the runs above; all four Claude Code runs and eight of the Codex runs did start that way.
  - Linux, a changed `CODEX_HOME` or Claude Code configuration folder, and an isolation wrapper that hides the session files.
- For define to settle:
  - Which session file belongs to which run. Claude Code accepts `--session-id`; the Codex file contains the prompt, which names the run.
  - Who works on after a reset: the waiting session or a new run. It must be one of them, also when Claude Code goes on by itself. Today a take-back stops the old session before another run of the ticket starts, which can serve as the guard.
  - Whether running out of credits, or a spend limit, counts as a usage limit. For Codex the stop above was recorded that way although a window of some hours was full. Claude Code's same field also has a spend-limit kind.
  - How a reset time from an earlier session may be used, and when it is too old to trust.
  - The delay when the time is not known: its start, its growth, and its upper bound.
  - What happens to a session that is still working when its harness is paused, and to the lead, which is not a per-run seat and has no fallback.
  - What a person ending a pause does when the limit is still there: the next stop must pause again without using up a try.
- Assumptions:
  - "The whole computer" means every project of this factory home. Other machines keep their own pauses.
  - The source is the session record, not the screen text, since the ticket rules out quoted messages.
  - Program formats change between versions. An unknown form falls back to today's behaviour and never pauses a harness by guess.
  - The work is large. Define may split it, for example into noticing and pausing, then fallback and page.
