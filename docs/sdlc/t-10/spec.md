# Show machines on the dashboard

## Problem

A person can name other machines and check them with `factory machine`, but the
dashboard shows none of this. To learn that a machine went offline or lacks a
tool, they must remember to run `factory machine check` in a terminal.

## Outcome

The dashboard has a **Machines** place. It shows this computer and each added
machine, whether it is online, when it was last reached, and what the check
found, with the command that fixes each gap. A person can add, remove, and
re-check machines there. The hub does the checking by itself.

## Terms

- **Round**: one check of this computer and every listed machine, by the hub.
- **Online**: the latest check reached the machine (`reachable` is true in the
  check report). This computer is always online.
- **Offline**: the latest check did not reach it, whatever the reason.
- **Last reached**: the time of the latest check that found it online.
- **Last findings**: the tool list of the latest check that returned one.

## Acceptance criteria

### The place

- AC1: The navigation has a sixth place, **Machines** (`#/machines`). It lists
  this computer first, marked as such, then each added machine by name, sorted.
  With no added machine it lists this computer and offers the add form.
- AC2: Each entry shows its name (and, for an added machine, its destination),
  `online`, `offline`, or `not checked yet`, the time it was last reached or
  "never reached", and the time of the latest check.
- AC3: For each entry with findings, every tool `factory machine check` reports
  is shown with installed or missing, its version or sign-in state, and, when it
  is missing or not signed in, the fix command, which can be copied. A problem
  of the whole machine (`problem`, `fix` in the check report) is shown the same
  way.
- AC4: When a machine that was reached before goes offline, the next round shows
  it as offline with its current problem and fix, and still shows its last
  findings and last reached time, labelled as old. When it comes back, the next
  round shows the new findings and it is online again. Every other place on the
  page works as before throughout.
- AC5: Last reached and last findings survive a hub restart. Right after a
  restart they are shown with their times, before the first round ends.

### This computer

- AC6: This computer is checked for the same tools by the same probe, run
  locally. No `ssh` runs for it, and its fix commands are plain commands for a
  terminal here, without an `ssh` wrapper.

### Checking

- AC7: While `factory serve` or the daemon runs, the hub checks on a thread of
  its own without anyone opening the page: a first round at start, then a round
  about 60 seconds after the previous one ends. `serve --once` checks nothing.
- AC8: No page request waits for a check. With a machine that does not answer,
  `GET /api/machines`, the other `GET` paths, and the machine actions answer
  without waiting for `ssh` to reach or give up on a machine, and ticket
  dispatch goes on as before.
- AC9: A machine added by the page or by `factory machine add` appears on the
  next page refresh as `not checked yet` (or already checked). A removed one
  disappears on the next refresh, and a check that was running when it was
  removed does not bring it back.
- AC10: Stored results belong to a name and destination. A machine removed and
  added again under the same name with another destination shows none of the
  old results.

### Forms and actions

- AC11: An add form (name, destination) adds a machine under the same rules as
  `factory machine add`. The hub starts a round right after it. A refusal is
  shown beside the form and never repeats the destination.
- AC12: Each added machine has **Remove**, which asks to confirm, does what
  `factory machine remove` does (the shared connection ends too), and drops the
  stored results.
- AC13: Each entry, this computer included, has **Check again**. It returns at
  once and the hub checks without waiting for the minute. The entry's latest
  check time moves when the result arrives. A press while a round is running
  leads to one more check after it, not to overlapping checks of one machine.
- AC14: `POST /api/do/machine` with `{"name", "to": "add"|"remove"|"check",
  "destination"?}` does these under the existing action guard: it needs the page
  key, JSON, and the hub's own origin, and a hub that listens beyond this
  machine refuses it. `factory api --do machine` behaves as for other actions
  and stays refused to seats and runs. An unknown `to` or unknown name is
  refused.
- AC15: When the buttons are locked, the list is still shown, the forms and
  buttons are not, and the page says how to unlock, as elsewhere.
- AC16: Text typed in the add form, and the cursor, survive the page's
  refreshes. A successful add clears the form; a refused one keeps it.

### Safety, tests, documents

- AC17: Everything that comes from a remote machine or from `ssh` (versions,
  reasons, paths inside fix commands) is put on the page as text nodes only.
- AC18: `GET /api/machines` returns this computer and the added machines with
  the fields above from stored results only, and never runs `ssh`. `factory api
  /api/machines` prints the same, with or without a running hub. It asks for the
  token where other `/api/` reads do. Destinations do not appear in
  `/api/board`, events, queue items, or notify lines.
- AC19: When `machines.json` cannot be read or parsed, the Machines place says
  so, naming the file without quoting it, still shows this computer, and leaves
  the file as it is. A stored entry that breaks a rule is shown as refused,
  without its destination. A missing or damaged results file is treated as no
  results.
- AC20: Offline tests (fake `ssh` through `FACTORY_SSH_BIN`) cover the hub's
  `/api/machines` answer, the three actions with their refusals, an offline
  machine keeping its last findings across a reload, and remove during a check.
  `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, and
  `cargo test --locked` pass.
- AC21: `docs/DESIGN.md` describes the Machines place, `/api/machines`, the
  `machine` action, the hub's check thread, the stored results file, and the new
  known limits.

## Must stay the same

- `factory machine add|list|remove|check`: arguments, output, JSON, exit codes,
  and who may run them. `machines.json` keeps its shape.
- Every `ssh` option, the time limits, the jump-host refusal, and that nothing
  can prompt. Fix commands are shown and never run.
- The other places, actions, and hub threads. `/api/board` and `/api/work`.
- No new dependency; the page stays plain JavaScript with its current CSP.

## Non-goals

- Projects, tickets, or agents of other machines (issues 8 and 9).
- Running anything on a machine beyond the existing check, or running a fix.
- Editing or renaming a machine, a setting for the check interval, history of
  past checks, and notifications or "Needs you" items when a machine goes
  offline.
- Changing `factory machine check` to use or update the hub's stored results.

## Decisions and assumptions

| Decision | Why | Authority |
| --- | --- | --- |
| Add and remove stay a person's; the page key guards them | Same rule as the CLI and other actions | triage brief, DESIGN (Actions, Machines) |
| Online means reached; every unreached state is offline with its reason | The ticket asks for two states; the reason keeps the difference visible | factory default |
| Last reached and last findings are kept in a file under `$FACTORY_HOME`, separate from `machines.json` | Survives restarts; the list keeps its shape | triage brief |
| This computer uses the same probe without `ssh` | "what `factory machine check` found" for every entry | triage brief |
| The interval counts from the end of a round | A slow round never overlaps the next | factory default |
| One `machine` action with `to`, one `/api/machines` read | Follows the `project` and `ticket` actions | factory default |
| Through `factory api --do`, `check` only asks: a running hub covers it in its next round | That process has no check thread; matches "a running hub sees an action at its next poll" | DESIGN (command line) |
| Not rated high risk | Reuses the existing check and action guard; no new secret, login, or migration | factory-decide |

## Open questions

None.

## Follow-ups

- Known limits to record in `docs/DESIGN.md`: the hub uses its own environment,
  so a daemon without the person's ssh agent can show "sign-in refused" where a
  terminal check succeeds; a custom `ProxyCommand` now runs about once a minute;
  the shared connection to a reachable machine stays open while the hub runs.
- Issues 8 and 9: projects of other machines.
