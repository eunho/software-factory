# Plan: gh-3

## Approach

The Node factory grows as its own tree beside the Python package: `bin/factory.js`, then
`src/*.js` modules that mirror the Python modules they port one to one (`config`, `timeutil`,
`ledger`, `events`, the pause and breaker part of `daemon`, `cli`). One more module,
`src/pyjson.js`, reproduces Python's `json` and `str()` output, because nearly every parity
row depends on how Python prints a value (`120.0`, `0.12`, `é`, `'nope'`, `None`).
Slice 1 lays down the harness first: the package, the gate's test command and the Node rule.
From then on every slice is judged by the same command the gate runs. Slice 2 is the tracer
bullet: `steps` running through the entry point, config and CLI. Each later slice adds one
module together with its command. Docs change in the slice that makes them true. The Node
tests port the Python tests' scenarios and assert Python's literal output. Each slice's
check also compares Node with the Python CLI byte for byte on one temp factory home.

## Design sketch

Files added (no Python file changes):

```
package.json            name software-factory, version 0.1.0, private, "type": "module",
                        engines node >=24, no dependencies
package-lock.json       committed; lists no packages
bin/factory.js          #!/usr/bin/env node; checks Node >= 24 before importing anything
                        else (one line naming the version found, exit 1), then
                        process.exitCode = await (await import('../src/cli.js')).main(argv)
src/pyjson.js           Python's json and str() for JSON values
src/config.js           port of factory/config.py
src/timeutil.js         port of factory/timeutil.py
src/ledger.js           port of factory/ledger.py, with no lock
src/events.js           port of factory/events.py
src/state.js            the pause and breaker files (daemon.py's pause_path .. resume)
src/log.js              stderr logger: "LEVEL name: message", -v info, -vv debug
src/cli.js              argument parsing, the seven commands, errors -> exit codes
tests/node/*.test.js    node:test, offline; fixtures in tests/node/fixtures/
scripts/test.sh         the gate's test command (commands.test = "bash scripts/test.sh")
```

Interfaces (camelCase ports of the Python names; build may refine them, but must keep the
behavior):

```js
// src/pyjson.js
loads(text)                 // JSON.parse; logic sees plain JS values (0.0 stays falsy, costs add
                            // as numbers), and the source text of each number decides whether
                            // it prints as a Python int or float (reviver context, Node 24)
dumps(value, { indent, sortKeys, ensureAscii = true, separators })  // json.dumps, byte for byte
pyStr(value), pyRepr(value) // str() and repr() of a JSON value: None, True, 120.0, 'x', {'a': 1}
format2f(value)             // f"{float(v):.2f}": round half to even on the exact binary value

// src/config.js
ConfigError, FamilySplitError(problems)        // message === Python's, word for word
STEPS, RISKS, DEFAULT_RISK, JUDGE_STEPS, PROJECT_MERGE_KEYS
factoryHome(), userConfigPath(), stateDir(), ledgerDir(), eventsPath()
deepMerge(base, override), readJsonFile(path), loadDefaults(), loadUserConfig(),
saveUserConfig(data) -> path, loadConfig(overrides), projectEntry(config, name),
effectiveConfig(config, project, overrides), hostName(config)
normalizeRisk(risk), resolveStep(config, project, step, risk, attempt = 1)
  -> { agent, model, effort, family }
familyProblems(config) -> string[], checkFamilySplit(config) -> string[]

// src/timeutil.js
iso(date), utcNowIso(), parseTime(value) -> Date | null, utcDay(value) -> 'YYYY-MM-DD' | null

// src/ledger.js
ledgerFile(project, directory), append(record, { directory, config } = {}) -> written
iterRecords(project, { directory }), readRecords(...), filterRecords(records, match)
costByTicket, costByProjectDay, costByDay, ticketCost, dayCost, lastRecord,
ticketSteps, ticketElapsedS          // same results as the Python summaries

// src/events.js
EVENTS, MAX_BYTES = 5_000_000, NOTIFY_TIMEOUT_MS = 20_000
message(record) -> string
emit(event, project, ticket, fields = {}, { config, notifyTimeoutMs } = {}) -> Promise<record>
  // the line is appended before emit returns; the promise settles after notify; never rejects
notify(config, record, { timeoutMs } = {}) -> Promise<boolean>    // spawn, no shell, stdin ignored
read(limit) -> record[], follow({ pollMs = 1000, signal }) -> async iterator of records

// src/state.js
pausePath(), breakerPath(), isPaused(), pause(host), readBreaker(), resume() -> { paused, breaker },
writeJson(path, data)                // atomic, Python's json.dump(indent=2) + "\n"

// src/cli.js
main(argv) -> Promise<exit code>
```

