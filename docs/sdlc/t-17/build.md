# Build: T-17

All six slices of `plan.md` are built, in its order. No new dependency. No
finding was open.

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
  file in `tests/`, `--doc`): 135 + 12 + 108 + 16 passed, 0 failed.
- `node docs/sdlc/t-17/evidence/page.mjs src/web target/debug/factory`: 39 of 39
  `ok` (`evidence/build.log`). It is not part of the gate.

## Choices within the plan

- `page.mjs` has one more check: news that arrives while the field's corner is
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

- `GET /api/do/unlock` answers 404 and other methods 405, as for every action
  on the base. None opens anything.
- A body over the limit is refused by the length it gives. A client that sends
  all of it may see the connection reset before it reads the 413, as today.
- Not run: Firefox, Linux, the page open as `localhost`, a real opener, and the
  cards of a real project on a real hub.
- Never click "Unlock" on the operator's hub: it opens a window on their screen.
