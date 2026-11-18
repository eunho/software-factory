# SECURITY axis review: gh-3

Read-only subreview of `3cdc6b52ff9ee49b46b088f5c054d6b8618025a6...84b46e37f15401dbf81111eaa760ec6ee22a8e7e`.
Commit inventory: [commits.txt](commits.txt). Applied `C:/Users/eunho/.agents/skills/sdlc-security/SKILL.md`; read `AGENTS.md`, `docs/DESIGN.md`, `spec.md`, `build.md`, and `verify.md`.

**Findings: two blockers.** These are review findings, not a phase status or claim. No product, status, commit, or push changes were made. No agents or terminals were started.

## Threat model and boundary checks

Assets: existing hub/peer bearer tokens in user configuration, shared-home config/state/ledger/event integrity, and the operator's subprocess authority. The local operator, CLI arguments, `FACTORY_HOME`, executable environment, and operator-owned configuration already select projects and notify executables. Control of that configuration alone is not a new privilege escalation. Other OS users and diagnostic-log readers are not implicitly entitled to credentials.

M1 adds local commands and library modules, with no HTTP endpoint, authentication flow, model run, issue ingestion, or external service. No new path lets issue/model text supply command arguments, filesystem roots, or notify configuration. Existing Python behavior is context, not an expansion of scope.

| Boundary / use case | Abuse case and check | Result / evidence |
|---|---|---|
| CLI arguments: steps, ledger/events, projects, pause/resume | Invalid flags/tracker, prototype names, traversal in a project name. | Parser descriptors/tracker choices are fixed (`src/cli.js:36-97,237-248`). Reused verified AC2/AC11/AC12 and special-key evidence. Project names are existing operator inputs; arbitrary names do not acquire another identity or extra OS rights. No new remote authorization action. |
| Environment / paths | Redirect `FACTORY_HOME`, ledger project paths, parent symlinks, or the Windows registry executable via environment. | Requires control of existing operator environment/config or owned directories. Reviewed `src/config.js:31-64`, `src/ledger.js:15-30`, `src/out.js:22-24`; no lower-trust caller newly supplies these values. No new confinement guarantee is claimed. |
| JSON configuration | Malformed secret-bearing JSON; `__proto__` / `constructor.prototype` global pollution or inherited agent names. | **security-2** for diagnostics. `deepMerge` clones own entries and defines own properties (`src/config.js:68-84`); project/step/agent lookups check own keys. Existing special-key readback evidence: `../r3/extra-win32.json` and `../r3/extra-linux.json`. Local shallow assignment to temporary objects does not mutate `Object.prototype`; trusted config can already explicitly select step values. |
| Shared-home overwrites, deletion, rotation | Broaden token-file permissions; delete a symlink target; derive a recursive deletion from ticket text. | **security-1**. State paths and event rotation suffixes are fixed. Resume nonrecursively removes two fixed entries (`src/state.js:43-45`), unlinking a symlink rather than its target. Project add stores/inspects checkout paths, without deleting or executing them. No new issue-derived destructive path. |
| Ledger/events/breaker contents | Smuggle code, corrupt audit data, print control/issue text, exhaust resources. | JSON parsing, no eval/HTML/query sink. Malformed-ledger warnings contain file/line, not source data. New M1 callers do not ingest issue text; library message fields remain trusted-producer inputs. Whole-file reads and unbounded trusted-hook output also exist in Python, so are not new lower-trust DoS findings. Reviewed `src/ledger.js`, `src/events.js`, `src/state.js`, `src/pyjson.js`. |
| Notify subprocess / child output | Shell metacharacters in messages, waiting on stdin, indefinite child, secret-bearing failure output. | `shell:false`, ignored stdin, configured event selection, 20-second timeout (`src/events.js:78-129`). Reused AC9 evidence `../r3/ac9-win32.jsonl` / `ac9-linux.jsonl`. `tests/node/events.test.js` tests literal shell syntax, timeout, and batch refusal. An operator-selected shell is existing operator authority. Last-300-character failure-output logging is inherited from Python; no new recipient. |
| CLI stderr / logs | Copy private config tokens into captured/shared diagnostics. | **security-2**. Unexpected-error stacks require explicit `-vv`; that does not remove source excerpts already in parser messages. |
| Dependencies / evidence / personal data | Malicious install script/package; committed credentials or environment dumps; unnecessary new personal-data store. | Package/lock contain zero dependencies or install scripts; dependency-audit requirement is inapplicable. Scanned all 284 changed blobs for credential signatures, credential URLs, secret/auth/token keywords, and whole-environment output patterns; no candidates. [security-checks.json](security-checks.json). No new personal-data category/store or retention flow. |

