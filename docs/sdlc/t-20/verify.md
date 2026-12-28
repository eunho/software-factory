# Verify T-20

**Pass.** All 24 criteria passed. No open findings.

Candidate `db2e9ca968a86f2c80a583c6bba8e328eb55f95e`, run `q-0214-r1`.

| Criterion | Verdict | Evidence |
| --- | --- | --- |
| AC1 | Pass | [Browser](evidence/r2-new.log). The real hub rendered the attempt cap, both findings and severities, the note, the recommendation, and both buttons on both routes. The browser recorded the person's answer, closed the question, and queued build. |
| AC2 | Pass | [Rust](evidence/r2-gate.log). The `card_` route cases asserted the reason for each route family, including failed starts, stalled work, circular blocking, takebacks, and a phase name the router could not recognize. |
| AC3 | Pass | [Rust](evidence/r2-gate.log). The scope, early branch change, history, result, judgment, checks, and closure cases asserted separate findings alongside the fixed reason. |
| AC4 | Pass | [Rust](evidence/r2-gate.log). Real queue commands exercised filed and handed-over text, file changes and removal, and an 8,000-character cut of multibyte text. |
| AC5 | Pass | [Rust](evidence/r2-gate.log). Old, unrecognized, torn, and missing question records get the general reason. The legacy item remained answerable. |
| AC6 | Pass | [Rust](evidence/r2-gate.log) and [browser](evidence/r2-new.log). The card kept open findings and severity order, omitting fixed findings. |
| AC7 | Pass | [Rust](evidence/r2-gate.log) and [browser](evidence/r2-new.log). The real command left the question open, accepted argument and file inputs, replaced both values, and removed the previous recommendation on a note-only update. |
| AC8 | Pass | [Rust](evidence/r2-gate.log). The command rejected the wrong caller, invalid and superseded items, and blank, missing, and too-long inputs. |
| AC9 | Pass | [Browser](evidence/r2-new.log). Assertions covered attribution, line breaks, the exact posted answer, and editing without posting, including a note on several questions. |
| AC10 | Pass | [Browser](evidence/r2-new.log). Both authors' recommendations appeared and the buttons used the lead's once. |
| AC11 | Pass | [Rust](evidence/r2-gate.log). A subsequent question with the same basis got a different ID and no note. |
| AC12 | Pass | [Rust](evidence/r2-gate.log) and [independent CLI probe](evidence/r2-checks.log). Neither factory nor seat questions inherited the step's advice. An older card lost the step's advice when the tracking status changed before routing. |
| AC13 | Pass | [Browser](evidence/r2-new.log) and [independent CLI probe](evidence/r2-checks.log). The unattached question showed its reason, lead note and advice, and queue show command without answer buttons. |
| AC14 | Pass | [Rust](evidence/r2-gate.log) used a private tmux session and aged timestamps. [Browser](evidence/r2-new.log) confirmed the message and answer controls. |
| AC15 | Pass | [Browser](evidence/r2-new.log). Missing advice appeared per question, including while the lead was looking, and cleared when the lead supplied overall advice. |
| AC16 | Pass | [Browser](evidence/r2-new.log). Arriving note preserved draft value, selection, field scroll and height. |
| AC17 | Pass | [Browser](evidence/r2-new.log). Both routes showed all cards with the same content, including while locked. |
| AC18 | Pass | [CLI probe](evidence/r2-checks.log), [alternate base](evidence/r2-base.log) and [Rust](evidence/r2-gate.log). Both endpoints stayed local, returned matching cards and passed the HTTP parity and token checks. See v1 below. |
| AC19 | Pass | [Browser](evidence/r2-new.log). Literal-markup assertions checked the rendered text, absence of generated markup elements, and unchanged edit value on both routes. |
| AC20 | Pass | [Rust](evidence/r2-gate.log). The marker checks covered the queue, events, board, hub log and issue comment stand-in, with separate assertions on real private tmux nudge content and on one reference-only event per note. |
| AC21 | Pass | [Rust](evidence/r2-gate.log) checked the item ID in the brief and nudge. [Contract checks](evidence/r2-checks.log) checked the role and five skills. |
| AC22 | Pass | [Rust](evidence/r2-gate.log). The required phase, factory, stale note, filing, authority, looking, and marker scenarios ran. |
| AC23 | Pass | [Contract checks](evidence/r2-checks.log). Read the design changes against the requested list of topics. |
| AC24 | Pass | [Factory receipt](evidence/r2-receipt.log) confirms lint and test on this candidate. [Local run](evidence/r2-gate.log) and [rerun](evidence/r2-repeat.log) covered all 303 tests. [Spec preview](evidence/r2-checks.log) validated the bundled spec. |

## v1 (major) closed

The [original failure](evidence/verify-question-api.log) recorded remote Git
commands on both reads after removing a stored ticket's base pin. Repeating
the same probe now gives empty call lists for both endpoints. The pinned
control and unreadable-status fallback also passed.

The [additional probe](evidence/r2-base.sh) set the clone's recorded default
to trunk, whose config pointed to stable. Only stable named the correct
artifact directory. The ticket response returned its distinct status and file
list. The global and ticket cards still matched. The Rust regression also
checked the artifact bytes with and without a recorded default and confirmed
that the Git guard caught its positive control.

## AC24 rerun

Format and Clippy passed. The local full test run exited 101 after 302 passes.
The machine action test hit a connection reset reading a loopback response
at `tests/machines.rs:507`. All 18 machine tests passed on repeat, followed
by the doc test command. The cause of the reset remains unknown. The machine
test and machine endpoint were unchanged. The factory recorded a green full
run on the candidate under the main branch policy.

## Coverage and limits

Each log starts with its command. The browser ran in two parts against
headless Chrome with fixtures and disposable loopback hubs. All 10 ticket
checks and [48 inherited checks](evidence/r2-kept.log) passed. The CLI used
temporary factory state. Rust tests used private tmux sessions and a GitHub
comment stand-in. No live lead agent or external issue was involved.

Build reports that an unpinned clone missing its recorded default falls back
to main. If the actual base and artifact path are both nonstandard, the page
can lack status and files. The alternate-base proof used a recorded default.
