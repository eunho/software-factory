"""Check the final verdict, saved actions, gate controls and product boundary."""
import json
import pathlib
import re
import subprocess

base = pathlib.Path('docs/sdlc/gh-3')
out = base / 'evidence/r3'
text = (base / 'verify.md').read_text(encoding='utf-8')
status = json.loads((base / 'status.json').read_text(encoding='utf-8'))
rows = [line for line in text.splitlines() if re.match(r'\| AC\d+ \|', line)]
assert len(rows) == 16
assert {re.match(r'\| (AC\d+)', row)[1] for row in rows} == {f'AC{i}' for i in range(1, 17)}
assert all('| VERIFIED |' in row for row in rows)
paths = []
for row in rows:
    evidence = re.findall(r'`(evidence/[^`]+\.(?:jsonl|json|txt))`', row)
    assert evidence, row
    for name in evidence:
        assert (base / name).is_file(), name
        paths.append(name)
for ac in [*range(1, 14), 16]:
    for platform in ['win32', 'linux']:
        path = out / f'ac{ac}-{platform}.jsonl'
        records = [json.loads(line) for line in path.read_text(encoding='utf-8').splitlines()]
        assert records[-1]['verdict'] == 'PASS' and not records[-1]['failures'], path
        assert not any(record.get('verdict') == 'FAIL' for record in records), path
assert (status['phase'], status['status'], status['next']) == ('verify', 'pass', 'review')
assert status['run']['id'] == 'verify-gh3-a3-t65'
assert (status['run']['agent'], status['run']['model']) == ('codex', 'gpt-6.1-sol')
assert status['attempts']['verify'] == 3 and not status['questions']
assert not any(finding['open'] for finding in status['findings'])
for finding in status['findings']:
    assert finding['repro'] and finding['verification']
    assert pathlib.Path(finding['evidence']).is_file()
win = json.loads((out / 'gate-win32.json').read_text(encoding='utf-8'))
assert win['exit'] == 0 and 'tests 108' in win['stdout'] and 'fail 0' in win['stdout']
linux = (out / 'gate-linux.txt').read_text(encoding='utf-8')
assert linux.rstrip().endswith('exit_code=0') and 'Ran 213 tests' in linux and 'OK (skipped=1)' in linux
for name, expected in [('ac15-reduced-win32.json', 0), ('ac15-reduced-linux.json', 0),
                       ('ac15-node-fail-win32.json', 1), ('ac15-node-fail-linux.json', 1),
                       ('ac15-python-fail-linux.json', 1)]:
    assert json.loads((out / name).read_text(encoding='utf-8'))['exit'] == expected, name
arrivals = {}
for platform in ['win32', 'linux']:
    extra = json.loads((out / f'extra-{platform}.json').read_text(encoding='utf-8'))
    assert len([item for item in extra['log'] if item.get('action', '').startswith('compare')]) == 10
    assert not extra['failures']
    follow = json.loads((out / f'follow-deadline-{platform}.json').read_text(encoding='utf-8'))
    assert follow['pass'] and follow['arrivalMs'] < 2000
    arrivals[platform] = follow['arrivalMs']
assert json.loads((out / 'ac15-reduced-encoding-win32.json').read_text(encoding='utf-8'))['sameBytes']
assert json.loads((out / 'old-node-runtime.json').read_text(encoding='utf-8'))['exit'] == 1
assert json.loads((out / 'ac16-dependencies.json').read_text(encoding='utf-8'))['exit'] == 0
assert json.loads((out / 'ac16-lock.json').read_text(encoding='utf-8'))['exit'] == 0
command = ['git', 'diff', '--name-only', 'e93a678', '--', '.', ':!docs/sdlc/gh-3']
changed = subprocess.check_output(command).decode().splitlines()
assert not changed, changed
untracked = subprocess.check_output(['git', 'ls-files', '--others', '--exclude-standard']).decode().splitlines()
assert all(name.startswith('docs/sdlc/gh-3/') for name in untracked), untracked
result = {'verified_head': '2e649c57dbc86b34e24c46f98d12625598395c01',
          'product_head': subprocess.check_output(['git', 'rev-parse', 'e93a678']).decode().strip(),
          'criteria': 16, 'verified': 16, 'open_findings': [], 'closed_findings': ['v1', 'v2', 'v3', 'v4'],
          'status': 'pass', 'next': 'review', 'evidence_paths_exist': True,
          'product_boundary_command': command, 'product_files_changed': changed,
          'rotation_arrival_ms': arrivals}
(out / 'final-audit.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
print(json.dumps(result))
