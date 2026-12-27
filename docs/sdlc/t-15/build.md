# Build: T-15

All five slices of `plan.md` are built. The change is in `src/web/app.js`,
`src/web/app.css`, and `docs/DESIGN.md`. No Rust code, server answer, or
dependency changed.

## Slices

| Slice | Criteria | Commit | What changed |
| --- | --- | --- | --- |
| 1 | AC7 for "At once" | `a2aab6c` | Typing marks the row and the Save button in place instead of drawing the page again. Save works out the changed roles at the click. A refresh does not draw while a button is held down |
| 2 | AC4 to AC11, AC13 | `40a0721` | Both models are lists with the known models, a set or chosen model outside them, and "Other…" with a field for the name. "Other…" is a second key beside the model in `typed`; the suggestion lists are gone |
| 3 | AC12 | `5312b59` | Column widths and padding of the settings table |
| 4 | AC1, AC2, AC3 | `41a5228` | One notice for all pages that names the settings; one style for disabled lists, fields, and text areas |
| 5 | AC14 | `215bef2` | The page under "Agent settings", and the `/api/agents` row |

## Checks

On `215bef2`:

- `node docs/sdlc/t-15/evidence/page.mjs` -> `all passed`, 42 of 42, exit code 0
  (`evidence/build.log`). On the base 39 of them fail (`evidence/base.log`).
  The script was not changed.
- `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings`
  -> exit code 0
- `cargo test --locked`, its targets run side by side -> exit code 0 for each:
  126 unit, 12 `cli_flow`, 91 `cycle`, and 15 `machines` tests passed

The screenshots of the locked page, the unlocked page, the open "Other…" field,
and the fixed checks under "Add a repository" were looked at as well. They showed
one fault the script does not check, "At once" a few pixels too low, fixed in
`41a5228`.

## Findings fixed

None were open.

## For verify

- The checks above use recorded data. The page was not driven against a running
  hub.
- Not checked: opening the native list by hand, keyboard use of the list, a
  browser other than Chrome, and the notice on Needs you, Machines, Add a
  repository, and New ticket. They share the one notice.
- After a refused Save the message stays beside the button until the next Save,
  also once a name is typed. That is how every message on the page behaves.
