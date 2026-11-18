// The `ledger` command, as a child process. The expected text is what the Python factory printed for the same files
// (docs/sdlc/gh-3/evidence/define-probes.txt, section 8).
import { test, beforeEach } from 'node:test';
import assert from 'node:assert/strict';
import path from 'node:path';
import { runCli, useHome, writeFile } from './helpers.js';

const SEEDED = [
  '{"at":"2026-11-12T10:00:00Z","host":"h","project":"app","ticket":"gh-1","kind":"run","step":"build","attempt":1,"cost_usd":0.125,"duration_s":120.0,"note":"café"}',
  '{broken',
  '{"at":"2026-11-12T01:30:00+02:00","project":"app","ticket":"gh-2","kind":"run","cost_usd":0.375,"duration_s":60}',
  '{"at":"2026-11-12 23:30:00","project":"app","ticket":"gh-2","kind":"gate","cost_usd":0.0,"duration_s":0.0}',
  '',
].join('\n');

let home;
let file;
beforeEach(() => {
  home = useHome();
  file = path.join(home, 'ledger', 'app.jsonl');
});

test('an empty ledger prints no ledger records', () => {
  assert.deepEqual(runCli(['ledger'], { home }), { ...runCli(['ledger'], { home }), code: 0, out: 'no ledger records\n', err: '' });
  assert.equal(runCli(['ledger', '--json'], { home }).out, '');
});

test('the table and the sums, with half-even costs, float durations and a skipped line', () => {
  writeFile(file, SEEDED);
  const { code, out, err } = runCli(['ledger'], { home });
  assert.equal(code, 0);
  assert.equal(err, `WARNING factory.ledger: ${file}:2: skipping malformed ledger line\n`);
  assert.equal(out, [
    'at                         project  ticket  kind  step   try  agent  model  effort  result  usd   secs',
    '2026-11-12T10:00:00Z       app      gh-1    run   build  1                                  0.12  120.0',
    '2026-11-12T01:30:00+02:00  app      gh-2    run                                             0.38  60',
    '2026-11-12 23:30:00        app      gh-2    gate                                            0.00  0.0',
    '',
    'project  ticket  usd',
    'app      gh-1    0.12',
    'app      gh-2    0.38',
    '',
    'project  day         usd',
    'app      2026-11-11  0.38',
    'app      2026-11-12  0.12',
    '',
  ].join('\n'));
});

test('--json reprints records as json.dumps does', () => {
  writeFile(file, SEEDED);
  assert.equal(runCli(['ledger', '--json'], { home }).out, [
    '{"at": "2026-11-12T10:00:00Z", "host": "h", "project": "app", "ticket": "gh-1", "kind": "run", "step": "build", "attempt": 1, "cost_usd": 0.125, "duration_s": 120.0, "note": "caf\\u00e9"}',
    '{"at": "2026-11-12T01:30:00+02:00", "project": "app", "ticket": "gh-2", "kind": "run", "cost_usd": 0.375, "duration_s": 60}',
    '{"at": "2026-11-12 23:30:00", "project": "app", "ticket": "gh-2", "kind": "gate", "cost_usd": 0.0, "duration_s": 0.0}',
    '',
  ].join('\n'));
});

test('--project and --ticket filter', () => {
  writeFile(file, SEEDED);
  writeFile(path.join(home, 'ledger', 'web.jsonl'), '{"at":"2026-11-13T00:00:00Z","project":"web","ticket":"gh-7","kind":"run","cost_usd":4,"duration_s":0.0}\n');
  const ticket = runCli(['ledger', '--ticket', 'gh-2'], { home }).out;
  assert.ok(ticket.includes('gh-2') && !ticket.includes('gh-1') && !ticket.includes('gh-7'));
  assert.equal(runCli(['ledger', '--project', 'nope'], { home }).out, 'no ledger records\n');
  const web = runCli(['ledger', '--project', 'web'], { home }).out;
  assert.ok(web.includes('4.00') && web.includes('0.0'));
  assert.equal(runCli(['ledger', '--project', 'app', '--ticket', 'gh-1'], { home }).out.split('\n').length, 9);
});

test('a time zone east of UTC changes nothing: no offset means UTC, and offsets are applied', () => {
  writeFile(file, SEEDED);
  const plain = runCli(['ledger'], { home });
  const seoul = runCli(['ledger'], { home, env: { TZ: 'Asia/Seoul' } });
  assert.equal(seoul.out, plain.out);
  assert.match(seoul.out, /app {6}2026-11-11 {2}0\.38\napp {6}2026-11-12 {2}0\.12/);
});

test('a record with an invalid at counts toward no day', () => {
  writeFile(file, '{"at":"soon","project":"app","ticket":"gh-1","kind":"run","cost_usd":1}\n');
  const { out } = runCli(['ledger'], { home });
  assert.ok(out.includes('app      gh-1    1.00'));
  assert.ok(out.endsWith('project  day  usd\n'));
});

test('cost_usd that float() refuses in the table is one error line', () => {
  writeFile(file, '{"at":"2026-11-12T10:00:00Z","project":"app","ticket":"gh-1","cost_usd":"abc"}\n');
  const { code, out, err } = runCli(['ledger'], { home });
  assert.deepEqual([code, out], [1, '']);
  assert.equal(err, "factory: could not convert string to float: 'abc'\n");
});
