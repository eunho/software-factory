// Current-head public consumers. Every write is in a disposable factory home.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { pathToFileURL } from 'node:url';
const root = path.resolve(process.argv[2]), out = path.resolve(process.argv[3]);
const home = fs.mkdtempSync(path.join(os.tmpdir(), 'gh3-r4-regressions-'));
const configFile = path.join(home, 'config.json');
const env = { ...process.env, FACTORY_HOME: home, FACTORY_HOST: 'verifyhost' };
process.env.FACTORY_HOME = home;
const py = process.platform === 'win32' ? 'python' : 'python3';
const logs = [], failures = [];
function run(program, args) {
  const r = spawnSync(program, args, { cwd: root, env, encoding: 'utf8', timeout: 20000 });
  logs.push({ command: [program, ...args], exit: r.status, stdout: r.stdout, stderr: r.stderr });
  return r;
}
const node = args => run(process.execPath, [path.join(root, 'bin/factory.js'), ...args]);
const python = code => run(py, ['-I', '-c', `import sys;sys.path.insert(0,${JSON.stringify(root)})\n${code}`]);
async function check(name, action) {
  try { await action(); logs.push({ name, verdict: 'PASS' }); }
  catch (error) { failures.push({ name, message: error.message }); logs.push({ name, verdict: 'FAIL', error: error.stack }); }
}
try {
  await check('r1: exact signed integers, nested arrays, floats, and Python readback', () => {
    const numbers = ['9007199254740991', '9007199254740992', '9007199254740993', '-9007199254740993', '1' + '0'.repeat(79) + '7'];
    const original = `{"metadata":{"ids":[${numbers}],"zero":0,"float":120.0},"projects":{"app":{"keep":${numbers[2]}}}}`;
    fs.writeFileSync(configFile, original);
    const r = node(['project', 'add', 'app', '--repo', 'o/app', '--path', root]);
    assert.equal(r.status, 0);
    const saved = fs.readFileSync(configFile, 'utf8');
    const p = python(`import json,os\noriginal=json.loads(${JSON.stringify(original)})\nsaved=json.load(open(os.path.join(os.environ['FACTORY_HOME'],'config.json')))\nassert saved['metadata']==original['metadata']\nassert saved['projects']['app']['keep']==original['projects']['app']['keep']\nprint('all unrelated values preserved exactly')`);
    assert.equal(p.status, 0);
    assert.ok(saved.includes('120.0'));
    logs.push({ action: 'seed exact JSON; project add; read raw file; Python compare', original, saved });
  });
  await check('r8: public project add preserves private config on Linux', () => {
    if (process.platform === 'win32') { logs.push({ skipped: 'POSIX permissions require Linux' }); return; }
    process.umask(0o022);
    fs.writeFileSync(configFile, '{"hub":{"token":"SYNTHETIC-NOT-A-CREDENTIAL"}}');
    fs.chmodSync(configFile, 0o600);
    const before = fs.statSync(configFile).mode & 0o777;
    const r = node(['project', 'add', 'app', '--repo', 'o/app', '--path', root]);
    assert.equal(r.status, 0);
    const after = fs.statSync(configFile).mode & 0o777;
    const leftovers = fs.readdirSync(home).filter(name => name.startsWith('.config.json.'));
    assert.equal(after, 0o600); assert.deepEqual(leftovers, []);
    assert.equal(JSON.parse(fs.readFileSync(configFile)).hub.token, 'SYNTHETIC-NOT-A-CREDENTIAL');
    logs.push({ action: 'chmod 0600; project add; stat and read config', before: before.toString(8), after: after.toString(8), leftovers });
  });
  await check('r13: actual failed rename cleans its completed temp file', async () => {
    const config = await import(pathToFileURL(path.join(root, 'src/config.js')).href);
    const blocked = path.join(home, 'blocked.json'); fs.mkdirSync(blocked);
    let error;
    try { config.writeJson(blocked, { synthetic: 'pending write' }); }
    catch (caught) { error = { code: caught.code, message: caught.message }; }
    const leftovers = fs.readdirSync(home).filter(name => name.startsWith('.blocked.json.'));
    assert.ok(error); assert.deepEqual(leftovers, []); assert.ok(fs.statSync(blocked).isDirectory());
    logs.push({ action: 'writeJson to directory; inspect original and temp paths', error, leftovers, destinationStillDirectory: true });
  });
  await check('r9: malformed config never exposes input in normal or verbose diagnostics', async () => {
    const secret = 'SYNTHETIC_DIAGNOSTIC_MARKER';
    fs.writeFileSync(configFile, '{"hub":{"token":' + secret + '}}');
    for (const args of [['steps'], ['-vv', 'steps'], ['project', 'list']]) {
      const r = node(args); assert.equal(r.status, 1); assert.equal(r.stdout, '');
      assert.match(r.stderr, /invalid JSON:/); assert.ok(!r.stderr.includes(secret));
      assert.equal(r.stderr.trim().split(/\r?\n/).length, 1);
    }
    const config = await import(pathToFileURL(path.join(root, 'src/config.js')).href);
    let diagnostic;
    try { config.loadUserConfig(); } catch (error) { diagnostic = error.stack; }
    assert.ok(diagnostic); assert.ok(!diagnostic.includes(secret));
    logs.push({ action: 'load malformed config through CLI and public API', sourceWithheldFromStack: true });
  });
  await check('blast radius: large JSON integers still print through ledger/events CLI', () => {
    fs.rmSync(configFile);
    fs.mkdirSync(path.join(home, 'ledger'));
    fs.writeFileSync(path.join(home, 'ledger/app.jsonl'), '{"at":"2026-11-18T10:00:00Z","project":"app","ticket":"gh-1","cost_usd":0.125,"duration_s":9007199254740993,"metadata":-9007199254740993}\n');
    fs.writeFileSync(path.join(home, 'events.jsonl'), '{"at":"2026-11-18T10:00:00Z","event":"info","message":"integer metadata","id":9007199254740993}\n');
    for (const args of [['ledger'], ['ledger', '--json'], ['events'], ['events', '--json']]) {
      const n = node(args);
      const p = run(py, ['-I', path.join(root, 'docs/sdlc/gh-3/prototype/pyfactory.py'), root, ...args]);
      assert.equal(n.status, p.status); assert.equal(n.stdout, p.stdout);
    }
  });
  await check('known minor r7: inherited command remains a usage-exit mismatch', () => {
    for (const args of [['toString'], ['project', 'toString']]) {
      const n = node(args);
      const p = run(py, ['-I', path.join(root, 'docs/sdlc/gh-3/prototype/pyfactory.py'), root, ...args]);
      assert.equal(n.status, 1); assert.equal(p.status, 2);
    }
    logs.push({ action: 'reconfirm existing minor r7, retain open', expectedMinor: true });
  });
} finally { fs.rmSync(home, { recursive: true, force: true }); }
const result = { root, platform: process.platform, node: process.version, logs, failures, tempHomeRemoved: !fs.existsSync(home) };
fs.writeFileSync(path.join(out, `regressions-${process.platform}.json`), JSON.stringify(result, null, 2) + '\n');
console.log(JSON.stringify({ platform: process.platform, failures, checks: logs.filter(x => x.verdict === 'PASS').length }));
process.exitCode = failures.length ? 1 : 0;
