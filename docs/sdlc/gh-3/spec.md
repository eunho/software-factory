# GH-3: M1: Node foundation: config, step resolution, ledger and events

Child M1 of the map ticket #2 (`docs/sdlc/gh-2/spec.md` on the `gh-2` branch). ADRs 0001 to
0003 hold, and this branch now carries them.

## Problem

The factory exists only as the **Python factory**. On the operator's Windows machine its
ledger cannot even be imported (`No module named 'fcntl'`), so no factory command that touches
the ledger runs there. The rebuild on Node (ADR 0001) needs a foundation that later children
build on: the rule that governs the Node code, the config and the step table, the **Ledger**,
the **Event** stream with its **Notify hook**, and a command line. Each piece has to agree with
the Python factory, because both will share one factory home until M5.

## Outcome

The **Node factory** has an entry point, `node bin/factory.js`, that answers `steps`,
`ledger`, `events`, `pause`, `resume`, `project add` and `project list` on Windows, macOS and
Linux. For the same factory home and the same arguments, each command prints what
`bin/factory` prints and exits with the same code (**Parity**). The two implementations read
and write each other's config, ledger, events and pause files, and can append to the ledger at
the same time. The Python factory runs the whole cycle as before. The repo's rules, design and
README describe the Node runtime. The gate's test command runs the Node suite everywhere, and
the Python suite wherever Python can run it.

## Acceptance criteria

"Python" below is the Python factory's own CLI for the same factory home (`$FACTORY_HOME`): on
macOS and Linux `bin/factory`, on Windows the Python CLI with `fcntl` stubbed out (none of
these commands takes a lock; `prototype/pyfactory.py`). "Node" is `node bin/factory.js`.
"The same output" means the same stdout byte for byte and the same exit code.

**The step table**

- AC1: `steps --project P --risk high --attempt 3` gives the same output in Node and in
  Python for the same config. So does every combination of: no `--project`, or a project
  with its own `steps` and `risk_overrides`; `--risk` `low`, `medium`, `high`, or an unknown
  value (printed as `risk medium`); `--attempt` 1, 2, 3 and 5; the shipped defaults, a user
  config that overrides `steps`, `risk_overrides` and the ladders, and a config whose model
  or effort is off its ladder (it stays put).
