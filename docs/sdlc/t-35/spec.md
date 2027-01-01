# T-35: Notice when an agent's session ends with an error, and show the reason

## Problem

An agent's session can end its turn with an error that is no usage limit. It
then stays open and silent. The factory takes the run back after
`stale_minutes`, counts a try, and shows no reason.

On 2026-12-31 this happened to three review runs of T-22. Codex ended each with
`cyber_policy`, and each cost about 29 minutes.

## Outcome

The factory reads the error from what the program records, ends the run within a
minute, and shows what kind of error it was. Then it does what fits the kind:
wait and try again, use the other harness, or ask a person. An error that the
ticket did not cause uses no try.

## Terms

- **Error end**: a run's session ended its turn with an error that T-24 does not
  handle as a limit stop. The run's outcome is `session-error`.
- **Kind**: refused by the provider's safety check, signed out, model not
  available, service overloaded or not reachable, or another error.
- **Code**: the program's own word for the error, such as `cyber_policy`.
- **Out**: a harness that is not started again for the same work (AC9).
- **May take over**: the seat has another harness, and it is not barred, paused,
  or out. For a build, every judge must also have a harness besides that one
  (T-24's rule).
- **Main**, **fallback**, **taken back**, **the same work**, **builder**,
  **barred**: as in T-18. **Limit stop**, **pause**: as in T-24. An error end does
  not end the same work.

## Sources

The files are those of T-24: the run's own session file, and only the fields named
here, at the top level of a record. Text on the screen or in a message is never
used. Checked with Claude Code 2.1.358 and Codex 0.179.0. Neither format is a
promised interface.

"Proof" says where a shape comes from:

- **real**: in a session file on the computer this was checked on.
- **run**: written by the installed program in an offline run against a local
  stand-in service. The record is real, the service's answer was invented.
- **text**: only in the program's source (Codex), its own descriptions, or its
  documentation (Claude Code). No record was seen.

### Codex

An error end is an `event_msg` of type `task_complete`, `turn_complete`, or
`turn_aborted` with an `error` object. The code is `error.codex_error_info`: a
word, an object with one key that may hold `http_status_code`, or null. For an
object the key is the code.

| Kind | Code | Proof |
| --- | --- | --- |
| Refused | `cyber_policy` | real |
| Refused | `bio_policy`, `misalignment_policy_violation` | run |
| Signed out | `unauthorized`; any object with status 401 | run |
| Model not available | `model_not_found` | run |
| Overloaded or not reachable | `server_overloaded`, `internal_server_error`, `rate_limit_exceeded`, `policy_capacity_unavailable`; an object with status 429 or 503 | run |
| Overloaded or not reachable | `flex_unavailable`; an object with no status, 408, or another 5xx | text |
| Another error | `other`, `invalid_prompt`, `context_window_exceeded`; an object with status 403 | run |
| Another error | every other code, and no code | text |

**Goes on by itself**: a later `task_started`. An `item_completed` after the error
is only a command that was still running (real, three times).

**Cannot connect at all**: Codex tries again without end and records nothing (run;
`core/src/responses_retry.rs` at `rust-v0.179.0`). So there is no error end.

### Claude Code

An error end is an `assistant` record with `isApiErrorMessage: true` that is not a
subagent's (`isSidechain`). The code is `apiError`, else `refusal` for a refusal,
else `error`. `apiErrorStatus` is the HTTP status. The first row that fits counts.

| Kind | Fields | Proof |
| --- | --- | --- |
| Refused | `message.stop_reason: "refusal"` | run |
| Refused | `apiError: "safety_monitor_blocked"` | text |
| Another error | `apiError: "request_forbidden"` (signing in does not help) | run |
| Another error | `apiError: "network_edge_blocked"` (the same) | text |
| Signed out | `error: "authentication_failed"`, `apiError: "no_credential"` | real |
| Signed out | `error: "authentication_failed"` with status 401 | run |
| Signed out | `error: "authentication_failed"` with any other `apiError`; `error: "cloud_credential_error"` | text |
| Model not available | `error: "model_not_found"` | run |
| Model not available | `apiError: "model_not_allowed"` or `"model_requires_usage_credits"` | text |
| Overloaded or not reachable | `error: "server_error"` (status 500, 503, and 529; `apiError: "connection_failed"`); `error: "rate_limit"` without `apiError` | run |
| Overloaded or not reachable | `error: "overloaded"`; `apiError` `request_timeout`, `stream_idle_timeout`, `no_response`, or `computer_slept` | text |
| Another error, of the account | `error: "billing_error"` | run |
| Another error, of the account | `error: "oauth_org_not_allowed"` or `"account_on_hold"` | text |
| Another error | everything else; seen: `unknown`, `invalid_request`, `unexpected_response` | run |

**Goes on by itself**: a later `user`, `assistant`, or `api-request` record of the
main session. Seen after a limit stop (real), and when a background command ended
15 seconds after an error (run).

**No error end**: the program's own retries, which are `system` records with
`subtype: "api_error"`, and a refused answer that it tries again itself, which has
no `isApiErrorMessage` (both run).

The [hooks reference](https://code.claude.com/docs/en/hooks) lists the same values
of `error` for its `StopFailure` event.

### Requesting access

Each address is one the program itself names for a refusal. Both pages were read
for this spec, say who can apply, and link the form.

- Codex: [OpenAI's page on its safety checks](https://help.openai.com/en/articles/20001326)
- Claude Code: [Anthropic's Cyber Verification Program](https://support.claude.com/en/articles/14604842-real-time-cyber-safeguards-on-claude)

## What happens after each kind

| Kind | Uses a try | Next run | A person is asked |
| --- | --- | --- | --- |
| Overloaded or not reachable | no | same harness, after the wait | at the upper limit |
| Signed out, model not available, an error of the account | no | the other harness at once, if it may take over | at once, if it may not |
| Refused | no | once more, unchanged: the other harness at once if it may take over, else the same one after the wait | after the second refusal |
| Another error | yes | as after a run that was taken back; the same harness after the wait | when the tries are used up |

## Acceptance criteria

Noticing:

- AC1 (repro): a run on either harness makes an error end. Within a minute, at the
  default poll time, the run has ended as `session-error` with its kind and code
  on record, its session is gone, and its item waits or a person is asked. Today
  it is silent until `stale_minutes`, ends as `stalled`, counts as a try, and
  shows no reason.
- AC2: each row of the two tables gives the kind named there. A code that they do
  not name is another error.
- AC3: a program that goes on by itself is left alone. An error counts once its
  record is 20 seconds old and the session has not gone on, as Sources says. What
  Sources lists as no error end is none. A run that completed its item is done as
  usual.
- AC4: a session without such a record is treated as today. So is one with a
  record in another form, or with an exact copy of such a record in a prompt, an
  agent's text, a file, or a tool's output. Limit stops are handled as in T-24. A
  usage limit that T-24 leaves alone (of one model, or of a kind it does not know)
  is another error, and still pauses nothing.

Showing:

- AC5: the run list on the ticket's page shows an error end as such, with the kind,
  the code, and whether it used a try. While work waits after an error, Home and
  the ticket's page say so, with the kind and the time of the next run.
- AC6: when a person is asked because of error ends, the reason names the step,
  each harness with its kinds and codes, how often, and what helps: sign in, check
  the account, check the model in the settings, or the provider's page.
- AC7: only fixed words, names of steps, seats, and harnesses, counts, times, the
  code, and the HTTP status are stored or shown. A code is at most 64 letters,
  digits, and underscores, and is left out otherwise. The program's message is
  never in a run record, a queue item, an event, a log, a notify line, or a
  packet, nor on the page.

What happens next:

- AC8: after **overloaded or not reachable**, the next run is on the same harness,
  after the wait, and no try is used.
- AC9: after **signed out**, **model not available**, or an error of the account,
  that harness is out for the same work. The other one starts in the next round if
  it may take over, else a person is asked. So no harness starts the same work
  twice after such an error, and two harnesses do not hand it back and forth.
- AC10: after **refused**, there is exactly one more run, on the harness the table
  names. After the second refusal in the same work, on either harness, a person is
  asked, and the reason has the page of each provider that refused. The second run
  gets the same task. Nothing the factory writes for it names the refusal or
  suggests other words.
- AC11: **another error** uses a try, as a run that was taken back. T-18's rules
  choose the harness, except one that is out.
- AC12: the wait is 1 minute after the first error end of the same work, twice as
  long after each further one, and at most 30 minutes. It counts from the end of
  the latest run and holds only for that work, on a harness whose latest run of it
  was an error end. After the 12th error end of the same work, of whatever kinds, a
  person is asked. That is about three and a half hours of waiting.
- AC13: no error makes a judge start on the builder's harness. A judge without
  another harness is handled like any seat that has none.
- AC14: error ends count as in "How an error end counts". A step with more of them
  than `max_attempts` that used no try, each of which had pushed `running`, still
  goes on.
- AC15: an answer, or a run that ended in any other way, starts all these counts
  anew. A crash or restart of the hub in between gives the same result and no
  second count. Work without a ticket follows the same rules with its own runs.
- AC16: tests with stand-ins that write records of these shapes cover AC1 to AC4
  and AC6 to AC15 for both harnesses. The page (AC5, AC6) is shown in a browser
  during verify. `docs/DESIGN.md` has the kinds, the two tables of rules, the known
  limits below, and every place that lists outcomes or what a reason may hold.
  `cargo test --locked` and the repository lint command pass.

### How an error end counts

| Where | No try used | Another error |
| --- | --- | --- |
| Tries of the step: the factory's count, the page, and the used-up tries that make a merge need a person | not counted | counted |
| `attempts` that agents write | taken off, and the next packet names the number to write | stays |
| `retry_model` and `retry_effort` | no retry | a retry |
| Six failed starts in a row | ends the row, like a limit stop | the same |
| Who built, what a step changed, which answers were seen | counted, like a run that was taken back | the same |
| A pause without a known time, which grows until a run ended in another way | changes nothing | the same |

## Must stay the same

- S1: a silent run without an error end is taken back after `stale_minutes` and
  counted.
- S2: T-24's limit stops and pauses, and T-18's choice of harness, when there is no
  error end.
- S3: an `on-demand` seat, such as the lead, and a seat that keeps one session.
- S4: launch policy, isolation wrapper, checkout, and prompt handling. No run waits
  on a prompt.
- S5: nothing is asked of an agent, and no request goes to a provider to learn
  about an error.
- S6: existing settings, team specs, instance records, and run records load.
- S7: bundled skills do not change.

## Non-goals

- Errors that are only on the screen (ticket).
- Rewording a task, or telling an agent how to avoid a refusal (ticket).
- Holding back other work on a harness that is signed out.
- On-demand seats and seats that keep one session. A person may be using that
  session and sees the error there; its item is taken back as today.

## Findings on the base

Checked on base `5fc9d07`, by reading the code, this factory's run records, and
the session files on one computer, and by running both programs offline. No
request was sent to a provider.

- Of 228 Codex files, 3 turns ended with an error other than a usage limit, all
  `cyber_policy`. Of 264 Claude Code files, one did: `no_credential`.
- The refused runs were q-0344-r1, q-0348-r1, and q-0358-r1. The run after the
  first was refused too; the run after the third finished. So one more run is worth
  it, and with these rules a person would have been asked at 14:38 UTC instead of
  after 15:06. Claude Code had built the code, so no fallback was allowed.
- The session reader takes only a word as a Codex code. Five codes are objects.
- Codex records a lost stream, a timeout, and an unknown error of the service all
  as `other`. The record does not show whether trying again helps.
- Both programs try passing errors again themselves before they record the end.
- A reason may hold only fixed words, names of steps and seats, and counts today.

## Decisions and assumptions

| Decision | Why | Authority |
| --- | --- | --- |
| One ticket, not split | Noticing without the right next step would start the same error again at once | factory default |
| "Service overloaded or not reachable" is a kind of its own | It is handled differently, so the page should say why work waits | ticket names the case |
| 20 seconds before an error counts | Lets a program go on, and still fits a minute with a 15-second poll | findings |
| A refusal uses no try | It has its own, tighter limit, and lost tries were the complaint | ticket |
| The second run after a refusal is unchanged and may use the fallback | Each provider decides for itself; the task stays the same | brief |
| Another error uses a try | Nothing in the record shows that the ticket did not cause it | brief |
| An error of the account is handled like signed out | It does not go away by itself either | ticket |
| A person is asked when the other harness is only paused | Signing in is something only a person can do, and it may be quick | ticket |
| No hold on other work while a harness is signed out | The model differs by role, a wrong hold would stop every project, and each step finds out in one short run | factory default |
| 1 minute, doubled up to 30, and 12 error ends | The programs have tried for a while already; most outages are over in a few hours | factory default |
| Addresses are fixed in the factory, not read from a session | Nothing of a message is copied | ticket |
| On-demand seats are left out | The ticket speaks of runs, and a person may be using that session | brief asks |
| Risk is medium | It changes when every run ends and starts again, but no access, data, or merge rule | factory default |

## Open questions

None.

## Follow-ups

Known limits to record in `docs/DESIGN.md`:

- A Codex session that cannot connect at all records nothing. It is taken back when
  it is silent, and counted, as today.
- A lost stream or a timeout of Codex is another error, so it uses a try.
- A session that would have gone on later than 20 seconds after the error, for
  example when a background command ends, is ended. A new run takes over.
- T-24's limits for session files that are hidden, in an unknown folder, or changed
  by a new version hold here too.

Later work: hold a harness for all work while it is signed out and show that on
Home; cover on-demand seats.

## Note for plan and build

- T-34 also changes the ticket page and `docs/DESIGN.md`. Merge the base before
  touching either.
- Places that treat `usage-limit` or `launch-failed` specially are in `limits.rs`,
  `queue.rs`, `runs.rs`, `runner.rs`, `sdlc.rs`, `proof.rs`, `dashboard.rs`, and
  `web/app.js`. Go through each with the table "How an error end counts".
- Time of the next run, the counts, and "out" all follow from the run records. No
  new state file is needed.
- T-24's rule for when Claude Code worked on after a limit stop knows only a later
  `assistant` record. Leave it as it is.
- Verify can use the real programs offline: give Claude Code a local
  `ANTHROPIC_BASE_URL`, or Codex a provider with a local `base_url`, with a scratch
  home folder and invented credentials.
- Stand-in records use invented ids, times, and texts, never copies of real ones.
