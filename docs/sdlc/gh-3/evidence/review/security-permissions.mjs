// Focused SECURITY repro. All configuration and product snapshot writes stay in a disposable home.
// Run: node security-permissions.mjs <repo>; Linux/WSL needed for POSIX mode evidence.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import assert from 'node:assert/strict';
const source = path.resolve(process.argv[2]);
const pinned = '84b46e3';
const git = (...args) => {
  const p = spawnSync('git', args, { cwd: source, encoding: 'utf8' });
  assert.equal(p.status, 0, p.stderr);
  return p.stdout;
};
const head = git('rev-parse', pinned).trim();
const scratch = fs.mkdtempSync(path.join(os.tmpdir(), 'gh3-security-home-'));
const snapshot = path.join(scratch, 'snapshot');
const home = path.join(scratch, 'factory');
const env = { ...process.env, FACTORY_HOME: home, FACTORY_HOST: 'security-test', HOME: scratch, USERPROFILE: scratch, PYTHONDONTWRITEBYTECODE: '1' };
const fixture = { hub: { token: 'SYNTHETIC-NOT-A-CREDENTIAL' }, machines: { peer: { token: 'SYNTHETIC-NOT-A-CREDENTIAL' } }, projects: {} };
const result = { head, platform: process.platform, node: process.version, fixture: 'synthetic credentials only' };
try {
  assert.equal(process.platform, 'linux', 'Run under Linux/WSL to prove POSIX permissions');
  process.umask(0o022);
  fs.chmodSync(scratch, 0o755);
  fs.mkdirSync(home, { mode: 0o755 });
  for (const file of ['package.json', 'bin/factory.js', 'config/defaults.json', ...git('ls-tree', '-r', '--name-only', head, '--', 'src').trim().split('\n'), 'factory/__init__.py', 'factory/config.py']) {
    const dest = path.join(snapshot, file);
    fs.mkdirSync(path.dirname(dest), { recursive: true });
    fs.writeFileSync(dest, git('show', head + ':' + file));
  }
  const file = path.join(home, 'config.json');
  const mode = () => (fs.statSync(file).mode & 0o777).toString(8).padStart(3, '0');
  fs.writeFileSync(file, JSON.stringify(fixture), { mode: 0o600 });
  result.initialMode = mode();
  const py = spawnSync('/usr/bin/python3', ['-c', 'import sys; sys.path.insert(0, sys.argv[1]); from factory.config import load_user_config, save_user_config; save_user_config(load_user_config())', snapshot], { env, encoding: 'utf8' });
  assert.equal(py.status, 0, py.stderr);
  result.pythonSaveMode = mode();
  const node = spawnSync(process.execPath, [path.join(snapshot, 'bin/factory.js'), 'project', 'add', 'app', '--repo', 'example/app', '--path', snapshot], { cwd: snapshot, env, encoding: 'utf8' });
  assert.equal(node.status, 0, node.stderr);
  result.nodeProjectAddExit = node.status;
  result.nodeSaveMode = mode();
  const data = JSON.parse(fs.readFileSync(file, 'utf8'));
  result.syntheticTokensPreserved = data.hub.token === fixture.hub.token && data.machines.peer.token === fixture.machines.peer.token;
  result.parentDirectoriesTraversable = [os.tmpdir(), scratch, home].every(p => (fs.statSync(p).mode & 0o001) !== 0);
  result.groupReadable = (fs.statSync(file).mode & 0o040) !== 0;
  result.otherUsersReadable = (fs.statSync(file).mode & 0o004) !== 0;
  result.reproduced = result.initialMode === '600' && result.pythonSaveMode === '600' && result.nodeSaveMode === '644' && result.otherUsersReadable && result.syntheticTokensPreserved;
  assert.equal(result.reproduced, true);
} finally {
  fs.rmSync(scratch, { recursive: true, force: true });
  result.tempHomeRemoved = !fs.existsSync(scratch);
}
console.log(JSON.stringify(result, null, 2));
