"""Positive and failure controls for r3, on disposable product copies only."""
import json
import pathlib
import shutil
import subprocess
import sys
import tempfile

repo, out = map(lambda x: pathlib.Path(x).resolve(), sys.argv[1:3])
scratch = pathlib.Path(tempfile.mkdtemp(prefix='gh3-r4-pause-control-'))
try:
    root = scratch / 'repo'
    root.mkdir()
    for name in ['src', 'bin', 'config', 'tests', 'factory']:
        shutil.copytree(repo / name, root / name, ignore=shutil.ignore_patterns('__pycache__'))
    shutil.copyfile(repo / 'package.json', root / 'package.json')
    command = ['node', '--test', '--test-name-pattern', 'pause writes since', 'tests/node/cli-state.test.js']
    results = []
    for mode in ['positive', 'python-import-failure']:
        if mode == 'python-import-failure':
            (root / 'factory/daemon.py').write_text("raise RuntimeError('VERIFY_EXPECTED_PYTHON_IMPORT_FAILURE')\n")
        r = subprocess.run(command, cwd=root, capture_output=True, text=True)
        results.append({'mode': mode, 'command': command, 'cwd': str(root), 'exit': r.returncode,
                        'stdout': r.stdout, 'stderr': r.stderr})
    assert results[0]['exit'] == 0, results[0]
    assert results[1]['exit'] != 0, results[1]
    assert 'VERIFY_EXPECTED_PYTHON_IMPORT_FAILURE' in results[1]['stdout'], results[1]
    (out / 'pause-control-linux.json').write_text(json.dumps({'results': results, 'verdict': 'PASS'}, indent=2) + '\n')
    print('r3 positive and import-failure controls: PASS')
finally:
    shutil.rmtree(scratch)
