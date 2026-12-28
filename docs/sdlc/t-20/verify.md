# Verify T-20

**Pass.** All 24 criteria passed within the documented limits. All 308 Rust tests and 58 browser checks passed. Advance to Review.

Candidate `10f25e28d1029d9ee0ee9900dc60725fe55d61e8`, run `q-0244-r1`.
Answer 2 authorized a new verification attempt and the following review.

| Criterion | Verdict | Evidence |
| --- | --- | --- |
| AC1 | Pass | [Browser](evidence/q244-new.log). The real hub rendered the attempt cap, both findings and severities, the note, the recommendation, and both buttons on both routes. The browser recorded the person's answer, closed the question, and queued build. |
| AC2 | Pass | [Rust](evidence/q244-gate.log). The `card_` route cases asserted the reason for each route family, including failed starts, stalled work, circular blocking, takebacks, and a phase name the router could not recognize. |
| AC3 | Pass | [Rust](evidence/q244-gate.log). The scope, early branch change, history, result, judgment, checks, and closure cases asserted separate findings alongside the fixed reason. |
| AC4 | Pass | [Rust](evidence/q244-gate.log). Real queue commands exercised filed and handed-over text, file changes and removal, and an 8,000-character cut of multibyte text. |
| AC5 | Pass | [Rust](evidence/q244-gate.log). Old, unrecognized, torn, and missing question records get the general reason. The legacy item remained answerable. |
| AC6 | Pass | [Rust](evidence/q244-gate.log) and [browser](evidence/q244-new.log). The card kept open findings and severity order, omitting fixed findings. |
| AC7 | Pass | [Rust](evidence/q244-gate.log) and [browser](evidence/q244-new.log). The real command left the question open, accepted argument and file inputs, replaced both values, and removed the previous recommendation on a note-only update. |
| AC8 | Pass | [Offline reproduction](evidence/q244-checks.log), [legacy variant](evidence/q244-legacy.log) and [Rust](evidence/q244-gate.log). Changed step or reason suppressed advice. The CLI refused the stale write, invalid text and unauthorized callers. |
| AC9 | Pass | [Browser](evidence/q244-new.log). Assertions covered attribution, line breaks, the exact posted answer, and editing without posting, including a note on several questions. |
| AC10 | Pass | [Browser](evidence/q244-new.log). Both authors' recommendations appeared and the buttons used the lead's once. |
| AC11 | Pass | [Rust](evidence/q244-gate.log). A subsequent question with the same basis got a different ID and no note. |
| AC12 | Pass | [Rust](evidence/q244-gate.log) and [independent CLI probe](evidence/q244-checks.log). Neither factory nor seat questions inherited the step's advice. An older card lost the step's advice when the tracking status changed before routing. |
| AC13 | Pass | [Browser](evidence/q244-new.log) and [independent CLI probe](evidence/q244-checks.log). The unattached question showed its reason, lead note and advice, and queue show command without answer buttons. |
| AC14 | Pass | [Rust](evidence/q244-gate.log) used a private tmux session and aged timestamps. [Browser](evidence/q244-new.log) confirmed the message and answer controls. |
| AC15 | Pass | [Browser](evidence/q244-new.log). Missing advice appeared per question, including while the lead was looking, and cleared when the lead supplied overall advice. |
| AC16 | Pass | [Browser](evidence/q244-new.log). Arriving note preserved draft value, selection, field scroll and height. |
| AC17 | Pass | [Browser](evidence/q244-new.log). Both routes showed all cards with the same content, including while locked. |
| AC18 | Pass | [CLI probe](evidence/q244-checks.log), [alternate base](evidence/q244-checks.log) and [Rust](evidence/q244-gate.log). Both endpoints stayed local, returned matching cards and passed the HTTP parity and token checks. See v1 and r3 below. |
| AC19 | Pass | [Browser](evidence/q244-new.log). Literal-markup assertions checked the rendered text, absence of generated markup elements, and unchanged edit value on both routes. |
| AC20 | Pass | [Rust](evidence/q244-gate.log). The marker checks covered the queue, events, board, hub log and issue comment stand-in, with separate assertions on real private tmux nudge content and on one reference-only event per note. |
| AC21 | Pass | [Rust](evidence/q244-gate.log) checked the item ID in the brief and nudge. [Contract checks](evidence/q244-checks.log) checked the role and five skills. |
| AC22 | Pass | [Rust](evidence/q244-gate.log). The required phase, factory, stale note, filing, authority, looking, and marker scenarios ran. |
| AC23 | Pass | [Contract checks](evidence/q244-checks.log). Read the design changes against the requested list of topics. |
| AC24 | Pass | [Factory receipt and spec preview](evidence/q244-checks.log) and [local checks](evidence/q244-gate.log). |

## Findings

- **r2 confirmed fixed.** The [previous reproduction](evidence/r3-route.sh)
  switched a blocked ticket from Define to Build with empty questions and
  unchanged summary. With the local tracking ref updated and origin offline,
  both endpoints hid the recommendation before and after the refused write.
  Reconnecting replaced q-0001 with q-0002. In the SEND=1 run there was no
  recommendation to submit. This checks removal of the offer. It does not
  change how a manually submitted offline answer is handled.
- **r1 confirmed fixed.** The [recorder](evidence/r3-isolate.sh) caught its
  positive control and recorded zero login probes or client calls in the
  [hub test](evidence/q244-cycle.log) and both Chrome runs
  ([new](evidence/q244-new.log), [inherited](evidence/q244-kept.log)).
- **v1 confirmed fixed** for ordinary clones. The CLI probes checked pinned,
  unpinned and alternate-base tickets with a Git recorder.
- **r3 and r4 remain open minor limits** under Answer 1. A partial clone may
  fetch missing objects. File arguments may wait on a pipe or read an oversized
  file in full. Both are documented in the design and excluded from the pass.

Commands appear in the logs. The checks used disposable repositories,
loopback hubs, a private tmux server and headless Chrome. The issue comment
check used a stand-in. No external comment was posted.
