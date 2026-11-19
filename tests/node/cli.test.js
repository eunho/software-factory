// Port of tests/test_cli.py: the CLI as a child process, with a temp FACTORY_HOME.
import { test, describe, beforeEach } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { ENTRY, runCli, tempDir, useHome, writeFile } from './helpers.js';

let home;
beforeEach(() => {
  home = useHome();
});

describe('steps and the command shell', () => {
  test('steps prints the table', () => {
    const { code, out } = runCli(['steps', '--risk', 'low'], { home });
    assert.equal(code, 0);
    const lines = out.trimEnd().split('\n');
    assert.equal(lines[0], 'risk low, attempt 1');
    assert.match(lines[1], /^step\s+agent\s+model\s+effort\s+family$/);
    const rows = Object.fromEntries(lines.slice(2).map((l) => [l.split(/\s+/)[0], l.split(/\s+/).slice(1)]));
    assert.deepEqual(Object.keys(rows), ['triage', 'define', 'plan', 'build', 'verify', 'review', 'ship', 'retro', 'answer']);
    assert.deepEqual(rows.build, ['claude', 'claude-sonnet-5-5', 'medium', 'anthropic']);
    assert.deepEqual(rows.review, ['codex', 'gpt-6.1-sol', 'high', 'openai']);
    const attempt3 = runCli(['steps', '--attempt', '3'], { home }).out.split('\n');
    assert.ok(attempt3.find((l) => l.startsWith('build')).includes('claude-fable-5-2'));
  });

  test('an unknown risk prints as medium; the project shows in the header', () => {
    writeFile(path.join(home, 'config.json'), JSON.stringify({ projects: { p: { repo: 'o/p', path: '/x' } } }));
    assert.equal(runCli(['steps', '--risk', 'extreme', '--attempt', '5', '--project', 'p'], { home }).out.split('\n')[0],
      'risk medium, attempt 5, project p');
  });

  test('--version', () => {
    const { code, out } = runCli(['--version'], { home, cwd: tempDir() });
    assert.deepEqual([code, out], [0, 'factory 0.1.0\n']);
  });

  test('every console line ends with CRLF on win32 and LF elsewhere', () => {
    const { rawOut } = runCli(['--version'], { home });
    assert.equal(rawOut, process.platform === 'win32' ? 'factory 0.1.0\r\n' : 'factory 0.1.0\n');
  });

  test('no command prints usage and exits 2', () => {
    const { code, out } = runCli([], { home });
    assert.equal(code, 2);
    assert.match(out, /^usage: factory /);
  });

  test('a bad argument exits 2 with a usage error on stderr', () => {
    for (const args of [['steps', '--attempt', 'x'], ['steps', '--nope'], ['frobnicate']]) {
      const { code, out, err } = runCli(args, { home });
      assert.equal(code, 2, args.join(' '));
      assert.equal(out, '');
      assert.match(err, /^usage: factory .*\nfactory: error: /s);
    }
    assert.match(runCli(['steps', '--attempt', 'x'], { home }).err, /invalid int value: 'x'/);
  });

  test('argparse reads int the way Python does', () => {
    for (const [given, shown] of [[' 3', '3'], ['+3', '3'], ['03', '3'], ['-2', '-2']]) {
      const { code, out } = runCli(['steps', `--attempt=${given}`], { home });
      assert.equal(code, 0, given);
      assert.equal(out.split('\n')[0], `risk medium, attempt ${shown}`);
    }
    assert.equal(runCli(['steps', '--attempt', '-2'], { home }).out.split('\n')[0], 'risk medium, attempt -2');
  });

  test('a command of a later child exits 2 and points to bin/factory', () => {
    for (const name of ['run', 'doctor', 'serve', 'status', 'add', 'approve', 'logs', 'takeover', 'service']) {
      const { code, out, err } = runCli([name, 'app', '1'], { home });
      assert.equal(code, 2, name);
      assert.equal(out, '');
      assert.match(err, /not in the Node factory yet.*bin\/factory/);
    }
  });

  test('-v and -vv are accepted', () => {
    assert.equal(runCli(['-vv', 'steps'], { home }).code, 0);
    assert.equal(runCli(['-v', 'steps'], { home }).code, 0);
  });

  test('a config error prints one factory: line and exits 1', () => {
    const file = writeFile(path.join(home, 'config.json'), '{broken');
    const { code, out, err } = runCli(['steps'], { home });
    assert.deepEqual([code, out], [1, '']);
    assert.ok(err.startsWith(`factory: ${file}: invalid JSON: `));
    assert.equal(err.trimEnd().split('\n').length, 1);
    assert.equal(runCli(['steps', '--project', 'nope'], { home: tempDir() }).err, "factory: unknown project 'nope' (known: none)\n");
  });

  test('a config shape that crashes Python is one line here, with no stack frames', () => {
    for (const config of [{ projects: { x: 5 } }, { steps: 5 }, { agents: [] }]) {
      writeFile(path.join(home, 'config.json'), JSON.stringify(config));
      const { code, err } = runCli(['steps', '--project', 'x'], { home });
      assert.equal(code, 1);
      assert.match(err, /^factory: .*\n$/);
      assert.ok(!/\n\s+at /.test(err));
    }
  });

  test('an unexpected error shows its stack only at -vv', () => {
    writeFile(path.join(home, 'config.json'), JSON.stringify({ escalation: { effort_ladder: 5 } }));
    assert.ok(!/\n\s+at /.test(runCli(['steps', '--attempt', '2'], { home }).err));
    assert.match(runCli(['-vv', 'steps', '--attempt', '2'], { home }).err, /\n\s+at /);
  });

  test('a step that names an unknown agent', () => {
    writeFile(path.join(home, 'config.json'), JSON.stringify({ steps: { build: { agent: 'ghost' } } }));
    assert.equal(runCli(['steps'], { home }).err, "factory: step 'build' names unknown agent 'ghost'\n");
  });

  test('a broken family split does not stop steps', () => {
    writeFile(path.join(home, 'config.json'), JSON.stringify({ steps: { review: { agent: 'claude' } } }));
    const { code, out } = runCli(['steps'], { home });
    assert.equal(code, 0);
    assert.match(out, /review\s+claude\s+gpt-6\.1-sol\s+high\s+anthropic/);
  });

  test('it runs from any working directory', () => {
    assert.equal(runCli(['--version'], { home, cwd: path.parse(process.cwd()).root }).out, 'factory 0.1.0\n');
  });

  test('it runs through a symlink', { skip: process.platform === 'win32' }, () => {
    const link = path.join(tempDir(), 'factory');
    fs.symlinkSync(ENTRY, link);
    const result = spawnSync(process.execPath, [link, '--version'], { cwd: tempDir(), encoding: 'utf8' });
    assert.equal(result.stdout, 'factory 0.1.0\n');
  });
});
