# Correctness subreview: gh-3 at 84b46e3

Read-only correctness axis; no phase claim, status update, product edit, commit, push, agent, or terminal. Two minor follow-ups below; no additional blocker or major. The parent's existing findings remain parent-owned and are not re-raised here.

## Scope and checks

- Read AGENTS.md and docs/DESIGN.md first, followed by spec.md, plan.md, build.md, verify.md, decisions.tsv and evidence/review/commits.txt.
- Inspected the pinned three-dot diff, `git diff 3cdc6b52ff9ee49b46b088f5c054d6b8618025a6...84b46e3`, concentrating on all added product modules, the entry point and related test coverage. Compared the Python config/ledger/event/time behavior where relevant.
- `git diff --stat e93a678 84b46e3 -- src bin scripts tests/node package.json package-lock.json` produced no output. The working product files also match the pinned head. AC1–AC16 remain supported by verify.md's existing Windows/WSL proof; none was rerun. The parent already ran the mandatory gate, so this subreview did not repeat it.
- Checked configuration merge and preservation, CLI dispatch/error handling, numeric serialization, UTC-day handling, ledger append ordering and descriptor cleanup, event rotation/follow ordering, notify exit/timeout cleanup, and atomic state/config writes. No broad matrix or network/paid action was run. Security analysis is left to its own axis.
- Ran only the two focused scenarios in `correctness-followups.mjs` under a disposable FACTORY_HOME. The home was removed in finally. The rotation test controls the exact filesystem interleaving; it does not measure the race's natural frequency.

## Existing parent proof inspected — not new findings

Read `correctness-probe.mjs` and `correctness-probe.json` without rerunning them. Their reproduction command is `node docs/sdlc/gh-3/evidence/review/correctness-probe.mjs .`.

- Config preservation: both project-add commands exit 0, but Python retains unrelated `external_id` and existing-project `keep_id` as `9007199254740993`; Node rewrites both to `9007199254740992`. This is the parent's existing data-loss finding, at src/pyjson.js:27 through src/cli.js:246. Do not create another issue for it.
- Inherited command names: `toString` and `project toString` exit 2 in Python. Node exits 1 with `factory: Cannot read properties of undefined (reading 'options')`. These are the parent's existing usage-exit finding, at src/cli.js:292 and src/cli.js:343. Do not create another issue for them.
- The supplied symlink-plus-parent path resolves identically in the recorded Windows case. No new path-resolution finding is claimed.

## c1 — minor — correctness — src/events.js:183

**Issue and impact.** follow() stats the pathname, then opens it outside any retry handling. An emitter can rename events.jsonl after that stat and before the open, leaving the pathname absent until its next append. The open throws ENOENT, permanently closing the async iterator; the CLI's main catch would return exit 1, and later events are no longer followed. The previously verified normal rotation and larger-replacement paths remain proven; this is a narrow interleaving follow-up. Python has the same stat/open exposure, so this is not claimed as a new parity regression.

**Run and output.** `node docs/sdlc/gh-3/evidence/review/correctness-followups.mjs .`, Windows Node 24, exit 0, stderr empty. The script uses a real rename triggered immediately after the follower's stat, then creates a replacement after observing the rejection:

```text
rotation between follower stat and open ends the iterator
observed.error.code = ENOENT
observed.error.message = ENOENT: no such file or directory, open '<temporary home>/events.jsonl'
afterReplacement = { done: true }
```

Full output: `correctness-followups-output.json`. Exit 0 means the repro assertions confirmed the reported behavior, not that the product handled the race.

**Fix direction.** Catch an ENOENT from opening the file and poll/retry without advancing the cursor; use fstat on the opened descriptor to reconcile rotation identity and size before reading.

## c2 — minor — correctness — src/config.js:110

**Issue and impact.** writeJson() creates its temporary file, but has no cleanup path if writing or renaming fails. A failed save therefore leaves an unreferenced .<name>.<pid>.<random> file. Repeated failed writes accumulate files even though each operation reports failure. This is cleanup of an exceptional write path, not evidence that a successful save loses its destination. Python save_user_config has the same missing cleanup, so this is an inherited improvement opportunity rather than a demonstrated parity failure.

**Run and output.** The same command above calls the exported writer with a destination that is already a directory, producing an actual filesystem rename failure rather than a mocked error:

```text
atomic rename failure leaves the completed temp file
error.code = EPERM
destinationStillDirectory = true
leftovers.length = 1
leftovers[0].name = .blocked.json.32808.4mrhx1m9
leftovers[0].contents = {\n  "sample": "pending write"\n}\n
```

Full output: `correctness-followups-output.json`; command exit 0, stderr empty.

**Fix direction.** Wrap the temporary-file write and rename in try/finally and remove only that invocation's temporary pathname on failure, preserving the original error.

## Execution limitation

An initial nonterminal `hc exec --cwd D:/code/software-factory.gh-3 --timeout 5 node docs/sdlc/gh-3/evidence/review/correctness-followups.mjs D:/code/software-factory.gh-3` returned no output before the caller's 10-second ETIMEDOUT. The bounded direct Node invocation above completed in about 1.2 seconds. Both receipts are retained in correctness-followups-output.json; the transport timeout is not a product finding.

## Handoff

Delivered the report path with `hc send t66` through the calling environment, without allocating a terminal. Exit 0; receipt: `{ "started": true, "status": "working", "turn": 1 }`.
