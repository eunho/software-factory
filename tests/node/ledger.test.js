// Port of tests/test_ledger.py: reading, filtering and the summaries.
import { test, describe, beforeEach } from 'node:test';
import assert from 'node:assert/strict';
import path from 'node:path';
import * as ledger from '../../src/ledger.js';
import { dumps, format2f } from '../../src/pyjson.js';
import { parseTime, utcDay } from '../../src/timeutil.js';
import { useHome, writeFile } from './helpers.js';

const rec = (at, { project = 'app', ticket = 'gh-1', kind = 'run', step = 'build', cost = 1.0, ...extra } = {}) => ({
  at, project, ticket, kind, step, cost_usd: cost, duration_s: 60, ...extra,
});

let home;
beforeEach(() => {
  home = useHome();
});

describe('reading', () => {
  test('malformed lines are skipped with a warning naming file and line', () => {
    const file = path.join(home, 'ledger', 'app.jsonl');
    writeFile(file, JSON.stringify(rec('2026-11-12T10:00:00Z')) + '\n{broken\n\n' + JSON.stringify(rec('2026-11-12T11:00:00Z')) + '\n');
    const lines = [];
    const write = process.stderr.write;
    process.stderr.write = (text) => lines.push(String(text));
    try {
      assert.equal(ledger.readRecords('app').length, 2);
    } finally {
      process.stderr.write = write;
    }
    assert.equal(lines.length, 1);
    assert.match(lines[0], new RegExp(`^WARNING factory\\.ledger: ${file.replace(/\\/g, '\\\\')}:2: skipping malformed ledger line\\r?\\n$`));
  });

  test('a line that is JSON but not an object is skipped silently; CRLF and CR end lines', () => {
    writeFile(path.join(home, 'ledger', 'app.jsonl'), '[1]\r\n{"project":"app"}\r{"project":"app","n":2}\n');
    assert.deepEqual(ledger.readRecords('app'), [{ project: 'app' }, { project: 'app', n: 2 }]);
  });

  test('no project reads every file in name order; a missing file reads as empty', () => {
    writeFile(path.join(home, 'ledger', 'web.jsonl'), '{"project":"web"}\n');
    writeFile(path.join(home, 'ledger', 'app.jsonl'), '{"project":"app"}\n');
    assert.deepEqual(ledger.readRecords().map((r) => r.project), ['app', 'web']);
    assert.deepEqual(ledger.readRecords('nope'), []);
  });

  test('filterRecords matches every given field', () => {
    const records = [rec('a', { ticket: 'gh-1' }), rec('b', { ticket: 'gh-2' })];
    assert.equal(ledger.filterRecords(records, { ticket: 'gh-2' })[0].at, 'b');
    assert.equal(ledger.filterRecords(records, { ticket: null }).length, 2);
    assert.equal(ledger.filterRecords(records, { ticket: '' }).length, 0);
  });
});

