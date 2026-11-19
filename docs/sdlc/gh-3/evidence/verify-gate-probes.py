"""Run gate failures only in isolated scratch copies; never edit the ticket's product tree."""
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

source = pathlib.Path(sys.argv[1]).resolve()
out = pathlib.Path(sys.argv[2]).resolve()
mode = sys.argv[3]
root = pathlib.Path(tempfile.mkdtemp(prefix=f'gh3-gate-{mode}-')) / 'repo'
shutil.copytree(source, root, ignore=shutil.ignore_patterns('.git', 'evidence', '__pycache__'))
env = dict(os.environ)
if os.name != 'nt':
    env['PATH'] = '/home/eunho/.local/node-v24/bin:/usr/bin:/bin'
if mode == 'node-fail':
    (root / 'tests/node/verify-injected.test.js').write_text("import {test} from 'node:test'; test('verify injected failure',()=>{throw new Error('VERIFY_EXPECTED_NODE_FAILURE')});\n")
elif mode == 'python-fail':
    (root / 'tests/test_verify_injected.py').write_text("import unittest\nclass Injected(unittest.TestCase):\n def test_expected_failure(self): self.fail('VERIFY_EXPECTED_PYTHON_FAILURE')\n")
command = ['C:/Program Files/Git/bin/bash.exe' if os.name == 'nt' else 'bash', '-c', 'bash scripts/test.sh']
result = subprocess.run(command, cwd=root, env=env, capture_output=True)
record = {'mode': mode, 'command': command, 'cwd': str(root), 'path': env['PATH'],
          'exit': result.returncode, 'stdout': result.stdout.decode(errors='replace'),
          'stderr': result.stderr.decode(errors='replace')}
(out / f'ac15-{mode}-{"win32" if os.name == "nt" else "linux"}.json').write_text(json.dumps(record, indent=2) + '\n')
print(json.dumps({'mode': mode, 'exit': result.returncode, 'cwd': str(root)}))
if mode == 'node-fail':
    assert result.returncode != 0 and b'VERIFY_EXPECTED_NODE_FAILURE' in result.stdout
elif mode == 'python-fail':
    assert result.returncode != 0 and b'VERIFY_EXPECTED_PYTHON_FAILURE' in result.stderr
else:
    assert result.returncode == 0
