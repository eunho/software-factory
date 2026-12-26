# Plan: t-10

## Approach

Build from the stored results outward: a results file and a read, then the
hub's check thread that fills it, then the action, then the page. All Rust
logic stays in `src/machines.rs`; `hub.rs`, `actions.rs`, and `app.js` get thin
callers. Each slice updates `docs/DESIGN.md` for what it adds.

### Design

**Results file** `$FACTORY_HOME/machine-checks.json`, written with
`util::write_json` under its own lock `machine-checks.json.lock`:

```
{"here": Stored?, "machines": {"<name>": Stored}}
Stored = {id, checked_at, reachable, reached_at?, problem?, fix?, tools, tools_at?}
```

- `id` is `util::hash_str("<name>\n<destination>")`, as the socket name is. A
  stored entry counts only when its `id` matches the listed one (AC10).
- A result with tools replaces `tools` and `tools_at`. A result without keeps
  both. `reached_at` moves only when `reachable`. Findings are old when
  `tools_at != checked_at` (AC4).
- A missing or damaged file is empty (AC19).
- `Tool.name` and `Tool.signed_in` become `String` so results can be read back.
  The `check --json` output does not change.

**Recording.** Each machine's result is recorded as it arrives, not at the end
of the round, so one silent machine does not hold back the others. Recording
takes the results lock, reads the list again, drops a result and a stored entry
whose name and `id` are no longer listed, and, after releasing the lock, closes
the shared connection of a result dropped that way (a check may have reopened it
after `remove`). `remove` changes the list first and then drops the stored entry
under the results lock, so either order ends clean. An unreadable list drops
nothing.

**This computer** (AC6). The same `probe_script(TOOL_FOLDERS)` runs through
local `sh -s` with `within` and `CHECK_LIMIT`. The fix builders take
`Option<&str>` as destination; `None` gives the plain command, keeping the
`env PATH=...` prefix, with no `ssh` wrapper. It is always online; a probe that
does not finish is its `problem`.

**View** (`GET /api/machines`):

```
{"machines": [{here, name, destination?, refused?, state: "online"|"offline"|"unchecked",
               checked_at?, reached_at?, problem?, fix?, tools, old}], "error"?}
```

Built from `list()` joined with the results file, so it never runs `ssh` and a
removed machine never appears. This computer comes first (`here: true`, `name`
is the host name). `list()` is already sorted. An unreadable list sets `error`
(the existing `load` messages name the file and do not quote it) and still
returns this computer.

**Check thread.** In `hub::serve`, after the `once` return, one more thread of
the same form as the issues and update threads: `machines::round(paths)`, then
wait `machines::EVERY` (60 s) or until `machines::WAKE.swap(false)`. One thread
means rounds never overlap; presses during a round leave the flag set and
collapse into one more round (AC13). `check again` checks every machine, which
meets AC13 with no per-machine scheduling.

**Action** `machine`: `{name, to: add|remove|check, destination?}`. The empty
`name` means this computer, which no safe name can be. `add` and `remove` call
`machines::add` and `machines::remove`; `check` refuses an unsafe or unlisted
name. `add` and `check` set `machines::WAKE`. Through `factory api --do` there
is no thread to wake, so a running hub covers it in its next round.

### Test seam for this computer

A test that runs `serve` or a round must not run the host's tools. Set `SHELL`
to a stand-in: for the probe call (`-lc 'exec sh -s'`) it reads its input and
prints `@factory@` lines ending in `@factory@ end`; for anything else it runs
`exec /bin/sh "$@"`, because tmux in the cycle tests also uses `SHELL`. Stubs on
`PATH` alone are not enough, since a macOS login shell reorders `PATH`. The
tests in `tests/cycle.rs` that start `serve` or the daemon (near lines 3046 and
3626) need the same stand-in once the check thread exists.

## Slices

### Slice 1: `/api/machines` answers from stored results
- Criteria: AC2 (data), AC5, AC10, AC18, AC19
- Changes: `src/machines.rs` (results file types and load, view, `Tool` field
  types); `src/hub.rs` (the `GET` arm); `tests/machines.rs` (with a written
  results file: times and findings shown, other destination shows none, damaged
  file, unreadable list, refused entry, no `ssh` call, no destination in
  `/api/board`); DESIGN hub table and Machines section.