`emit` and `notify` are async so that M4's daemon is not blocked for up to 20 s while a
ping runs. Ledger appends and file reads are synchronous, as in Python.

**Console newlines.** On Windows, Python's stdout and stderr write `\r\n` (probe in this
run: `print('a')` gives `a\r\n` in Git Bash, Node's `console.log` gives `x\n`). The CLI
writes all its output through one function that matches this: `\r\n` on win32 and `\n`
elsewhere, on stdout and on stderr, log lines included. Files Node writes use `\n` on every
platform, because that is the shared format where Python actually runs. Node tests normalize
`\r\n` before comparing to literals, and one test asserts the CRLF on win32.

**Parity traps found while reading the Python code** (build ports each one, with a test):

- `str()` of `None` is `None`: a step whose `model` is null shows `None` in `steps`, and an
  event whose `at` is null prints `None  <message>`. Messages quote with `repr`.
- `project_entry` runs every `path` through pathlib: `~` is expanded, separators become
  the platform's own (`\` on Windows), and doubled slashes, a trailing slash and `.` are
  dropped. `project list` prints that form.
- `project add` stores `Path(DIR).resolve()`. That works for a path that does not exist (it
  resolves the existing prefix). On Windows it also expands 8.3 short names.
- `family_problems` loops over the sorted union of `low`, `medium`, `high` and any extra
  `risk_overrides` key. An extra key resolves as `medium`, but it is labeled with its own name.
- `message()` removes every ` ()` in a needs-you, reminder or done line, not only the first one.
- `events -n 0` and negative `-n` print nothing. `events.read(N)` takes the last N lines of
  the file and then drops the bad ones. argparse reads `-n -3` as a negative number, but
  `node:util` `parseArgs` in strict mode refuses a value that starts with `-`.
- argparse's `type=int` also accepts `" 3"`, `+3` and `03` (`--attempt`, `-n`), and prints
  the int it got (`attempt 3`).
- `ledger.append` fills `host` without reading the config, but AC5 asks for the config's
  `host` before the machine name. Node follows the spec through `append`'s optional
  `config`. `pause` fills `host` from `FACTORY_HOST` or the machine name, never from the
  config. Node does the same, so the pause file matches.
- The ledger file is compact JSON with non-ASCII written raw. `ledger --json` reprints each
  record with `json.dumps` defaults: `, ` and `: ` separators, non-ASCII escaped, keys in
  file order. `events --json` and the events file use `sort_keys=True`.
- Python's text readers also split lines on `\r\n` and `\r`. The stubbed Python on Windows
  writes `\r\n` into the files it writes (config, pause, events), so Node readers accept that.
