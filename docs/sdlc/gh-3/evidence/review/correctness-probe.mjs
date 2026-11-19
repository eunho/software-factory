// Focused review probes beyond the acceptance evidence. Uses disposable homes only.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';

const repo = path.resolve(process.argv[2] || '.');
const root = fs.mkdtempSync(path.join(os.tmpdir(), 'gh3-review-correctness-'));
const temporaryRoot = fs.realpathSync.native(os.tmpdir());
if (!fs.realpathSync.native(root).startsWith(temporaryRoot + path.sep)) throw new Error('scratch root escaped temp directory');
const result = { platform: process.platform, product: 'e93a678', cases: [] };
const run = (program, args, home) => {
  const r = spawnSync(program, args, { cwd: repo, env: { ...process.env, FACTORY_HOME: home, FACTORY_HOST: 'review' }, encoding: 'utf8' });
  return { exit: r.status, stdout: r.stdout, stderr: r.stderr, error: r.error?.message };
};
const pyArgs = ['-I', 'docs/sdlc/gh-3/prototype/pyfactory.py', repo];
try {
  const target = path.join(root, 'real', 'deep');
  fs.mkdirSync(target, { recursive: true });
  fs.mkdirSync(path.join(root, 'real', 'project', '.git'), { recursive: true });
  fs.mkdirSync(path.join(root, 'project', '.git'), { recursive: true });
  fs.symlinkSync(target, path.join(root, 'alias'), process.platform === 'win32' ? 'junction' : 'dir');
  // Keep the literal '..' component: path.join would normalize it before the CLI sees it.
  const supplied = path.join(root, 'alias') + path.sep + '..' + path.sep + 'project';
  const args = ['project', 'add', 'app', '--repo', 'o/app', '--path', supplied];
  const pythonHome = path.join(root, 'python');
  const nodeHome = path.join(root, 'node');
  const python = run('python', [...pyArgs, ...args], pythonHome);
  const node = run(process.execPath, ['bin/factory.js', ...args], nodeHome);
  const saved = (home) => JSON.parse(fs.readFileSync(path.join(home, 'config.json'), 'utf8')).projects.app.path;
  result.cases.push({ name: 'symlink followed by parent component', supplied, python, node, pythonSavedPath: saved(pythonHome), nodeSavedPath: saved(nodeHome) });
  for (const args of [['toString'], ['project', 'toString']]) {
    result.cases.push({ name: 'invalid command inherited from Object.prototype', args, python: run('python', [...pyArgs, ...args], pythonHome), node: run(process.execPath, ['bin/factory.js', ...args], nodeHome) });
  }
  const integer = '9007199254740993';
  const original = '{"operator_metadata":{"external_id":' + integer + '},"projects":{"app":{"keep_id":' + integer + '}}}';
  for (const home of [pythonHome, nodeHome]) fs.writeFileSync(path.join(home, 'config.json'), original);
  const update = ['project', 'add', 'app', '--repo', 'o/app', '--path', path.join(root, 'project')];
  const pyUpdate = run('python', [...pyArgs, ...update], pythonHome);
  const nodeUpdate = run(process.execPath, ['bin/factory.js', ...update], nodeHome);
  const keptInteger = (home, key) => new RegExp('"' + key + '":\\s*(\\d+)').exec(fs.readFileSync(path.join(home, 'config.json'), 'utf8'))?.[1];
  result.cases.push({ name: 'unrelated large integers survive project add', originalInteger: integer, python: pyUpdate, node: nodeUpdate, pythonExternalId: keptInteger(pythonHome, 'external_id'), nodeExternalId: keptInteger(nodeHome, 'external_id'), pythonProjectExtra: keptInteger(pythonHome, 'keep_id'), nodeProjectExtra: keptInteger(nodeHome, 'keep_id') });
} finally {
  fs.rmSync(root, { recursive: true, force: true });
}
console.log(JSON.stringify(result, null, 2));
