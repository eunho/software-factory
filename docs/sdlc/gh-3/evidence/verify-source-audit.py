"""Record branch invariants using git's actual tracked objects."""
import json
import pathlib
import subprocess

out = pathlib.Path('docs/sdlc/gh-3/evidence')
def git(*args):
    return subprocess.check_output(['git', *args])
approved = json.loads(git('show', 'origin/gh-2:docs/sdlc/config.json'))
current = json.loads(pathlib.Path('docs/sdlc/config.json').read_text())
expected = json.loads(json.dumps(approved))
expected['commands']['test'] = 'bash scripts/test.sh'
assert current == expected
(out / 'ac15-config.json').write_text(json.dumps({'approved_gh2': approved, 'landed_config': current,
    'result': 'Only commands.test changed from gh-2; all other approved values preserved.'}, indent=2) + '\n')
changed = git('diff', '--name-only', '0b627f59bf498a9eaf71ac66ab4e0cd274c66083', 'HEAD', '--', '.', ':!docs/sdlc/gh-3').decode()
assert not changed
(out / 'verify-product-unchanged.json').write_text(json.dumps({'command': 'git diff --name-only 0b627f59bf498a9eaf71ac66ab4e0cd274c66083 HEAD -- . :!docs/sdlc/gh-3', 'stdout': changed, 'exit': 0}, indent=2) + '\n')
# Make the initial setup log readable without changing its captured contents.
setup = out / 'verify-gate-windows.txt'
raw = setup.read_bytes()
if raw.startswith(b'\xff\xfe'):
    setup.write_text(raw.decode('utf-16'), encoding='utf-8')
console = out / 'ac9-linux-console.txt'
if console.exists():
    (out / 'ac9-linux-console.json').write_text(json.dumps({'stderr_and_stdout': console.read_text()}, indent=2) + '\n')
    console.unlink()