- `table()` strips trailing spaces from each row. Column widths count code points.
- This Windows checkout has `core.autocrlf=true` (system gitconfig) and no
  `.gitattributes`, so repo text files such as `DESIGN.md` have `\r\n` in the working copy.
  Python's `read_text()` hides that, but Node's `readFileSync` does not. So the Node twin of
  `test_defaults_match_design` must match `` ```json\r?\n ``, and fixtures must not rely on
  their bytes. Git Bash runs a CRLF `scripts/test.sh` correctly (probe in this run).

## Parity check setup

Every check below runs from the repo root in Git Bash (or bash on Linux). It starts with:

```bash
export FACTORY_HOME=$(mktemp -d) FACTORY_HOST=testhost T=$(mktemp -d)
same() {   # stdout and exit code of the Python CLI and the Node CLI, byte for byte
  python3 -I docs/sdlc/gh-3/prototype/pyfactory.py . "$@" >"$T/py" 2>"$T/py.err"; echo "exit $?" >>"$T/py"
  node bin/factory.js "$@" >"$T/nd" 2>"$T/nd.err"; echo "exit $?" >>"$T/nd"
  if cmp -s "$T/py" "$T/nd"; then echo "same: $*"; else echo "DIFF: $*"; diff "$T/py" "$T/nd" | head -20; fi
}
same_from() {   # same_from SNAPSHOT args...: each side starts from a copy of SNAPSHOT at the same
                #   $FACTORY_HOME; compares stdout + exit code and the list of files left behind
  local snap=$1; shift
  rm -rf "$FACTORY_HOME"; cp -r "$snap" "$FACTORY_HOME"
  python3 -I docs/sdlc/gh-3/prototype/pyfactory.py . "$@" >"$T/py" 2>"$T/py.err"; echo "exit $?" >>"$T/py"
  rm -rf "$T/after-py"; cp -r "$FACTORY_HOME" "$T/after-py"
  rm -rf "$FACTORY_HOME"; cp -r "$snap" "$FACTORY_HOME"
  node bin/factory.js "$@" >"$T/nd" 2>"$T/nd.err"; echo "exit $?" >>"$T/nd"
  if cmp -s "$T/py" "$T/nd" && [ "$(cd "$T/after-py" && find . -type f | sort)" = "$(cd "$FACTORY_HOME" && find . -type f | sort)" ]
  then echo "same: $*"; else echo "DIFF: $*"; diff "$T/py" "$T/nd" | head -20; fi
}
nopy() { git diff --name-only origin/main -- '*.py' ':!docs/sdlc'; }   # must print nothing (AC14)
pyemit() { python3 -I -c "import sys; sys.path.insert(0,'.'); from factory import events as e; $1"; }
ndemit() { node --input-type=module -e "import {emit as em} from './src/events.js'; $1"; }
```

`pyfactory.py` is the define prototype (Python's CLI with `fcntl` stubbed out). Use it only
for commands that do not append to the ledger. On Linux, `bin/factory` can replace it.
Python's `factory.events` and `factory.config` import without `fcntl`, so `pyemit` and the
S3 check need no stub.

## Slices

### S1: The gate runs the Node suite beside the Python suite
- Covers: AC15, AC16 (the rule in `AGENTS.md` and `DESIGN.md`, the lock file, no runtime
  dependency, the Node twin of the defaults test)
- Blocked by: none
- Build: Add `package.json` and `package-lock.json`, with no dependencies. `scripts/test.sh`
  runs `node --test "tests/node/**/*.test.js"`, then runs the Python suite only when
  `python3 -c 'import fcntl'` succeeds. Otherwise it prints one line saying the Python suite
  was skipped and why. It exits non-zero when either suite fails. The quoted glob is needed:
  in Node 24, `node --test tests/node/` fails with "Cannot find module" (probe in this run).
  `docs/sdlc/config.json` `commands.test` becomes `bash scripts/test.sh`, and nothing else in
  that file changes. Add the first Node test: the JSON block after `## Configuration` in
  `DESIGN.md` equals `config/defaults.json`. `AGENTS.md` takes the approved Node rule word
  for word in place of "No third-party dependencies". The standard-library note stays on
  `factory/` only. The "before finishing" command becomes `bash scripts/test.sh`.
  `DESIGN.md` states the same rule where it now says "Python 3.11+, standard library only".
- Check: `bash -c "$(node -p "require('./docs/sdlc/config.json').commands.test")"; echo $?`
  prints the Node summary with `fail 0`, the Python-skipped line, and `0` on Windows.
  `npm ls --omit=dev --all` lists no package. `git ls-files package-lock.json` prints the
  file. `python3 -m unittest discover -s tests -p test_config.py -k defaults_match_design`
  gives OK. `PATH="$(dirname "$(command -v node)"):$(dirname "$(command -v git)"):/usr/bin" bash scripts/test.sh`
  exits 0 (verify reruns this on the finished suite). `nopy` prints nothing.

### S2: `node bin/factory.js` answers `--version` and `steps` as Python does
- Covers: AC1, AC2, AC12 (every row except `| head -1`, which is S7, and `project` with no
  subcommand, which is S8), AC16 (`DESIGN.md` runtime, entry point and Layout; `README.md`
  prerequisite)