describe('summaries', () => {
  test('port of test_summaries', () => {
    const records = [
      rec('2026-11-11T23:30:00Z', { cost: 1.0 }),
      rec('2026-11-12T00:30:00Z', { cost: 2.0 }),
      rec('2026-11-12T01:00:00Z', { ticket: 'gh-2', cost: 0.5 }),
      rec('2026-11-12T02:00:00Z', { project: 'web', ticket: 'gh-7', cost: 4.0 }),
      rec('2026-11-12T03:00:00Z', { kind: 'gate', step: 'gate', cost: 0.0 }),
    ];
    assert.deepEqual(ledger.costByTicket(records), [[['app', 'gh-1'], 3.0], [['app', 'gh-2'], 0.5], [['web', 'gh-7'], 4.0]]);
    assert.deepEqual(ledger.costByProjectDay(records), [[['app', '2026-11-11'], 1.0], [['app', '2026-11-12'], 2.5], [['web', '2026-11-12'], 4.0]]);
    assert.deepEqual(ledger.costByDay(records), { '2026-11-11': 1.0, '2026-11-12': 6.5 });
    assert.equal(ledger.ticketCost(records, 'app', 'gh-1'), 3.0);
    assert.equal(ledger.dayCost(records, '2026-11-12'), 6.5);
    assert.equal(ledger.dayCost(records, '2026-11-12', 'app'), 2.5);
    const steps = ledger.ticketSteps(records, 'app', 'gh-1');
    assert.equal(steps.length, 2);
    assert.deepEqual(Object.keys(steps[0]).sort(), ['agent', 'at', 'cost_usd', 'duration_s', 'effort', 'host', 'model', 'result', 'step']);
    assert.equal(ledger.ticketSteps(records, 'app', 'gh-1', true).length, 3);
    assert.equal(ledger.lastRecord(records, { project: 'app', kind: 'run' }).ticket, 'gh-2');
    assert.equal(ledger.lastRecord(records, { project: 'nope' }), null);
    assert.equal(ledger.ticketElapsedS(records, 'app', 'gh-1'), 3.5 * 3600 + 60);
  });

  test('a cost that float() refuses counts as zero', () => {
    assert.equal(ledger.ticketCost([rec('x', { cost: 'abc' }), rec('x', { cost: '1.5' }), rec('x', { cost: null })], 'app', 'gh-1'), 1.5);
  });
});

describe('time', () => {
  test('parseTime follows fromisoformat for the forms the factory meets', () => {
    const utc = (text) => parseTime(text)?.toISOString();
    assert.equal(utc('2026-11-12T10:00:00Z'), '2026-11-12T10:00:00.000Z');
    assert.equal(utc('2026-11-12T01:30:00+02:00'), '2026-11-11T23:30:00.000Z');
    assert.equal(utc('2026-11-12 23:30:00'), '2026-11-12T23:30:00.000Z');
    assert.equal(utc('2026-11-12T10:00:00.5-0130'), '2026-11-12T11:30:00.500Z');
    assert.equal(utc('2026-11-12'), '2026-11-12T00:00:00.000Z');
    assert.equal(utc('  2026-11-12t10:00:00z '), '2026-11-12T10:00:00.000Z');
    for (const bad of ['', 'yesterday', '2026-13-01', '2026-02-30', '2026-11-12T25:00:00', null, 5, '2026-11-12T10:00:00+25:00']) {
      assert.equal(parseTime(bad), null, String(bad));
    }
  });

  test('utcDay is the UTC calendar day, or null', () => {
    assert.equal(utcDay('2026-11-12T01:30:00+02:00'), '2026-11-11');
    assert.equal(utcDay('2026-11-12 23:30:00'), '2026-11-12');
    assert.equal(utcDay('nonsense'), null);
  });
});

describe('Python number and JSON formatting', () => {
  test('format2f rounds half to even on the exact binary value', () => {
    const cases = [[0.125, '0.12'], [0.375, '0.38'], [2.675, '2.67'], [0, '0.00'], [4, '4.00'], [1.005, '1.00'], [1234.5678, '1234.57'],
      [-0.001, '-0.00'], [1e-9, '0.00'], [0.5, '0.50'], [1e15, '1000000000000000.00']];
    for (const [value, text] of cases) assert.equal(format2f(value), text, String(value));
  });

  test('dumps matches json.dumps', () => {
    assert.equal(dumps({ a: [1, 2, { b: null }], c: 'é\n"' }), '{"a": [1, 2, {"b": null}], "c": "\\u00e9\\n\\""}');
    assert.equal(dumps({ b: 1, a: 2 }, { sortKeys: true }), '{"a": 2, "b": 1}');
    assert.equal(dumps({ a: [], b: {} }, { indent: 2 }), '{\n  "a": [],\n  "b": {}\n}');
    assert.equal(dumps({ a: [1] }, { indent: 2 }), '{\n  "a": [\n    1\n  ]\n}');
    assert.equal(dumps({ at: 'x' }, { separators: [',', ':'], ensureAscii: false }), '{"at":"x"}');
    assert.equal(dumps('é\u007f', { ensureAscii: false }), '"é\u007f"');
    assert.equal(dumps('\u007f'), '"\\u007f"');
  });
});
