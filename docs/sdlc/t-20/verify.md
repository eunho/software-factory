# Verify T-20

**Fail.** AC18 does not hold for existing tickets that have no pinned base
branch. Candidate `0dfeb092dce5a3b9065ea02fdcc0649c839666ed`, run
`q-0208-r1`.

| Criterion | Verdict | Evidence |
| --- | --- | --- |
| AC1 | Pass | [Browser](evidence/verify-page.log). The real hub rendered the attempt cap, both findings and severities, the note, the recommendation, and both buttons on both routes. The browser recorded the person's answer, closed the question, and queued build. |
| AC2 | Pass | [Rust](evidence/verify-gate.log). The `card_` route cases asserted the reason for each route family, including failed starts, stalled work, circular blocking, takebacks, and a phase name the router could not recognize. |
| AC3 | Pass | [Rust](evidence/verify-gate.log). The scope, early branch change, history, result, judgment, checks, and closure cases asserted separate findings alongside the fixed reason. |
| AC4 | Pass | [Rust](evidence/verify-gate.log). Real queue commands exercised filed and handed-over text, file changes and removal, and an 8,000-character cut of multibyte text. |
| AC5 | Pass | [Rust](evidence/verify-gate.log). Old, unrecognized, torn, and missing question records get the general reason. The legacy item remained answerable. |
| AC6 | Pass | [Rust](evidence/verify-gate.log) and [browser](evidence/verify-page.log). The card kept open findings and severity order, omitting fixed findings. |
| AC7 | Pass | [Rust](evidence/verify-gate.log) and [browser](evidence/verify-page.log). The real command left the question open, accepted argument and file inputs, replaced both values, and removed the previous recommendation on a note-only update. |
| AC8 | Pass | [Rust](evidence/verify-gate.log). The command rejected the wrong caller, invalid and superseded items, and blank, missing, and too-long inputs. |
| AC9 | Pass | [Browser](evidence/verify-page.log). Assertions covered attribution, line breaks, the exact posted answer, and editing without posting, including a note on several questions. |
| AC10 | Pass | [Browser](evidence/verify-page.log). Both authors' recommendations appeared and the buttons used the lead's once. |
| AC11 | Pass | [Rust](evidence/verify-gate.log). A subsequent question with the same basis got a different ID and no note. |
| AC12 | Pass | [Rust](evidence/verify-gate.log) and [independent CLI probe](evidence/verify-question-api.log). Neither factory nor seat questions inherited the step's advice. An older card lost the step's advice when the tracking status changed before routing. |
| AC13 | Pass | [Browser](evidence/verify-page.log) and [independent CLI probe](evidence/verify-question-api.log). The unattached question showed its reason, lead note and advice, and queue show command without answer buttons. |
| AC14 | Pass | [Rust](evidence/verify-gate.log) used a private tmux session and aged timestamps. [Browser](evidence/verify-page.log) confirmed the message and answer controls. |
| AC15 | Pass | [Browser](evidence/verify-page.log). Missing advice appeared per question, including while the lead was looking, and cleared when the lead supplied overall advice. |
| AC16 | Pass | [Browser](evidence/verify-page.log). Arriving note preserved draft value, selection, field scroll and height. |
| AC17 | Pass | [Browser](evidence/verify-page.log). Both routes showed all cards with the same content, including while locked. |
| AC18 | **Fail, v1** | [Independent CLI probe](evidence/verify-question-api.log). The populated endpoint results matched across instances, and the pinned-ticket control stayed local. Without a stored pin, both reads ran remote Git. [Rust](evidence/verify-gate.log) confirmed HTTP/CLI parity and token rejection. |
| AC19 | Pass | [Browser](evidence/verify-page.log). Literal-markup assertions checked the rendered text, absence of generated markup elements, and unchanged edit value on both routes. |
| AC20 | Pass | [Rust](evidence/verify-gate.log). The marker checks covered the queue, events, board, hub log and issue comment stand-in, with separate assertions on real private tmux nudge content and on one reference-only event per note. |
| AC21 | Pass | [Rust](evidence/verify-gate.log) checked the item ID in the brief and nudge. [Contract checks](evidence/verify-contract.log) checked the role and five skills. |
| AC22 | Pass | [Rust](evidence/verify-gate.log). The required phase, factory, stale note, filing, authority, looking, and marker scenarios ran. |
| AC23 | Pass | [Contract checks](evidence/verify-contract.log). Read the design changes against the requested list of topics. |
| AC24 | Pass | [Gate](evidence/verify-gate.log). Format, Clippy, and all 302 Rust tests passed. [Spec preview](evidence/verify-preview.log) validated the bundled spec. |

## v1 (major). Question card reads contact the remote for existing unpinned tickets

Using the same fetched refs, same two open ticket questions, and same
unavailable origin, a ticket with `base_branch: main` caused neither read to
invoke remote Git. Removing that optional pin to represent an earlier stored
ticket caused `/api/questions` to run `ls-remote` and `fetch`. The ticket
endpoint ran both commands twice. The probe intercepts these calls before they
reach a remote and records the actual subcommands. It also proves that an
unreadable pushed status still leaves the filed question cards intact.

`src/questions.rs:573` calls `sdlc::ticket_config` from `pushed_status`. On an
unpinned ticket, `src/sdlc.rs:142` falls through to `trusted_base`, which queries
the remote default branch and refreshes it. `src/dashboard.rs:172` already called
that resolver for ticket details. The candidate calls it again through
`pushed_status` and introduces it into the shared Needs you request.
An ordinary dashboard refresh can now wait on an unavailable or slow origin
for an existing project and delay all question cards, including cards from
other projects. AC18 requires both reads to work from local data.

Have Build resolve display config from already-fetched refs and reuse the
resolved artifact directory within the ticket endpoint. Add a regression
using a stored ticket without a base pin and assert that neither GET path
invokes a remote Git command.

Reproduce with `python3 docs/sdlc/t-20/evidence/verify-question-api.py target/debug/factory`.
The probe exits 1 when it observes remote commands.

## Scope

Browser evidence uses headless Chrome and disposable fixture servers or real
loopback hubs with temporary state. It includes an inherited T-17 Unlock
confirmation that was read while the button still showed `Working…` during
the first run. The AC1 real-hub answer flow and all new T-20 browser assertions
passed on that run. A [separate rerun](evidence/verify-page-kept-repeat.log) of the
inherited checks passed all 48, including the Unlock confirmation. Rust evidence uses offline fixtures, including a GitHub
comment stand-in and private tmux. Firefox, Linux and a live lead agent were
outside the checks.
