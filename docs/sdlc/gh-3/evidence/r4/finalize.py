"""Audit every fresh evidence file before writing the final verify verdict."""
import datetime
import json
import pathlib
import re
import subprocess

base = pathlib.Path('docs/sdlc/gh-3')
out = base / 'evidence/r4'
def read(name):
    return json.loads((out / name).read_text(encoding='utf8'))

checks = {}
for criterion in [*range(1, 14), 16]:
    for platform in ['win32', 'linux']:
        filename = f'ac{criterion}-{platform}.jsonl'
        records = [json.loads(line) for line in (out / filename).read_text(encoding='utf8').splitlines()]
        assert records[-1]['verdict'] == 'PASS' and not records[-1]['failures'], filename
        checks[filename] = sum(record.get('verdict') == 'PASS' for record in records[:-1])
assert read('gate-win32.json')['exit'] == 0
linux_gate = (out / 'gate-linux.txt').read_text(encoding='utf8')
assert 'Ran 213 tests' in linux_gate and 'OK (skipped=1)' in linux_gate and 'exit_code=0' in linux_gate
assert 'fail 0' in linux_gate and 'pass 108' in linux_gate
for platform in ['win32', 'linux']:
    assert read(f'ac15-reduced-{platform}.json')['exit'] == 0
    assert read(f'ac15-node-fail-{platform}.json')['exit'] != 0
    assert not read(f'regressions-{platform}.json')['failures']
    assert not read(f'extra-{platform}.json')['failures']
    assert read(f'follow-deadline-{platform}.json')['pass']
assert read('ac15-python-fail-linux.json')['exit'] != 0
assert read('ac15-reduced-encoding-win32.json')['sameBytes']
assert read('pause-control-linux.json')['verdict'] == 'PASS'
assert read('ac16-dependencies.json')['exit'] == 0
assert read('ac14-source-audit.json')['python_product_files_changed'] == []
assert all(record['exit'] == 0 for platform in ['windows', 'linux']
           for record in read(f'ac15-controls-{platform}.json'))
assert len(read('ac15-controls-windows.json')) == 2
assert len(read('ac15-controls-linux.json')) == 3
unchanged_command = ['git', 'diff', '--name-only', 'e77334b66cab43446948cee8242bb4ef0eb6d0be', 'HEAD', '--', '.', ':!docs/sdlc/gh-3']
unchanged = subprocess.check_output(unchanged_command, text=True)
assert unchanged == '', unchanged

