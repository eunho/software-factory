# T-10 independent verification

**Pass with one minor finding.** Tested pushed 692e47afe5c85f4f9df6e7a8e044c98960139419 against base 638c4f7. Only ticket artifacts changed during verification.

Evidence below is under `docs/sdlc/t-10/evidence/`. UI means `dashboard.log`, suite means `ac20.log`. Each log contains the command and output. For standalone probes, save the appended sources with the indicated names in a temporary directory d outside the checkout. Run from the worktree root with Chrome installed and playwright-core 1.66.1 in d for the browser drive. The token probe uses the built library. The suite ran in zsh with factory seat variables cleared.

| AC | Verdict | Evidence and observation |
|---|---|---|
| 1 | Pass | UI, sixth link, local alone with add form, then abe before zed |
| 2 | Pass | UI and suite machine_api_answers_from_stored_results_alone, states, destination and both times |
| 3 | Pass | UI, all six CLI tools matched, missing and signed-out fixes, clipboard equality. Suite covers machine fixes |
| 4 | Pass | UI, offline reason, old label, unchanged tools and reach time, all five other pages, new version on recovery |
| 5 | Pass | UI, exact offline object before and after restart with both probes held |
| 6 | Pass | UI and suite this_computer_gets_commands_without_ssh, matching tool names, no local SSH invocation or wrapper |
| 7 | Pass | ac7.log, no browser, two-second probe starts 62.22 s apart. Suite machine_serve_once_checks_nothing and daemon cycle |
| 8 | Pass | UI, held probes, five reads and two checks in 409 ms including 400 ms pause. Dispatcher success advanced while held. Suite covers ticket dispatch separately |
| 9 | Pass | UI, CLI and page additions and removal. Suite machine_removed_during_its_check_stays_removed checks disk and subsequent read |
| 10 | Pass | UI, same name with new destination unchecked. Suite also seeds mismatched id |
| 11 | Pass | UI, password destination refused without echo, valid add starts check. Suite exercises CLI rules |
| 12 | Pass | UI, confirmation, stored entry removed and close observed. Suite asserts -O exit |
| 13 | Minor v1 | UI, check time advanced on offline transition. Two local requests during held round gave one subsequent round. ac13.log shows timestamp precision limit |
| 14 | Pass | UI, missing key, wrong content type, seat and run refusals. Suite machine_actions_add_check_and_remove_under_the_page_key covers foreign origin and invalid requests. ac14.log tests nonlocal refusal |
| 15 | Pass | UI, locked list with unlock instructions and no machine actions or inputs |
| 16 | Pass | UI, selection at position 1 survived CLI addition and redraw, refusal preserved draft, success cleared both fields |
| 17 | Pass | UI, literal version and reason containing angle brackets, no injected elements. CLI fix strings matched rendered text |
| 18 | Pass | UI, CLI parity running and stopped, unchanged SSH log, destination absent from board, work, queue and events. ac14.log shows 401 and 200. notify.log finds no separate notify implementation in src |
| 19 | Pass | UI, damaged list unchanged, local card and file error. Suite checks rejected entry redaction and damaged or missing results |
| 20 | Pass | Suite, fmt and strict Clippy clean, 124 unit + 12 CLI + 85 cycle + 14 machines passed |
| 21 | Pass | ac21.log, reviewed design additions covering navigation, endpoint, action, timing, persistence and three operational limits |

## v1 · Minor · Open

Rapid checks can share the previous check time. In `evidence/ac13.log` three distinct completed versions have the same checked_at. At `src/machines.rs:1134` the timestamp comes from `src/util.rs:55-56` with whole-second precision. A user rechecking within that second cannot distinguish completions by time alone. Findings still update and longer intervals advance normally. Consider subsecond timestamps for machine results and a consecutive-check regression test.

## Scope

Used isolated homes, fake SSH and a local probe stand-in. No real remote host, external notification receiver or fix command was exercised. Nonlocal policy used the real handlers without exposing a listener. The held-round dispatcher had no tickets. The cycle tests used isolated tickets. Earlier harness runs needed a longer startup allowance, explicit cursor placement, unlocking the new port and moving the fake executable away from the socket directory. The final dashboard drive includes those corrections. The rapid timing probe uses the unshared connection fallback.
