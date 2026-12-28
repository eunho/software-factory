# Verify T-20

**Fail.** 23 of 24 criteria passed. All 306 Rust tests passed. Reopen r2 (major) for AC8. Return to Build.

Candidate `15695f6bdcb8f0bf088ce5d368875d567af17f9b`, run `q-0230-r1`.

| Criterion | Verdict | Evidence |
| --- | --- | --- |
| AC1 | Pass | [Browser](evidence/r3-new.log). The real hub rendered the attempt cap, both findings and severities, the note, the recommendation, and both buttons on both routes. The browser recorded the person's answer, closed the question, and queued build. |
| AC2 | Pass | [Rust](evidence/r3-gate.log). The `card_` route cases asserted the reason for each route family, including failed starts, stalled work, circular blocking, takebacks, and a phase name the router could not recognize. |
| AC3 | Pass | [Rust](evidence/r3-gate.log). The scope, early branch change, history, result, judgment, checks, and closure cases asserted separate findings alongside the fixed reason. |
| AC4 | Pass | [Rust](evidence/r3-gate.log). Real queue commands exercised filed and handed-over text, file changes and removal, and an 8,000-character cut of multibyte text. |
| AC5 | Pass | [Rust](evidence/r3-gate.log). Old, unrecognized, torn, and missing question records get the general reason. The legacy item remained answerable. |
| AC6 | Pass | [Rust](evidence/r3-gate.log) and [browser](evidence/r3-new.log). The card kept open findings and severity order, omitting fixed findings. |
| AC7 | Pass | [Rust](evidence/r3-gate.log) and [browser](evidence/r3-new.log). The real command left the question open, accepted argument and file inputs, replaced both values, and removed the previous recommendation on a note-only update. |
| AC8 | Fail | [Independent replacement and answer probe](evidence/r3-route.log). The lead could still write on a superseded question. [Rust](evidence/r3-gate.log) covers invalid inputs and changed question text. |
| AC9 | Pass | [Browser](evidence/r3-new.log). Assertions covered attribution, line breaks, the exact posted answer, and editing without posting, including a note on several questions. |
| AC10 | Pass | [Browser](evidence/r3-new.log). Both authors' recommendations appeared and the buttons used the lead's once. |
| AC11 | Pass | [Rust](evidence/r3-gate.log). A subsequent question with the same basis got a different ID and no note. |
| AC12 | Pass | [Rust](evidence/r3-gate.log) and [independent CLI probe](evidence/r3-api.log). Neither factory nor seat questions inherited the step's advice. An older card lost the step's advice when the tracking status changed before routing. |
| AC13 | Pass | [Browser](evidence/r3-new.log) and [independent CLI probe](evidence/r3-api.log). The unattached question showed its reason, lead note and advice, and queue show command without answer buttons. |
| AC14 | Pass | [Rust](evidence/r3-gate.log) used a private tmux session and aged timestamps. [Browser](evidence/r3-new.log) confirmed the message and answer controls. |
| AC15 | Pass | [Browser](evidence/r3-new.log). Missing advice appeared per question, including while the lead was looking, and cleared when the lead supplied overall advice. |
| AC16 | Pass | [Browser](evidence/r3-new.log). Arriving note preserved draft value, selection, field scroll and height. |
| AC17 | Pass | [Browser](evidence/r3-new.log). Both routes showed all cards with the same content, including while locked. |
| AC18 | Pass | [CLI probe](evidence/r3-api.log), [alternate base](evidence/r3-checks.log) and [Rust](evidence/r3-gate.log). Both endpoints stayed local, returned matching cards and passed the HTTP parity and token checks. See v1 and r3 below. |
| AC19 | Pass | [Browser](evidence/r3-new.log). Literal-markup assertions checked the rendered text, absence of generated markup elements, and unchanged edit value on both routes. |
| AC20 | Pass | [Rust](evidence/r3-gate.log). The marker checks covered the queue, events, board, hub log and issue comment stand-in, with separate assertions on real private tmux nudge content and on one reference-only event per note. |
| AC21 | Pass | [Rust](evidence/r3-gate.log) checked the item ID in the brief and nudge. [Contract checks](evidence/r3-checks.log) checked the role and five skills. |
| AC22 | Pass | [Rust](evidence/r3-gate.log). The required phase, factory, stale note, filing, authority, looking, and marker scenarios ran. |
| AC23 | Pass | [Contract checks](evidence/r3-checks.log). Read the design changes against the requested list of topics. |
| AC24 | Pass | [Factory receipt and spec preview](evidence/r3-checks.log) and [local checks](evidence/r3-gate.log). |

## r2 reopened, major

[Reproduction](evidence/r3-route.sh) and [output](evidence/r3-route.log).
The original case with changed question text now has regression coverage.
A change in the reason alone still lets the wrong step act on an answer.

1. A disposable repository has a blocked Define step with no summary and an
   empty list of questions. The lead recommends retrying Define on q-0001.
2. Push a blocked Build status with the same empty fields and update the
   tracking ref. Disconnect the disposable origin. Before reconciliation,
   both APIs still offer the old advice. A second leave succeeds and both
   cards show its recommendation. The script checks equality on every read.
3. Restore origin without answering. Advance replaces q-0001 with q-0002
   asking about Build, confirming the router distinguishes the questions.
4. In a separate run, send the displayed recommendation via the page action
   while offline. The answer is recorded. Restoring origin and advancing
   queues Build with that answer instead of asking about Build.

At `src/sdlc.rs:1018-1041,2110-2122`, replacement depends on label, reason,
questions and summary. The advice digest includes only the last two.
Consequently `src/questions.rs:569-579` misses the changed phase both when
writing at line 461 and when showing advice at line 626. The page uses that
recommendation even for an empty question list.

Build should compare the full applicable router basis for step questions on
read and leave, including when refreshing fails. Add a regression for a
changed phase with empty fields. Check both APIs, refusal without a new
event or record change, and unchanged advice when only findings change.
Preserve the existing offline answer policy.

## Other findings and scope

- r1 stays closed. [Recorder](evidence/r3-isolate.sh) caught its positive
  control and recorded zero client or login probe calls during the
  [Rust hub test](evidence/r3-cycle.log), [10 new checks](evidence/r3-new.log)
  and [48 inherited checks](evidence/r3-kept.log). An initial wrapper
  intercepted the outer shell that starts every machine check. The final
  run allowed that shell to execute so the quiet fixture actually ran.
- v1 stays closed for ordinary clones. The [API repeat](evidence/r3-api.log)
  covers pinned and legacy tickets. The first probes (local paths shortened in the log) timed out creating
  a fixture question during concurrent tests. The alternate-base probe
  also ran again. No live factory questions or external issues were used.
- r3 and r4 remain open minor limits under answer 1. AC18 covers ordinary
  clones. A partial clone can fetch missing objects. File arguments can
  wait on a pipe or read an oversized file in full. Both are documented
  in the design. No claim of fixes for these configurations.

Commands start each log. Tests used temporary state, private tmux sessions,
headless Chrome and loopback hubs. The wrong-step submission used the CLI
page action, without a browser click.
