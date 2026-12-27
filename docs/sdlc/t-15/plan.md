# Plan: T-15

## Approach

The change is in `src/web/app.js`, `src/web/app.css`, and `docs/DESIGN.md`. No
Rust code, server answer, or dependency changes.

The spec can be built as written. The approach below was tried on a scratch copy
of the page and passed every check in `evidence/page.mjs`; none of that code is
on the branch.

- **The model stays one value.** The value kept in `typed` for `model` and
  `retry_model` is always the name to save, chosen or typed. "Other…" is a second
  key beside it (`…-model-other`) that is present while the entry is chosen. So
  the comparison with the setting and the body of the save do not change (AC13),
  and every `forget(prefix)` that clears a role also clears its "Other…" (AC11).
- **An entry is recognised by its place, not its value** (`selectedIndex`), so a
  model called `other` is a model like any other.
- **Leaving a text field does not redraw.** That redraw replaces the Save button
  between press and release, and the browser then sends no click. The row mark
  and the count in Save are updated in place instead, on `input`.

`evidence/page.mjs` serves the page's files with recorded data to headless Chrome
and drives them, with real pointer input for the clicks. It contacts no hub.
On the base 39 of its 42 checks fail or cannot run (`evidence/base.log`). Each
slice turns its own checks green; build may extend the script but not relax a
check.

## Slices

### Slice 1: one click on Save saves what was typed

- Criteria: AC7 for "At once"
- Changes: `app.js`, `settings()` and `refresh()`.
  - In `put`, a list still redraws on `change`. A text or number field instead
    updates the marks on `input`: the `changed` class of each row and the text of
    the Save button.
  - Work out the changed roles when Save is clicked, not when the page was drawn;
    otherwise the click sees "Nothing changed."
  - `refresh()` does not draw while a button is held down
    (`button:active`). `seen` stays as it was, so the next refresh draws. Without
    this, news that arrives during the click loses it in the same way.
- Check: `node docs/sdlc/t-15/evidence/page.mjs | grep 'At once\|during the click'`
  -> two lines, both `ok`
- Risk / rollback: the riskiest seam, so it comes first. Do not hold redraws with
  pointer events: an open native list can swallow the release and the page would
  stay frozen. Revert the commit.

### Slice 2: the model lists with "Other…"

- Criteria: AC4, AC5, AC6, AC7, AC8, AC9, AC10, AC11, AC13
- Changes: `app.js`, `settings()`.
  - One helper builds both lists. Entries: the empty choice, `s.models[harness]`,
    the set model if the chosen harness is the setting's own, the chosen model if
    it is still missing, then "Other…". No entry twice; names compared exactly.
  - Keep `id` and `data-draft` on the list, so a redraw returns the focus. The
    name field needs its own `id` but shares the model's key in `typed`; `render()`
    then keeps its focus and cursor.
  - Choosing "Other…" sets the model to empty and adds the second key. Any other
    entry removes the key. Changing the harness empties both models and removes
    both keys.
  - A role with "Other…" chosen counts as changed even if its name equals the
    setting (a team default that is empty, for example).
  - Save with "Other…" and an empty name throws before `post`, naming each such
    role; `button()` already shows that beside Save.
  - Remove the `datalist` elements and the `list` attributes.
- Check: `node docs/sdlc/t-15/evidence/page.mjs | grep -v 'AC1 \|AC2\|AC12'`
  -> every check line `ok` (the closing count still includes later slices)
- Risk / rollback: a saved setting changes without the person noticing; the
  checks compare the whole body that is sent. Revert the commit.

### Slice 3: model names readable in full

- Criteria: AC12
- Changes: `app.css`, `.role`.
  - Measured in Chrome: `claude-opus-5-6` needs 150 px with today's padding and
    142 px with 4 px at the sides; the column has 122 px. The table has 850 px.
  - Columns that worked: minimums of 64, 116, 144, 94, 144, 94, 52, and 84 px
    with the `fr` shares kept, a gap of 8 px, and `padding: 6px 4px` on the lists
    of a role; row minimum 848 px. All names fit, the table does not scroll at
    1280 px, and Reset stays in view. Only widening the columns pushed Reset out
    of view.
  - A long role name must wrap in its narrower column.
  - Space between a list and the name field below it.
- Check: `node docs/sdlc/t-15/evidence/page.mjs src/web <scratch dir> | grep AC12`
  -> `ok`; look at `unlocked.png` and `other-model.png`
- Risk / rollback: fonts differ between systems; the check measures the font in
  use. Style only; revert the commit.

### Slice 4: a locked page says so and looks it

- Criteria: AC1, AC2, AC3
- Changes:
  - `app.js`, `unlock()`: one text for all pages that says settings cannot be
    changed until this browser is unlocked. Keep `command('factory open')`.
  - `app.css`: one rule for `:disabled` on `input`, `select`, and `textarea`,
    replacing the one for `input`: `--dim` text, `--panel` background, a dashed
    border, `opacity: 1`. That text on that background has a contrast of 4.84:1;
    on `--raise` it has only 4.05:1, so do not use that. Buttons keep their look.
- Check: `node docs/sdlc/t-15/evidence/page.mjs src/web <scratch dir>`
  -> `all passed`, exit code 0; look at `locked-every.png`, `locked-shop.png`,
  and `add.png`
- Risk / rollback: without `opacity: 1` the browser fades a disabled list below
  4.5:1. Style and one text; revert the commit.

### Slice 5: the design document

- Criteria: AC14, AC15
- Changes: `docs/DESIGN.md`. In "Agent settings": the locked page (notice, fields
  off, values readable) and the model lists (known models, a set model outside
  them, "Other…" and its refusal without a name, the change of harness). In the
  hub table, the `/api/agents` row says known model names, not "to suggest".
- Check: `grep -n 'to suggest' docs/DESIGN.md` -> no line for `/api/agents`; then
  the gate commands below -> exit code 0
- Risk / rollback: none; text only.

## Gate commands

From `docs/sdlc/config.json`:

- `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`
- `cargo test --locked`

They embed the page but do not run its script, so a green gate says nothing about
AC1 to AC13. `page.mjs` is not part of the gate: it needs Chrome.

## Verification surface

- Verify drives the real page in a browser. It may run `page.mjs`, but needs a
  probe of its own as well: the script was written together with this plan.
- Not covered by the script: opening the native list by hand, keyboard use of the
  list, and the notice on
  the other pages that show it (Needs you, Machines, Add a repository, New
  ticket).
- For a run against the real server use a hub with a temporary `FACTORY_HOME`,
  never the operator's.
- Keep the computer's name out of saved screenshots.

## Follow-ups

None filed. Seen on the base, outside this ticket:

- Unsaved choices are cleared by the start of their key. Saving for project
  `shop` also drops unsaved choices for a project called `shop-x`; the same holds
  for roles named that way.
