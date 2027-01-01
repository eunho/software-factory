# T-35

## Ticket (quoted data)

> Notice at once when an agent's session ends with an error, and show the reason
>
> From https://github.com/eunho/software-factory/issues/36
> 
> An agent's session can end its turn with an error that is no usage limit. The session stays open and silent. The factory takes the run back after `stale_minutes`, uses up a try, and shows no reason. On T-22 this happened to two reviews: Codex ended each with `cyber_policy` ("flagged for possible cybersecurity risk"), and each cost about 30 minutes.
> 
> **Wanted:** the factory notices at once when a run's session has ended with an error, and shows the reason.
> 
> **Done when**
> 
> - The factory reads the end of a run's session from the same records T-24 uses for usage limits. An error that is no usage limit ends the run within a minute at the default poll time, with an outcome of its own.
> - The kind of the error is shown on the ticket's page, in the run list, and in the reason when a person is asked: refused by the provider's safety check, signed out, model not available, or another error with its code. Only fixed words and the code are used, never the program's message text.
> - A passing error, such as an overloaded or unreachable service, is tried again after a short wait that grows, on the same harness.
> - An error that will not go away by itself, such as signed out or no such model, does not start the same thing again and again. The fallback takes over if it may, otherwise a person is asked.
> - A refusal by the provider's safety check is tried again once at most. After that a person is asked, with a pointer to the provider's own way to request access. The factory never rewords a task to get around such a check.
> - A program that goes on by itself after an error is left alone, and a session without such a record is treated as today.
> - How each kind counts as a try is written down in `docs/DESIGN.md`. An error the ticket did not cause does not use up a try, and there is still an upper limit.
> - Tests cover each point for both harnesses, with records of the shape the real programs write.
> 
> **Not now:** errors on the screen only, which are not in the session's records.

## Brief

Triage: ready for an agent.
- Category: enhancement
- What is asked: when a run's session ends its turn with an error that is no usage limit, the factory ends the run within a minute with an outcome of its own, shows the kind of error in fixed words and a code, and then does what fits the kind: try again after a growing wait, switch to the fallback, or ask a person. An error the ticket did not cause uses up no try, within an upper limit.
- Verified on base `5fc9d07`, from the code, the run records, and the real session files (fields and codes only; no message text was copied):
  - The claim is true, and it happened three times on T-22, not twice. Each review's Codex session ended with `cyber_policy`, and the run was taken back as `stalled` about 30 minutes later:

    | Run | Error (UTC, 2026-12-31) | Taken back |
    | --- | --- | --- |
    | q-0344-r1 | 12:51:54 | 13:21:43 |
    | q-0348-r1 | 14:37:22 | 15:06:52 |
    | q-0358-r1 | 19:22:51 | 19:52:34 |

  - The session reader of T-24 already reads these files but keeps usage limits only. `docs/DESIGN.md`, "Usage limits", says an overloaded server and other errors are no stop and such a run is taken back when silent. Run outcomes have no value for it. `stalled` counts as a try; only `launch-failed` and `usage-limit` do not.
  - Real Codex shape: an `event_msg` with `payload.type: "task_complete"` and `payload.error.codex_error_info: "cyber_policy"`. In all three files an `item_completed` record of a command follows, 2 to 6 minutes later. That is a command left running, not the agent working on, so "a later record" alone must not count as going on.
  - Real Claude Code shape: one sample, an `assistant` record with `isApiErrorMessage: true`, `error: "authentication_failed"`, `apiError: "no_credential"`, no HTTP status (version 2.1.357). That session was used again later.
  - These are the only errors other than usage limits in the session files on this computer. Codes that appear in the installed programs (Codex 0.179.0, Claude Code 2.1.358), seen as text only and not as records: Codex `server_overloaded`, `internal_server_error`, `unauthorized`, `bad_request`, `context_window_exceeded`, `http_connection_failed`, `response_stream_disconnected`, `response_too_many_failed_attempts`; Claude Code `overloaded`, `server_error`, `oauth_org_not_allowed`, `billing_error`, `model_not_found`, `invalid_request`.
  - Not a duplicate: T-24 (usage limits) and T-18 (fallback) are done and leave this out. No other ticket, open issue, or merged pull request covers it, and no recorded decision rejects it.
- Where it lives: the session reader and pauses of T-24, the watchdog's sweep, giving an item back and run outcomes in the queue, the choice of harness and the count of tries (in the run records, the router, and the page's data), the reason given to a person, the ticket page and run list, and `docs/DESIGN.md`.
- Blocked by: none. T-24, T-18, and T-22 are merged. T-34 (in define) also changes the ticket page and `docs/DESIGN.md`; expect merges of the base.
- Not checked:
  - The record shape of every error without a sample above, and which of them the programs retry by themselves first. Some Codex codes may be recorded as an object instead of a string; the reader now takes strings only.
  - Whether Claude Code records a safety refusal as an error record or as a normal answer.
  - The address where each provider takes requests for access.
  - No test was run; this triage changes no code.
- For define:
  - Name which kinds have a real sample and which are built from the program's source or documentation only.
  - For a judge, the harness that built the code stays barred. On T-22 that leaves no fallback after a refusal, so a person is asked.
  - Say how the new outcome counts everywhere `usage-limit` and `launch-failed` are treated specially, the agent-written `attempts` included.
- Assumptions:
  - The second try after a safety refusal is an unchanged run of the same task. It may use the fallback where the rules allow it.
  - An unknown code is shown as "another error" with its code, and is tried again only within the upper limit. A code is shown only if it has the form of a code (a short word of letters, digits, and underscores).
  - Signed out and no such model hold for the harness or the seat's setting, not for the ticket. Define decides whether they hold back other work on that harness as a pause does.
  - Lengths of waits and the upper limit are define's to choose, like those of T-24.
  - On-demand seats such as the lead are read for usage limits today. The ticket speaks of runs; define says whether they are included.