Spoofing/elevation remain bounded by the existing OS identity and trusted executable configuration; tampering/repudiation retain the existing local-file authority and audit model. Disclosure has the two new paths below. Trusted local producers' existing resource-exhaustion possibilities were not promoted to new remote attacks. No network fetch/redirect or cross-origin boundary was added.

## Findings

### security-1 — blocker — project add makes private credential configuration group/world readable

- **Location:** `src/config.js:110` (temporary file creation; renamed at line 111), reached by `src/cli.js:246` through `saveUserConfig`.
- **Issue:** `fs.writeFileSync(tmp, ...)` supplies no private mode. Under ordinary umask `022`, it creates a `0644` replacement. Renaming over an existing `0600` config discards its private mode. Python's existing writer uses `tempfile.mkstemp`, which creates `0600`.
- **Impact:** Ordinary `project add` preserves `hub.token` / `machines.*.token` while potentially granting other local users read access when the home path is traversable. These tokens authenticate the configured read-only hub APIs and can expose ticket/board/artifact data. The attacker need not modify config or choose the command. A `0700` parent or umask `077` masks the exposure.
- **Evidence:** [security-permissions-linux.json](security-permissions-linux.json): exact pinned source on WSL Linux / Node 24.21.0; initial config `0600`; Python save `0600`; Node CLI `project add` exit 0, replacement `0644`, synthetic tokens retained, group/other read bits set, parents traversable. [security-permissions.mjs](security-permissions.mjs) reproduces this using synthetic credentials in a disposable home, which was removed.
- **Fix direction:** Exclusively create the temp file with mode `0600` (for example `openSync(tmp, 'wx', 0o600)`), write through its descriptor, close, then rename; clean up on failure. Keep configuration private on first creation and replacement. Add a POSIX regression starting with a `0600` token-bearing config under umask `022`, asserting no group/other permission bits after `project add`.

### security-2 — blocker — malformed config can disclose a complete token in stderr

- **Location:** `src/config.js:92`, emitted by `src/cli.js:363`.
- **Issue:** The reader copies the raw Node `JSON.parse` `SyntaxError.message` into its public error. Some messages contain a source excerpt. Omitting quotes around a token can copy that token verbatim into `factory: ... invalid JSON: ...`. Python reports error kind/line/column without source values.
- **Impact:** Malformed secret-bearing config moves credential material from a private file into diagnostics. A complete short hub token fits the excerpt; longer credentials can be partially revealed. Disclosure to another principal requires captured/shared stderr with readers who lack config access; M1 does not itself send diagnostics over a network. This concerns credential output, not ordinary file paths or a claim that operator config is attacker-owned.
- **Evidence:** [security-diagnostics-linux.json](security-diagnostics-linux.json): exact pinned Node CLI `steps` on a private config with an intentionally unquoted synthetic hub token exits 1, empty stdout, and the entire synthetic token in stderr. Python's config reader also exits 1 with no token. Stored diagnostics redact the synthetic value. [security-diagnostics.mjs](security-diagnostics.mjs) reproduces this in a disposable home and removes it afterward.
- **Fix direction:** Emit a source-free parse error: a stable description with safe numeric location metadata, or a generic invalid-JSON message. Do not copy parser messages containing source snippets. Add malformed secret-bearing fixtures and assert no secret substring appears in stderr, including verbose diagnostics where supported.

Both severities follow the skill's rule that an exposed secret is a blocker. No actual committed credential was detected, so there is no credential-rotation incident to report from this review.

## Reproduction and limits

Direct subprocess invocations used the existing WSL Node binary; no terminal was created:

```text
wsl.exe -d Ubuntu -- /home/eunho/.local/node-v24/bin/node /mnt/d/code/software-factory.gh-3/docs/sdlc/gh-3/evidence/review/security-permissions.mjs /mnt/d/code/software-factory
wsl.exe -d Ubuntu -- /home/eunho/.local/node-v24/bin/node /mnt/d/code/software-factory.gh-3/docs/sdlc/gh-3/evidence/review/security-diagnostics.mjs /mnt/d/code/software-factory
```

The final argument is the shared main checkout so Linux git can read native `.git` metadata; Windows worktree gitfiles contain Windows absolute paths. Each script resolves `84b46e3`, copies only its required blobs to a temporary snapshot/home, and executes that source. These are new security repros, not repetitions of verified acceptance criteria.

The independent `bash scripts/test.sh` results are in `verify.md`, `../r3/gate-win32.json`, and `../r3/gate-linux.txt`; the gate was not rerun for this evidence-only subreview. POSIX mode behavior was executed on Linux; no macOS run or Windows ACL claim is made.
