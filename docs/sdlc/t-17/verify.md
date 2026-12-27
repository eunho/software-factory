# Verify T-17

**Fail.** A locked browser opened directly to a ticket file has no Unlock
button, so that part of AC1 fails. Return to Build with finding `v1`.

Verified candidate `b985f16a33eff3c5685cd4a90ccb25372c1bb70f` in run
`q-0172-r1`. The clean ticket worktree matched the fetched head and the
factory's green gate receipt. Fresh lint and all 271 Rust tests passed.

## Findings

### v1 — Major — Ticket Files view has no Unlock button

On a fresh headless Chrome profile, open
`#/work/fixture/T-1/files/spec.md` on a disposable instance with an open
question and a tracked `spec.md`. Wait for the actual fixture artifact text.
The page stays locked and has no Unlock button. The same browser flow opens
Needs you, project New ticket, and project Agent settings unlocked at their
original places.

In `src/web/app.js:420`, the Files branch returns the file list and document.
The ticket lock notice is added only in the overview branch at
`src/web/app.js:431`. This blocks a normal entry point explicitly named by
AC1. Render the lock notice on the Files view and verify the click there
without navigating away first. The bundled browser harness at
`docs/sdlc/t-17/evidence/page.mjs:124` switches to New ticket when it cannot
find Unlock, then changes the hash before clicking. Its green Files check
covers reopening the destination after a request.

Reproduction and output are in [verify-real.mjs](evidence/verify-real.mjs)
and [verify-real.txt](evidence/verify-real.txt).

## Acceptance criteria

| Criterion | Verdict | Evidence |
| --- | --- | --- |
| AC1 | **Fail** | [Real hub](evidence/verify-real.txt). Three of four pages opened at the same place with the key absent from tab navigation history and HTTP request URLs. The Files view had no button. |
| AC2 | Pass | [Browser](evidence/verify-page.txt). Notices appeared on the seven named routes and after an action returned locked. Checked the notice text and the alternative browser command. |
| AC3 | Pass | [Browser](evidence/verify-page.txt) and [real hub](evidence/verify-real.txt). The success notice identified the hub computer's default browser and persisted on the page that also unlocked. The `localhost` tab kept the notice and stayed locked when the IP-address origin acquired the key. |
| AC4 | Pass | [Real hub](evidence/verify-real.txt). An opener exiting with code 7 produced the fallback and a second click invoked it again immediately. |
| AC5 | Pass | [Real hub](evidence/verify-real.txt) and [browser](evidence/verify-page.txt). Storage changes switched the controls in place. Draft text, route, and the document survived loss and restoration of the key in another tab. |
| AC6 | Pass | [Rust and HTTP tests](evidence/verify-gate.txt) and [real hub](evidence/verify-real.txt). Compared guard responses and absence of file/opener side effects for refused host, origins, media, body size, and methods. Also confirmed refusal on a non-loopback listener with a valid hub token. |
| AC7 | Pass | [Rust tests](evidence/verify-gate.txt). All action names, including unknown names, returned 403 locked with absent, empty, or invalid keys. |
| AC8 | Pass | [Rust and HTTP tests](evidence/verify-gate.txt) and [real hub](evidence/verify-real.txt). Verified owner-only mode, opener arguments, HTTP response and browser URLs, hub logs and event output. The real opener stand-in printed the private file to both streams and the hub log contained no key. |
| AC9 | Pass | [Rust tests](evidence/verify-gate.txt). Checked known routes and the 512-character boundary. Invalid or omitted places produced the Home doorway without a place field, including inputs with a quote, less-than sign, backslash, line break, and second hash. |
| AC10 | Pass | [Real hub](evidence/verify-real.txt) and [Rust tests](evidence/verify-gate.txt). The opened page used the actual IP and `serve --port` listener despite the alternate hostname, Origin, body values, and configured port. |
| AC11 | Pass | [Real hub](evidence/verify-real.txt) and [Rust tests](evidence/verify-gate.txt). Twenty concurrent requests yielded one `now`, nineteen `before`, and one recorded opener invocation. A follow-up left the file and its mtime intact. The Rust clock-boundary check reopened after expiry. |
| AC12 | Pass | [Real hub](evidence/verify-real.txt) and [Rust tests](evidence/verify-gate.txt). The response arrived under ten seconds while the opener was still running, and the opener completed afterward. |
| AC13 | Pass | [Real hub](evidence/verify-real.txt) and [browser](evidence/verify-page.txt). Locked question controls matched the enabled set in order and wording, were disabled, and replaced terminal commands on Needs you and ticket overview. A question without a ticket kept its command. |
| AC14 | Pass | [Real hub](evidence/verify-real.txt) and [browser](evidence/verify-page.txt). Approve and Decline matched in order and wording, and were disabled on locked cards on both routes. |
| AC15 | Pass | [Browser](evidence/verify-page.txt). Verified button availability, focus, single and multiple recommendation text, and no request on edit. |
| AC16 | Pass | [Browser](evidence/verify-page.txt). Declining replacement kept the draft, confirming replaced it, and equal or whitespace-only drafts filled without a prompt. |
| AC17 | Pass | [Browser](evidence/verify-page.txt). Confirmed actual node replacement with the text, focus, selection direction, scroll offset, and resized height preserved. The live drag also survived a refresh. |
| AC18 | Pass | [Browser](evidence/verify-page.txt). Checked exact request text, including leading spaces and trailing line breaks, rejection of whitespace-only text, and the unchanged recommendation payload. |
| AC19 | Pass | [Rust tests](evidence/verify-gate.txt). Nine unlock unit tests and one HTTP integration test ran with stand-in openers or a page-name check. |
| AC20 | Pass | [Design and CLI](evidence/verify-design.txt). Confirmed the request, guards, cooldown, notice, cards, and CLI exclusion in the contract. The built CLI returned `not found` for `api --do unlock`. |
| AC21 | Pass | [Fresh gate commands](evidence/verify-gate.txt). Formatting and Clippy passed. Rust passed 271 tests with zero failures. |

## Verification scope

The retained logs include the run commands and outputs. The browser used a
temporary profile, fixture repository and factory state, and stand-in
openers. The independent browser run waited for the pushed fixture details
before judging controls, and compared the three opening routes to the direct
Files route. This verifies tab navigation history under the plan's reading
of AC1. The browser's separate visited-pages list, an actual system opener,
Firefox, and Linux were outside this run.
