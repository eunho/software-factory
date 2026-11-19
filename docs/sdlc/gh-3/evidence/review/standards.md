# Standards axis: GH-3 at 84b46e3

Scope: `git diff 3cdc6b52ff9ee49b46b088f5c054d6b8618025a6...84b46e3`. The saved `diff.patch` matches that exact diff (SHA-256 comparison). Commit inventory: `docs/sdlc/gh-3/evidence/review/commits.txt`. This is an axis report only; no phase status was claimed or changed.

## Checks

- Read `AGENTS.md`, `CLAUDE.md`, all of `docs/DESIGN.md`, ADRs 0001–0003, `GLOSSARY.md`, and the ticket's spec, plan, build, decisions and verify records. No additional standards/instructions were present in the checked source/test directories or the report's ancestor directories.
- Reviewed every added production JavaScript module, entry point, gate script, package/lock file, and all nine Node test files plus their helpers/fixtures. Compared the ported assertions with `tests/test_config.py`, `test_cli.py`, `test_ledger.py` and the relevant `test_extras.py` cases.
- Runtime rules: plain JavaScript ES modules, Node >=24, no build step, no runtime dependencies, and a committed lock file. No Python product file or installed/repository skill changed. DESIGN changes accompany the runtime, notify and ledger changes.
- Test seams: CLI subprocesses and the named public config/ledger/events interfaces; real filesystem/process collaborators and isolated factory homes. Shared-file byte assertions are part of the explicit interoperability contract, rather than an undocumented storage side channel. Expected CLI tables/messages come from independent Python probes/literals. Capturing stderr observes contractual logging. The empty `fcntl` module is used only for non-locking Python reads; mixed writers require real `fcntl`.
- Bar comparison: no old test was deleted or loosened, and no `.only`, todo test or lint/coverage suppression was added. The Windows symlink exclusion, fcntl/Python availability exclusions, Windows-specific encoding/batch tests and gate's Python availability check are consistent with the spec/ADR platform rules; they are not findings. Later-child commands deliberately return the specified exit-2 diagnostic, not an unimplemented M1 stub. The separate suppression in r1 goes beyond availability.
- Smell baseline: checked naming, duplication, module responsibilities, data clumps, repeated branching, speculative abstractions and forwarding layers. The Python-shaped module split and formatting adapter follow the approved parity design; no additional material smell finding.
- TDD provenance: build.md records passing slice/gate runs, while the earlier verify artifacts preserve the failing public repros for v1–v4. Those records do not establish red-first execution for every individual added Node test; no such claim is made here.
- No tests or acceptance repros were run. Existing verification at the same product content was read as evidence; this review does not re-prove its acceptance verdicts. Only this report was written; no commits/pushes, agents or terminals were created.

## Findings

### r1 — blocker — Standards — tests/node/cli-state.test.js:34

**What/why:** The Python interoperability assertion runs only when the Python subprocess already succeeded: `if (py.status === 0) assert.equal(...)`. When Python exists but importing the factory or calling `daemon.is_paused()` fails, the test silently succeeds without checking interoperability. This is a new failure suppression, distinct from the permitted skip when Python is unavailable, and can make the gate green after a real Python-side regression.

**Rule/evidence:** `C:/Users/eunho/.agents/skills/sdlc-review/SKILL.md:44` makes a new suppression a blocker. `C:/Users/eunho/.agents/skills/sdlc-tdd/SKILL.md:32` requires a test to fail when its behavior breaks. Spec AC10 (`docs/sdlc/gh-3/spec.md:113`) requires Python to observe Node's pause. Lines 31–34 swallow any unsuccessful Python result, not just missing Python.

**Fix direction:** Detect Python availability separately and report an explicit availability skip; when available, assert subprocess success (including stderr on failure) and then assert `True`.

### r2 — minor — Standards — tests/node/events.test.js:78

**What/why:** The string-command test calls Node with message `-e` and asserts only `false`. Returning `false` immediately for every string command would still pass this test. It does not independently observe that the executable launched or received the message as its single argument.

**Rule/evidence:** `C:/Users/eunho/.agents/skills/sdlc-tdd/SKILL.md:32` and `:37` require assertions that detect a skipped effect and observe behavior. Spec AC9 (`docs/sdlc/gh-3/spec.md:104`) defines the string-to-argv behavior. The other notify sink cases use list commands, so they do not protect the string branch. This is an added weak test, not a loosened pre-existing assertion.

**Fix direction:** Assert launch-specific external output, such as the captured Node missing-script diagnostic, or use a real executable fixture that records its argument and assert that record.

### r3 — minor — Standards — tests/node/events.test.js:105

**What/why:** Both the seeded rotation size and expected rotated size are taken from production's `events.MAX_BYTES`. Changing that constant to an incorrect threshold changes the test's input and expectation together, so the test still passes despite its title promising the fixed 5,000,000-byte contract.

**Rule/evidence:** `C:/Users/eunho/.agents/skills/sdlc-tdd/SKILL.md:38` requires an independent expected value. Spec AC8 (`docs/sdlc/gh-3/spec.md:100`) fixes the boundary at 5,000,000 bytes; lines 105/107 instead use the implementation constant. This is a shared-oracle weakness, not evidence that current rotation is wrong.

**Fix direction:** Seed literal/spec-derived 5,000,000 and 5,000,001-byte cases and assert the externally visible rotation boundary independently of the exported constant.

### r4 — minor — Standards — tests/node/events.test.js:139

**What/why:** The test named “a command still running at the timeout is stopped” checks emit's elapsed time, recording and warning, but never observes that the child stopped. Removing only `child.kill('SIGKILL')` from `src/events.js:101` leaves those assertions satisfied while the sleeper remains alive.

**Rule/evidence:** `C:/Users/eunho/.agents/skills/sdlc-tdd/SKILL.md:32` requires a skipped effect to fail the test. Spec AC9 (`docs/sdlc/gh-3/spec.md:108`) separately requires stopping the command; returning promptly and logging the timeout do not prove that effect. This is a coverage weakness, not a claim that the current kill fails.

**Fix direction:** Have the subprocess fixture expose liveness or a delayed observable effect, and assert termination after the deadline, with a positive control showing the fixture would reveal a surviving child.
