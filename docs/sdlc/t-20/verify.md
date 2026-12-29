# Verify T-20

**Pass to Review.** All 321 Rust tests and 58 Chrome checks passed. The independent upgrade probes found a minor exception affecting AC8 and AC12. No major or blocker remains open.

Run `q-0288-r1` on `1cc431c7ba24ddc9cc55af6393dad07574092de9`.
Answer 4 resets Verify to attempt 1. The factory gate was green on that commit.
The table links fresh runs on its code. Each log includes the command.

| Criterion | Verdict | Evidence |
| --- | --- | --- |
| AC1 | Pass | [Browser](evidence/q288-new.log). The real hub rendered the attempt cap, both findings and severities, the note, the recommendation, and both buttons on both routes. The browser recorded the person's answer, closed the question, and queued build. |
| AC2 | Pass | [Rust](evidence/q288-gate.log). The `card_` route cases asserted the reason for each route family, including failed starts, stalled work, circular blocking, takebacks, and a phase name the router could not recognize. |
| AC3 | Pass | [Rust](evidence/q288-gate.log). The scope, early branch change, history, result, judgment, checks, and closure cases asserted separate findings alongside the fixed reason. |
| AC4 | Pass | [Rust](evidence/q288-gate.log). Real queue commands exercised filed and handed-over text, file changes and removal, and an 8,000-character cut of multibyte text. |
| AC5 | Pass | [Rust](evidence/q288-gate.log). Old, unrecognized, torn, and missing question records get the general reason. The legacy item remained answerable. |
| AC6 | Pass | [Rust](evidence/q288-gate.log) and [browser](evidence/q288-new.log). The card kept open findings and severity order, omitting fixed findings. |
| AC7 | Pass | [Rust](evidence/q288-gate.log) and [browser](evidence/q288-new.log). The real command left the question open, accepted argument and file inputs, replaced both values, and removed the previous recommendation on a note-only update. |
| AC8 | Minor exception v2 | [Handoffs](evidence/q288-checks.log) and [Rust](evidence/q288-gate.log) cover stale writes, invalid inputs, closed items and callers. [Legacy write](evidence/q288-legacy-write.log) shows the exception below. |
| AC9 | Pass | [Browser](evidence/q288-new.log). Assertions covered attribution, line breaks, the exact posted answer, and editing without posting, including a note on several questions. |
| AC10 | Pass | [Browser](evidence/q288-new.log). Both authors' recommendations appeared and the buttons used the lead's once. |
| AC11 | Pass | [Rust](evidence/q288-gate.log). A subsequent question with the same basis got a different ID and no note. |
| AC12 | Minor exception v2 | [Current record](evidence/q288-checks.log) suppressed both recommendations before routing. [Upgrade](evidence/q288-upgrade.log) retained the step recommendation. [Rust](evidence/q288-gate.log) covers replacement history, changed questions, factory questions and seat filings. |
| AC13 | Pass | [Browser](evidence/q288-new.log) and [independent CLI probe](evidence/q288-checks.log). The unattached question showed its reason, lead note and advice, and queue show command without answer buttons. |
| AC14 | Pass | [Rust](evidence/q288-gate.log) used a private tmux session and aged timestamps. [Browser](evidence/q288-new.log) confirmed the message and answer controls. |
| AC15 | Pass | [Browser](evidence/q288-new.log). Missing advice appeared per question, including while the lead was looking, and cleared when the lead supplied overall advice. |
| AC16 | Pass | [Browser](evidence/q288-new.log). Arriving note preserved draft value, selection, field scroll and height. |
| AC17 | Pass | [Browser](evidence/q288-new.log). Both routes showed all cards with the same content, including while locked. |
| AC18 | Pass with known limit r3 | [CLI probe](evidence/q288-checks.log) found identical cards across both reads and zero remote commands with pinned and unpinned ordinary clones. [Rust](evidence/q288-gate.log) covers HTTP parity and token checks. |
| AC19 | Pass | [Browser](evidence/q288-new.log). Literal-markup assertions checked the rendered text, absence of generated markup elements, and unchanged edit value on both routes. |
| AC20 | Pass | [Rust](evidence/q288-gate.log). The marker checks covered the queue, events, board, hub log and issue comment stand-in, with separate assertions on real private tmux nudge content and on one reference-only event per note. |
| AC21 | Pass | [Rust](evidence/q288-gate.log) checked the item ID in the brief and nudge. [Contract checks](evidence/q288-checks.log) checked the role and five skills. |
| AC22 | Pass | [Rust](evidence/q288-gate.log). The required phase, factory, stale note, filing, authority, looking, and marker scenarios ran. |
| AC23 | Pass | [Contract checks](evidence/q288-checks.log). Read the design changes against the requested list of topics. |
| AC24 | Pass | [Format, Clippy, preview and locked tests](evidence/q288-gate.log) |

## Findings

**v2 reopened as minor, limited to legacy records (AC8 and AC12).**
[Upgrade reproduction](evidence/q288-upgrade.sh) repeats the ticket change
without a per-question record, as on an upgrade. Both APIs still returned
the step recommendation on T-1 after the fetched status named T-2. With
a current record the same test returned an empty list. In the
[offline variant](evidence/q288-legacy-write.sh) a failed refresh also
allowed the lead to write a new note on the old question. Both APIs showed it.
Reconnection and advance replaced the item and cleared the recommendations.

At `src/questions.rs:641` the legacy fallback compares only the basis,
which omits ticket identity (`src/sdlc.rs:1022-1033`). This needs a legacy
question, a wrong ticket with unchanged question content, and a read before
routing. The stale write additionally needs an independent refresh failure.
No external trigger, data loss or prompt was demonstrated. Under answers 1
and 4 and the unusual setup rule, keep this as a limit. The legacy comparison
is documented at `docs/DESIGN.md:792-793`. The wrong-ticket consequence
belongs in Known limits when that document is next updated. Verify changed
only ticket artifacts.

**r2 closed for the reviewed handoff.** In [four runs](evidence/q288-checks.log)
the three attempted stale writes each added zero events and left the record
unchanged. Earlier valid advice disappeared from both APIs when the step
asked another question. No superseded recommendation was sent.

**v1 and r1 closed.** Ordinary reads stayed local. The controlled client
recorders saw no host sign-in calls during the hub test or Chrome runs
([new](evidence/q288-new.log), [inherited](evidence/q288-kept.log)).
**r3 and r4 remain minor** under answers 1 and 4. Partial clones may retrieve
missing objects. File options may wait on a pipe or read oversized input
in full. Both limits are already in the design document.

## Scope

The browser checks used headless Chrome, fixtures and a real loopback hub
with disposable factory state. The nudge used private tmux and the issue
comment used a stand-in. No live issue was updated. The tests do not qualify
other browsers or demonstrate behavior on all remote configurations.
