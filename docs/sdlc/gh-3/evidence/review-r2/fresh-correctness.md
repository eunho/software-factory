# Fresh correctness subreview: gh-3 at 7c50718

Correctness axis only, for parent t6s. No new findings; no blocker or major.
Existing minors r7 and r12 remain open. r13 is resolved.

## Pin and scope

- Pinned review: `git diff 3cdc6b52ff9ee49b46b088f5c054d6b8618025a6...7c507188d5b97c0c99add93c5c2615dd881001aa`.
- Commit list: `docs/sdlc/gh-3/evidence/review-r2/commits.txt`.
- Rerun delta inspected in full: `git diff 84b46e3..7c50718 -- src tests/node`.
  Only `src/config.js`, `src/pyjson.js`, and `tests/node/cli-state.test.js` changed.
- `git diff 93ca941..7c50718 -- src tests/node bin scripts package.json package-lock.json`
  and the equivalent working-tree comparison against `7c50718` produced no output.
  Product is still `93ca941ca71214825413d9171694ff30430d6aa3`.
- Read `docs/DESIGN.md`, `build.md`, `verify.md`, this axis's previous
  `evidence/review/correctness.md`, `correctness-followups-output.json`, and its
  `correctness-followups.mjs`. Read all of `src/config.js`, `pyjson.js`,
  `cli.js`, `ledger.js`, `events.js`, and `state.js`; compared the relevant
  `factory/config.py`, `ledger.py`, `events.py`, `cli.py`, and
  `daemon.py` implementations. Consulted the numeric-format and ledger
  contract in `spec.md` for correctness boundaries.
- Did not read parent `review.md`, `status.json`, or another axis report.
  No fetch, claim, phase invocation, decisions, product edit, commit, push,
  label change, agent, or persistent terminal.

## Earlier findings checked first

| Id | Severity / axis | Location | Verdict |
|---|---|---|---|
| r7 | minor / correctness | `src/cli.js:292`, `src/cli.js:343` | Still open; dispatch maps and lookups are unchanged. |
| r12 (previous c1) | minor / correctness | `src/events.js:183` | Still open; stat/open handling is unchanged. |
| r13 (previous c2) | minor / correctness | `src/config.js:110` | Resolved by `93ca941`; descriptor closure and temporary-file cleanup now cover encoding, writing, and rename failures. |

**r7, carried forward only.** Inherited command names such as `toString`
resolve through Object.prototype and return exit 1 instead of Python's usage
exit 2. `verify.md` freshly reproduces that result at the unchanged product;
this review did not repeat it or increase its severity.
**Fix:** use own-key membership, a null-prototype object, or a Map for both command registries.

**r12, carried forward only.** Rotation between stat and open can throw ENOENT
and terminate the follower. Prior executable proof is in
`evidence/review/correctness-followups-output.json`: the controlled real rename
produced ENOENT and a later `next()` returned `done: true`.
This narrow interleaving remains a minor follow-up; normal/larger-file rotation
already VERIFIED was not repeated.
**Fix:** retry a missing pathname without advancing the cursor and reconcile identity/size using the opened descriptor.

**r13, resolved.** The new writer creates its file exclusively, enters a close
finally before serialization/writing, renames only after closing, and removes
its own temporary pathname on failure. Existing r4 verification independently
proves an actual rename failure preserves the destination and leaves no
temporary file on Windows and Linux. The supplemental probes below exercise
the earlier serialization/partial-write failure paths, rather than repeating
that rename test.

## Checks of the new hunks

- Traced large-integer values through loading, deep merge/clone, existing-project
  preservation, repr/str, JSON output, truthiness, and numeric consumers.
  BigInt primitives remain scalars in the object/list tests; signed source digits
  survive the new parse/dump branches. Formatting, cost conversion, event messages,
  host fields, and breaker text use the corresponding supported helpers.
  Ledger grouping uses string project/ticket identifiers per DESIGN's stored
  format; unrelated numeric fields do not enter its native JSON.stringify keys.
  Existing VERIFIED signed, nested, safe-boundary and 81-digit cases at this
  same product commit were not rerun.
- Checked config-write ordering and cleanup across serialization failure,
  a partial write, close, and rename. A failure before opening cannot remove
  another invocation's pre-existing pathname; successful replacement happens
  only after the new descriptor closes.
- Checked the sanitized parse-error branch still distinguishes SyntaxError
  from filesystem failures and still rejects non-object JSON through the
  existing ConfigError boundary. The allowed parser-detail variation retains
  the CLI error prefix and exit path.
- Inspected all new tests and the changed Python-availability check: an
  available interpreter's interop invocation must now succeed, while an absent
  interpreter takes the availability path. The independent deliberate-failure
  proof is already recorded in `verify.md`.