artifact = base / 'verify.md'
text = artifact.read_text(encoding='utf8')
text = text.replace('Python 213 tests in 46.462 s', 'Node 111 tests, 108 passed, 0 failed, 3 expected Windows-only skips. Python 213 tests in 46.462 s')
text += '| AC15 | VERIFIED | Gate + failure controls | `evidence/r4/ac15-config.json`, `evidence/r4/ac15-reduced-win32.json`, `evidence/r4/ac15-reduced-linux.json`, `evidence/r4/ac15-node-fail-win32.json`, `evidence/r4/ac15-node-fail-linux.json`, `evidence/r4/ac15-python-fail-linux.json`: approved settings preserved; reduced PATH succeeds; either failing suite returns nonzero. |\n'
rows = re.findall(r'^\| AC\d+ .*$', text, re.M)
assert len(rows) == 16
assert {re.match(r'\| (AC\d+)', row)[1] for row in rows} == {f'AC{i}' for i in range(1, 17)}
start = text.index(rows[0])
text = text[:start] + '\n'.join(sorted(rows, key=lambda row: int(re.match(r'\| AC(\d+)', row)[1]))) + '\n'
text += r'''
## Blast radius

1. The lossless-integer change is safe only if all JSON consumers still handle
   its representation. Real `project add` writes preserve signed, nested and
   81-digit integers, floats, and unrelated fields; Python independently reads
   back equal values. `ledger`, `ledger --json`, `events` and `events --json`
   retain Python output/exit parity for large integer fields. Evidence:
   `evidence/r4/regressions-win32.json`, `evidence/r4/regressions-linux.json`.
   AC1-AC6 and AC13 separately re-prove config resolution, formatting, UTC
   summaries, shared-home interoperability and mixed-process append safety.
2. Atomic-write and diagnostic changes affect config plus pause/breaker state.
   A public project update retains mode 0600 under Linux umask 022 and preserves
   synthetic token values. A real rename failure against a directory preserves
   the destination and leaves no temporary file on either platform. Normal and
   verbose CLI errors plus the public loader's exception stack withhold malformed
   input. AC10 re-proves Python observing Node pause and Node clearing Python
   breaker state. Evidence: `evidence/r4/regressions-*.json`,
   `evidence/r4/ac10-win32.jsonl`, `evidence/r4/ac10-linux.jsonl`.

Bounded exploration covered signed/safe-boundary/81-digit integers, nested
arrays, malformed synthetic-token config, failed rename, inherited command
names, three special project names, four Unicode strings and larger replacement
event files. No new failure was reproduced. Existing minor r7 was reconfirmed:
`toString` and `project toString` return 1 in Node versus Python's usage exit 2.
The larger replacement arrives in 760 ms on Windows and 749 ms on Linux, below
2 seconds (`evidence/r4/follow-deadline-*.json`).

## Findings

| Finding | Verdict at this SHA | Evidence |
|---|---|---|
| r1: unrelated large integers changed | Confirmed fixed; exact Python readback, including nested and signed values. | `evidence/r4/regressions-win32.json`, `evidence/r4/regressions-linux.json` |
| r3: Python pause failures suppressed | Confirmed fixed; positive targeted test exits 0; available Python with deliberate import failure makes it exit 1. | `evidence/r4/pause-control-linux.json` |
| r8: private config becomes 0644 | Confirmed fixed on Linux; before/after 0600 and no temporary files. | `evidence/r4/regressions-linux.json`, `evidence/r4/gate-linux.txt` |
| r9: JSON diagnostic discloses input | Confirmed fixed in normal/verbose CLI and public loader stack. | `evidence/r4/regressions-win32.json`, `evidence/r4/regressions-linux.json` |
| r13: failed rename leaves temp file | Confirmed fixed on both platforms, using an actual destination error. | `evidence/r4/regressions-win32.json`, `evidence/r4/regressions-linux.json` |
| v1: native Windows event encoding | Reconfirmed fixed for cp1252 representable and unrepresentable strings. | `evidence/r4/extra-win32.json`, `evidence/r4/ac7-win32.jsonl` |
| v2: larger rotated replacement lost | Reconfirmed fixed within 2 seconds on both platforms. | `evidence/r4/follow-deadline-win32.json`, `evidence/r4/follow-deadline-linux.json` |
| v3: saved __proto__ reload | Reconfirmed fixed for __proto__, constructor and toString through list and steps. | `evidence/r4/extra-win32.json`, `evidence/r4/extra-linux.json` |
| v4: reduced-PATH encoding/gate | Reconfirmed fixed; both reduced-PATH gates pass and Windows output bytes remain unchanged without bare reg. | `evidence/r4/ac15-reduced-win32.json`, `evidence/r4/ac15-reduced-linux.json`, `evidence/r4/ac15-reduced-encoding-win32.json` |

Existing minors r2, r4-r7 and r10-r12 remain open; none was silently closed.
r7 is freshly reproduced above. The r4-r6 and r11 test-quality observations
remain in unchanged test code; independent AC8/AC9 probes observe literal
rotation boundaries and notify behavior, including stopped-child liveness.
r10 remains the earlier decision log's missing evidence pointer.
r2's ACP 932/949 path and r12's narrow stat/open rotation interleaving are not
newly proven here; their original review evidence and follow-up status remain
in `status.json`. No blocker or major finding remains open.

All 16 criteria are VERIFIED. Verdict: **pass**; next: **review**.
No product code changed in this run.

## Assumptions

The operator-approved spec accepts WSL Linux and leaves macOS unexecuted until
CI exists. Native Windows Python uses its actual locale encoding without a
UTF-8 override. Every runtime write uses a disposable factory home. Gate
failure controls alter only disposable copies. These choices are recorded in
`decisions.tsv`; no new product-scope assumption was made.

## Reproduction and audit

- Windows/WSL criterion and progress driver: `python docs/sdlc/gh-3/evidence/r4/criterion.py acN` (N=1..13 or 16). It runs the public consumer on both platforms, then commits and pushes that criterion's evidence.
- Linux setup and gate: `wsl.exe -d Ubuntu -- bash /mnt/d/code/software-factory.gh-3/docs/sdlc/gh-3/evidence/r4/linux.sh setup`. The wrapper unpacks the clean LF archive of the claimed SHA.
- Review-fix consumer: `node docs/sdlc/gh-3/evidence/r4/regressions.mjs . docs/sdlc/gh-3/evidence/r4`; run the same script under WSL with the recorded Linux snapshot root.
- Gate controls: `python docs/sdlc/gh-3/evidence/r4/gate-controls.py`. Full commands and streams are in `evidence/r4/ac15-controls-*.json` and their referenced evidence files.
- Final audit: `python docs/sdlc/gh-3/evidence/r4/finalize.py`. This validates criterion results, evidence paths, control exits and the product diff before writing this final verdict. Output: `evidence/r4/final-audit.json`.
'''
for match in re.findall(r'`(evidence/[^`*]+)`', text):
    if ',' not in match:
        assert (base / match).exists() or match == 'evidence/r4/final-audit.json', match
artifact.write_text(text, encoding='utf8')
status_file = base / 'status.json'
status = json.loads(status_file.read_text())
assert not [finding for finding in status['findings'] if finding['open'] and finding['severity'] in ['blocker', 'major']]
status.update(status='pass', next='review', summary='All 16 criteria verified on Windows and WSL Linux; r1/r3/r8/r9 and r13 confirmed fixed. Existing eight minor follow-ups remain open.', questions=[])
now = datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')
status['run']['heartbeat_at'] = now
status_file.write_text(json.dumps(status, indent=2) + '\n')
with (base / 'decisions.tsv').open('a', encoding='utf8') as stream:
    stream.write(f'{now}\tverify\tretain the eight existing minor follow-ups and pass to review\tfresh criteria and blocker repros pass; unchanged minor test/locale/interleaving follow-ups are not claimed fixed\tdocs/sdlc/gh-3/verify.md\tpass; next review\n')
audit = {'claim': read('setup.json')['head'], 'product_commit': '93ca941ca71214825413d9171694ff30430d6aa3',
         'criteria_verified': 16, 'criterion_checks': checks, 'product_diff_command': unchanged_command,
         'product_diff_stdout': unchanged, 'open_minor_ids': [finding['id'] for finding in status['findings'] if finding['open']],
         'gate_controls': 'both reduced PATH pass; Node failure exits nonzero on both; Python failure exits nonzero on Linux',
         'verdict': 'pass', 'next': 'review'}
(out / 'final-audit.json').write_text(json.dumps(audit, indent=2) + '\n')
print(json.dumps(audit, indent=2))
