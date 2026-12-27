# T-15 independent review

**Pass to Ship with two open minors.** No blockers or majors. Run `q-0152-r1`
reviewed `0e86ede2cc27712b3b00e1c3fbb95564c269ad8c` against
`1ddbd9553bea21132a9ae3286edfccd426539fc5`.

## Evidence and coverage

The recorded Verify verdict names the reviewed head. Its [report](verify.md)
tested build `be238cac0bb0a9cfe1cf4ae447f8075b3c0640e6`. The factory gate
record on that build passed lint and test. `git diff --exit-code be238ca
0e86ede -- . ':(exclude)docs/sdlc/t-15'` exited 0 with no output. The
review claim changed only status. Build ran on Claude Code and Review on Codex.

| Axis | Verdict | Evidence |
| --- | --- | --- |
| Correctness | Pass with r1 and r2 | Traced selection by index, draft keys, harness reset, validation and POST construction in `src/web/app.js:460-512`. In a two-role Chrome check, switching Plan to Codex and forcing a redraw kept Build's custom `beta-1`. Save showed two changes and sent `null` for Plan's model and `beta-1` for Build. |
| Scope | Pass | Outside T-15 artifacts the full diff changes only `src/web/app.js`, `src/web/app.css` and `docs/DESIGN.md`. It covers the five planned slices, including the shared click guard and the updated API description. Server checks, storage, dependencies and settings are unchanged. |
| Security | Pass | Model text goes through DOM text and value setters (`src/web/app.js:6-16,475-490`). Locked controls stay disabled, mutation buttons stay hidden and the existing keyed POST and refusal paths remain in use (lines 55-61, 494-512). The fixtures use disposable local origins. |
| Tests | Pass | The planned [42 checks](evidence/page.mjs) are unchanged since `1d94f7b`. The [base run](evidence/base.log) exposed 39 failures. The [independent probe](evidence/verify-browser.mjs) checks actual POST values, keyboard selection, contrast and widths. No existing checks were weakened. |
| Simplicity | Pass | Both model columns use one helper. The separate Other… flag leaves serialization in `entry`, and typing updates row marks and Save without replacing the button. No new build step or library. |

## Findings

### r1 · minor · Two retry choices can both read “same”

**Open** (`open: true`). `src/web/app.js:478-486,498` uses the empty
choice's label unchanged for a literal model of that name. The name passes
the syntax checks at `src/team.rs:84-97`.

In the Chrome fixture, choose Other… for Build's second try, Tab to the
field, type `same` and save. The fixture showed two entries labelled `same`,
`[text="same", value="", selected=false]` and
`[text="same", value="same", selected=true]`. Choosing the first and saving
posted `null` instead of the string `"same"`. The two choices work, but the
closed control gives no way to tell which is set. This requires an unusual
custom name. Qualify the literal label on a collision, keeping its value intact.

### r2 · minor · A narrow table scrolls away from the focused retry field

**Open** (`open: true`). `src/web/app.js:549-560` restores the main vertical
position and focuses with `preventScroll` after replacing the horizontally
scrollable table (`src/web/app.css:131`). It drops the table's horizontal offset.

In the project fixture at 390 × 900 CSS pixels, scroll to the second model,
choose Other…, focus its field and type `m-name`. Change the fixture board
and trigger a visibility refresh as in [page.mjs](evidence/page.mjs).
The table's horizontal offset fell from 392 to 0. The model column moved
from x=153–297 to x=545–689, beyond the table's right edge at 374.
The field still held focus, `m-name` and cursor position 6. Scrolling back
recovers it. Both controls stayed visible at 1280 px. Restore the table's
horizontal position on same-page redraws.

## Checks run during review

- `node --check src/web/app.js`, `cargo fmt --check` and
  `cargo clippy --all-targets --locked -- -D warnings` each exited 0.
- `cargo test` passed 126 unit, 12 CLI flow and 91 cycle tests, then exited
  101 with 14 of 15 Machines tests passing. A first parallel target retry
  reproduced a connection reset in `tests/machines.rs:469`. The backtrace
  points to the initial keyless POST at line 641. The test uses a raw TCP
  client and runs no dashboard code. The server and tests are unchanged.
  The case passed alone, then `cargo test --test machines -- --test-threads=1`
  and a fresh parallel `cargo test --test machines` each passed 15/15.
  `cargo test --doc` exited 0. The reset cause is unresolved. The full
  green run is [Verify’s](evidence/verify-gate.log).
- `node docs/sdlc/t-15/evidence/page.mjs` printed `all passed` (42 checks).
- `node docs/sdlc/t-15/evidence/verify-browser.mjs` printed
  `Independent browser checks passed.` Minimum contrast was 4.84:1.
  Both lists had 144 px for a widest measured name of 142 px.
  `factory api /api/agents | jq -c .models` matched the four Claude and
  nine Codex entries in the fixture.
- `git diff --check origin/main...0e86ede -- src docs/DESIGN.md` exited 0.
  The full check flagged only spaces after quote markers in the original
  ticket transcription.

## Residual risk

Chrome checks used isolated responses. No live settings were written. Other
engines, fonts and continuous visibility of a native popup during polling
remain unverified.

Two existing limits concern draft cleanup. The plan notes overlapping name
prefixes. Also, on both the base and candidate, delaying the first POST reply
by 1.8 seconds, saving a Plan effort change, then editing and leaving Build's
model field before the reply discarded that later draft. Only Plan was
posted. The existing success handler clears the whole scope
(`src/web/app.js:109,472`). This needs an edit during a pending write, outside
the ordinary refresh and refusal cases. A follow-up could clear only submitted
drafts that still match their submitted values.
