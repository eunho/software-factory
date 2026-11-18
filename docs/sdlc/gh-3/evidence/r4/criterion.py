"""Fresh two-platform criterion run; publish each result with its evidence."""
import concurrent.futures
import datetime
import json
import pathlib
import subprocess
import sys

base = pathlib.Path('docs/sdlc/gh-3')
out = base / 'evidence/r4'
ac = sys.argv[1]
commands = {
    'win32': ['node', str(base / 'evidence/verify-driver.mjs'), '.', ac, str(out)],
    'linux': ['wsl.exe', '-d', 'Ubuntu', '--', 'bash',
              '/mnt/d/code/software-factory.gh-3/docs/sdlc/gh-3/evidence/r4/linux.sh', ac],
}

def run(item):
    platform, command = item
    result = subprocess.run(command, capture_output=True)
    record = {'command': command, 'exit': result.returncode,
              'stdout': result.stdout.decode('utf8', errors='replace'),
              'stderr': result.stderr.decode('utf8', errors='replace')}
    (out / f'{ac}-{platform}-console.json').write_text(json.dumps(record, indent=2) + '\n')
    evidence = out / f'{ac}-{platform}.jsonl'
    last = json.loads(evidence.read_text(encoding='utf8').splitlines()[-1]) if evidence.exists() else {}
    assert result.returncode == 0 and last.get('verdict') == 'PASS', record
    print(f'{ac} {platform}: PASS', flush=True)

with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
    list(pool.map(run, commands.items()))

surfaces = {'ac3': 'library + CLI', 'ac5': 'library + Python', 'ac6': 'multiprocess library',
            'ac8': 'library + Python', 'ac9': 'notify subprocesses', 'ac13': 'CLI + library',
            'ac16': 'docs + package'}
artifact = base / 'verify.md'
text = artifact.read_text(encoding='utf8')
text += f'| {ac.upper()} | VERIFIED | {surfaces.get(ac, "CLI")} | `evidence/r4/{ac}-win32.jsonl`, `evidence/r4/{ac}-linux.jsonl` |\n'
artifact.write_text(text, encoding='utf8')
status_file = base / 'status.json'
status = json.loads(status_file.read_text())
status['run']['heartbeat_at'] = datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')
status['summary'] = f'{ac.upper()} independently verified on Windows and Linux; verification continues.'
status_file.write_text(json.dumps(status, indent=2) + '\n')
files = [str(artifact), str(status_file)] + [str(out / f'{ac}-{platform}{suffix}')
          for platform in commands for suffix in ['.jsonl', '-console.json']]
subprocess.run(['git', 'add', *files], check=True)
changed = subprocess.check_output(['git', 'diff', '--cached', '--name-only'], text=True).splitlines()
assert all(name.startswith('docs/sdlc/gh-3/') for name in changed), changed
subprocess.run(['git', 'diff', '--cached', '--stat'], check=True)
subprocess.run(['git', 'diff', '--cached', '--check'], check=True)
subprocess.run(['git', 'commit', '-m', f'chore(sdlc): verify gh-3 {ac.upper()}'], check=True)
subprocess.run(['git', 'push', 'origin', 'gh-3'], check=True)