- Check: `cargo test --locked --test machines` -> pass, the fake `ssh` log stays
  empty.
- Risk / rollback: low; a new read only. Revert the commit.

### Slice 2: a serving hub checks every machine and this computer
- Criteria: AC4, AC6, AC7, AC8, AC9 (CLI add and remove), AC10
- Changes: `src/machines.rs` (`round`, `record`, `EVERY`, `WAKE`, local probe,
  `Option` destination in the fix builders, a per-result callback in the check
  so `check_with` and `round` share it, `remove` drops the stored entry);
  `src/hub.rs` (the thread); `tests/machines.rs` (start `serve` on a free port:
  first round with no page request; a machine turned offline keeps findings and
  `reached_at` across a restart; `GET` answers at once while a fake `ssh` hangs;
  remove during a check stays removed and unstored); `tests/support/machines.rs`
  (local fix commands carry no `ssh`); `tests/cycle.rs` (the `SHELL` stand-in);
  DESIGN.
- Check: `cargo test --locked machine` and `cargo test --locked` -> pass;
  `serve --once` makes no `ssh` call and writes no results file.
- Risk / rollback: the riskiest seam (threads, locks, tests touching the host).
  `factory machine check` must give the same output: the existing tests stay
  unchanged apart from added ones. Revert the commit.

### Slice 3: add, remove, and check through `POST /api/do/machine`
- Criteria: AC9, AC11 to AC14
- Changes: `src/actions.rs` (the `machine` arm and its body type);
  `src/machines.rs` (the existence check for `check`); `tests/machines.rs` (over
  HTTP with the page key: each action, an immediate round after `add` and
  `check`, refusals for no key, wrong origin, unknown `to`, unknown name, bad
  destination that is never repeated, `api --do` refused to a seat);
  DESIGN actions table.
- Check: `cargo test --locked --test machines` -> pass.
- Risk / rollback: low; reuses the guard and the CLI functions. The
  beyond-this-machine refusal is already covered for every action in
  `src/actions.rs`. Revert the commit.

### Slice 4: the Machines place
- Criteria: AC1 to AC4, AC11 to AC13, AC15 to AC17
- Changes: `src/web/app.js` (icon, sixth rail entry, `PAGES.machines`, the
  `/api/machines` request in `details()`; `field` names `machine-name` and
  `machine-destination`, cleared with `forget('machine-')` only on success;
  `button` with a confirm for Remove; `command()` for every fix; `unlock()` and
  no forms when locked; text nodes only through `h`); `src/web/app.css` only if
  the entries need it; DESIGN (six places).
- Check: `node --check src/web/app.js` if node is present, `cargo test --locked`,
  then drive the page as below -> each listed state is seen.
- Risk / rollback: page only. Revert the commit.

### Slice 5: documents and gates complete
- Criteria: AC20, AC21
- Changes: `docs/DESIGN.md` (module map, home layout for the results file, the
  check thread, and the spec's known limits: hub environment and ssh agent,
  `ProxyCommand` about once a minute, shared connection held open while the hub
  runs; also that `factory api --do machine check` waits for the hub's round).
- Check: `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked` -> exit 0.
- Risk / rollback: none beyond the earlier slices.

## Verification surface

Run the built binary with a temporary `FACTORY_HOME` and `HOME`,
`FACTORY_SSH_BIN` set to a fake `ssh` whose answer can be switched (ready,
missing tools, unreachable, hang, markup in a version and reason), and the
`SHELL` stand-in. `factory serve` on a free port; open the page through
`$FACTORY_HOME/state/open.html` (made by `factory open`, or the key from
`state/page.key` in the address as `#key=`) with `agent-browser`. Capture: the
list with this computer first; add, refused add, typing kept across refreshes;
online to offline with old findings and back; copy of a fix; Remove with its
confirm; Check again; locked browser; markup shown as text; the other places.

## Gate commands

```
cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

## Follow-ups

- Issues 8 and 9: projects of other machines.
