"""Update this run's artifact and heartbeat; commits and pushes remain explicit."""
import datetime
import json
import pathlib
import sys

base = pathlib.Path('docs/sdlc/gh-3')
ac, verdict, surface, note = sys.argv[1:]
artifact = base / 'verify.md'
if artifact.exists():
    text = artifact.read_text(encoding='utf-8')
else:
    text = '''# Verify: gh-3 at 0b627f59bf498a9eaf71ac66ab4e0cd274c66083 (attempt 1)

Verified product head: `0b627f59bf498a9eaf71ac66ab4e0cd274c66083`. The claim at
`2aaba96` changes phase artifacts only. Independent consumer: `evidence/verify-driver.mjs`.
Windows uses Node 24.20.0 and the native Python reference with no encoding override;
Linux uses Node 24.21.0 and Python 3.14.4 in WSL on a clean archive of the claim head.
Reproduce a row: `node docs/sdlc/gh-3/evidence/verify-driver.mjs . acN docs/sdlc/gh-3/evidence`.
Linux: `wsl.exe -d Ubuntu -- bash /mnt/d/code/software-factory.gh-3/docs/sdlc/gh-3/evidence/verify-linux.sh acN`.

## Gate

Configured test: `bash scripts/test.sh`; no typecheck, lint, or build command is configured.
Windows Git Bash: 104 Node tests, 102 passed, 2 skipped, zero failures; Python skipped as expected;
exit 0 (`evidence/verify-gate-gitbash.txt`). Linux gate result is being captured.
The push-guard probe refused a simulated push to main (exit 1), without pushing.

## Criteria

| Criterion | Verdict | Surface | Evidence and observation |
|---|---|---|---|

## Blast radius

Pending completion of criterion and boundary probes.

## Findings

Pending completion of criterion and boundary probes.

## Assumptions

macOS is unexecuted, as explicitly accepted in the spec; Windows and WSL Linux are available.
The first Linux archive inherited Windows core.autocrlf=true and could not execute shell files.
Recreated the archive with `git -c core.autocrlf=false archive` so Linux verifies committed LF bytes.
The initial bare `bash` also resolved to WSL without node on PATH; the actual Windows check names
Git Bash and the Linux check supplies its installed Node 24 path. These setup failures are retained
in `evidence/verify-gate-windows.txt`; the clean Linux gate is the decisive Linux run.
'''
row = f'| {ac.upper()} | {verdict} | {surface} | `evidence/{ac}-win32.jsonl`, `evidence/{ac}-linux.jsonl`: {note} |'
if ac == 'ac14':
    row = f'| AC14 | {verdict} | Python suite/source | `evidence/ac14-source-audit.json`, `evidence/verify-gate-linux.txt`: {note} |'
if ac == 'ac15':
    row = f'| AC15 | {verdict} | Gate command | `evidence/ac15-config.json`, `evidence/ac15-reduced-win32.json`, `evidence/ac15-reduced-linux.json`, `evidence/ac15-node-fail-linux.json`, `evidence/ac15-python-fail-linux.json`: {note} |'
old = next((line for line in text.splitlines() if line.startswith(f'| {ac.upper()} |')), None)
if old:
    text = text.replace(old, row)
else:
    text = text.replace('\n## Blast radius', row + '\n\n## Blast radius')
artifact.write_text(text, encoding='utf-8')
status_file = base / 'status.json'
status = json.loads(status_file.read_text(encoding='utf-8'))
status['run']['heartbeat_at'] = datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')
status['summary'] = f'Independent verification in progress; {ac.upper()} {verdict}. {note}'
status_file.write_text(json.dumps(status, indent=2) + '\n', encoding='utf-8')
