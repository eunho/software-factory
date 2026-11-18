# Build: gh-3 (attempt 1)

## Slices
| Slice | Commit | Check | Result |
|---|---|---|---|
| S1 | b4d3743 | `bash scripts/test.sh` | node: 1 passed, fail 0; Python suite skipped line; exit 0 |
| S2 | 2206657 | `bash scripts/test.sh`; `same steps ...` loops | node 33 passed, fail 0; every `same:` line identical to the Python CLI |
| S3 | 6bef380 | `node --test tests/node/config.test.js`; `same steps` on a broken split; Python/Node message diff | node 38 passed; diff empty; same: steps |
| S4 | f5d8623 | `node --test tests/node/ledger.test.js tests/node/cli-ledger.test.js`; `same ledger` loops, TZ=Asia/Seoul | node 55 passed; every `same:` identical, stderr warning identical |
| S5 | 94e5d3d | `node --test tests/node/ledger-append.test.js`; Node append then Python read prints True; refused case | node 63 passed (mixed Node+Python writers skipped on Windows: no fcntl; verify runs it in WSL) |
| S6 | 6dc8c0e | `node --test tests/node/events.test.js`; 9 event kinds emitted by Python and Node, `at` stripped, diffed | node 80 passed; diff empty (EVENTS-SAME) |
| S7 | 8227690 | `node --test tests/node/cli-events.test.js`; `same events` forms on a 216 KB file ending in a Python CRLF line; `events -n 100 \| head -1` with pipefail | node 86 passed; every `same:`; exit 0, stderr 0 bytes |
| S8 | 429128c | `node --test tests/node/cli-state.test.js`; `same_from` pause/resume/project add rows; Python is_paused() after Node pause | node 102 passed; every `same:`, config.json equal (True), is_paused True |

## Gate
`docs/sdlc/config.json` has one command, `commands.test = "bash scripts/test.sh"`; there is no typecheck,
lint or build command in this repo, so none ran. Run from the repo root on Windows (Git Bash), clean tree:

