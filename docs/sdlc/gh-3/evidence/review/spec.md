# SPEC review: gh-3 at 84b46e3

Pinned diff: `git diff 3cdc6b52ff9ee49b46b088f5c054d6b8618025a6...84b46e3`.
Commit list: `docs/sdlc/gh-3/evidence/review/commits.txt`.
This is the SPEC axis artifact only; it assigns no phase verdict or status.

## Checks

- Read `spec.md`, `plan.md`, `build.md`, `verify.md`, `decisions.tsv`, `answers.md`, `docs/DESIGN.md`, the commit list, and the pinned product/documentation/test diff.
- Resolved the pinned head to `84b46e37f15401dbf81111eaa760ec6ee22a8e7e`. The diff from verified product head `e93a678` to the pinned head is empty outside `docs/sdlc`; verified behavior was not rerun.
- Matched AC1-AC3 to config loading, project/risk merging, escalation, CLI errors, and the exported family-split check. The CLI deliberately does not enforce family split: spec lines 216-223 record the approved decision, corroborated by `answers.md:3` and `decisions.tsv:18`.
- Matched AC4-AC6 and AC13 to ledger reading/writing, Python-style formatting, UTC summaries, host defaults and append concurrency. The no-lock decision and whole-float ledger-write exception are explicitly in spec lines 244-256; neither is unauthorized scope.
- Matched AC7-AC9 to event display/follow, message generation, rotation and notify selection/argv/timeout behavior. Accepted the existing r3 proof for the specified fixtures and the v1/v2/v4 repairs. The broader Windows locale assumption is recorded below.
- Matched AC10-AC12 to shared pause/breaker files, project add/list, shell exit codes, later-command rejection and entry-point handling. The config-preservation requirement has the gap below.
- Matched AC14-AC16 to the unchanged Python product, landed gate config, package/lock, approved Node rule and docs. The pinned diff changes no Python product file. `evidence/r3/ac15-config.json` preserves the gh-2 gates/limits and changes only `commands.test`; the package and lock add no dependency.
- All 47 distinct concrete `evidence/...` references extracted from `verify.md` resolve to nonempty files, including each AC row and `evidence/r3/final-audit.json`. The define probe sections supporting the numeric-format, append, CLI and notify decisions also resolve.
- The approved WSL proof and unexecuted macOS assumption are explicit in spec lines 336-337 and `decisions.tsv:41`. No new approval is inferred from the build log or the plan's compatibility exclusions.
- Read the v1-v4 build replies and their r3 closure evidence pointers. Those verified fixtures remain accepted; neither finding below repeats those cases.

## Findings

### spec-r1 — blocker — SPEC — project updates can change unrelated integer values

- Location: `src/pyjson.js:27`; write path at `src/cli.js:238` and `src/cli.js:246`.
- Spec quote: `docs/sdlc/gh-3/spec.md:123`: "the config file it writes loads in each implementation as the same value"; lines 125-126: "Every other key of the file and of an existing `app` entry is kept."
- Wrong behavior: an unrelated valid JSON integer outside JavaScript's safe-integer range is rounded during `project add`, then the entire config is overwritten with that changed value. For example, `{"operator_metadata":{"external_id":9007199254740993}}` passes through `JSON.parse` as `9007199254740992`, and that rounded integer is saved even though the requested edit concerns only a project. This is persistent alteration of an unrelated config value, rather than a display-only parity difference.
- Evidence: static trace in the pinned diff. `loads` returns the already-converted numeric value unchanged for integer tokens (`src/pyjson.js:26-30`); only decimal/exponent tokens get a wrapper, which also contains a Number. `readJsonFile` uses `loads` (`src/config.js:90`); `project add` loads the whole user config and calls `saveUserConfig`; `writeJson` serializes it with `dumps` (`src/config.js:107-111`). `numberStr` serializes that rounded Number (`src/pyjson.js:50-52`). No approved spec decision permits changing unrelated numeric values. The existing small-integer/float preservation fixtures in `tests/node/cli-state.test.js:105` and `tests/node/cli-state.test.js:115` do not establish this boundary.
- Fix direction: preserve exact integer source values through config read/modify/write, using a lossless representation analogous to the float wrapper, and cover an unrelated large integer through the public project-add/readback seam.
- Evidence limit: source review only; no new product execution or test was performed.

### spec-r2 — minor — SPEC — Windows byte parity is narrowed to single-byte ANSI pages

- Location: `src/out.js:27`; fallback at `src/out.js:41`.
- Spec quote: `docs/sdlc/gh-3/spec.md:18-20`: "on Windows, macOS and Linux. For the same factory home and the same arguments, each command prints what `bin/factory` prints and exits with the same code"; line 31: "The same output" means the same stdout byte for byte and the same exit code.
- Wrong behavior: the implementation intentionally falls back to UTF-8 for ANSI pages it cannot turn into a 256-entry single-byte map. That is an additional parity exception for non-UTF-8 multibyte Windows locales, such as ACP 932/949, where native redirected Python output uses that locale encoding. Representable text can therefore produce different bytes; unrepresentable text can also lose Python's encoding-failure exit behavior.
- Evidence: `src/out.js:15-16` explicitly documents the fallback, `ansiEncoder` builds only a byte-to-character inverse map, and a failed decoder leaves `ansi = null`; `emit` then writes UTF-8. `build.md:85` records "single-byte pages; others stay UTF-8". The approved parity exceptions in spec lines 230-234 cover argparse and JSON-parser text, not Windows locales. `verify.md:64-68` and the r3 encoding evidence prove the operator's cp1252 cases; they do not supply approval or evidence for the fallback on another ACP.
- Fix direction: honor the actual non-UTF-8 multibyte ACP, or send that scope restriction back to define for an explicit decision. A native Python/Node event comparison under ACP 932 or 949, with one representable and one unrepresentable non-ASCII string, would settle the additional locale behavior.
- Evidence limit: this locale path was not run in this axis; reported as a follow-up rather than a reproduced regression of the verified cp1252 cases.

## Review boundaries

Only `docs/sdlc/gh-3/evidence/review/spec.md` was written. No product edits, phase claim/status changes, commit, push, agents, terminals, or test reruns were made by this axis.
