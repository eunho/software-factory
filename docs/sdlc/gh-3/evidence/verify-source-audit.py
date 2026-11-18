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
# Preserve the initial setup log's control characters inside readable JSON.
setup = out / 'verify-gate-windows.txt'
if setup.exists():
    raw = setup.read_bytes()
    text = raw.decode('utf-16' if raw.startswith(b'\xff\xfe') else 'utf-8')
    (out / 'verify-gate-setup.json').write_text(json.dumps({'note': 'Initial bare bash resolved to WSL without Node on PATH and used the Windows CRLF working tree; superseded by the clean platform gates.', 'captured_output': text}, indent=2) + '\n', encoding='utf-8')
    setup.unlink()
console = out / 'ac9-linux-console.txt'
if console.exists():
    (out / 'ac9-linux-console.json').write_text(json.dumps({'stderr_and_stdout': console.read_text()}, indent=2) + '\n')
    console.unlink()