- Inspected the unchanged ledger/event/state callers for effects of the new
  JSON representation and shared writer. No new partial-failure or stored-format
  defect was found within their documented inputs.

## Supplemental executable evidence

Ran only the following two bounded cases in one disposable home using a
nonterminal Node stdin invocation. No acceptance matrix or broad gate was
rerun: `verify.md` records independent Windows and Linux gates at the same
product commit, plus AC1–AC16 VERIFIED. This subreview changes only this report.

1. Inject ENOSPC after writing real prefix bytes to the temporary file.
   Assert the same error object is returned, the old destination bytes are
   intact, the opened descriptor is closed (EBADF), and no temporary file remains.
2. Supply a circular value so the serializer actually raises RangeError after
   opening the temporary file. Assert destination preservation, closed descriptor,
   and absence of temporary files. This is an error-path check, not an extension
   of the supported JSON input format.

Exact invocation (PowerShell; exit 0):

```powershell
@'
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { writeJson } from './src/config.js';

const temporaryBase = fs.realpathSync.native(os.tmpdir());
const disposableHome = fs.mkdtempSync(path.join(temporaryBase, 'gh3-r2-correctness-'));
assert.equal(path.dirname(fs.realpathSync.native(disposableHome)), temporaryBase);
const target = path.join(disposableHome, 'config.json');
const originalBytes = '{"saved":"unchanged"}\n';
const originalOpen = fs.openSync;
const originalWrite = fs.writeFileSync;
let openedFd;
const output = { node: process.version, platform: process.platform, cases: [] };
const remainingTemps = () => fs.readdirSync(disposableHome).filter(name => name.startsWith('.config.json.'));
const fdIsClosed = () => {
  try { fs.fstatSync(openedFd); return false; }
  catch (error) { assert.equal(error.code, 'EBADF'); return true; }
};
try {
  originalWrite(target, originalBytes);
  fs.openSync = (file, flags, mode) => {
    const fd = originalOpen(file, flags, mode);
    if (flags === 'wx') openedFd = fd;
    return fd;
  };
  // Fault injection after real bytes reach the temporary file.
  const injected = Object.assign(new Error('injected partial-write failure'), { code: 'ENOSPC' });
  fs.writeFileSync = (file, data, ...args) => {
    if (typeof file !== 'number') return originalWrite(file, data, ...args);
    fs.writeSync(file, String(data).slice(0, 8));
    throw injected;
  };
  let caught;
  try { writeJson(target, { pending: 'replacement' }); }
  catch (error) { caught = error; }
  fs.writeFileSync = originalWrite;
  assert.equal(caught, injected);
  assert.equal(fs.readFileSync(target, 'utf8'), originalBytes);
  assert.equal(fdIsClosed(), true);
  assert.deepEqual(remainingTemps(), []);
  output.cases.push({ name: 'partial temporary-file write failure', error: caught.code,
    originalErrorPreserved: caught === injected, destinationUnchanged: true, descriptorClosed: true, temporaryFiles: [] });

  // A real serialization error occurs after the descriptor is opened, before writing.
  const circular = {};
  circular.self = circular;
  caught = undefined;
  try { writeJson(target, circular); }
  catch (error) { caught = error; }
  assert.ok(caught instanceof RangeError);
  assert.equal(fs.readFileSync(target, 'utf8'), originalBytes);
  assert.equal(fdIsClosed(), true);
  assert.deepEqual(remainingTemps(), []);
  output.cases.push({ name: 'serialization failure after opening temporary file', error: caught.name,
    destinationUnchanged: true, descriptorClosed: true, temporaryFiles: [] });
} finally {
  fs.openSync = originalOpen;
  fs.writeFileSync = originalWrite;
  const resolvedHome = fs.realpathSync.native(disposableHome);
  assert.equal(path.dirname(resolvedHome), temporaryBase);
  assert.ok(path.basename(resolvedHome).startsWith('gh3-r2-correctness-'));
  fs.rmSync(resolvedHome, { recursive: true, force: true });
}
output.disposableHomeRemoved = !fs.existsSync(disposableHome);
console.log(JSON.stringify(output, null, 2));
'@ | node --input-type=module
```

Observed output (stderr empty):

```json
{
  "node": "v24.20.0",
  "platform": "win32",
  "cases": [
    {
      "name": "partial temporary-file write failure",
      "error": "ENOSPC",
      "originalErrorPreserved": true,
      "destinationUnchanged": true,
      "descriptorClosed": true,
      "temporaryFiles": []
    },
    {
      "name": "serialization failure after opening temporary file",
      "error": "RangeError",
      "destinationUnchanged": true,
      "descriptorClosed": true,
      "temporaryFiles": []
    }
  ],
  "disposableHomeRemoved": true
}
```

No new correctness finding is raised. The two carried minors remain follow-ups;
the cleanup repair has direct supplemental evidence.

