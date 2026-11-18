# Verify: gh-3 at 0b627f59bf498a9eaf71ac66ab4e0cd274c66083 (attempt 1)

Verified product head: `0b627f59bf498a9eaf71ac66ab4e0cd274c66083`. The claim at
`2aaba96` changes phase artifacts only. Independent consumer: `evidence/verify-driver.mjs`.
Windows uses Node 24.20.0 and the native Python reference with no encoding override;
Linux uses Node 24.21.0 and Python 3.14.4 in WSL on a clean archive of the claim head.
Reproduce a row: `node docs/sdlc/gh-3/evidence/verify-driver.mjs . acN docs/sdlc/gh-3/evidence`.
Linux: `wsl.exe -d Ubuntu -- bash /mnt/d/code/software-factory.gh-3/docs/sdlc/gh-3/evidence/verify-linux.sh acN`.

## Gate

Configured test: `bash scripts/test.sh`; no typecheck, lint, or build command is configured.
Windows Git Bash: 104 Node tests, 102 passed, 2 skipped, zero failures; Python skipped as expected;
exit 0 (`evidence/verify-gate-gitbash.txt`).
Linux clean LF checkout: 104 Node tests, 103 passed, 1 Windows-only skip, zero failures;
Python ran 213 tests, OK with 1 skipped; exit 0 (`evidence/verify-gate-linux.txt`).
Commands ran through `bash -c "bash scripts/test.sh"`. The Linux transcript ends with:

```text
Ran 213 tests in 45.425s
OK (skipped=1)
exit_code=0
```

Gate controls: a failing Node assertion in Windows and Linux scratch copies gives exit 1;
a failing Python assertion in a Linux scratch copy gives exit 1. Reduced-PATH runs
pass on both platforms without agents, gh, or hc. Node uses only node:test; npm lists no
runtime dependency. `evidence/ac15-*.json` records each command, stdout, stderr and exit code.
The push-guard probe refused a simulated push to main (exit 1), without pushing.

## Criteria

| Criterion | Verdict | Surface | Evidence and observation |
|---|---|---|---|
| AC1 | VERIFIED | CLI | `evidence/ac1-win32.jsonl`, `evidence/ac1-linux.jsonl`: 96 step combinations per platform; shipped defaults, overrides and off-ladder values match Python. |
| AC2 | VERIFIED | CLI/library | `evidence/ac2-win32.jsonl`, `evidence/ac2-linux.jsonl`: Every config error matches required exit, stdout and stderr behavior. |
| AC3 | VERIFIED | CLI/library | `evidence/ac3-win32.jsonl`, `evidence/ac3-linux.jsonl`: Public family-split check matches Python messages and ordering; steps remains exit 0. |
| AC4 | VERIFIED | CLI/library | `evidence/ac4-win32.jsonl`, `evidence/ac4-linux.jsonl`: Ledger output, JSON floats, half-even costs, malformed-line warning and day summaries match. |
| AC5 | VERIFIED | CLI/library | `evidence/ac5-win32.jsonl`, `evidence/ac5-linux.jsonl`: Cross-language reads and writes, host precedence and refusal without project pass. |
| AC6 | VERIFIED | CLI/library | `evidence/ac6-win32.jsonl`, `evidence/ac6-linux.jsonl`: All concurrent writers leave 200 valid records over 2000 characters; Linux mixed writers pass. |
| AC7 | NOT VERIFIED | CLI | `evidence/ac7-win32.jsonl`, `evidence/ac7-linux.jsonl`: v1: native Windows encoding differs; v2: follow misses replacement file when it grows beyond old offset before next poll (boundaries-win32.json and boundaries-linux.json). |
| AC8 | VERIFIED | CLI/library | `evidence/ac8-win32.jsonl`, `evidence/ac8-linux.jsonl`: All nine event kinds match Python records; literal messages, size boundary, rotation and write errors pass. |
| AC9 | VERIFIED | CLI/library | `evidence/ac9-win32.jsonl`, `evidence/ac9-linux.jsonl`: Argv and string hooks, placeholders, reminder alias, stdin EOF, literal shell syntax and failure handling pass. |
| AC10 | VERIFIED | CLI/library | `evidence/ac10-win32.jsonl`, `evidence/ac10-linux.jsonl`: Python observes Node pause; resume clears pause and valid or corrupt breakers with matching output. |
| AC11 | NOT VERIFIED | CLI | `evidence/ac11-win32.jsonl`, `evidence/ac11-linux.jsonl`: Named spec cases pass; v3: project add silently drops __proto__ and rejects constructor or toString unlike Python (boundaries-win32.json and boundaries-linux.json). |
| AC12 | VERIFIED | CLI/library | `evidence/ac12-win32.jsonl`, `evidence/ac12-linux.jsonl`: Version, working directories, Linux symlink, usage, invalid arguments, verbosity and EPIPE pass. |
| AC13 | VERIFIED | CLI/library | `evidence/ac13-win32.jsonl`, `evidence/ac13-linux.jsonl`: UTC sums and timestamp formats match Python, including TZ=Asia/Seoul, offset and naive timestamps. |
| AC14 | VERIFIED | Python suite/source | `evidence/ac14-source-audit.json`, `evidence/verify-gate-linux.txt`: No Python product changes; Linux runs 213 tests, OK with 1 skipped. |
| AC15 | VERIFIED | Gate command | `evidence/ac15-config.json`, `evidence/ac15-reduced-win32.json`, `evidence/ac15-reduced-linux.json`, `evidence/ac15-node-fail-linux.json`, `evidence/ac15-python-fail-linux.json`: Approved config values preserved; both platform gates pass; reduced PATH excludes all agents, gh and hc; injected Node or Python failures return 1 in scratch copies. |
| AC16 | VERIFIED | Docs/package | `evidence/ac16-win32.jsonl`, `evidence/ac16-linux.jsonl`: Exact Node rule, README commands and Layout reviewed; defaults match in both suites; npm ls empty; lock tracked. |

