# Fresh standards axis: GH-3 at 7c50718

Scope: pinned diff `git diff 3cdc6b52ff9ee49b46b088f5c054d6b8618025a6...7c507188d5b97c0c99add93c5c2615dd881001aa`; commit inventory `docs/sdlc/gh-3/evidence/review-r2/commits.txt`. Rerun inspection used `git diff 84b46e3..7c50718 -- src tests/node`. Its only changed files are `src/config.js`, `src/pyjson.js`, and `tests/node/cli-state.test.js`, all changed in product commit `93ca941`. No product, test, entry-point, package or gate changes occur between `93ca941` and the pinned head.

No open blocker or major on this axis. Three earlier minors remain open; one new minor concerns an added test. This is a scoped report, not a phase verdict.

## Earlier findings checked first

The canonical IDs below follow the build/verify records: r3 corresponds to r1 in my own prior standards report, and r4/r5/r6 correspond to its r2/r3/r4. No parent review, phase status, or other axis report was read.

- **r3 — resolved in 93ca941.** At `tests/node/cli-state.test.js:59`, Python availability is checked independently; an available Python must then exit successfully at line 64 and print `True` at line 65. The former success-only assertion is gone. The existing `evidence/r4/pause-control-linux.json` shows the positive control exiting 0 and an intentional factory import failure exiting 1 at the status assertion. Availability exclusion remains distinct from a factory/import failure.
- **r4 — minor — Standards — tests/node/events.test.js:78 — still open, unchanged.** The string-command test only expects `false`; a notify implementation that never launches a string command could satisfy it. Evidence/standard: lines 79–82 and sdlc-tdd, “Break the behavior” and observable effects. **Fix:** assert a launch-specific external result or use a real executable that records its single argument.
- **r5 — minor — Standards — tests/node/events.test.js:105 — still open, unchanged.** Both input size and expected rotated size derive from production `events.MAX_BYTES`, so changing the threshold changes the oracle with it. Evidence/standard: lines 105/107, DESIGN’s fixed rotation boundary, and sdlc-tdd’s independent expected-value rule. **Fix:** use literal/spec-derived 5,000,000- and 5,000,001-byte boundary fixtures and inspect rotation.
- **r6 — minor — Standards — tests/node/events.test.js:139 — still open, unchanged.** The timeout test observes elapsed time, event recording and a warning, but never observes child termination; omitting the kill effect would leave these assertions satisfied. Evidence/standard: lines 140–145, DESIGN lines 726–727 and sdlc-tdd’s skipped-effect check. **Fix:** assert child liveness or a delayed external effect, with a positive control that detects a surviving child.

Independent AC8/AC9 verification is not a change to these tests and does not silently close their test-quality follow-ups. No new minor was raised on unchanged code.

## New finding

### fresh-standards-1 — minor — Standards — tests/node/cli-state.test.js:35

**Issue/impact:** The new mode-0600 test ignores the CLI result and never confirms that `project add` wrote the new project. It seeds the file as 0600 itself; an early command failure leaving the original file untouched would satisfy both the final mode and no-temp-file assertions. That gives this regression test a false-positive path. This is coverage polish in a new test, not a weakened old assertion or evidence that the current product fails.

**Evidence/standard:** Lines 33–37 create/chmod the original file, discard `runCli`’s result, and inspect only unchanged properties. `C:/Users/eunho/.agents/skills/sdlc-tdd/SKILL.md`, “What a good test is,” requires a skipped effect to fail the test and assertions of observable behavior. Existing VERIFIED product behavior is not rerun here.

**Fix:** Assert CLI exit 0 (with stderr on failure) and the saved `projects.other` entry before asserting permissions and temporary-file cleanup.

## What was checked

- Read `AGENTS.md`, `CLAUDE.md`, `GLOSSARY.md`, all 1,130 lines of `docs/DESIGN.md`, all three ADRs, sdlc-review and sdlc-tdd, the complete `cli-state.test.js`, `helpers.js`, `scripts/test.sh`, both package files, build/verify records, the supplied commit inventory, and my own prior `evidence/review/standards.md`. A standards-file search found only the root AGENTS/CLAUDE instruction files and no additional coding/contribution/linter rules.
- Reviewed every new source/test hunk, its surrounding code, and the unchanged event tests needed for r4/r5/r6. Compared the read source, standards, package and gate files with their pinned `7c50718` versions after normalizing CRLF; each matched.
- Checked runtime and repository rules: Node >=24, plain JavaScript ES modules, no build step, committed lockfile, no runtime dependency added, no Python product or skill changes, and no new factory phase/state behavior. The existing JSON adapter and atomic-write seam remain within their documented modules.
- Checked all added lines for suppressions, disabled checks, skipped/todo/only tests, loosened assertions and stubs. The Python status assertion is strengthened. The new Windows exclusion is limited to a POSIX-mode assertion, which Windows cannot implement; it does not waive the supported-platform behavior. No new unimplemented stub, suppression, or loosened assertion was found.
- Checked test quality: new tests invoke the real CLI with isolated homes and filesystem collaborators. The large-integer oracle is a known exact decimal literal; malformed-input diagnostics use a synthetic token and assert exit/error behavior. Raw config bytes and mode are observable under the explicit shared-file contract. The new permission test’s missing rewrite observation is reported above. No broad internal mocks or new production-derived oracle were added.
- Checked the standards smell baseline in the changed code: naming, duplication, responsibility boundaries, repeated branching, speculative abstractions and forwarding layers. The numeric cases extend the existing JSON adapter; the descriptor lifecycle stays local to the existing writer. No additional material standards finding.
- Read the recorded failure control for r3. Accepted verify.md’s Windows/Linux gates and VERIFIED behavior at product `93ca941`; no acceptance check or gate was repeated. This review wrote only this named report and did not fetch, claim a phase, alter status/decisions, commit, push, label, or create agents/terminals.
