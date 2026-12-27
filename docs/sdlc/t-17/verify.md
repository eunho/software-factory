# Verify T-17

**Pass.** Verified candidate `f40fbd619b96ff53e12dc108a57d7e505d3bcb19`
in run `q-0175-r1`. All 21 acceptance criteria passed. Route to Review.

## Findings

### v1 — Closed — Ticket Files view has no Unlock button

From a locked browser, navigate directly to the real fixture tickets at
`#/work/fixture/T-1/files/spec.md` and `#/work/fixture/T-3/files/spec.md`.
The first ticket has a pending question and the second has none. Both loaded
their tracked document and displayed Unlock. A click on each Files view
invoked the opener once and restored the selected document in an unlocked
tab. The lock notice disappeared in the reopened tab.

[Reproduction](evidence/verify-real.mjs) ·
[Current results](evidence/verify-q-0175-real.txt) ·
[Previous failure](evidence/verify-real.txt)

## Acceptance criteria

| Criterion | Verdict | Evidence |
| --- | --- | --- |
| AC1 | Pass | [Real hub](evidence/verify-q-0175-real.txt). One click on each locked route opened the same place. Both Files cases restored the selected document. The key was absent from tab navigation history and HTTP request URLs. |
| AC2 | Pass | [Browser](evidence/verify-q-0175-page.txt). Notices appeared on all required routes and after an action returned locked. Checked the notice text and the alternative browser command. |
| AC3 | Pass | [Browser](evidence/verify-q-0175-page.txt) and [real hub](evidence/verify-q-0175-real.txt). The success notice identified the hub computer's default browser and persisted on the page that also unlocked. The `localhost` tab kept the notice and stayed locked when the IP-address origin acquired the key. |
| AC4 | Pass | [Real hub](evidence/verify-q-0175-real.txt). An opener exiting with code 7 produced the fallback and a second click invoked it again immediately. |
| AC5 | Pass | [Real hub](evidence/verify-q-0175-real.txt) and [browser](evidence/verify-q-0175-page.txt). Storage changes switched the controls in place. Draft text, route, and the document survived loss and restoration of the key in another tab. |
| AC6 | Pass | [Rust and HTTP tests](evidence/verify-q-0175-gate.txt) and [real hub](evidence/verify-q-0175-real.txt). Compared guard responses and absence of file/opener side effects for refused host, origins, media, body size, and methods. Also confirmed refusal on a non-loopback listener with a valid hub token. |
| AC7 | Pass | [Rust tests](evidence/verify-q-0175-gate.txt). All action names, including unknown names, returned 403 locked with absent, empty, or invalid keys. |
| AC8 | Pass | [Rust and HTTP tests](evidence/verify-q-0175-gate.txt) and [real hub](evidence/verify-q-0175-real.txt). Verified owner-only mode, opener arguments, HTTP response and browser URLs, hub logs and event output. The real opener stand-in printed the private file to both streams and the hub log contained no key. |
| AC9 | Pass | [Rust tests](evidence/verify-q-0175-gate.txt). Checked known routes and the 512-character boundary. Invalid or omitted places produced the Home doorway without a place field, including inputs with a quote, less-than sign, backslash, line break, and second hash. |
| AC10 | Pass | [Real hub](evidence/verify-q-0175-real.txt) and [Rust tests](evidence/verify-q-0175-gate.txt). The opened page used the actual IP and `serve --port` listener despite the alternate hostname, Origin, body values, and configured port. |
| AC11 | Pass | [Real hub](evidence/verify-q-0175-real.txt) and [Rust tests](evidence/verify-q-0175-gate.txt). Twenty concurrent requests yielded one `now`, nineteen `before`, and one recorded opener invocation. A follow-up left the file and its mtime intact. The Rust clock-boundary check reopened after expiry. |
| AC12 | Pass | [Real hub](evidence/verify-q-0175-real.txt) and [Rust tests](evidence/verify-q-0175-gate.txt). The response arrived under ten seconds while the opener was still running, and the opener completed afterward. |
| AC13 | Pass | [Real hub](evidence/verify-q-0175-real.txt) and [browser](evidence/verify-q-0175-page.txt). Locked question controls matched the enabled set in order and wording, were disabled, and replaced terminal commands on Needs you and ticket overview. A question without a ticket kept its command. |
| AC14 | Pass | [Real hub](evidence/verify-q-0175-real.txt) and [browser](evidence/verify-q-0175-page.txt). Approve and Decline matched in order and wording, and were disabled on locked cards on both routes. |
| AC15 | Pass | [Browser](evidence/verify-q-0175-page.txt). Verified button availability, focus, single and multiple recommendation text, and no request on edit. |
| AC16 | Pass | [Browser](evidence/verify-q-0175-page.txt). Declining replacement kept the draft, confirming replaced it, and equal or whitespace-only drafts filled without a prompt. |
| AC17 | Pass | [Browser](evidence/verify-q-0175-page.txt). Confirmed actual node replacement with the text, focus, selection direction, scroll offset, and resized height preserved. The live drag also survived a refresh. |
| AC18 | Pass | [Browser](evidence/verify-q-0175-page.txt). Checked exact request text, including leading spaces and trailing line breaks, rejection of whitespace-only text, and the unchanged recommendation payload. |
| AC19 | Pass | [Rust tests](evidence/verify-q-0175-gate.txt). Nine unlock unit tests and one HTTP integration test ran with stand-in openers or a page-name check. |
| AC20 | Pass | [Design and CLI](evidence/verify-q-0175-design.txt). Confirmed the request, guards, cooldown, notice, cards, and CLI exclusion in the contract. The built CLI returned `not found` for `api --do unlock`. |
| AC21 | Pass | [Fresh gate commands](evidence/verify-q-0175-gate.txt). Formatting and Clippy passed. Rust passed 271 tests with zero failures. |

## Verification scope

Browser coverage used headless Chrome on macOS with temporary profiles,
disposable hubs, and a fixture HTTP server. Stand-in openers supplied the
private file to Chrome in place of an operating-system browser handoff.
History coverage was the tab's Back and Forward entries, checked through
Chrome DevTools Protocol. The plan and design describe Chrome's separate
visited-pages list.

The first real-hub probe reached its eight-second startup limit before the
hub was listening. The rerun used a 30-second fixture startup allowance and
one temporary skill installation per hub. The ten-second unlock criterion
was measured independently of fixture startup. The slow-opener request
returned in 4.087 seconds.