- Blocked by: S1
- Build: The entry point does the Node version guard, then runs the CLI. Then
  `src/pyjson.js` (loads, pyStr, pyRepr), `src/config.js` (paths, merge, load and
  validation errors, project entry, effective config, host name, resolve step with the
  ladders), `src/log.js` and `src/cli.js`. The CLI handles the global `--version`, `-v` and
  `-vv`, and the `steps` command. With no command it prints usage and exits 2. A bad
  argument exits 2 with a usage error on stderr. A command from a later child (`doctor`,
  `run`, `serve`, `status`, `add`, `approve`, `logs`, `_exec`, `service`, `takeover`,
  `project init`) exits 2, naming `bin/factory`. A `ConfigError` prints
  `factory: <message>` and exits 1. Any other error prints one line and exits 1, with the
  stack only at `-vv`. Output uses the console newline rule. Port `test_config`'s merge and
  resolve scenarios into `tests/node/config.test.js`, and the CLI rows into
  `tests/node/cli.test.js` (spawn `process.execPath bin/factory.js` with a temp
  `FACTORY_HOME`). The symlink row is skipped on win32. `DESIGN.md` describes the Node
  runtime and its entry point, and Layout lists the Node files beside the Python ones.
  `README.md` lists Node 24 or later for the Node entry point and shows
  `node bin/factory.js steps`.
- Check: `bash scripts/test.sh` exits 0. With the setup above, every line prints `same:`:
  `for a in "steps" "steps --risk high --attempt 3" "steps --risk low --attempt 2" "steps --risk extreme --attempt 5" "--version"; do same $a; done`.
  Then repeat the loop after writing
  `{"steps":{"build":{"model":"custom","effort":"weird"}},"escalation":{"effort_ladder":["low","high"]},"projects":{"p":{"repo":"o/p","path":"/x","steps":{"build":{"model":"claude-fable-5-2"}},"risk_overrides":{"low":{"build":{"effort":"low"}}}}}}`
  to `$FACTORY_HOME/config.json`, and also run
  `same steps --project p --risk high --attempt 3`, `same steps --project p --risk low` and
  `same steps --project nope`. For the AC2 rows, define
  `chk() { printf '%s' "$1" > "$FACTORY_HOME/config.json"; shift; same "$@"; echo "py: $(tail -1 "$T/py.err")"; echo "nd: $(cat "$T/nd.err")"; }`
  and run `chk '{broken' steps; chk '[]' steps; chk '{"steps":{"build":{"agent":"ghost"}}}' steps; chk '{"projects":{"x":5}}' steps --project x`.
  Each prints `same:` (empty stdout, exit 1). Each `nd:` is one `factory: ` line equal to
  `py:`, except the detail after `invalid JSON: `. For `x: 5`, Python's last line is a
  traceback line. Then rm the config and run these:
  `node bin/factory.js steps --attempt x; echo $?` gives `2` with a usage error on stderr.
  `node bin/factory.js run app 1; echo $?` gives `2` with stderr naming `bin/factory`.
  `node bin/factory.js; echo $?` gives usage and `2`. `node bin/factory.js -vv steps; echo $?`
  gives `0`. `cd / && node "$OLDPWD/bin/factory.js" --version; cd "$OLDPWD"` prints
  `factory 0.1.0`. `nopy` prints nothing.

