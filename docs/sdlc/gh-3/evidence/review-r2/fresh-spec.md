# Fresh SPEC subreview: gh-3 at 7c50718

This is a scoped SPEC-axis report for t6s, not a phase verdict.

Pinned cumulative diff: `git diff 3cdc6b52ff9ee49b46b088f5c054d6b8618025a6...7c507188d5b97c0c99add93c5c2615dd881001aa`.
Commit list: `docs/sdlc/gh-3/evidence/review-r2/commits.txt`.
Prior reviewed head: `84b46e37f15401dbf81111eaa760ec6ee22a8e7e`.
New product diff: `git diff 84b46e3..7c50718 -- src tests/node` (three files, +55/-7).

## Result

No new SPEC finding and no open SPEC blocker or major. Earlier r1 is resolved;
r2 and r10 remain existing minor follow-ups. No new minor is raised on unchanged code.

## Earlier findings checked first

### r1 — resolved in 93ca941 — SPEC — exact config integers

Location: `src/pyjson.js:25`, consumed by `src/config.js:90` and
`src/cli.js:238` through `src/cli.js:246`.

Spec: `spec.md:123` requires that the written config "loads in each
implementation as the same value"; `spec.md:125-126` says "Every other key of
the file and of an existing `app` entry is kept."

`loads` now obtains an unsafe integer directly from its JSON source as BigInt;
`pyRepr`, `dumps`, truthiness and numeric conversion support that representation.
Config cloning and the project rewrite preserve it without converting it to Number.
The added public project-add test retains `9007199254740993` in unrelated metadata
and an existing project entry. Verify's committed
`evidence/r4/regressions-win32.json` and `evidence/r4/regressions-linux.json`,
with consumer `evidence/r4/regressions.mjs`, additionally record signed, boundary,
nested and 81-digit values read back exactly by Python, plus ledger/event output
consumers. This closes the preservation finding; those VERIFIED cases were not rerun.

### r2 — minor — SPEC — Windows multibyte locale parity remains deferred

- Location: `src/out.js:27` (UTF-8 fallback at `src/out.js:41`).
- Spec quote: `spec.md:18-20` requires the commands "on Windows, macOS and Linux"
  to print what Python prints and exit with the same code; `spec.md:31` defines
  output as "the same stdout byte for byte and the same exit code."
- Issue/impact: the encoder still constructs only a 256-entry single-byte map.
  Unsupported multibyte ANSI pages fall back to UTF-8, so ACP 932/949 can differ
  from Python's redirected bytes and encoding-failure exit behavior.
- Evidence/standard: unchanged `src/out.js:15-16,27-30,41` and
  `build.md:85` explicitly retain that fallback. `verify.md` proves cp1252 and
  expressly leaves ACP 932/949 unproven. The approved exceptions in
  `spec.md:230-234` cover help/argument text and JSON-parser details, not locales.
  This is the earlier additional-locale follow-up, without a new execution claim.
- One-line fix: implement the actual multibyte ACP or obtain an explicit spec
  decision narrowing locale coverage, with a native Python/Node comparison.

### r10 — minor — SPEC — historical glob-probe evidence still does not resolve

- Location: `docs/sdlc/gh-3/decisions.tsv:22` at the pinned head (the row naming
  `node --test "tests/node/**/*.test.js"`).
- Spec context: `spec.md:169-170` requires that "The Node suite passes with a
  `PATH` holding only node, git and the shell's own tools" and that it runs
  offline. This finding concerns the historical rationale's audit trail, not
  whether current gate behavior meets that criterion.
- Issue/impact: the row cites `probe in this run (scratchpad nt/)` for the
  directory-versus-glob choice. That scratchpad is absent and no committed probe
  is named, so a reviewer cannot inspect the original evidence for the claim.
- Evidence/standard: the pinned row is unchanged; `nt/` does not exist in the
  worktree. The review skill says a decision whose evidence does not resolve is
  a SPEC finding. Current gate and reduced-PATH evidence independently establish
  AC15, so this remains the existing minor documentation follow-up.
- One-line fix: replace the scratchpad reference with a committed command/output
  artifact supporting the glob choice, or an explicit supported rationale.

## What was checked

- Read the requested spec, plan, build, verify, decisions, answers and complete
  `docs/DESIGN.md`; the prior own-axis `evidence/review/spec.md`; the own-axis
  rerun notes; and the pinned commit list. Parent `review.md`, ticket status,
  and other axes' report contents were not read.
- Checked every hunk of the new `src`/`tests/node` diff and the surrounding
  changed runtime. The prior own-axis report supplies cumulative AC1-AC16
  coverage of unchanged code; it was not reopened for new minor observations.
- `src/pyjson.js`: the lossless integer representation and all added support
  branches implement AC11's preservation requirement and the number-source
  decision at `spec.md:235-241`. They introduce no new command or dependency.
- `src/config.js:93`: source-free malformed-JSON diagnostics retain the required
  `factory: <path>: invalid JSON: ` prefix and exit behavior. AC2 at
  `spec.md:46-50` explicitly permits a different parser detail; withholding the
  input does not narrow the accepted config data.
- `src/config.js:108-123`: exclusive mode-0600 temporary creation, descriptor
  closure, rename and cleanup stay within the prior config-write repairs.
  The persisted JSON fields and shared pause/breaker formats remain those of
  AC10/AC11. Verify records both the private-file case and an actual failed
  rename without leftover temporary files.
- `tests/node/cli-state.test.js`: the new project-preservation, private-file and
  malformed-config assertions correspond to those repairs. The changed pause
  test checks Python availability separately, then requires exit 0 and `True`
  when Python exists, supporting AC10's Python-observes-pause requirement.
- Reviewed the builder's attempt-4 replies (`build.md:104-120`) as claims against
  the implementation and committed verification evidence. Unchanged r2/r10 are
  explicitly retained rather than described as repaired.
- Confirmed `git diff --quiet 93ca941ca71214825413d9171694ff30430d6aa3..7c507188d5b97c0c99add93c5c2615dd881001aa -- . ':!docs/sdlc'`
  exits 0. Verify's headline claim SHA is older, but its explicitly verified
  product SHA is exactly `93ca941`; later pinned commits contain artifacts only.
  The 16 VERIFIED criteria therefore require no behavioral rerun for this axis.
- All 47 distinct concrete evidence links in pinned `verify.md` resolve to
  nonempty files. All 24 concrete file paths extracted from the pinned decision
  log exist; the historical prose scratchpad reference remains the r10 exception.
  The referenced define-probe sections 1-8 exist. New pinned decision rows
  48-52 point to the human answer, approved platform assumption, existing public
  consumer and current verification report. The operator's `continue` answer
  authorizes continuation and does not amend parity or locale scope.
- Retained the approved family-split module-seam decision (`spec.md:216-223`)
  and WSL/macOS evidence limitation (`spec.md:336-337`); neither the plan nor
  build log supplies an additional approval to narrow requirements.

Only this named report was written. No product edits, phase invocation, claims,
status/decision changes, fetch, commit, push, labels, agents, terminals, or test
reruns were performed. Completion is reported to t6s through the requested `hc send`.
