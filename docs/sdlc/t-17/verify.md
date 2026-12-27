# Verify T-17

**Pass.** Run `q-0181-r1` verified the pushed candidate
`747b8fd44e160acf12181c337a8ddb88fc6dbe60`. All 21 acceptance criteria passed.
Route to Review.

## Findings

| Finding | Verdict | Verification |
| --- | --- | --- |
| v1 | Closed | A direct locked navigation to Files showed Unlock on tickets with and without a pending question. One click opened the selected file in the unlocked tab. [Real hub][real] |
| r1 | Closed | The served hub opened the bound endpoint for `--host localhost`, including when the other loopback address held the same port, and used the system-assigned port with `--port 0`. A Chrome tab requesting from `localhost` saw the success message while the new tab unlocked at the numeric address. [Rust checks][gate] · [Real hub][real] |
| r2 | Closed | A confirmed redraw preserved backward and forward selections in two answer fields and kept focus in the active field. Separate cases preserved scroll and height with and without focus. [Browser checks][page] |
| r3 | Closed | With the heading selected, a second tab removed and restored the key. Both transitions replaced the answer control in place and preserved the draft, route, and document. The dashboard fixture also verified that a selection defers ordinary updates. [Real hub][real] · [Browser checks][page] |
| r4 | Closed | The IPv4 and IPv6 unit assertions passed. They compare the complete destination against the fixture's actual key and omit the page from the failure message. The old whole-file substring check is gone. [Rust checks][gate] |

## Acceptance criteria

| Criterion | Verdict | Evidence |
| --- | --- | --- |
| AC1 | Pass | One click reopened Needs you, project New ticket and settings, and both Files cases at the same place. The selected files loaded. The key stayed out of Back and Forward history and HTTP URLs. [Real hub][real] · [Browser checks][page] |
| AC2 | Pass | The required pages and a refused action showed the lock notice, Unlock, and the alternative browser instructions. [Browser checks][page] |
| AC3 | Pass | The success notice named the computer's default browser and persisted whether the asking tab unlocked or stayed locked at the `localhost` alias. [Real hub][real] · [Browser checks][page] |
| AC4 | Pass | A failed opener showed the command fallback. A second click immediately started another attempt. [Real hub][real] |
| AC5 | Pass | Same-origin tabs updated in place on key changes and kept their draft, including with selected page text. [Real hub][real] · [Browser checks][page] |
| AC6 | Pass | The refused host, origins, media type, size and methods had no opener or private-file side effects. A non-loopback listener refused even an authenticated request. [Rust checks][gate] · [Real hub][real] |
| AC7 | Pass | Other and unknown actions refused missing, empty, and invalid keys with 403 locked. [Rust checks][gate] |
| AC8 | Pass | Responses, requests, logs, events, and opener arguments excluded the key. The response excluded the private path. Both opener streams were discarded and the file mode was 0600. [Rust checks][gate] · [Real hub][real] |
| AC9 | Pass | Verified allowed routes, the 512-character boundary, and Home fallback for absent or invalid places, including the requested special characters. [Rust checks][gate] |
| AC10 | Pass | The actual bound IP and port determined the destination, including both loopback families and port 0. Request headers, body fields, and a different configured port left the destination unchanged. [Rust checks][gate] · [Real hub][real] |
| AC11 | Pass | Twenty concurrent requests returned one `now` and nineteen `before`. The repeat kept the file and its mtime. The Rust clock-boundary check reopened after expiry. [Real hub][real] · [Rust checks][gate] |
| AC12 | Pass | The response arrived at 4.040 seconds while the slow opener was still running. The opener finished on its own. [Real hub][real] · [Rust checks][gate] |
| AC13 | Pass | Question controls kept the same order and wording and were disabled while locked on Needs you and ticket overview. A question without a ticket kept its queue command. [Browser checks][page] · [Real hub][real] |
| AC14 | Pass | Approve and Decline kept their order and wording and were disabled while locked on Needs you and ticket overview. [Browser checks][page] · [Real hub][real] |
| AC15 | Pass | Edit the recommendation focused the field without sending. One question loaded its recommendation alone, and several loaded labeled recommendations. [Browser checks][page] |
| AC16 | Pass | Declining replacement kept the draft. Accepting replaced it. Equal, empty and whitespace-only values needed no confirmation. [Browser checks][page] |
| AC17 | Pass | Replaced DOM nodes retained text, selection, scroll, height, and active focus. Refreshing during a resize left the drag in progress. [Browser checks][page] |
| AC18 | Pass | The browser sent the answer payload untrimmed, rejected a whitespace-only draft, and sent the same recommendation payload regardless of the draft. [Browser checks][page] |
| AC19 | Pass | Nine unlock unit tests and three served-hub integration tests exercised the guards, opener and destination. [Rust checks][gate] |
| AC20 | Pass | The design covers the unlock request, guards, cooldown, notice, and cards. The built CLI returned `not found` for `api --do unlock`. [Design and CLI][design] |
| AC21 | Pass | Fresh formatting and Clippy passed. All 273 Rust tests passed. [Rust checks][gate] |

## Scope

Browser checks used headless Chrome on macOS with isolated profiles, disposable
hub state, and stand-in openers. The browser followed the private file produced
by the hub. System opener behavior, Linux, and other browsers were outside this
run. History coverage followed the plan's Back and Forward definition. Chrome's
visited-pages list can retain the fragment, as documented in the design.

[page]: evidence/verify-q-0181-page.txt
[real]: evidence/verify-q-0181-real.txt
[gate]: evidence/verify-q-0181-gate.txt
[design]: evidence/verify-q-0181-design.txt