```
$ bash -c "$(node -p "require('./docs/sdlc/config.json').commands.test")"
ℹ tests 104   ℹ suites 18   ℹ pass 102   ℹ fail 0   ℹ cancelled 0   ℹ skipped 2   ℹ todo 0
Python suite skipped: python3 is missing or cannot import fcntl (it runs on macOS and Linux)
exit 0
$ PATH="<node dir>:<git dir>:/usr/bin" bash scripts/test.sh      -> exit 0
$ (with one throwing test added to tests/node)                   -> exit 1
$ npm ls --omit=dev --all                                         -> software-factory@0.1.0 `-- (empty)
$ git ls-files package-lock.json                                  -> package-lock.json
$ python3 -m unittest discover -s tests -p test_config.py -k defaults_match_design   -> OK
$ git diff --name-only origin/main -- '*.py' ':!docs/sdlc'        -> (nothing)
```
The 2 skipped tests: the symlink row (win32) and the mixed Node+Python writers test (no `fcntl` here).
The Python suite itself did not run here (no `fcntl`); verify runs it in WSL (AC14, AC6 on Linux).

## Findings addressed
None: this is the first build run, no open findings.
Diff before: none (new work). After: `git diff --shortstat origin/main...HEAD` -> 44 files, +3826 -6
(includes the define and plan artifacts, the glossary and the ADRs those phases landed).

## How to verify
Run from the repo root in Git Bash. The parity helpers (`same`, `same_from`, `chk`, `nopy`, `pyemit`,
`ndemit`) are the ones in `plan.md` under "Parity check setup"; every slice's `Check` in `plan.md` is the
script to drive, and each printed `same:` / empty diff here.

- AC1 `steps` (all flag and config combinations): S2 loop, then the loop again with the `config.json` of S2.
- AC2 config errors: S2 `chk` rows; the detail after `invalid JSON: ` differs, as the spec allows. For
  `{"projects":{"x":5}}`, Node prints `factory: project 'x' must be a JSON object, not 5`.
- AC3 family split: S3 `diff <(python ...) <(node ...)` is empty; `tests/node/config.test.js` asserts Python's literal text.
- AC4 `ledger`: S4 seed and loop (also `TZ=Asia/Seoul`); `tests/node/cli-ledger.test.js` holds Python's literal output.
- AC5, AC6 ledger append: S5 `True` / `refused` checks; `tests/node/ledger-append.test.js`. The Node+Python
  mixed-writer test only runs where `python3` imports `fcntl`: run `bash scripts/test.sh` in WSL.
- AC7 `events` and `--follow`: S7 loop, `tests/node/cli-events.test.js`.
- AC8, AC9 emit and notify: S6 diff of the 9 kinds (EVENTS-SAME), `tests/node/events.test.js`.
- AC10, AC11 pause/resume/project: S8 `same_from` rows and the `True` JSON-equality line.
- AC12 shell: `node bin/factory.js` (usage, exit 2), `run app 1` (exit 2, names `bin/factory`), `-vv steps`, `--version` from `/`,
  `events -n 100 | head -1` with `set -o pipefail` (exit 0, stderr empty). The symlink row runs on Linux only.
- AC13 timestamps: `tests/node/ledger.test.js` (time, TZ run in `cli-ledger.test.js`).
- AC14: the `nopy` line above. AC15: the gate lines above. AC16: read `AGENTS.md`, `docs/DESIGN.md`, `README.md`.

## Deviations and assumptions
- **Python's console encoding on Windows.** Python writes redirected stdout in the locale code page (cp1252 here), so
  a non-ASCII message (`café` in `events`) differs byte for byte from Node's UTF-8 unless Python runs with
  `-X utf8` (`python3 -I -X utf8 ...`). With `-X utf8` the output is identical. Verify should add `-X utf8` to the
  Python side of `same` when a case has non-ASCII text on stdout. ASCII cases and `--json` (escaped) are unaffected.
- **`loads` keeps floats as `PyFloat` objects** (a wrapper with `valueOf`) rather than plain numbers, because a plain
  number cannot carry whether its source was `120.0`. `truthy()` and `toFloat()` in `src/pyjson.js` give logic the
  Python view. Config and ledger code use them; nothing else sees a `PyFloat`.
- **`project` is a real command from S8**; between S2 and S7 it was listed with the later commands.
- **The family-split check is not called by any command** (Q1), as the spec decided.
- **`writeJson` lives in `src/config.js`** and `src/state.js` re-exports it, to avoid a cycle between the two modules.
- **Tests are split by command** (`cli-ledger`, `cli-events`, `cli-state`, `ledger-append`) instead of one `cli.test.js`.
- The `-nVALUE` attached form is accepted, as argparse does.
- Out of scope per the plan, not done: integer-like object keys, `NaN`/`Infinity`, astral characters in widths and sorting,
  invalid UTF-8, argparse prefix abbreviations.
- Not run here: the Python suite and the Linux mixed-writer test (no `fcntl` on this Windows host); macOS has no run.

## Follow-ups
- A CI workflow running the Node suite on Windows, macOS and Linux (already proposed on #2).
- M2 decides the number format of ledger fields it writes (`duration_s` as a float).

## Attempt 2: findings addressed (9467c85)
Diff before this round: 128 files, +7299 -6. After: see below.

| Id | What was done | Commit |
|---|---|---|
| v1 | on win32, non-TTY stdout/stderr are encoded in the ANSI code page read from the registry (single-byte pages; others stay UTF-8); test pins the bytes | 9467c85 |
| v2 | follow also treats a changed inode as a rotation and rereads from 0; test replaces the file with a larger one | 9467c85 |
| v3 | project add checks own-key existence and stores with defineProperty; test covers __proto__, constructor, toString | 9467c85 |

Gate: `bash scripts/test.sh` -> tests 107, pass 105, fail 0, skipped 2; exit 0 (Windows Git Bash). Linux not rerun here; verify runs it.

## Attempt 3: findings addressed (405f980)
Diff before this round: 128 files, +7299 -6 (attempt 2 figure). After:  205 files changed, 11581 insertions(+), 6 deletions(-).

| Id | What was done | Commit |
|---|---|---|
| v1 | on win32 non-TTY stdout, a character outside the ANSI page now throws (exit 1, that line unwritten), as Python's UnicodeEncodeError does; stderr writes a backslash escape as Python does | 405f980 |
| v3 | the cause was `deepMerge` assigning `merged[key]`, which set the prototype for `__proto__`; it now uses defineProperty; test runs project list and steps --project __proto__ | 405f980 |
| v4 | `reg` is run as `%SystemRoot%\System32\reg.exe`, so a reduced PATH keeps the ANSI page; test runs with only node's directory on PATH | 405f980 |

Gate: `bash scripts/test.sh` -> tests 108, pass 106, fail 0, skipped 2; exit 0.
Reduced PATH: `bash docs/sdlc/gh-3/evidence/verify-reduced-path.sh` -> pass 105, fail 0, exit_code=0 (Windows Git Bash).
Linux not rerun here; verify runs it.

## Attempt 4: findings addressed (93ca941)
Diff (non-docs, `git diff --shortstat main...HEAD -- . ':!docs'`) before this round: 29 files, +2720 -2. After: 29 files, +2768 -2.

| Id | What was done | Commit |
|---|---|---|
| r1 | `loads` returns a BigInt for an integer past 2**53, so a rewrite keeps every digit; `str`, `repr`, `dumps`, truthiness and `toFloat` accept it; test rewrites `9007199254740993` in two places | 93ca941 |
| r3 | the pause interop test checks python3 availability apart from the run, then requires exit 0 and `True` | 93ca941 |
| r8 | `writeJson` creates its temp file with `wx` and mode 0600 before writing; test asserts mode 600 (skipped on Windows, which has no POSIX modes) | 93ca941 |
| r9 | an unparseable config now reports `invalid JSON: syntax error (text withheld)`; V8's message quotes the input; test asserts a token does not reach stderr | 93ca941 |
| r13 | closed by the r8 change: a failed write or rename removes this call's temp file and rethrows; no separate test | 93ca941 |
| r2, r4, r5, r6, r7, r10, r11, r12 | not changed: minor follow-ups the review itself marks as such | - |

## Gate (attempt 4)
`bash scripts/test.sh` -> Node tests pass 108, fail 0; exit 0 (Windows Git Bash). Python suite skipped (no `fcntl`); Linux not run here, so the 0600 test has not run anywhere yet. Verify runs it on Linux.

## Follow-ups (attempt 4)
r2, r4, r5, r6, r7, r10, r11, r12 above.
