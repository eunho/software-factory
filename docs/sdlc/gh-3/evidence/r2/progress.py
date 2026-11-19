"""Record a criterion and heartbeat; staging and pushing remain explicit."""
import datetime
import json
import pathlib
import sys

base = pathlib.Path('docs/sdlc/gh-3')
criterion, verdict, surface, note = sys.argv[1:]
p = base / 'verify.md'
text = p.read_text(encoding='utf-8')
row = f'| {criterion.upper()} | {verdict} | {surface} | {note} |'
assert not any(line.startswith(f'| {criterion.upper()} |') for line in text.splitlines())
text = text.replace('\n## Blast radius', row + '\n\n## Blast radius')
p.write_text(text, encoding='utf-8')
p = base / 'status.json'
status = json.loads(p.read_text(encoding='utf-8'))
status['run']['heartbeat_at'] = datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')
status['summary'] = f'Attempt 2: {criterion.upper()} {verdict}; evidence in evidence/r2.'
p.write_text(json.dumps(status, indent=2) + '\n', encoding='utf-8')
