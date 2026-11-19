// Port of tests/test_extras.py EventsTest: emit, the messages, the notify hook, and reading the stream back.
import { test, describe, beforeEach } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import * as events from '../../src/events.js';
import { tempDir, useHome, writeFile } from './helpers.js';

const NOTIFY = fileURLToPath(new URL('./fixtures/notify.js', import.meta.url));
let home;
let sink;
beforeEach(() => {
  home = useHome();
  sink = path.join(tempDir(), 'pings.txt');
});

const notifyConfig = (wanted = ['needs-you', 'done', 'failed']) => ({
  notify: { command: [process.execPath, NOTIFY, 'sink', sink, '{event}', '{project}', '{message}'], events: wanted },
});
const pings = () => fs.readFileSync(sink, 'utf8').trimEnd().split('\n');

// Capture what the process writes to stderr while `fn` runs.
async function captureStderr(fn) {
  const lines = [];
  const write = process.stderr.write;
  process.stderr.write = (chunk) => lines.push(String(chunk));
  try {
    return { result: await fn(), lines };
  } finally {
    process.stderr.write = write;
  }
}

describe('message', () => {
  test('the texts of AC8', () => {
    const needsYou = { event: 'needs-you', project: 'app', ticket: 'gh-1', ref: 'GH-1', issue: 1, url: 'https://x/1', detail: 'question, 2 questions' };
    assert.equal(events.message(needsYou),
      'factory: app GH-1 needs you (question, 2 questions). https://x/1 Answer on the issue, or run: factory approve app 1');
    assert.equal(events.message({ event: 'needs-you', project: 'app', ref: 'GH-1' }), 'factory: app GH-1 needs you.');
    assert.equal(events.message({ event: 'failed', detail: 'boom' }), 'factory: the factory failed: boom');
  });

  test('the other kinds, word for word', () => {
    assert.equal(events.message({ event: 'reminder', project: 'app', ref: 'GH-1', issue: 1 }),
      'factory: app GH-1 still needs you. Answer on the issue, or run: factory approve app 1');
    assert.equal(events.message({ event: 'done', project: 'app', ref: 'GH-1', detail: 'merged' }), 'factory: app GH-1 is done (merged).');
    assert.equal(events.message({ event: 'done', project: 'app', ticket: 'gh-1' }), 'factory: app gh-1 is done.');
    assert.equal(events.message({ event: 'answered', project: 'app', ref: 'GH-1', detail: 'Q1' }), 'factory: answered for you on app GH-1: Q1');
    assert.equal(events.message({ event: 'step-started', project: 'app', ticket: 'gh-1', step: 'build' }), 'factory: app gh-1 build step-started');
    assert.equal(events.message({ event: 'step-finished', project: 'app', ticket: 'gh-1', step: 'build', detail: 'pass' }), 'factory: app gh-1 build step-finished: pass');
    assert.equal(events.message({ event: 'info', project: 'app', detail: 'café' }), 'factory: app info: café');
    assert.equal(events.message({ event: 'triage', project: 'app', ticket: 'gh-1', detail: 'accept' }), 'factory: app gh-1 triage: accept');
  });

  test('every empty () is removed from a needs-you, reminder or done line, not only the first', () => {
    assert.equal(events.message({ event: 'needs-you', project: 'app', url: 'u (x) ()', detail: '' }), 'factory: app needs you. u (x)');
  });
});

