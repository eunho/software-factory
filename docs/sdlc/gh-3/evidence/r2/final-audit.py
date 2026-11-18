"""Audit the verdict against evidence and the untouched product boundary."""
import json
import pathlib
import re
import subprocess

base = pathlib.Path('docs/sdlc/gh-3')
out = base / 'evidence/r2'
text = (base / 'verify.md').read_text(encoding='utf-8')
status = json.loads((base / 'status.json').read_text(encoding='utf-8'))
rows = [line for line in text.splitlines() if re.match(r'\| AC\d+ \|', line)]
assert len(rows) == 16
assert sum('| VERIFIED |' in row for row in rows) == 13
assert {re.match(r'\| (AC\d+)', row)[1] for row in rows if '| NOT VERIFIED |' in row} == {'AC7', 'AC11', 'AC15'}
paths = []
for row in rows:
    evidence = re.findall(r'`(evidence/[^`]+\.(?:jsonl|json|txt))`', row)
    assert evidence, row
    for path in evidence:
        assert (base / path).is_file(), path
        paths.append(path)
assert (status['phase'], status['status'], status['next']) == ('verify', 'fail', 'build')
assert status['run']['agent'] == 'codex' and status['run']['model'] == 'gpt-6.1-sol'
assert status['attempts']['verify'] == 2 and not status['questions']
assert {f['id'] for f in status['findings'] if f['open']} == {'v1', 'v3', 'v4'}
for finding in status['findings']:
    assert pathlib.Path(finding['evidence']).is_file()
    assert finding['repro']
for path in out.glob('ac*-*.jsonl'):
    last = json.loads(path.read_text(encoding='utf-8').splitlines()[-1])
    assert last['verdict'] == 'PASS', (path, last)
    assert not last['failures']
assert json.loads((out / 'gate-win32.json').read_text(encoding='utf-8'))['exit'] == 0
assert (out / 'gate-linux.txt').read_text(encoding='utf-8').rstrip().endswith('exit_code=0')
for platform in ['win32', 'linux']:
    follow = json.loads((out / f'follow-deadline-{platform}.json').read_text(encoding='utf-8'))
    assert follow['pass'] and follow['arrivalMs'] < 2000
for name, expected in [('ac15-reduced-win32.json', 1), ('ac15-reduced-linux.json', 0),
                       ('ac15-node-fail-win32.json', 1), ('ac15-node-fail-linux.json', 1),
                       ('ac15-python-fail-linux.json', 1)]:
    assert json.loads((out / name).read_text(encoding='utf-8'))['exit'] == expected
command = ['git', 'diff', '--name-only', '6bd405020d269fc4edea35d3a910a549fc158ccf', '--', '.', ':!docs/sdlc/gh-3']
changed = subprocess.check_output(command).decode()
assert not changed, changed
result = {'verified_head': '6bd405020d269fc4edea35d3a910a549fc158ccf',
          'criteria': 16, 'verified': 13, 'not_verified': ['AC7', 'AC11', 'AC15'],
          'open_findings': ['v1', 'v3', 'v4'], 'closed_findings': ['v2'],
          'status': 'fail', 'next': 'build', 'evidence_paths_exist': True,
          'product_boundary_command': command, 'product_files_changed': [],
          'v2_arrival_ms': {'win32': 730, 'linux': 745}}
(out / 'final-audit.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
print(json.dumps(result))
