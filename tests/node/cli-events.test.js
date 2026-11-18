// The `events` command, as a child process (port of test_extras.test_events_command, plus follow and EPIPE).
import { test, beforeEach } from 'node:test';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import * as events from '../../src/events.js';
import { ENTRY, ROOT, runCli, useHome, writeFile } from './helpers.js';

// What each implementation writes: Python's on a Windows host ends its lines with CRLF; Node's with LF.
const PYTHON_LINE = '{"at": "2026-11-12T10:00:00Z", "detail": "merged", "event": "done", "host": "h", "message": "factory: app GH-1 is done (merged).", "project": "app", "ref": "GH-1", "ticket": "gh-1"}\r\n';
const NODE_LINE = '{"at": "2026-11-12T10:01:00Z", "detail": "caf\\u00e9", "event": "info", "host": "h", "message": "factory: app info: caf\\u00e9", "project": "app", "ticket": null}\n';

let home;
let file;
beforeEach(() => {
  home = useHome();
  file = path.join(home, 'events.jsonl');
});

test('with no events file both print nothing and exit 0', () => {
  for (const args of [['events'], ['events', '--json'], ['events', '-n', '5']]) {
    const { code, out, err } = runCli(args, { home });
    assert.deepEqual([code, out, err], [0, '', ''], args.join(' '));
  }
});

test('events prints the at and the message; both writers are read', () => {
  writeFile(file, PYTHON_LINE + NODE_LINE);
  assert.equal(runCli(['events'], { home }).out,
    '2026-11-12T10:00:00Z  factory: app GH-1 is done (merged).\n2026-11-12T10:01:00Z  factory: app info: café\n');
  assert.equal(runCli(['events', '-n', '1'], { home }).out, '2026-11-12T10:01:00Z  factory: app info: café\n');
  assert.equal(runCli(['events', '-n', '0'], { home }).out, '');
  assert.equal(runCli(['events', '-n', '-3'], { home }).out, '');
  assert.equal(runCli(['events', '-n3'], { home }).out.split('\n').length, 3);
});

test('--json reprints each event with sorted keys and escaped non-ASCII', () => {
  writeFile(file, PYTHON_LINE + NODE_LINE);
  assert.equal(runCli(['events', '--json'], { home }).out, PYTHON_LINE.replace('\r\n', '\n') + NODE_LINE);
  assert.equal(runCli(['events', '-n', '1', '--json'], { home }).out, NODE_LINE);
});

test('a bad line is skipped, and one without an at prints an empty cell', () => {
  writeFile(file, '{broken\n{"event":"info","project":"app","message":"hi"}\n{"at":null,"event":"done","project":"app","ref":"GH-1"}\n');
  assert.equal(runCli(['events'], { home }).out, '  hi\nNone  factory: app GH-1 is done.\n');
});

test('--follow prints events appended by either implementation, and keeps going after a rotation', async () => {
  writeFile(file, PYTHON_LINE);
  const child = spawn(process.execPath, [ENTRY, 'events', '-n', '1', '--follow'], { cwd: ROOT, env: { ...process.env, FACTORY_HOME: home, FACTORY_HOST: 'testhost' } });
  let output = '';
  child.stdout.on('data', (chunk) => (output += chunk));
  const until = async (needle, ms = 2500) => {
    const deadline = Date.now() + ms;
    while (!output.includes(needle)) {
      if (Date.now() > deadline) assert.fail(`did not see ${needle} within ${ms} ms; got ${JSON.stringify(output)}`);
      await new Promise((resolve) => setTimeout(resolve, 20));
    }
  };
  try {
    await until('is done (merged)');
    await new Promise((resolve) => setTimeout(resolve, 200)); // the follower reads the end of the file as it starts
    await events.emit('info', 'app', 'gh-1', { detail: 'from node' });
    await until('app gh-1 info: from node');
    fs.appendFileSync(file, PYTHON_LINE.replaceAll('merged', 'from python'));
    await until('(from python)');
    fs.renameSync(file, file + '.1');
    await new Promise((resolve) => setTimeout(resolve, 1200));
    await events.emit('info', 'app', 'gh-2', { detail: 'after rotation' });
    await until('app gh-2 info: after rotation');
  } finally {
    child.kill();
  }
});

test('a closed stdout ends the command quietly with exit 0', async () => {
  for (let i = 0; i < 100; i++) await events.emit('info', 'app', `gh-${i}`, { detail: 'x'.repeat(1000) });
  for (const args of [['events', '-n', '100'], ['events', '-n', '100', '--follow']]) {
    const child = spawn(process.execPath, [ENTRY, ...args], { cwd: ROOT, env: { ...process.env, FACTORY_HOME: home, FACTORY_HOST: 'testhost' } });
    let stderr = '';
    child.stderr.on('data', (chunk) => (stderr += chunk));
    await new Promise((resolve) => child.stdout.once('data', resolve));
    child.stdout.destroy();
    const code = await new Promise((resolve) => child.on('exit', resolve));
    assert.equal(code, 0, args.join(' '));
    assert.equal(stderr, '');
  }
});
