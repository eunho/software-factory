# Standards axis: gh-3 review rerun

Read AGENTS.md, CLAUDE.md (imports AGENTS), DESIGN, GLOSSARY, ADRs 0001-0003,
package/lock files, gate script, changed tests/helpers, and the sdlc-tdd skill.
No separate CODING_STANDARDS, CONTRIBUTING or linter configuration was found.
Compared every new product/test hunk since 84b46e3. Prior unchanged code retains
its earlier review; no new minors are raised on it.

- r3 is resolved in 93ca941. Availability is checked by a separate python3
  invocation; once available, the actual daemon import/read must return 0 and
  True. The former conditional assertion is gone. The independent positive and
  deliberate-import-failure controls in evidence/r4/pause-control-linux.json
  return 0 and 1 respectively. This is the permitted Python-availability branch,
  not suppression of an available collaborator's failure.
- Existing minor r4/r5/r6 remain at tests/node/events.test.js:78/:105/:139;
  the string notify observation, constant-derived rotation oracle and timeout
  child-liveness test have not changed. Their prior evidence remains applicable.
- New r14, minor, tests/node/cli-state.test.js:35: the mode regression ignores
  project add's result and never checks that the update happened. The fixture is
  chmodded to 0600 before the command, so a command that exits unsuccessfully
  without writing leaves every asserted condition true. This cannot distinguish
  successful private replacement from no replacement. sdlc-tdd requires observing
  the behavior after the write; the independent Linux verify probe does so, hence
  this is a test-coverage follow-up rather than evidence that the fix is broken.
  Fix: assert exit 0 and read back the added project before checking mode/temp files.

The other new tests drive the public CLI with independent integer/text literals.
The POSIX mode test's explicit Windows exclusion reflects unsupported OS mode
bits; Linux gate evidence proves that test ran. No existing assertion was weakened,
no new suppression introduced, and no unimplemented product stub added. Runtime
code remains standard-library ES modules, offline node:test, no new dependency,
no Python changes, no skill changes, and no change to human gates or limits.

Standards result: no open blocker or major; minors r4/r5/r6/r14.
