"""Check the completed verify artifact, evidence, identity and unchanged product boundary."""
import datetime
import json
import pathlib
import re
import subprocess

base = pathlib.Path('docs/sdlc/gh-3')
text = (base / 'verify.md').read_text(encoding='utf-8')
rows = [line for line in text.splitlines() if re.match(r'\| AC\d+ \|', line)]
assert len(rows) == 16
assert sum('| VERIFIED |' in row for row in rows) == 14
assert sum('| NOT VERIFIED |' in row for row in rows) == 2
for row in rows:
    paths = re.findall(r'`(evidence/[^`]+\.(?:jsonl|json|txt))`', row)
    assert paths, row
    for path in paths:
        assert (base / path).is_file(), path
status_file = base / 'status.json'
status = json.loads(status_file.read_text(encoding='utf-8'))
assert (status['phase'], status['status'], status['next']) == ('verify', 'fail', 'build')
assert status['run']['agent'] == 'codex' and status['run']['model'] == 'gpt-6.1-sol'
assert status['attempts']['verify'] == 1 and not status['questions']
assert {f['id'] for f in status['findings'] if f['open']} == {'v1', 'v2', 'v3'}
for finding in status['findings']:
    assert pathlib.Path(finding['evidence']).is_file()
    assert finding['repro']
changed = subprocess.check_output(['git', 'diff', '--name-only', '0b627f59bf498a9eaf71ac66ab4e0cd274c66083', '--', '.', ':!docs/sdlc/gh-3']).decode()
assert not changed, changed
status['run']['heartbeat_at'] = datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')
status_file.write_text(json.dumps(status, indent=2) + '\n', encoding='utf-8')
result = {'criteria': 16, 'verified': 14, 'not_verified': ['AC7', 'AC11'],
          'findings': ['v1', 'v2', 'v3'], 'product_files_changed': [],
          'status': 'fail', 'next': 'build', 'evidence_paths_exist': True}
(base / 'evidence/verify-final-audit.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
print(json.dumps(result))
