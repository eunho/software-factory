# Plan: T-17

## Approach

The change is in `src/actions.rs`, `src/hub.rs`, `src/cli.rs`, `src/web/app.js`,
`src/web/app.css`, the tests, and `docs/DESIGN.md`. No new dependency.

The spec can be built as written, with one reading of AC1 (below). The approach
was tried on a throwaway copy: every line of `evidence/page.mjs` was `ok`, and so
were trial Rust tests for the 30 seconds, 20 requests at once, a failing opener,
and one that stays. None of that code is on the branch.

- **The guards are split, not loosened.** `refused()` keeps the port's guards
  and loses the key check, which becomes a second function. `respond()` runs the
  guards, then answers exactly `/api/do/unlock`, then checks the key for
  everything else. `act()` does not learn the name, so `factory api --do unlock`
  stays `not found`.
- **The place travels beside the key**, in the part of the address no server
  sees: `#key=<hex>&place=/needs`. The hub checks it before it writes it. The
  page puts it in the address with `history.replaceState`.
- **The lock state follows the browser's store.** A `storage` event tells the
  other pages, so nothing polls.
- **A redraw gives back what the element held** (scroll, height), as it already
  does for the cursor.

`evidence/page.mjs` drives the page's own files with made-up data in headless
Chrome. Given a built `factory`, it also starts hubs of its own with a stand-in
opener. It takes about 15 s. On the base 28 of 34 checks fail
(`evidence/base.log`; the four with a real hub were not run there). Build may
extend it but not relax a check.

### How AC1 is read: "the history"

"The history" is the tab's own, what Back and Forward reach. There, the key is
gone. Chrome's separate list of visited pages does keep the address with the
key. This was measured, and `factory open` does the same on the base. No page
can remove it, and another way to hand over the key is outside this ticket. The
list is in the person's own browser profile. Name it in `docs/DESIGN.md`
(slice 6) and see Follow-ups.

## Slices

### Slice 1: the hub opens the unlocked page on request

- Criteria: AC6, AC7, AC8, AC9, AC10, AC11, AC12, AC19; the hub's part of AC4
- Changes:
  - `actions.rs`: `doorway` takes an optional place. `factory open` passes none
    and keeps its address.
  - A place counts only when it starts with `#/`, its first part is one of
    `home needs work projects add new agents machines settings`, every byte is
    allowed by AC9, and it has at most 512. `ticket` and `agent` are names of
    drawings in the script, not addresses. Anything else, a `place` that is not
    text included, is no place.
  - The opener's state belongs to the hub, as a field of `HubContext`: the
    program and a mutex with the end and the outcome of the last opening.
    `HubContext` then loses `Clone`, which nothing uses.
  - The mutex is held during an opening. A request notes when it arrived. If an
    opening failed after that, it gives the same failure instead of trying again,
    or 20 requests would wait one after another. A failure starts no 30 seconds.
  - Start the opener with the file as its only argument, all three streams on
    null, in its own process group (as `update.rs` does). Look for its end for
    4 s. A result other than success is a failure. One that still runs counts as
    opened; a thread waits for its end, so no dead process is left.
  - The address is `http://{context.host}:{context.port}/`.
  - Answers: 200 `{"opened": "now"}` or `{"opened": "before"}`; 500 with one
    fixed text that names `factory open`. Do not pass on an error from writing
    the file: it names the path. A body that is not JSON text is 400, as today.
  - `cli.rs`: only the opener's name is shared.
- Tests, in `actions::tests` with a stand-in program, and over a real connection
  for what only the server decides (foreign `Host`, too large, another method,
  the log): `tests/machines.rs` has a hub that needs no tmux. Name each new test
  with `unlock`.
  - Also test that the list of places equals the pages in `app.js`, so a new page
    cannot be forgotten.
  - **No test may open a window.** The unit tests' `context()` names a program
    that does not exist. A served hub gets stand-ins for both `open` and
    `xdg-open` first on its `PATH`.
  - Move the stored time back instead of waiting 30 s, with `checked_sub`.
- Check: `cargo test --locked unlock` -> all pass, and more than 0 were run; then
  `cargo test --locked --lib actions::` and
  `cargo test --locked --test cli_flow api_` -> pass, with `unlock` added to the
  names that `--do` refuses
- Risk / rollback: the riskiest seam, so it comes first. A mistake gives the key
  away or lets an action through without it. Revert the commit.

### Slice 2: one click on "Unlock" leads to the same place

