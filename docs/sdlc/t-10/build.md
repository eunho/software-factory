# Build: t-10

## Slices

| Slice | What | Proof |
| --- | --- | --- |
| 1 | `machine-checks.json` and `GET /api/machines` from stored results | `machine_api_answers_from_stored_results_alone` (red first: `not found`) |
| 2 | the hub's round on its own thread, this computer without `ssh`, `remove` drops results | `machine_hub_checks_by_itself_and_keeps_findings_of_an_offline_machine`, `machine_removed_during_its_check_stays_removed`, `machine_serve_once_checks_nothing`, `this_computer_gets_commands_without_ssh` |
| 3 | `POST /api/do/machine` (add, remove, check) | `machine_actions_add_check_and_remove_under_the_page_key` (red first: 404) |
| 4 | the Machines place in `src/web/app.js` and `app.css` | `node --check src/web/app.js`; page drive below |
| 5 | `docs/DESIGN.md`: page, API, action, check thread, results file, module map, home layout, known limits, tests | gates below |

## Gates

- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`: clean.
- `cargo test --locked`: 235 passed, 0 failed (124 unit, 12 CLI flow, 85 cycle,
  14 machine).

## Page drive

A built `factory` with a temporary `FACTORY_HOME` and `HOME`, a stand-in `ssh`
and login shell, driven in headless Chrome over its debugging protocol
(`agent-browser` is not installed here). Seen:

- this computer listed first and online; add form below it;
- a destination with a password refused, the text not repeated, both fields kept;
- the typed text and cursor kept across refreshes; the form cleared after a
  good add;
- markup in a version and in an `ssh` reason shown as text, no element made;
- Check again: offline with the reason and old findings, then online again;
- Copy on a fix command; Remove with its confirm;
- Home, Needs you, Work, Projects, and Agents still draw; no page errors;
- with no page key: the list, no forms or buttons, and how to unlock.

## Differences from the plan

- A stored result keeps an `old` flag instead of `tools_at`: two checks in the
  same second would have made the times equal for findings that are old.
- `view` gives a refused entry its problem and fix without waiting for a check.

## Notes for verify

- `factory open` starts a background hub. A drive or test that uses it must
  stop that hub (`factory daemon stop`).
- Tests that serve a hub set `SHELL` to a stand-in, so no host tool is run.
