# Build: T-17

All six slices of `plan.md` are built, in its order. No new dependency. The
second run fixed finding `v1`, the third `r1` to `r4`; none is open.

## Findings fixed

### r1 — Unlock can send the browser to a different listener

- Reproduced with two new tests in `tests/machines.rs` on real hubs. With
  `--host localhost` the private file held `localhost:<port>`; with `--port 0`
  the hub itself announced port 0.
- Cause: the hub kept the host and port it was asked for, not those it got.
- Fix: `HubContext.address` is the socket's own `local_addr()`, and `unlock()`
  builds the address from it alone, so it is always an IP address, with brackets
  for IPv6. `Host` and `Origin` are judged as before. The line the hub prints at
  its start has the real port too; it is the same as before for any other port
  than 0.
- `unlock_leads_to_the_listening_address_of_localhost` runs once for each
  address `localhost` has here, while a listener of the test holds the same port
  on the others: the case of the finding.
  `unlock_leads_to_the_port_the_system_chose` covers `--port 0`.
- On a hub started with `--host localhost`, the opened page is now at
  `127.0.0.1` or `[::1]`, so a page open as `localhost` stays locked. The spec
  names this edge case, and the message of AC3 covers it.

### r2 — A redraw loses the selection in a second answer

- Reproduced with a new check in `page.mjs` (`[1349,1349,none]`).
- Fix: `render()` keeps the range and direction of every answer field, beside
  its scroll position and height. Only the active field gets the focus.
- The check of a field without focus now also compares its cursor.

### r3 — Selected page text defers the other tab's unlock

- Reproduced with a new check in `page.mjs`.
- Fix: `refresh()` draws despite selected text when the page was last drawn
  locked and is now unlocked, or the other way round. The same check shows that
  other news still waits for the selection. The drawing ends the selection once.

### r4 — A randomly generated test key can fail the port assertion

- Fix: the test compares the whole destination with the key of its hub, for an
  IPv4 and an IPv6 address, and does not print the page when it fails.

### v1 — Ticket Files view has no Unlock button

- Reproduced with `verify-real.mjs` on the head that failed.
- Cause: the ticket page drew the lock notice only in its Overview, and only for
  a ticket with a question or a proposal. The Files view drew none. `page.mjs`
  did not show it: without a button it clicked "Unlock" on New ticket instead.
- Fix, `fix: a ticket's Files offer Unlock too`: the Files view draws the notice
  above the files while the browser is locked, for every ticket, since AC1 names
  a file without a condition. `docs/DESIGN.md` says so.
- `page.mjs`: the detour is gone. Its real hubs now have a project with a
  question, a proposal, and a file, and each click is on the page itself. New
  checks: the notice on Files with and without a chosen file, the click there for
  a ticket with and without a question, and no notice when unlocked. Before the
  fix 6 of 46 failed, all for the missing button; after it, none.
- `node docs/sdlc/t-17/evidence/verify-real.mjs target/debug/factory`: all `ok`,
  exit 0. On the run before the fix, the hub for `#/needs` once did not answer
  within that script's 8 seconds; it did on the run after it.

## Slices

| Slice | Commit | What changed | Check |
| --- | --- | --- | --- |
| 1 | `feat: the hub opens the unlocked page on request` | `actions.rs`: `refused()` keeps the port's guards, `has_key()` is the key check, `respond()` answers exactly `/api/do/unlock` between them. `Opener` holds the program and the last opening. `doorway()` takes a place and checks it itself. `hub.rs`, `cli.rs`: the opener. | 9 unit tests and 1 over a connection, all named `unlock`; `--do unlock` is `not found` |
| 2 | `feat: an Unlock button that leads to the same page, unlocked` | `app.js`: arriving at a place, the notice, its message, the notice after a refused action, the `storage` event. `app.css`: room below the button. | `page.mjs`: 15 lines of AC1 to AC4, four of them on real hubs |
| 3 | `feat: locked question and proposal cards look like unlocked ones` | `app.js`: the cards always draw their controls; `button()` and the field are off while locked. | `page.mjs`: AC5, AC13, AC14, and the edge case |
| 4 | `feat: the recommended answer can be edited, and an answer goes as written` | `app.js`, `reply()` | `page.mjs`: 10 lines of AC15, AC16, AC18 |
| 5 | `feat: a redraw leaves the answer field as it was` | `app.js`, `render()` and `refresh()` | `page.mjs`: 3 lines of AC17 |
| 6 | `docs: the unlock request, the lock notice, and the cards` | `docs/DESIGN.md` | lines naming "unlock": 2 -> 14 |

The Rust tests of slice 1 were run red before the request was routed (8 of 9
failed; the ninth guards what must not change). One of them caught a page
missing from the list of places.

## Gate commands, on the final code

- `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`:
  pass.
- `cargo test --locked`, run as its parts side by side (`--lib --bins`, each
  file in `tests/`, `--doc`), again after the fixes of `r1` to `r4`: 135 + 12 +
  108 + 18 passed, 0 failed.
- `node docs/sdlc/t-17/evidence/page.mjs src/web target/debug/factory`: 48 of 48
  `ok` (`evidence/build.log`). It is not part of the gate.

## Choices within the plan

- `page.mjs` has one more check for AC17: news that arrives while the field's corner is
  dragged does not end the drag. It fails without the change to `refresh()`. No
  check was relaxed.
- Loading a recommendation puts the cursor at its start, so a long one is read
  from the top.
- After a second click within the 30 seconds, the page says that a page was
  opened a moment ago and when to try again.
- The served hub in `tests/machines.rs` now has stand-ins for `open` and
  `xdg-open` in every test and writes its log to a file, so the test can search
  it for the key.

## For verify

- `factory open` still uses the configured name, so with `daemon.host` set to
  `localhost` it has the risk of `r1`. The spec keeps `factory open` as it is;
  this is a follow-up for ship to file, not part of this ticket.
- The spec's known limit about `::1` without brackets now holds for
  `factory open` only.

- `GET /api/do/unlock` answers 404 and other methods 405, as for every action
  on the base. None opens anything.
- A body over the limit is refused by the length it gives. A client that sends
  all of it may see the connection reset before it reads the 413, as today.
- Not run: Firefox, Linux, and a real opener.
- Never click "Unlock" on the operator's hub: it opens a window on their screen.
