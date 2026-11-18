// Focused SECURITY repro: synthetic malformed secret; all writes in a temporary factory home.
// Run under Linux/WSL: node security-diagnostics.mjs <repo-with-readable-git-metadata>
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import assert from 'node:assert/strict';
const source = path.resolve(process.argv[2]);
const git = (...args) => { const p = spawnSync('git', args, { cwd: source, encoding: 'utf8' }); assert.equal(p.status, 0, p.stderr); return p.stdout; };
const head = git('rev-parse', '84b46e3').trim();
const scratch = fs.mkdtempSync(path.join(os.tmpdir(), 'gh3-security-home-'));
const snapshot = path.join(scratch, 'snapshot');
const home = path.join(scratch, 'factory');
const env = { ...process.env, FACTORY_HOME: home, FACTORY_HOST: 'security-test', HOME: scratch, USERPROFILE: scratch, PYTHONDONTWRITEBYTECODE: '1' };
const token = 'SYNTH11'; // Explicitly synthetic, short so the entire value fits the parser excerpt.
const result = { head, platform: process.platform, node: process.version, fixture: 'synthetic credential only, value deliberately unquoted' };
try {
  fs.mkdirSync(home);
  for (const file of ['package.json', 'bin/factory.js', 'config/defaults.json', ...git('ls-tree', '-r', '--name-only', head, '--', 'src').trim().split('\n'), 'factory/__init__.py', 'factory/config.py']) {
    const dest = path.join(snapshot, file);
    fs.mkdirSync(path.dirname(dest), { recursive: true });
    fs.writeFileSync(dest, git('show', head + ':' + file));
  }
  const file = path.join(home, 'config.json');
  fs.writeFileSync(file, '{"hub":{"token":' + token + '}}', { mode: 0o600 });
  const node = spawnSync(process.execPath, [path.join(snapshot, 'bin/factory.js'), 'steps'], { cwd: snapshot, env, encoding: 'utf8' });
  const py = spawnSync('/usr/bin/python3', ['-c', 'import sys; sys.path.insert(0, sys.argv[1]); from factory.config import load_config, ConfigError;\ntry: load_config()\nexcept ConfigError as e: print("factory: " + str(e), file=sys.stderr); sys.exit(1)', snapshot], { env, encoding: 'utf8' });
  assert.equal(node.status, 1, node.stderr);
  assert.equal(py.status, 1, py.stderr);
  result.nodeExit = node.status;
  result.pythonExit = py.status;
  result.nodeStdoutEmpty = node.stdout === '';
  result.nodeDiagnosticContainsEntireSyntheticToken = node.stderr.includes(token);
  result.pythonDiagnosticContainsSyntheticToken = py.stderr.includes(token);
  const redact = text => text.replaceAll(token, '[SYNTHETIC_TOKEN]').replaceAll(home, '<TEMP_FACTORY_HOME>');
  result.nodeStderrRedacted = redact(node.stderr);
  result.pythonStderrRedacted = redact(py.stderr);
  result.reproduced = result.nodeDiagnosticContainsEntireSyntheticToken && !result.pythonDiagnosticContainsSyntheticToken;
  assert.equal(result.reproduced, true);
} finally {
  fs.rmSync(scratch, { recursive: true, force: true });
  result.tempHomeRemoved = !fs.existsSync(scratch);
}
console.log(JSON.stringify(result, null, 2));
