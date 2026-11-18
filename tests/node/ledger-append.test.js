// Writing the ledger: defaults, refusal, and writers in separate processes (port of test_ledger's append tests).
import { test, describe, beforeEach } from 'node:test';
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import * as ledger from '../../src/ledger.js';
import { ROOT, useHome } from './helpers.js';

const WRITER = fileURLToPath(new URL('./fixtures/ledger-writer.js', import.meta.url));
let home;
beforeEach(() => {
  home = useHome();
});

const pythonSees = (code) => spawnSync('python3', ['-I', '-c', code], { encoding: 'utf8' });
const hasPython = pythonSees('print(1)').status === 0;
const hasFcntl = hasPython && pythonSees('import fcntl').status === 0;
// Python's ledger module imports fcntl; none of the reads below takes a lock, so an empty module will do.
const PY_READ = `import sys, types, json; sys.modules.setdefault('fcntl', types.ModuleType('fcntl')); sys.path.insert(0, ${JSON.stringify(ROOT)})
from factory import ledger
`;

function waitFor(child) {
  return new Promise((resolve, reject) => {
    child.on('error', reject);
    child.on('exit', (code) => resolve(code));
  });
}

describe('append', () => {
  test('fills at and host, keeps their order first, and reads back', () => {
    const written = ledger.append({ project: 'app', ticket: 'gh-1', kind: 'event', note: 'hello' });
    assert.equal(written.host, 'testhost');
    assert.match(written.at, /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/);
    assert.deepEqual(Object.keys(written).slice(0, 2), ['at', 'host']);
    const file = path.join(home, 'ledger', 'app.jsonl');
    assert.deepEqual(JSON.parse(fs.readFileSync(file, 'utf8')), written);
    assert.deepEqual(ledger.readRecords('app'), [written]);
    assert.deepEqual(ledger.readRecords(), [written]);
  });

  test('a record that has at and host keeps them', () => {
    const written = ledger.append({ at: '2026-11-12T10:00:00Z', host: 'h', project: 'app' });
    assert.deepEqual(written, { at: '2026-11-12T10:00:00Z', host: 'h', project: 'app' });
  });

  test('host comes from FACTORY_HOST, then the config, then the short machine name', () => {
    assert.equal(ledger.append({ project: 'app' }, { config: { host: 'cfg-host' } }).host, 'testhost');
    delete process.env.FACTORY_HOST;
    try {
      assert.equal(ledger.append({ project: 'app' }, { config: { host: 'cfg-host' } }).host, 'cfg-host');
      assert.equal(ledger.append({ project: 'app' }).host, os.hostname().split('.')[0]);
    } finally {
      process.env.FACTORY_HOST = 'testhost';
    }
  });

  test('a record without a project is refused and nothing is written', () => {
    assert.throws(() => ledger.append({ kind: 'event' }), { message: 'a ledger record needs a project' });
    assert.throws(() => ledger.append({ project: '' }));
    assert.equal(fs.existsSync(path.join(home, 'ledger')), false);
  });

  test('a line is compact JSON with non-ASCII written raw', () => {
    ledger.append({ at: 't', host: 'h', project: 'app', note: 'café', cost_usd: 0.5 });
    assert.equal(fs.readFileSync(path.join(home, 'ledger', 'app.jsonl'), 'utf8'), '{"at":"t","host":"h","project":"app","note":"café","cost_usd":0.5}\n');
  });

  test('an explicit directory is used', () => {
    const dir = path.join(home, 'elsewhere');
    ledger.append({ project: 'app' }, { directory: dir });
    assert.equal(ledger.readRecords('app', { directory: dir }).length, 1);
  });
});

describe('writers in separate processes', () => {
  test('four Node processes writing 50 records of more than 2,000 characters leave 200 whole records', async () => {
    const children = [1, 2, 3, 4].map((n) => spawn(process.execPath, [WRITER, String(n)], { env: process.env, stdio: 'inherit' }));
    for (const code of await Promise.all(children.map(waitFor))) assert.equal(code, 0);
    const text = fs.readFileSync(path.join(home, 'ledger', 'app.jsonl'), 'utf8');
    assert.equal(text.split('\n').length, 201);
    assert.equal(ledger.readRecords('app').length, 200);
  });

  test('Python reads what Node appended, as the same value', { skip: !hasPython && 'no python3' }, () => {
    ledger.append({ project: 'app', ticket: 'gh-1', kind: 'run', cost_usd: 0.5, note: 'café' });
    const result = pythonSees(`${PY_READ}r = ledger.read_records('app')[-1]
print(list(r)[:2] == ['at', 'host'] and r['host'] == 'testhost' and r['at'].endswith('Z') and len(r['at']) == 20
      and r['note'] == 'café' and r['cost_usd'] == 0.5 and r['kind'] == 'run')`);
    assert.equal(result.stdout.trim(), 'True', result.stderr);
  });

  test('2 Node and 2 Python writers at once leave every record whole', { skip: !hasFcntl && 'needs python3 with fcntl (macOS, Linux)' }, async () => {
    const script = `import sys; sys.path.insert(0, ${JSON.stringify(ROOT)})
from factory import ledger
for i in range(50):
    ledger.append({"project": "app", "ticket": "py-" + sys.argv[1], "kind": "event", "note": "x" * 2000})`;
    const children = [
      spawn(process.execPath, [WRITER, '1'], { env: process.env }),
      spawn(process.execPath, [WRITER, '2'], { env: process.env }),
      spawn('python3', ['-I', '-c', script, '1'], { env: process.env }),
      spawn('python3', ['-I', '-c', script, '2'], { env: process.env }),
    ];
    for (const code of await Promise.all(children.map(waitFor))) assert.equal(code, 0);
    assert.equal(ledger.readRecords('app').length, 200);
    const text = fs.readFileSync(path.join(home, 'ledger', 'app.jsonl'), 'utf8');
    assert.equal(text.split('\n').length, 201);
  });
});
