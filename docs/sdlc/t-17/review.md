# T-17 independent review

**Pass. Route to Ship.** The fixes for v1 and r1–r4 hold. One new minor
finding, r5, remains open. No blocker or major remains.

Run `q-0182-r1` reviewed the full change from base `2ca069f` through
`aee813335fed520976f6db69dda8926999354a72`. [Verify](verify.md) judged
`747b8fd44e160acf12181c337a8ddb88fc6dbe60`.
`git diff --exit-code 747b8fd aee8133 -- . ':!docs/sdlc/t-17'` exited 0
with no output. The prior report is preserved at
`76dc5b6:docs/sdlc/t-17/review.md`.

## r5 — Minor — A focused settings list delays relocking

**Open.** A settings tab can still show editable lists and Save after a
second tab removes the key. It offers no Unlock button until focus leaves
the list and the page refreshes. This conflicts with the relock behavior in
`docs/DESIGN.md:1438-1440`. The hub still rejects a keyless save.
Restoring the key works.

I used the helpers in [verify-real.mjs](evidence/verify-real.mjs) with a
disposable project and headless Chrome. Open `#/settings/fixture`, unlock,
focus the first harness list in the foreground tab, and remove
`factory-key` from local storage in a second tab on the same origin.
The first tab gave these observations.

| Step | Key present | Focus | List disabled | Unlock visible | Save visible |
| --- | --- | --- | --- | --- | --- |
| Before removal | yes | SELECT | no | no | yes |
| 4.5 seconds after removal | no | SELECT | no | no | yes |
| After blur and scheduled refresh | no | BODY | yes | yes | no |
| After reopening the private file | yes | BODY | no | no | yes |

The dashboard fixture with one settings role gave the same result after
3.7 seconds. `src/web/app.js:666-670` updates the flag and requests a
refresh. At line 649 the focused-select check defers **every** redraw.
Only the page-text check makes an exception for a lock change. Let a lock
transition redraw despite a focused list, keep ordinary updates deferred,
and cover both transitions with a populated settings fixture.

## Prior findings

| ID | Verdict | Evidence |
| --- | --- | --- |
| v1 | Closed | `src/web/app.js:420-424` renders Unlock directly on Files. The [real hub run](evidence/verify-q-0181-real.txt) opened the selected file with and without a question. The dashboard rerun also checked both cases. |
| r1 | Closed | `src/hub.rs:470-484` records the bound socket. `src/actions.rs:244-247` uses it for the destination. The served tests at `tests/machines.rs:961-1006` cover competing loopback addresses and port zero. Both browser probes below succeeded. |
| r2 | Closed | `src/web/app.js:583,594-599` restores every textarea's range and direction. The two-field check retained a backward selection and a forward selection across two redraws with focus on the second answer. |
| r3 | Closed | `src/web/app.js:648-649` allows a lock change through the selected-text check. The rerun preserved ordinary selection deferral and unlocked with the heading selected. Verify also checked relocking and draft preservation. |
| r4 | Closed | `src/actions.rs:758-768` compares the complete destination using the actual fixture key for both IP families. Random digits in the key cannot fail the port check. |

## Five axes

- **Correctness — pass with r5.** The hub serializes openings, shares a
  failed attempt with waiting callers and applies the cooldown only on
  success. The editor confirms replacement, labels multiple answers and
  sends the original whitespace. The record still trims it.
- **Scope — pass.** Five runtime files, two Rust test files, the design
  contract and this ticket's artifacts changed. The CLI keeps its existing
  opening flow. No dependency, gate policy or other ticket changed.
- **Security — pass.** The HTTP guards precede the exact unlock exception.
  Other actions still require the page key. The route allowlist, owner-only
  file, fixed replies, discarded opener streams and bound destination agree
  with the contract. The CLI action dispatcher excludes unlock.
- **Tests — pass with a gap for r5.** No check was weakened. Rust exercises
  the request guards, destination, concurrency, failure and slow opener.
  The browser checks cover actual DOM replacement and submitted payloads.
  The settings mock in `evidence/page.mjs` has no roles by default.
- **Simplicity — pass.** One shared opener holds the timing state. The
  dashboard reuses the same card and field builders in both states. A
  regression test compares the route allowlist with the dashboard pages.

## Checks and limits

- `cargo test` exited 0. All 273 tests passed (135 library, 12 CLI, 108
  cycle and 18 machine tests), with zero failures.
- `node docs/sdlc/t-17/evidence/page.mjs src/web target/debug/factory`
  printed 48 successful checks and `all passed`, exit 0.
- With the real-hub helpers, I started separate disposable hubs bound to
  `127.0.0.1` and `::1`. From `localhost` I clicked Unlock on Needs you
  and followed the recorded private file in the test profile. In each case
  the destination matched the numeric socket, the alias tab stayed locked,
  and Decline on the numeric origin changed the fixture proposal to
  `wontfix`. Both checks printed `ok`, exit 0.
- [Verify's gate log](evidence/verify-q-0181-gate.txt) records formatting,
  Clippy and the locked test suite. The product diff passed
  `git diff --check`. The full diff reports trailing spaces in the quoted
  ticket and historical base log, which remain intact.
- Tests used stand-in openers on macOS. Actual desktop opening, Linux and
  other browsers remain untested. Back and Forward are the history scope
  agreed in the plan. The browser's visited-pages list can retain the
  fragment. As [Build](build.md) notes, the separate `factory open` command
  still uses the configured hostname. Ship should retain that follow-up.
