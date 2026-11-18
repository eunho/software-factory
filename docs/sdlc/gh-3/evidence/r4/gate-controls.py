"""Reduced-PATH and deliberate-failure gate controls, without editing this checkout."""
import concurrent.futures
import json
import pathlib
import subprocess

base = pathlib.Path('docs/sdlc/gh-3/evidence')
out = base / 'r4'

def windows():
    commands = [
        ['python', str(base / 'verify-capture.py'), str(out / 'ac15-reduced-win32.json'),
         'C:/Program Files/Git/bin/bash.exe', str(base / 'verify-reduced-path.sh')],
        ['python', str(base / 'verify-gate-probes.py'), '.', str(out), 'node-fail'],
    ]
    return run('windows', commands)

def linux():
    prefix = ['wsl.exe', '-d', 'Ubuntu', '--', 'bash',
              '/mnt/d/code/software-factory.gh-3/docs/sdlc/gh-3/evidence/r4/linux.sh']
    return run('linux', [prefix + [mode] for mode in ['reduced', 'node-fail', 'python-fail']])

def run(platform, commands):
    records = []
    for command in commands:
        r = subprocess.run(command, capture_output=True, text=True)
        record = {'command': command, 'exit': r.returncode, 'stdout': r.stdout, 'stderr': r.stderr}
        records.append(record)
        (out / f'ac15-controls-{platform}.json').write_text(json.dumps(records, indent=2) + '\n')
        assert r.returncode == 0, record
        print(f'{platform}: {command[-1]} control complete', flush=True)
    return platform

with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
    list(pool.map(lambda fn: fn(), [windows, linux]))