- AC2: Config errors give the same output, with nothing on stdout and one line on stderr:
  - `steps --project nope` prints `factory: unknown project 'nope' (known: <names, sorted, or none>)`
    and exits 1.
  - A step naming an agent that does not exist prints `factory: step 'build' names unknown agent 'ghost'`
    and exits 1.
  - A user config that is not valid JSON exits 1, and the line starts with
    `factory: <path>: invalid JSON: ` (the parser's detail after it may differ).
  - A user config that is valid JSON but not an object prints `factory: <path>: expected a JSON object`.
  - A config shape that makes Python fail with a traceback, such as a project entry that is not
    an object, exits 1 in Node too, with one `factory: ...` line and no stack trace.
- AC3: **Family split.** For a config where review or verify shares build's family, Node's
  config check finds the same problems as Python's, worded the same and in the same order
  (scopes global then projects by name; risks `high`, `low`, `medium`; verify before review).
  Under `family_split: "error"` it fails with exactly Python's message:
  `author and judge share a family:` followed by one line per problem, indented two spaces,
  such as `global, risk high: review (claude) and build (claude) are both family anthropic`.
  Under `"warn"` it returns the same problems and logs each as a warning. The shipped
  defaults have no problem. `steps` on a config that breaks the split prints its table and
  exits 0 in both, because no M1 command runs this check (see the family-split decision).

**The ledger**

- AC4: `ledger`, `ledger --project P`, `ledger --ticket T` and `ledger --json` give the same
  output for the same ledger files. That includes these cases:
  - No records prints `no ledger records`.
  - A malformed line is skipped, with a warning on stderr, and the other records still print.
  - Records missing fields print empty cells.
  - Costs that fall exactly on a half round as Python rounds them: `0.125` prints `0.12` and
    `0.375` prints `0.38`.
  - A `duration_s` written as `120.0` prints `120.0`, one written as `60` prints `60`, and
    `--json` keeps `0.0` as `0.0`.
  - Non-ASCII text in `--json` is escaped as Python escapes it (`é` becomes `\u00e9`).
  - Costs are summed per ticket and per project per UTC day, across two days.
- AC5: A record appended by Node reads back in Python's ledger module as the same value, and
  a record Python appended reads back the same in Node. When a record has no `at`, Node fills
  it as `YYYY-MM-DDTHH:MM:SSZ`, and when it has no `host`, Node fills it from `FACTORY_HOST`,
  then the config's `host`, then the short host name. A record without `project` is refused
  and nothing is written.
- AC6: Writers in separate processes never break a line:
  - Four Node processes each appending 50 records of more than 2,000 characters at once
    leave 200 whole records. This holds on Windows, macOS and Linux.
  - On macOS and Linux, Node processes and Python processes (Python's own ledger module,
    with its lock) appending at once leave every record whole, and the count is the sum of
    what each wrote.

**Events and the notify hook**

- AC7: `events`, `events -n N`, `events -n 0` and `events --json` give the same output for
  the same events file. With no events file, both print nothing and exit 0.
  `events --follow` prints each event appended after it started, by either implementation,
  within 2 seconds, and keeps printing after the file has been rotated.
- AC8: For the same arguments, Node's emit writes one line with the same keys and values as
  Python's (`at` aside), for each kind of event: `step-started`, `step-finished`, `triage`,
  `answered`, `needs-you`, `reminder`, `done`, `failed` and `info`. Its message is the same
  text. For example:
  - `factory: app GH-1 needs you (question, 2 questions). https://x/1 Answer on the issue, or run: factory approve app 1`
  - `factory: app GH-1 needs you.` when there is no detail, with no `()`.
  - `factory: the factory failed: boom` when there is no project or ticket.

  The file is renamed to `events.jsonl.1` once it is past 5,000,000 bytes. Emitting never
  fails the caller.
- AC9: The notify hook runs `notify.command` only for the event kinds listed in
  `notify.events`, and a `reminder` counts as `needs-you`:
  - A list runs as an argv. A string means `[command, "{message}"]`.
  - `{message}`, `{event}`, `{project}`, `{ticket}`, `{url}` and `{ref}` are substituted.
  - There is no shell, and stdin is empty.
  - A missing binary, a non-zero exit, or a command still running when the timeout ends
    (20 s; the test may shorten it) is logged. The command is stopped, the event is still
    recorded, and emit returns normally.

**Pause, resume and projects**

- AC10: `pause` and `resume` give the same output and leave the same files:
  - `pause` writes the pause file with `since` and `host`, prints
    `paused: dispatch starts nothing new (<path>)` and exits 0. The Python factory then
    treats dispatch as paused.
  - `resume` removes the pause file and the breaker file. It prints `pause lifted`,
    `breaker cleared (<reason>)`, both joined by `; `, or
    `nothing to resume: not paused, breaker not tripped`.
  - A breaker that Python tripped is cleared by Node with its reason. A breaker file that
    cannot be read gives the reason `breaker tripped`.
- AC11: `project add app --repo o/app --path DIR [--tracker github|local]` gives the same
  output, and the config file it writes loads in each implementation as the same value:
  - It writes `{repo, path, tracker}` (tracker `github` by default) into
    `$FACTORY_HOME/config.json`. Every other key of the file and of an existing `app` entry
    is kept.
  - `DIR` is stored as an absolute path with symlinks resolved, or verbatim when it starts
    with `~`.
  - It prints `project app: o/app at <path> (<tracker>) -> <config path>`.
  - A `DIR` that is not a git checkout adds `warning: <path> is not a git checkout` on
    stderr, and the command still exits 0.
  - A missing `--repo` or `--path`, or another tracker, exits 2 and writes nothing.

  `project list` gives the same table, or
  `no projects (add one with: factory project add <name> --repo owner/name --path DIR)`.

**The command shell**

- AC12: The entry point behaves as the Python one does around the commands:
  - `node bin/factory.js --version` prints `factory 0.1.0`, which is what Python prints.
  - It works from any working directory, and on macOS and Linux through a symlink.
  - With no command it prints usage and exits 2. `project` with no subcommand prints usage
    naming `add` and `list` on stdout and exits 2.
  - A bad argument (`steps --attempt x`) exits 2 with a usage error on stderr.
  - A command the Node factory does not have yet (such as `run`) exits 2. Its stderr says
    the command is not in the Node factory yet and to use `bin/factory`.
  - `-v` and `-vv` are accepted.
  - When stdout is closed early (`events -n 100 | head -1`), the command ends quietly, with
    nothing on stderr.
- AC13: Timestamps:
  - Every timestamp Node writes has the form `YYYY-MM-DDTHH:MM:SSZ`.
  - Reading behaves as Python does. A record at `2026-11-12T01:30:00+02:00` counts toward
    2026-11-11.
  - A record at `2026-11-12 23:30:00` has no offset, so it is taken as UTC and counts toward
    2026-11-12, whatever the machine's time zone (run with `TZ` set to a zone east of UTC).
  - A record with an invalid `at` counts toward no day.

**Shared home, gate and docs**

- AC14: The Python factory keeps working. No Python file changes. The Python suite passes on
  Linux as it does today (213 tests, 1 skipped: `evidence/python-tests-wsl.txt`), including
  the test that compares `DESIGN.md`'s config block with the shipped defaults.
- AC15: The gate's test command is in the landed config. All its other values are those
  approved on gh-2. Run with `bash -c` from the repo root, it behaves like this:
  - On Windows (Git Bash) it runs the Node suite and prints a line saying the Python suite
    was skipped.
  - On macOS and Linux with `python3` it runs both suites.
  - It exits non-zero when either suite fails.
  - The Node suite passes with a `PATH` holding only node, git and the shell's own tools.
    No agent, `gh` or `hc` is needed, so it runs offline and spends nothing.
- AC16: The docs describe the Node factory:
  - `AGENTS.md` carries the approved Node rule word for word in place of "No third-party
    dependencies". The standard-library rule now names only the Python package, until M5
    removes it. Its "before finishing" command is the gate's test command.
  - `DESIGN.md` states the same rule. It describes the Node runtime and its entry point, and
    lists the Node files in Layout beside the Python ones. Its ledger section says how a Node
    writer stays safe without the file lock. Its config block still equals the shipped
    defaults, and a Node test checks that too.
  - `README.md` lists Node 24 or later as a prerequisite for the Node entry point and shows
    the M1 commands through it.
  - The Node package declares no runtime dependency yet and commits its lock file.

## Verification plan

The CLI rows are checked by comparison: verify runs Python and Node on one temp factory home
with `FACTORY_HOST` fixed, and compares stdout bytes and exit codes. On Windows, Python is
`python -I docs/sdlc/gh-3/prototype/pyfactory.py <repo> <args>`. Linux runs happen in WSL
(Ubuntu, Python 3.14 with `fcntl`, which already passes the Python suite here). WSL has no
Node, so verify unpacks an official Node 24 Linux binary into the WSL user's home; this needs
no sudo. No scripted driver beyond these commands is needed, so no `sdlc-verify-setup` slice.

| Criterion | Surface | How it is proved |
|---|---|---|
| AC1 | CLI | Write each config, run `steps` with each flag combination in both, then diff stdout and exit codes. Expect no difference on Windows and on Linux. |
| AC2 | CLI | Run each error case in both. Expect exit 1, empty stdout and the same stderr line, except the invalid-JSON detail after `invalid JSON: `. The traceback case: Node prints one line with no `at ` stack frames. |
| AC3 | library (node:test) | Use the ported family-split tests: the default config, a review violation (3 problems), a project's one risk level (1 problem), and warn mode. Assert the error message against the literal Python text. Then run `steps` on a broken config in both: exit 0, same table. |
| AC4 | CLI | Seed a ledger with a malformed line, 0.125 and 0.375 costs, `120.0`, `60` and `0.0` durations, `é`, and two UTC days. Run the four `ledger` forms in both and diff. |
| AC5 | library + Python | Node appends records; `python -c` reads them with Python's ledger module and prints equality. Python appends (on Linux); Node reads. A record without a project is refused. |
| AC6 | library (node:test), Windows and Linux | Ported concurrent-writer test: 4 Node processes × 50 records. On Linux also 2 Node + 2 Python writers. Count and parse every line. |
| AC7 | CLI | Seed events from both implementations and diff the `events` forms. Start `events --follow` in Node, emit from Python and from Node, and read both lines within 2 s. Force a rotation and emit again. |
| AC8 | library (node:test) + Python | Emit each event kind with the same fields from both and compare the records without `at`. Assert the literal message texts above. Rotation: write a file just over 5,000,000 bytes, emit, then expect `.1` and a fresh file. |
| AC9 | library (node:test) | Use a notify command that appends its argv to a file: only the listed kinds ping, a reminder pings as needs-you, and the string form works. Then a missing binary, `exit 3`, and a sleeper with a 1 s timeout: each is logged, the event is recorded, and emit returns. |
| AC10 | CLI | `pause` in Node, then Python's `is_paused()` is True. `resume` in both, after a breaker written by Python, a corrupt breaker file, and no state. Diff output and the files left. |
| AC11 | CLI | `project add` in Node with a real checkout, a symlinked path (Linux), `~/nowhere`, a non-checkout, an existing entry with extra keys, and bad flags. Python loads the file to the same value. Diff `project list` in both. |
| AC12 | CLI | Run `--version` from `/` and a temp dir, through a symlink (Linux), with no command, `project`, `steps --attempt x`, `run app 1` and `-vv steps`. Run `events -n 100 \| head -1` with `set -o pipefail`: exit 0 and empty stderr. |
| AC13 | CLI + library | Seed the AC13 timestamps and run `ledger` with `TZ=Asia/Seoul` in both. Expect the same per-day table. Check that `at` values Node writes match `^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$`. |
| AC14 | Python suite (Linux) | `git diff --stat origin/main -- '*.py'` is empty. In WSL, `python3 -m unittest discover -s tests` gives OK. |
| AC15 | gate command | Run `bash -c "<commands.test>"` in Git Bash (Node suite plus the skip line, exit 0) and in WSL (both suites, exit 0). Then add one failing assertion to each suite in a scratch copy: non-zero both times. Run again with `PATH` cut down to node, git and coreutils (and python3 on Linux): still green. |
| AC16 | docs | Read AGENTS.md, DESIGN.md and README.md against the criterion. The Python `test_defaults_match_design` and its Node twin both pass. `npm ls --omit=dev --all` lists no packages. `package-lock.json` is tracked. |

## Decisions

"Evidence section N" refers to `evidence/define-probes.txt`. Its section 8 shows Python's
output for the AC4 and AC13 ledger cases and for the AC2 and AC3 config errors.

- **The family-split done-when is met at the config module** (Q1, approved by the operator
  on 2026-11-18). The ticket says "A family-split violation exits 1 with the same message",
  but no M1 command runs that check: Python's `steps` prints its table and exits 0 on a
  broken split, and only `run` (M2) and `serve` (M4) refuse to start. M1 meets it this way.
  Node's family-split error equals Python's message word for word, tested at the config
  module (AC3). The CLI path that turns any config error into `factory: <message>` and exit 1
  is proven by AC2. Node's `steps` keeps Python's exit 0 on a broken split. M2 shows the
  exit 1 end to end through `run`.
- **Entry point.** `node bin/factory.js <command>` runs from any directory, with the package
  as ES modules. It refuses to start on Node older than 24, with one line naming the version
  it found. M5 makes `bin/factory` run it.
- **One copy of the defaults.** Node reads the same shipped defaults file and the same
  `$FACTORY_HOME` (`~` expanded; empty means `~/.factory`) as Python. It applies the same
  merge order and the same project merge keys.
- **What parity covers.** It covers stdout byte for byte and the exit code, for the seven
  commands and `--version`. Stderr matches for the error lines in AC2 and the warnings in
  AC4 and AC11. Two texts are Node's own: argument-error and help text, which argparse
  formats, and the parser's detail after `invalid JSON: `. Log lines keep Python's shape,
  `LEVEL name: message`, with `-v` for info and `-vv` for debug.
- **Numbers print from their JSON source.** Node 24 gives a `JSON.parse` reviver the source
  text of each number (evidence section 3). The CLI uses it so that a number prints as
  Python prints the int or float it read: `120.0` stays `120.0`, and costs are formatted to
  two places with Python's round-half-even on the exact binary value (`0.125` gives `0.12`,
  where JavaScript's `toFixed` gives `0.13`: evidence section 2). The `--json` outputs use
  Python's serialization: `, ` and `: ` separators, non-ASCII escaped, keys in file order
  for `ledger`, and keys sorted for `events`.
- **Messages quote as Python does.** A message that quotes a name uses Python's repr form
  (`'nope'`, `None`), so the error lines match.
- **Ledger writes.** Node appends each record in a single append-mode write of the whole
  line, and takes no file lock. The standard library has no `flock` (evidence section 4), and
  a native addon would be a new dependency. A single append-mode write is atomic against
  other appenders on Windows (six processes, 1,800 lines of 5 KB, none broken: evidence
  section 5) and on local macOS and Linux filesystems. Python also writes each line in one
  append-mode write, so its lock only orders Python writers, and the two mix safely. The
  Python factory cannot run on Windows (evidence section 6), so mixed writers occur only on
  macOS and Linux. `DESIGN.md`'s "Writers take an exclusive file lock" is reworded to say
  this.
- **Records are written as each implementation writes them.** Ledger lines from Node are
  compact JSON with keys in the given order (`at` and `host` first). That is Python's format,
  except that a whole-number float is written `0` rather than `0.0`. Event lines are
  serialized exactly as Python serializes them.
- **Notify without a shell, everywhere.** On Windows the command must resolve to an
  executable on `PATH`. `hc` is `hc.exe` here (evidence section 7). A batch file fails to
  start, and that failure is logged like any notify failure. No shell means a message can
  never be read as shell syntax.
- **Errors.** A config error prints `factory: <message>` and exits 1. Any other unexpected
  error also prints one line and exits 1, where Python prints a traceback; the stack shows
  only with `-vv`. A command from a later child exits 2 and points to `bin/factory`.
- **No runtime dependency in M1.** None is used yet. Each of the four allowed by ADR 0001
  arrives, pinned exactly, with the first child that uses it. The lock file is committed from
  the start.
- **The gate's test command** runs the Node suite, then the Python suite only where `python3`
  can import `fcntl`, which means macOS and Linux. Anywhere else it prints that the Python
  suite was skipped. It is plain bash, because the gate runs checks with `bash -c` (Git Bash
  on Windows), and npm would run scripts through `cmd.exe` there.
- **Docs.** The approved rule text replaces "No third-party dependencies" in `AGENTS.md` and
  in `DESIGN.md`. The "standard library only" note stays on the Python package alone until
  M5 deletes it. Editing `DESIGN.md` must keep its config block equal to the shipped
  defaults, which a Python test checks.
- **Landed by this define run.** `GLOSSARY.md` and ADRs 0001 to 0003 came over from `gh-2`
  unchanged, and the glossary gained the terms this spec uses: Python factory, Node factory,
  Parity, Ledger, Event, Notify hook, Family split, Escalation. `docs/sdlc/config.json` came
  over with gh-2's test command, which gh-2 ran once. Build changes only `commands.test`
  (AC15). `main` has no config, so the gate judges this branch by its own copy. That copy is
  an addition, not a change to a protected path.

## Seams

- **The CLI**: spawn the Node entry point with argv, a temp `FACTORY_HOME` and
  `FACTORY_HOST=testhost`, then read stdout, stderr and the exit code. This is the seam of
  the Python CLI tests, which call `cli.main`. The ported scenarios come from `test_cli`
  (steps, project, ledger, config error, launcher) and `test_extras` (the events command).
- **The config module**: load, effective config, resolve a step, and check the family split.
  The scenarios come from `test_config`.
- **The ledger module**: append, read, filter and the summaries, including the multi-process
  writer test. The scenarios come from `test_ledger`.
- **The events module**: emit, message, notify, read and follow. The scenarios come from
  `test_extras` (EventsTest).
- Time formatting and parsing are tested through the ledger's day sums and the `at` field.

## Out of scope

- Every other command (`run`, `add`, `approve`, `logs`, `takeover`, `project init`, `doctor`,
  `serve`, `status`, `service`, `_exec`) and everything that writes run records. Those are
  M2 to M4.
- Changing any Python file, and byte parity of argparse's usage and help text.
- Installing any of the four dependencies.
- Follow-ups, proposed:
  - **M2 decides the number format of the ledger fields it writes.** Python writes
    `cost_usd` and `duration_s` as floats, so `ledger` prints a whole duration as `120.0`.
    A Node writer that keeps that form keeps the table identical whichever implementation
    ran the step. M1 writes no run records, so it does not need it.
  - **A CI workflow running the Node suite on Windows, macOS and Linux** (already proposed
    on #2). Until it exists, the Linux proof runs in WSL on the operator's machine, and
    macOS is unproven by a run.

## Assumptions

Each is logged in `decisions.tsv`. The operator approved the spec with them on 2026-11-18
("approved" in `answers.md`).

1. **The entry point is `node bin/factory.js`.** It is the shortest name that runs on all
   three platforms with no launcher script. `bin/factory` stays Python's until M5.
2. **Parity is stdout byte for byte plus the exit code**, with argparse's own texts and
   JSON parser details excepted. Reason: the ticket asks for "the same output", and those
   two texts come from Python's libraries, not from the factory.
3. **Numbers print from their JSON source text**, because Python prints `0.0` and `120.0`
   where a JavaScript number would print `0` and `120`, and every real ledger record has
   float durations.
4. **The ledger takes no lock in Node, and Python keeps its own.** Reason: there is no lock
   in Node's standard library, and one append-mode write per line is already what keeps
   lines whole (evidence 4 to 6).
5. **No runtime dependency is added before the first child that uses one.** Reason: the
   rule names what may be added. An unused pinned package is review and update work for
   nothing.
6. **A command that is not ported yet exits 2 and points to `bin/factory`.** Reason: Python
   exits 2 for an unknown command, and the pointer saves the operator a lookup.
7. **Notify runs without a shell on Windows too**, so a batch-file command fails and is
   logged. Reason: no shell means no injection through a message, and the one documented
   command, `hc`, is an executable.
8. **Linux evidence comes from WSL with a user-space Node 24 binary.** Reason: no CI exists,
   and WSL here already runs the Python suite green. macOS has no run until CI exists.
9. **This define run lands the glossary, the ADRs and the config.** Reason: glossary and ADR
   changes are define's to write, and the contract has the first run in a repo write the
   missing config on the ticket branch.

## Open questions

None. Q1 (how M1 meets the family-split done-when) was answered "approved" on 2026-11-18,
which accepted its recommendation, and is now a decision.
