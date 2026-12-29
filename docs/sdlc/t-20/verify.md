# Verify T-20

**Pass to Review.** 23 criteria passed and AC12 has a minor exception. All 316 Rust tests and 58 browser checks passed. No major or blocker remains open.

Candidate `317c6f57a8f0d60a8a3e31062fd4baeafe1d306f`, run `q-0265-r1`.
The factory gate passed on this head. This run checked all 24 criteria,
including the split replacement from Review and the hub response fix.

| Criterion | Verdict | Evidence |
| --- | --- | --- |
| AC1 | Pass | [Browser](evidence/q265-new.log). The real hub rendered the attempt cap, both findings and severities, the note, the recommendation, and both buttons on both routes. The browser recorded the person's answer, closed the question, and queued build. |
| AC2 | Pass | [Rust](evidence/q265-gate.log). The `card_` route cases asserted the reason for each route family, including failed starts, stalled work, circular blocking, takebacks, and a phase name the router could not recognize. |
| AC3 | Pass | [Rust](evidence/q265-gate.log). The scope, early branch change, history, result, judgment, checks, and closure cases asserted separate findings alongside the fixed reason. |
| AC4 | Pass | [Rust](evidence/q265-gate.log). Real queue commands exercised filed and handed-over text, file changes and removal, and an 8,000-character cut of multibyte text. |
| AC5 | Pass | [Rust](evidence/q265-gate.log). Old, unrecognized, torn, and missing question records get the general reason. The legacy item remained answerable. |
| AC6 | Pass | [Rust](evidence/q265-gate.log) and [browser](evidence/q265-new.log). The card kept open findings and severity order, omitting fixed findings. |
| AC7 | Pass | [Rust](evidence/q265-gate.log) and [browser](evidence/q265-new.log). The real command left the question open, accepted argument and file inputs, replaced both values, and removed the previous recommendation on a note-only update. |
| AC8 | Pass | [Split reproduction](evidence/q265-checks.log), [legacy variant](evidence/q265-more.log) and [Rust](evidence/q265-gate.log). Changed step or reason suppressed advice. The CLI refused the stale write, invalid text and unauthorized callers. |
| AC9 | Pass | [Browser](evidence/q265-new.log). Assertions covered attribution, line breaks, the exact posted answer, and editing without posting, including a note on several questions. |
| AC10 | Pass | [Browser](evidence/q265-new.log). Both authors' recommendations appeared and the buttons used the lead's once. |
| AC11 | Pass | [Rust](evidence/q265-gate.log). A subsequent question with the same basis got a different ID and no note. |
| AC12 | Minor exception v2 | [CLI and API](evidence/q265-ticket.log) and [submission](evidence/q265-send.log). [Rust](evidence/q265-gate.log) and [CLI](evidence/q265-checks.log) passed for changed question text, factory questions and seat filings. |
| AC13 | Pass | [Browser](evidence/q265-new.log) and [independent CLI probe](evidence/q265-checks.log). The unattached question showed its reason, lead note and advice, and queue show command without answer buttons. |
| AC14 | Pass | [Rust](evidence/q265-gate.log) used a private tmux session and aged timestamps. [Browser](evidence/q265-new.log) confirmed the message and answer controls. |
| AC15 | Pass | [Browser](evidence/q265-new.log). Missing advice appeared per question, including while the lead was looking, and cleared when the lead supplied overall advice. |
| AC16 | Pass | [Browser](evidence/q265-new.log). Arriving note preserved draft value, selection, field scroll and height. |
| AC17 | Pass | [Browser](evidence/q265-new.log). Both routes showed all cards with the same content, including while locked. |
| AC18 | Pass | [CLI probe](evidence/q265-checks.log), [alternate base](evidence/q265-final.log) and [Rust](evidence/q265-gate.log). Both endpoints stayed local, returned matching cards and passed the HTTP parity and token checks. See v1 and r3 below. |
| AC19 | Pass | [Browser](evidence/q265-new.log). Literal-markup assertions checked the rendered text, absence of generated markup elements, and unchanged edit value on both routes. |
| AC20 | Pass | [Rust](evidence/q265-gate.log). The marker checks covered the queue, events, board, hub log and issue comment stand-in, with separate assertions on real private tmux nudge content and on one reference-only event per note. |
| AC21 | Pass | [Rust](evidence/q265-gate.log) checked the item ID in the brief and nudge. [Contract checks](evidence/q265-checks.log) checked the role and five skills. |
| AC22 | Pass | [Rust](evidence/q265-gate.log). The required phase, factory, stale note, filing, authority, looking, and marker scenarios ran. |
| AC23 | Pass | [Contract checks](evidence/q265-checks.log). Read the design changes against the requested list of topics. |
| AC24 | Pass | [Factory receipt](evidence/q265-checks.log) and [local checks](evidence/q265-gate.log). |

## Findings

### v2 · Minor · Open · AC12 retains step advice when the ticket ID changes

[Probe](evidence/q265-ticket.sh) and [output](evidence/q265-ticket.log).
I pushed a blocked Define status on T-1, added lead advice, then changed
only the status ticket to T-2. Both card APIs hid the lead note and still
returned the step question with its recommendation on T-1. Advancing
replaced the old item with a wrong-ticket finding and no questions.

The [submission probe](evidence/q265-send.sh) used the answer payload from
`src/web/app.js:279`. [Online and offline results](evidence/q265-send.log)
show refusal online and an answer recorded on T-1 offline. This requires
a malformed status that repeats the same question, summary and reason.
Recording the answer also required a failed refresh. The probe showed
no loss of an existing answer or change of authority.

At `src/questions.rs:633-634,664-665` the step checks the question basis
alone. Only the lead note checks freshness. The basis omits the ticket
and answer count that `src/sdlc.rs:1038-1049` checks separately. Withhold
the step fields on a known mismatch too. Test both endpoints before
advance and retain the unchanged-status control.

### Earlier findings

- **r2 closed.** [Split replay](evidence/q265-checks.log) changed T-2 to
  T-3. Neither API offered the old note. The stale write produced zero
  new events. The send variant had no offer. Both runs replaced q-0002
  with q-0003 on reconnection. [Phase and legacy cases](evidence/q265-more.log)
  exercise the same refusal without a working origin.
- **v1 closed** for ordinary clones. The Git recorder saw no remote lookup
  on pinned or unpinned card reads.
- **r3 and r4 remain open minor limits** under Answer 1. A partial clone
  may fetch missing objects. File inputs may wait on a pipe or read an
  oversized file in full.
- **r1 closed.** The recorder caught its control and recorded zero client
  calls in the [hub fixture](evidence/q265-final.log) and Chrome runs
  ([new](evidence/q265-new.log), [inherited](evidence/q265-kept.log)).

## Execution notes

Logs include commands. Paths in traces are relative or redacted.
The [alternate-base setup](evidence/q265-checks.log) exceeded 15 seconds
and the [hub probe](evidence/q265-retry.log) could not connect within
10 seconds during concurrent tests. Both recurred in the
[second run](evidence/q265-more.log). Both passed with
[longer startup allowances](evidence/q265-startup.log) and then with
[original commands](evidence/q265-final.log) after the suite. All 1,500
refused requests returned 403, including late bodies. The original
unlock test passed too. This does not establish the cause of the old reset.

These checks used disposable repositories and factory homes, loopback
HTTP, private tmux and headless Chrome. The issue comment used a stand-in.