- Criteria: AC1, AC2, AC3, AC4, AC5
- Changes, `app.js`:
  - Arriving: accept `#key=<hex>` alone or with `&place=/...`.
  - `unlock()`: the new words, the "Unlock" button, and `factory open --print`.
    It sends `location.hash`. Give the line below the button some room in
    `app.css`; without it they touch.
  - Put it above the cards on a ticket page with a question or a proposal.
  - After an action was refused as locked: one constant for that message, without
    a command. `render()` adds the notice while such a message is shown and the
    page has not drawn one itself.
  - On a `storage` event for the key (or for a cleared store), read the lock state
    again, drop messages about the lock, and refresh. Add the lock state to what
    `refresh()` compares, or the page is not drawn.
  - The page that asked usually unlocks a second later. Keep the message of AC3
    then, without the button, until the person goes to another page.
- Check: `cargo build --locked && node docs/sdlc/t-17/evidence/page.mjs src/web target/debug/factory | grep 'AC[1-4] '`
  -> 15 lines, all `ok`
- Risk / rollback: the notice shows twice or not at all; the checks cover seven
  addresses. Revert the commit.

### Slice 3: locked cards look like unlocked ones

- Criteria: AC13, AC14; it completes AC5, whose check needs the field while locked
- Changes, `app.js`:
  - `questionCard` and `proposalCard` always draw the field and the buttons. The
    command stays for a question without a ticket.
  - `button()` is off while the page is locked, except "Unlock". The field gets
    `disabled`.
- Check: `node docs/sdlc/t-17/evidence/page.mjs | grep 'AC3 \|AC5\|AC13\|unlocked cards\|Edge'`
  -> 13 lines, all `ok`
- Risk / rollback: a control that works while locked would only be refused by the
  hub. Revert the commit.

### Slice 4: the recommendation can be edited, and an answer goes as written

- Criteria: AC15, AC16, AC18
- Changes, `app.js`, `reply()`:
  - "Edit the recommendation" between the two buttons. It is not an action: it
    sends nothing, so it does not go through `button()`.
  - Turn `\r\n` into `\n` before loading. A field does that itself, and the
    comparison of AC16 would otherwise always see other text.
  - Keep the loaded text in `typed`, or the next redraw drops it.
  - Send the text untrimmed. The other forms keep `value()`, which trims.
- Check: `node docs/sdlc/t-17/evidence/page.mjs | grep 'AC15\|AC16\|AC18'`
  -> 10 lines, all `ok`
- Risk / rollback: a person's text is lost; the checks cover refusing, agreeing,
  the same text, and blank space. Revert the commit.

### Slice 5: a redraw leaves the answer field as it was

- Criteria: AC17
- Changes, `app.js`:
  - In `render()`, note scroll and `style.height` of each text area, and give them
    back when the page is the same, after focus and selection, which can scroll.
    Set the height through `el.style.height`: the page's CSP refuses a `style`
    attribute.
  - Keep the direction of the selection too.
  - In `refresh()`, do not draw while a text area is pressed (as for a button), or
    a redraw ends the drag of its corner.
- Check: `node docs/sdlc/t-17/evidence/page.mjs | grep AC17` -> 2 lines, both `ok`
- Risk / rollback: page only. Revert the commit.

### Slice 6: the design document

- Criteria: AC20, AC21
- Changes, `docs/DESIGN.md`:
  - "On the page": the notice and the button. It says today that the notice gives
    `factory open`.
  - Actions: the unlock request, its body and answers, its guards, the place, the
    30 seconds, an opener that stays; the bullet on the page key names the
    exception and that a browser's list of visited pages keeps the address.
  - The cards, locked and unlocked, and the edited recommendation.
  - "The same from the command line": `--do` does not offer `unlock`.
- Check: `grep -c -i 'unlock' docs/DESIGN.md` -> more than on the base; then the
  gate commands, and the whole of `page.mjs` with the binary -> `all passed`
- Risk / rollback: none; text only.

## Gate commands

From `docs/sdlc/config.json`:

- `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`
- `cargo test --locked`

They embed the page but do not run its script, so a green gate says nothing about
AC1 to AC5 and AC13 to AC18. `page.mjs` is not part of the gate: it needs Chrome.

## Verification surface

- The real page in a browser, against a hub with a temporary `FACTORY_HOME`, its
  own port, and stand-ins for `open` and `xdg-open`. **Never click "Unlock" on the
  operator's hub**: it opens a window on their screen.
- Verify may run `page.mjs` but needs a probe of its own as well: it was written
  together with this plan.
- Not covered by it: a real project's cards on a real hub (its real hubs are
  empty, so for some places it calls the button from another page); dragging the
  field's corner by hand; the page open as `localhost`; Firefox; Linux.
- Keep the computer's name, home folders, and the key out of saved evidence.

## Follow-ups

Noted, not filed:

- A browser's list of visited pages keeps the address with the key, also after
  `factory open`. A way to hand the key over without an address would end that.
- The one in the spec: a link on another site can replace a valid key.