## Blast radius

The claim that both implementations can share a factory home was driven through the
public ledger API and both CLIs, with file readback in the other language (AC4-AC6).
Windows four-writer and Linux four-writer/mixed-writer runs each left 200 complete
records larger than 2,000 characters. Float source text, non-ASCII JSON escaping,
UTC day grouping, config rewrite preservation, and Python's view of Node pause state
were checked. Python's `trip_breaker` also wrote a breaker that Node's CLI cleared,
preserving its reason (updated AC10 evidence).

Two assumptions outside the happy path were disproved in a bounded probe:

- A rotated stream is not always smaller at the next poll. Replacing a 182-byte
  stream with a 1,182-byte stream between polls loses the new event on both platforms.
- A project name is not necessarily a safe ordinary JavaScript object property.
  Python accepts `__proto__`, `constructor`, and `toString`; Node drops or rejects them.

The check used three project names and one rotation schedule on Windows and Linux;
it is recorded in `evidence/verify-boundaries.mjs` and `evidence/boundaries-*.json`.
The existing suites did not catch these failures. Node 22.19.0 was also run against
the entry point and correctly refused with exit 1 and a line naming that version
(`evidence/old-node-runtime.json`). No Python product file changed, and the diff from
the verified head contains only this ticket's phase artifacts
(`evidence/verify-product-unchanged.json`).

## Findings

v1 (blocker, AC7): Native Windows `events` stdout violates the approved byte parity.
Repro: `node docs/sdlc/gh-3/evidence/verify-driver.mjs . ac7 docs/sdlc/gh-3/evidence`.
The same file containing `caf\u00e9` produces `e9` for the accented character in the
native Python reference and `c3a9` in Node; both exit 0. See
`evidence/ac7-win32.jsonl` (commands, streams, and stdout hex). Running Python with
an encoding override would change the approved reference and is not accepted as proof.

v2 (blocker, AC7): `events --follow` drops the event after rotation when the replacement
has already grown beyond its old read offset. Repro:
`node docs/sdlc/gh-3/evidence/verify-boundaries.mjs . docs/sdlc/gh-3/evidence`.
The follower prints `before-rotation`; the stream is renamed and a larger event is
emitted immediately. Neither platform prints `after-rotation` within 2.1 seconds.
The smaller replacement case passes; this larger replacement case does not.
See `evidence/boundaries-win32.json` and `evidence/boundaries-linux.json`.

v3 (blocker, AC11): `project add` mishandles names inherited from Object.prototype.
Repro: the same `verify-boundaries.mjs` command above. With an empty config,
`project add __proto__ --repo o/app --path DIR` exits 0 and prints success but stores
`{"projects":{}}`; `constructor` and `toString` exit 1. Python exits 0 and persists
all three names as their own keys. Evidence includes both implementations' commands,
exit codes, streams, and config file readbacks in `evidence/boundaries-*.json`.

All three findings are open in `status.json`. Verdict: **fail**, next **build**.
Fourteen criteria are verified; AC7 and AC11 are not verified. No product fix was made.

## Assumptions

macOS is unexecuted, as explicitly accepted in the spec; Windows and WSL Linux are available.
The first Linux archive inherited Windows core.autocrlf=true and could not execute shell files.
Recreated the archive with `git -c core.autocrlf=false archive` so Linux verifies committed LF bytes.
The initial bare `bash` also resolved to WSL without node on PATH; the actual Windows check names
Git Bash and the Linux check supplies its installed Node 24 path. These setup failures are retained
in `evidence/verify-gate-setup.json`; the clean Linux gate is the decisive Linux run.
The reduced-PATH Linux run uses an explicit allowlist of Node, git, Python and shell
tools because `/usr/bin` on this machine also contains `gh`. The passing runs prove
`claude`, `codex`, `gh`, and `hc` are absent from PATH. Failure assertions were added
only to disposable scratch copies, as required by AC15, never to the ticket's code.