describe('emit', () => {
  test('records and notifies only the listed events; a reminder counts as needs-you', async () => {
    const config = notifyConfig();
    await events.emit('step-started', 'app', 'gh-1', { step: 'build' }, { config });
    await events.emit('needs-you', 'app', 'gh-1', { ref: 'GH-1', issue: 1, url: 'https://x/1', detail: 'question, 2 questions' }, { config });
    await events.emit('reminder', 'app', 'gh-1', { ref: 'GH-1', issue: 1, detail: 'question' }, { config });
    await events.emit('done', 'app', 'gh-1', { ref: 'GH-1', detail: 'merged' }, { config });
    const records = events.read();
    assert.deepEqual(records.map((r) => r.event), ['step-started', 'needs-you', 'reminder', 'done']);
    assert.equal(records[0].host, 'testhost');
    const lines = pings();
    assert.deepEqual(lines.map((p) => p.split('|')[0]), ['needs-you', 'reminder', 'done']);
    assert.equal(lines[0], 'needs-you|app|factory: app GH-1 needs you (question, 2 questions). https://x/1 Answer on the issue, or run: factory approve app 1');
    assert.ok(lines[1].includes('still needs you'));
    assert.equal(events.read(1)[0].event, 'done');
  });

  test('a string command runs with the message as its one argument', async () => {
    const config = { notify: { command: process.execPath, events: ['done'] } };
    const ran = await events.notify(config, { event: 'done', message: '-e' });
    assert.equal(ran, false); // node -e with no script exits non-zero: the command ran, with the message as argv
    assert.equal(await events.notify({}, { event: 'failed' }), false);
  });

  test('{message}, {event}, {project}, {ticket}, {url} and {ref} are substituted, with no shell', async () => {
    const config = { notify: { command: [process.execPath, NOTIFY, 'sink', sink, '{event}:{project}:{ticket}:{url}:{ref}:{message}'], events: ['done'] } };
    await events.emit('done', 'app', 'gh-1', { ref: 'GH-1', url: 'u', detail: '$(touch pwned); `x` & |' }, { config });
    assert.equal(pings()[0], 'done:app:gh-1:u:GH-1:factory: app GH-1 is done ($(touch pwned); `x` & |). u');
  });

  test('the emitted line has sorted keys, Python separators and escaped non-ASCII', async () => {
    await events.emit('info', 'app', null, { detail: 'café' });
    const line = fs.readFileSync(path.join(home, 'events.jsonl'), 'utf8');
    assert.match(line, /^\{"at": "[^"]+", "detail": "caf\\u00e9", "event": "info", "host": "testhost", "message": "factory: app info: caf\\u00e9", "project": "app", "ticket": null\}\n$/);
  });

  test('null fields are left out; a given host is kept', async () => {
    const record = await events.emit('done', 'app', 'gh-1', { host: 'other', url: null });
    assert.equal(record.host, 'other');
    assert.ok(!('url' in record));
  });

  test('the file is renamed to events.jsonl.1 once it is past 5,000,000 bytes', async () => {
    const file = path.join(home, 'events.jsonl');
    writeFile(file, 'x'.repeat(events.MAX_BYTES) + '\n');
    await events.emit('info', 'app', null, { detail: 'fresh' });
    assert.equal(fs.statSync(file + '.1').size, events.MAX_BYTES + 1);
    assert.equal(events.read().length, 1);
    await events.emit('info', 'app', null, { detail: 'again' });
    assert.equal(fs.existsSync(file + '.1'), true);
    assert.equal(events.read().length, 2);
  });

  test('emit never throws when the stream cannot be written', async () => {
    writeFile(path.join(home, 'events.jsonl', 'in-the-way'), 'x'); // events.jsonl is a directory
    const { result, lines } = await captureStderr(() => events.emit('failed', null, null, { detail: 'boom' }));
    assert.equal(result.event, 'failed');
    assert.match(lines[0], /^ERROR factory\.events: recording event failed: /);
  });
});

describe('notify failures are logged, and emit still returns', () => {
  const failing = (command, wanted = ['failed']) => ({ notify: { command, events: wanted } });

  test('a missing binary', async () => {
    const { result, lines } = await captureStderr(() => events.emit('failed', 'app', null, { detail: 'boom' }, { config: failing(['/no/such/binary', '{message}']) }));
    assert.equal(result.event, 'failed');
    assert.equal(events.read().length, 1);
    assert.match(lines.join(''), /WARNING factory\.events: notify command failed: .*ENOENT/);
  });

  test('exit 3', async () => {
    const config = failing([process.execPath, NOTIFY, 'exit', '3']);
    const { lines } = await captureStderr(() => events.emit('failed', 'app', null, {}, { config }));
    assert.equal(events.read().length, 1);
    assert.match(lines.join(''), /WARNING factory\.events: notify command exited 3: notify failed on purpose/);
  });

  test('a command still running at the timeout is stopped', async () => {
    const config = failing([process.execPath, NOTIFY, 'sleep', '30']);
    const started = Date.now();
    const { lines } = await captureStderr(() => events.emit('failed', 'app', null, {}, { config, notifyTimeoutMs: 1000 }));
    assert.ok(Date.now() - started < 8000, 'emit returned long after the timeout');
    assert.equal(events.read().length, 1);
    assert.match(lines.join(''), /notify command failed: timed out after 1 seconds/);
  });

  test('a grandchild holding the pipes does not hold emit past the exit', async () => {
    const config = failing([process.execPath, NOTIFY, 'grandchild']);
    const started = Date.now();
    await events.emit('failed', 'app', null, {}, { config, notifyTimeoutMs: 20_000 });
    assert.ok(Date.now() - started < 4000, 'emit waited for the grandchild');
  });

  test('a batch file cannot start without a shell and is logged', { skip: process.platform !== 'win32' }, async () => {
    const bat = writeFile(path.join(tempDir(), 'ping.bat'), '@echo off\r\n');
    const { result, lines } = await captureStderr(() => events.emit('failed', 'app', null, {}, { config: failing([bat, '{message}']) }));
    assert.equal(result.event, 'failed');
    assert.match(lines.join(''), /WARNING factory\.events: notify command failed: /);
  });
});

describe('read', () => {
  test('the last N lines, then the bad ones dropped', () => {
    writeFile(path.join(home, 'events.jsonl'), '{"event":"a"}\n{"event":"b"}\n{broken\n[1]\n');
    assert.deepEqual(events.read().map((r) => r.event), ['a', 'b']);
    assert.deepEqual(events.read(2).map((r) => r.event), []); // the last two lines are the bad ones
    assert.deepEqual(events.read(3).map((r) => r.event), ['b']);
    assert.deepEqual(events.read(100).map((r) => r.event), ['a', 'b']);
  });

  test('no file reads as empty; CRLF lines are read', () => {
    assert.deepEqual(events.read(), []);
    writeFile(path.join(home, 'events.jsonl'), '{"event":"a"}\r\n{"event":"b"}\r\n');
    assert.equal(events.read().length, 2);
  });
});
