# Correctness axis: gh-3 review rerun

Traced the complete new runtime hunks through config merging/loading/saving,
CLI project update/list/error handling, state pause/resume, ledger append/read/
summaries/JSON rendering, events read/follow/notify rendering and Python's
reference config writer. Reviewed existing independent verify receipts without
repeating their VERIFIED behavior.

The BigInt representation passes through clone/deepMerge unchanged, is distinct
from dictionaries/floats, prints exact integer digits and converts only at the
float consumer. Existing boundary/signed/nested/81-digit and ledger/events
evidence is in evidence/r4/regressions-{win32,linux}.json. No new incompatibility
on the required paths was found.

The new atomic writer exclusively opens before owning a temp file, closes the
descriptor in finally, renames only a completed file, and removes its own temp
on failure. r13 is resolved in 93ca941: independent actual rename failures leave
the destination directory intact and no temporary file on Windows and Linux
(evidence/r4/regressions-{win32,linux}.json).

Additional failure-path probes, not duplicates of verify's acceptance checks:

```
node docs/sdlc/gh-3/evidence/review-r2/write-failures.mjs
exit 0
serialization failure: RangeError; destination unchanged; no temp file; PASS
exclusive-create collision: EEXIST; sentinel and destination unchanged; PASS
temporaryRootRemoved: true
```

The first case also observes closed file cleanup on Windows. The second uses
a deterministic random suffix to prove that the wx-open failure does not
overwrite or remove a pre-existing file. Receipt: write-failures.json.

Existing r7 (src/cli.js:343/:292) remains minor: inherited invalid command names
exit 1 rather than Python's usage exit 2, reconfirmed by verify's current-head
consumer. Existing r12 (src/events.js:183) remains minor: stat/open rotation
interleaving is unchanged; its original controlled repro still applies. No new
minor is raised on unchanged code. r13 is closed, not carried as a follow-up.

Correctness result: no open blocker or major; existing minors r7 and r12 retained.