### S3: Node's family-split check finds and words problems as Python's does
- Covers: AC3
- Blocked by: S2
- Build: Add `familyProblems`, `checkFamilySplit` and `FamilySplitError` to
  `src/config.js`. The scopes are global, then projects by name. The risks are the sorted
  union described above. Verify comes before review. Under `"error"` it throws
  `author and judge share a family:` followed by `\n  `-joined problems. Under `"warn"` it
  logs each problem as `WARNING factory.config: family split: <problem>` and returns the
  list. Port `FamilySplitTest` (defaults pass, review violation gives 3 problems, a
  project's one risk level gives 1, warn mode). Assert the full message against the literal
  Python text. Add a CLI case: `steps` on a broken split prints its table and exits 0.
- Check: `node --test tests/node/config.test.js` passes. With the setup above and
  `{"steps":{"review":{"agent":"claude"}}}` in `$FACTORY_HOME/config.json`,
  `same steps` prints `same:` (exit 0, the table from evidence section 8). This
  prints nothing:
  `diff <(python3 -I -c "import sys,json; sys.path.insert(0,'.'); from factory import config as c; cfg=c.deep_merge(c.load_config(), json.loads(sys.argv[1]))
try: c.check_family_split(cfg)
except c.FamilySplitError as e: print(e)" '{"steps":{"review":{"agent":"claude"}},"projects":{"p":{"risk_overrides":{"high":{"verify":{"agent":"claude"}}}}}}' | tr -d '\r') <(node --input-type=module -e "import * as c from './src/config.js'; const cfg=c.deepMerge(c.loadConfig(), JSON.parse(process.argv[1])); try { c.checkFamilySplit(cfg) } catch (e) { console.log(e.message) }" '{"steps":{"review":{"agent":"claude"}},"projects":{"p":{"risk_overrides":{"high":{"verify":{"agent":"claude"}}}}}}')`.
  `nopy` prints nothing.

### S4: `ledger` prints what Python prints for the same ledger files
- Covers: AC4, AC13 (reading, and the per-day sums with `TZ` east of UTC)
- Blocked by: S2
- Build: Add `src/timeutil.js`. `parseTime` follows Python 3.11+'s `fromisoformat` for the
  forms the factory meets: `Z`, offsets, a space separator, fractional seconds, and a date
  alone. A value with no offset is UTC. An invalid value is null. Then the read side of
  `src/ledger.js`: malformed lines are skipped with
  `WARNING factory.ledger: <path>:<n>: skipping malformed ledger line`. Port filter and all
  the summaries. Add `dumps` and `format2f` to `src/pyjson.js`, and the `ledger` command
  with `--project`, `--ticket` and `--json`. Port `LedgerTest.test_summaries` and
  `test_malformed_lines_are_skipped`, plus `CliTest.test_ledger`. Add CLI tests for the
  evidence section 8 ledger file (the literal table and `--json` lines). Add a run with
  `TZ=Asia/Seoul`. `README.md` shows `node bin/factory.js ledger`.
- Check: `node --test tests/node/ledger.test.js tests/node/cli.test.js` passes. With the
  setup above, `same ledger` on an empty home prints `same:`. Seed the evidence section 8
  file (it spans two UTC days) plus a second project:
  `mkdir -p "$FACTORY_HOME/ledger"; sed -n '/^ledger file:/,/^\$ factory ledger$/p' docs/sdlc/gh-3/evidence/define-probes.txt | sed '1d;$d' > "$FACTORY_HOME/ledger/app.jsonl"; printf '{"at":"2026-11-13T00:00:00Z","host":"h","project":"web","ticket":"gh-7","kind":"run","cost_usd":4,"duration_s":0.0}\n' > "$FACTORY_HOME/ledger/web.jsonl"`.
  Then
  `for a in "ledger" "ledger --json" "ledger --project app" "ledger --ticket gh-2" "ledger --project nope" "ledger --project app --json"; do same $a; done`
  and `TZ=Asia/Seoul same ledger` all print `same:`. `diff "$T/py.err" "$T/nd.err"` is
  empty for `same ledger` (the malformed-line warning). `nopy` prints nothing.

### S5: Ledger appends from Node and Python mix without breaking a line
- Covers: AC5, AC6, AC13 (the `at` Node writes), AC16 (the `DESIGN.md` ledger text)
- Blocked by: S4
- Build: Add `append` to `src/ledger.js`. A record with no `project` throws, and nothing is
  written. `at` and `host` are filled when missing: `host` comes from `FACTORY_HOST`, then
  the given config's `host`, then the short machine name. Keys keep Python's order (`at` and
  `host` first). The record goes out as one compact line with non-ASCII raw, written with a
  single append-mode write and no lock. Port `test_append_fills_defaults_and_reads_back` and
  `test_concurrent_writers`: 4 Node child processes each write 50 records of more than 2,000
  characters, and all 200 come back whole. Add the mixed-writer test: 2 Node processes and 2
  Python processes using Python's own ledger module. It runs only where `python3` imports
  `fcntl`, so it is skipped on Windows. `DESIGN.md`'s "Writers take an exclusive file lock"
  is reworded to say that Python locks and Node writes each line in one append-mode write,
  and why the two mix safely.
- Check: `node --test tests/node/ledger.test.js` passes, including 200 records from 4
  processes. With the setup above, this prints `True`:
  `node --input-type=module -e "import {append} from './src/ledger.js'; append({project:'app',ticket:'gh-1',kind:'run',cost_usd:0.5,note:'café'})" && python3 -I -c "import sys,types; sys.modules['fcntl']=types.ModuleType('fcntl'); sys.path.insert(0,'.'); from factory import ledger; r=ledger.read_records('app')[-1]; print(list(r)[:2]==['at','host'] and r['host']=='testhost' and r['at'].endswith('Z') and len(r['at'])==20 and r['note']=='café' and r['cost_usd']==0.5 and r['kind']=='run')"`.
  `node --input-type=module -e "import {append} from './src/ledger.js'; try { append({kind:'event'}) } catch { console.log('refused') }"`
  prints `refused`, and the ledger directory still holds only `app.jsonl`.
  `bash scripts/test.sh` exits 0. `nopy` prints nothing. The Linux mixed-writer run is
  verify's job, in WSL.

### S6: Node's emit and notify hook behave as Python's do
- Covers: AC8, AC9, AC13 (the `at` emit writes)
- Blocked by: S4
- Build: Add `src/events.js`. `message` covers every event kind, word for word. `emit` adds
  `host`, fills `message`, rotates to `events.jsonl.1` past 5,000,000 bytes, and appends
  `dumps(record, { sortKeys: true })`. Nothing it does throws. `notify` maps `reminder` to
  `needs-you`, and a string command becomes `[command, "{message}"]`. It substitutes
  `{message}`, `{event}`, `{project}`, `{ticket}`, `{url}` and `{ref}`, and spawns the
  command with no shell and stdin ignored. It kills the command at the timeout (it waits on
  the process exit, not on its pipes closing). A missing binary, a non-zero exit or a
  timeout is logged as a warning. Port `EventsTest`. The notify command is
  `process.execPath` with a fixture script that appends its argv to a file, so no `sh` is
  needed. Add the three literal messages from AC8. Add the rotation test, and the missing
  binary, exit 3 and sleeper (1 s timeout) cases. `DESIGN.md`'s events section says that
  notify runs without a shell on every platform, and that a batch file fails and is logged.
- Check: `node --test tests/node/events.test.js` passes. With the setup above and
  `H1=$(mktemp -d) H2=$(mktemp -d)`, emit the 9 kinds with the same fields from both:
  `FACTORY_HOME=$H1 pyemit "e.emit('step-started','app','gh-1',step='build'); e.emit('step-finished','app','gh-1',step='build',detail='pass'); e.emit('triage','app','gh-1',detail='accept'); e.emit('answered','app','gh-1',ref='GH-1',detail='Q1'); e.emit('needs-you','app','gh-1',ref='GH-1',issue=1,url='https://x/1',detail='question, 2 questions'); e.emit('reminder','app','gh-1',ref='GH-1',issue=1); e.emit('done','app','gh-1',ref='GH-1',detail='merged'); e.emit('failed',None,None,detail='boom'); e.emit('info','app',None,detail='café')"`
  and
  `FACTORY_HOME=$H2 ndemit "await em('step-started','app','gh-1',{step:'build'}); await em('step-finished','app','gh-1',{step:'build',detail:'pass'}); await em('triage','app','gh-1',{detail:'accept'}); await em('answered','app','gh-1',{ref:'GH-1',detail:'Q1'}); await em('needs-you','app','gh-1',{ref:'GH-1',issue:1,url:'https://x/1',detail:'question, 2 questions'}); await em('reminder','app','gh-1',{ref:'GH-1',issue:1}); await em('done','app','gh-1',{ref:'GH-1',detail:'merged'}); await em('failed',null,null,{detail:'boom'}); await em('info','app',null,{detail:'café'})"`.
  Then `diff <(sed -E 's/"at": "[^"]*", //' "$H1/events.jsonl" | tr -d '\r') <(sed -E 's/"at": "[^"]*", //' "$H2/events.jsonl")`
  prints nothing. `nopy` prints nothing.

### S7: `events` prints and follows the stream as Python's does
- Covers: AC7, AC12 (`events -n 100 | head -1` ends quietly)
- Blocked by: S6
- Build: Add the `events` command with `-n N` (default 20; 0 or less prints nothing),
  `--follow`/`-f` and `--json`. `follow` starts at the end of the file, polls every second,
  starts again from 0 when the file shrinks (rotation), and keeps going. A closed stdout
  (EPIPE) ends the process with exit 0 and nothing on stderr, in follow mode too. Port
  `test_events_command`. Add tests for a seeded file with Python-written and Node-written
  lines (both forms, `-n 1`, `-n 0`, `--json`, and no file). A follow test spawns
  `events --follow`, appends a Node emit and a Python-format line, reads both within 2 s,
  renames the file to `.1`, appends again, and reads that too. An EPIPE test spawns
  `events -n 100` on 100 events, destroys its stdout after the first chunk, and expects
  exit 0 and empty stderr. `README.md` shows `node bin/factory.js events --follow`.
- Check: `node --test tests/node/cli.test.js tests/node/events.test.js` passes. With the
  setup above, `same events` on a home with no events file prints `same:`. Then
  `ndemit "for (let i = 0; i < 100; i++) await em('info', 'app', 'gh-' + i, {detail: 'x'.repeat(1000)})"`
  followed by `pyemit "e.emit('done','app','gh-1',ref='GH-1',detail='merged')"`. That
  makes about 100 KB, more than a pipe buffer, and the last line is a Python `\r\n` line.
  `for a in "events" "events -n 1" "events -n 0" "events -n -3" "events --json" "events -n 5 --json"; do same $a; done`
  prints `same:` each time.
  `set -o pipefail; node bin/factory.js events -n 100 2>"$T/e" | head -1 >/dev/null; echo $?; wc -c <"$T/e"`
  prints `0` and `0`. `nopy` prints nothing.

### S8: `pause`, `resume` and `project add`/`list` leave files Python reads the same
- Covers: AC10, AC11, AC12 (`project` with no subcommand)
- Blocked by: S3 (both change `src/config.js`), S7 (both change `src/cli.js`)
- Build: Add `src/state.js`, holding the pause and breaker paths, `isPaused`, `pause`,
  `readBreaker` (an unreadable file gives the reason `breaker tripped`) and `resume`. It
  writes atomically through a temp file and a rename, in Python's `json.dump(indent=2)`
  form. Add `saveUserConfig` to `src/config.js` in the same form. Then the commands:
  `pause` and `resume` with Python's three messages, `project add` and `project list`.
  `project add` takes `--tracker` (`github` or `local`, default `github`), and a missing
  flag or another tracker exits 2 and writes nothing. It keeps the other keys of the file
  and of the entry. A `~` path is stored verbatim; any other path is stored as
  `Path.resolve()` stores it. It prints the line, and adds the not-a-checkout warning on
  stderr. `project list` prints the table or the no-projects line. `project` with no
  subcommand prints usage naming `add` and `list` on stdout and exits 2. Port
  `CliTest.test_project_add_and_list` and `test_project_without_subcommand_prints_help`. Add
  pause and resume tests: a breaker file in Python's literal form, a corrupt breaker file,
  and no state. `README.md` shows the four commands through Node. `DESIGN.md` Layout lists
  `src/state.js`.
- Check: `node --test tests/node/cli.test.js` passes. With the setup above, build four
  snapshots. `E=$(mktemp -d)` is empty. `B=$(mktemp -d)` gets `mkdir -p $B/state` with an
  empty `$B/state/paused` and
  `printf '{"reason": "env failures", "since": "x", "failures": 2, "host": "h"}\n' > $B/state/breaker.json`.
  `C=$(mktemp -d)` gets `mkdir -p $C/state` and `printf '{x' > $C/state/breaker.json`.
  `P=$(mktemp -d)` gets
  `printf '{"host": "h", "projects": {"app": {"repo": "old", "max_tickets": 1}}}\n' > $P/config.json`.
  Make `R=$(mktemp -d) && git -C "$R" init -q` and `D=$(mktemp -d)`. Each of these prints
  `same:`: `same_from $E resume`, `same_from $E pause`, `same_from $B resume`,
  `same_from $C resume`, `same_from $E project list`,
  `same_from $E project add app --repo o/app --path "$R"`,
  `same_from $E project add loc --repo o/loc --path '~/nowhere' --tracker local`,
  `same_from $P project add app --repo o/app --path "$R"`,
  `same_from $E project add app --repo o/app`, and
  `same_from $E project add app --repo o/app --path "$R" --tracker gitlab`. The last two
  exit 2 with empty stdout and no config file. After each `project add`, this prints `True`:
  `python3 -c "import json,sys; print(json.load(open(sys.argv[1],encoding='utf-8'))==json.load(open(sys.argv[2],encoding='utf-8')))" "$T/after-py/config.json" "$FACTORY_HOME/config.json"`.
  `same_from $E project add app --repo o/app --path "$D"` prints `same:`, and
  `diff "$T/py.err" "$T/nd.err"` shows the same `warning: ... is not a git checkout` line.
  Right after `same_from $P project add app --repo o/app --path "$R"`, the home holds
  Node's result, and `same project list` prints `same:`. After
  `rm -rf "$FACTORY_HOME"; cp -r $E "$FACTORY_HOME"; node bin/factory.js pause`,
  `python3 -I -c "import sys,types; sys.modules['fcntl']=types.ModuleType('fcntl'); sys.path.insert(0,'.'); from factory import daemon; print(daemon.is_paused())"`
  prints `True`. `node bin/factory.js project; echo $?` prints usage naming `add` and `list`
  on stdout, then `2`. After `printf '{"projects":{"x":5}}' > "$FACTORY_HOME/config.json"`,
  `node bin/factory.js project list` exits 1 with one `factory: ` line. `nopy` prints
  nothing.

S3 shares no file with S4, S5 or S6 and may be built by a parallel subagent alongside
them. Every other pair is built in order, because each one adds to `src/cli.js`,
`tests/node/cli.test.js` or `DESIGN.md`.

## Coverage

| Criterion | Slices |
|---|---|
| AC1 | S2 |
| AC2 | S2 (the `project list` traceback case is rechecked in S8) |
| AC3 | S3 |
| AC4 | S4 |
| AC5 | S5 |
| AC6 | S5 (Linux mixed writers: verify, in WSL) |
| AC7 | S7 |
| AC8 | S6 |
| AC9 | S6 |
| AC10 | S8 |
| AC11 | S8 |
| AC12 | S2, S7 (EPIPE), S8 (`project` usage) |
| AC13 | S4 (reading, `TZ`), S5 and S6 (the `at` written) |
| AC14 | every slice (`nopy`); the Linux Python suite is verify's job, in WSL |
| AC15 | S1 |
| AC16 | S1 (rule, lock, no dependency, Node defaults test), S2 (runtime, entry point, Layout, README prerequisite), S4, S7, S8 (README commands), S5 and S6 (`DESIGN.md` ledger and notify text), S8 (Layout) |

## Risks

- **Python's number and time formats are wider than the AC cases.** That means float
  `repr` exponent rules (`1e-07`, `1e+16`), half-even ties, and the forms `fromisoformat`
  accepts, which differ between Python 3.11 and 3.14 (the reference here is 3.14.6).
  Signal: an S4 diff on a value outside the AC list. Port what the factory writes and the
  AC cases. Record any other gap in `build.md`, and do not chase it. Out of scope for M1,
  with no AC: integer-like object keys (JavaScript puts them first), `NaN` and `Infinity`
  literals (Python reads them and Node treats the line as malformed), astral-plane
  characters in column widths and sorting, invalid UTF-8, and argparse's prefix
  abbreviations (`--proj`).
- **`Path.resolve()` on Windows.** It expands 8.3 short names and resolves paths that do not
  exist. `fs.realpathSync.native` handles the first case. The second needs the existing
  prefix resolved and the rest appended. Signal: an S8 `project add` diff under a temp
  directory.
- **CRLF on the Windows console** is a choice made to keep stdout byte for byte with the
  Windows reference. Signal: if the operator or a consumer of `--json` objects, it is one
  function to change, and the tests normalize line endings.
- **Mixed Node and Python appenders on Linux** can only be proven in WSL, and that is
  verify's job. If lines break there, the spec's no-lock decision is wrong. That goes back
  to define, not to plan.
- **Timing tests** (follow within 2 s, the notify timeout, EPIPE) can flake on a loaded
  machine. Signal: a test that passes alone and fails in the suite. Then widen the waits;
  never drop the assertion.
- **A notify child that leaves a grandchild holding its pipes** would hold `emit` past the
  timeout if notify waits on `close`. Signal: the S6 sleeper test runs past its timeout.
