// `pause`, `resume`, `project add` and `project list` (port of CliTest.test_project_* and the daemon's pause files).
import { test, describe, beforeEach } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { ROOT, runCli, tempDir, useHome, writeFile } from './helpers.js';

let home;
beforeEach(() => {
  home = useHome();
});

const readConfig = () => JSON.parse(fs.readFileSync(path.join(home, 'config.json'), 'utf8'));
const checkout = () => {
  const dir = tempDir();
  fs.mkdirSync(path.join(dir, '.git'));
  return dir;
};

describe('project add keeps the config whole and private', () => {
  test('integers past 2**53 survive a rewrite', () => {
    const big = '9007199254740993';
    writeFile(path.join(home, 'config.json'), `{"meta": {"id": ${big}}, "projects": {"app": {"keep": ${big}}}}`);
    const { code } = runCli(['project', 'add', 'other', '--repo', 'o/other', '--path', checkout()], { home });
    assert.equal(code, 0);
    const text = fs.readFileSync(path.join(home, 'config.json'), 'utf8');
    assert.equal(text.match(/"id": (\d+)/)[1], big);
    assert.equal(text.match(/"keep": (\d+)/)[1], big);
  });

  test('the rewritten file keeps mode 0600', { skip: process.platform === 'win32' && 'no POSIX modes' }, () => {
    writeFile(path.join(home, 'config.json'), '{"token": "x"}');
    fs.chmodSync(path.join(home, 'config.json'), 0o600);
    runCli(['project', 'add', 'other', '--repo', 'o/other', '--path', checkout()], { home });
    assert.equal((fs.statSync(path.join(home, 'config.json')).mode & 0o777).toString(8), '600');
    assert.deepEqual(fs.readdirSync(home).filter((f) => f.startsWith('.config.json')), []);
  });

  test('a config that is not JSON is reported without quoting its text', () => {
    writeFile(path.join(home, 'config.json'), '{"token": SECRETVALUE}');
    const { code, err } = runCli(['project', 'list'], { home });
    assert.equal(code, 1);
    assert.match(err, /invalid JSON/);
    assert.doesNotMatch(err, /SECRETVALUE/);
  });
});

describe('pause and resume', () => {
  test('pause writes since and host, prints the path, and Python reads it as paused', () => {
    const { code, out } = runCli(['pause'], { home });
    const file = path.join(home, 'state', 'paused');
    assert.deepEqual([code, out], [0, `paused: dispatch starts nothing new (${file})\n`]);
    const written = JSON.parse(fs.readFileSync(file, 'utf8'));
    assert.deepEqual(Object.keys(written), ['since', 'host']);
    assert.equal(written.host, 'testhost');
    assert.match(written.since, /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/);
    assert.equal(fs.readFileSync(file, 'utf8'), `{\n  "since": "${written.since}",\n  "host": "testhost"\n}\n`);
    const hasPython = spawnSync('python3', ['-I', '-c', 'pass']).status === 0;
    if (!hasPython) return;
    const py = spawnSync('python3', ['-I', '-c', `import sys, types; sys.modules['fcntl'] = types.ModuleType('fcntl'); sys.path.insert(0, ${JSON.stringify(ROOT)})
from factory import daemon
print(daemon.is_paused())`], { encoding: 'utf8', env: { ...process.env, FACTORY_HOME: home } });
    assert.equal(py.status, 0, py.stderr);
    assert.equal(py.stdout.trim(), 'True');
  });

  test('pause takes its host from FACTORY_HOST or the machine name, never from the config', () => {
    writeFile(path.join(home, 'config.json'), '{"host": "from-config"}');
    runCli(['pause'], { home });
    assert.equal(JSON.parse(fs.readFileSync(path.join(home, 'state', 'paused'), 'utf8')).host, 'testhost');
  });

  test('resume with no state', () => {
    assert.deepEqual(runCli(['resume'], { home }).out, 'nothing to resume: not paused, breaker not tripped\n');
  });

  test('resume lifts the pause', () => {
    runCli(['pause'], { home });
    assert.equal(runCli(['resume'], { home }).out, 'pause lifted\n');
    assert.equal(fs.existsSync(path.join(home, 'state', 'paused')), false);
    assert.equal(runCli(['resume'], { home }).out, 'nothing to resume: not paused, breaker not tripped\n');
  });

  test('resume clears a breaker Python tripped, with its reason, and joins the two messages', () => {
    writeFile(path.join(home, 'state', 'paused'), '');
    writeFile(path.join(home, 'state', 'breaker.json'), '{"reason": "env failures", "since": "x", "failures": 2, "host": "h"}\n');
    assert.equal(runCli(['resume'], { home }).out, 'pause lifted; breaker cleared (env failures)\n');
    assert.deepEqual(fs.readdirSync(path.join(home, 'state')), []);
  });

  test('a breaker file that cannot be read has the reason "breaker tripped"', () => {
    for (const content of ['{x', '[]', '{"reason": ""}']) {
      writeFile(path.join(home, 'state', 'breaker.json'), content);
      assert.equal(runCli(['resume'], { home }).out, 'breaker cleared (breaker tripped)\n', content);
      assert.equal(fs.existsSync(path.join(home, 'state', 'breaker.json')), false);
    }
  });
});

describe('project add and list', () => {
  test('port of test_project_add_and_list', () => {
    const dir = checkout();
    const added = runCli(['project', 'add', 'app', '--repo', 'owner/app', '--path', dir], { home });
    assert.equal(added.code, 0, added.err);
    assert.equal(added.err, '');
    assert.equal(added.out, `project app: owner/app at ${dir} (github) -> ${path.join(home, 'config.json')}\n`);
    assert.deepEqual(readConfig().projects.app, { repo: 'owner/app', path: dir, tracker: 'github' });
    runCli(['project', 'add', 'loc', '--repo', 'owner/loc', '--path', '~/nowhere', '--tracker', 'local'], { home });
    assert.equal(readConfig().projects.loc.path, '~/nowhere');
    const list = runCli(['project', 'list'], { home });
    assert.equal(list.code, 0);
    assert.match(list.out, /^project {2}tracker {2}repo {7}path\n/);
    assert.ok(list.out.includes('owner/app') && list.out.includes('local'));
  });

  test('names that Object.prototype also has are stored as ordinary keys', () => {
    const dir = checkout();
    for (const name of ['__proto__', 'constructor', 'toString']) {
      const added = runCli(['project', 'add', name, '--repo', 'o/app', '--path', dir], { home });
      assert.equal(added.code, 0, added.err);
    }
    const saved = JSON.parse(fs.readFileSync(path.join(home, 'config.json'), 'utf8'));
    for (const name of ['__proto__', 'constructor', 'toString']) assert.equal(Object.hasOwn(saved.projects, name), true, name);
    assert.equal(runCli(['project', 'add', 'constructor', '--repo', 'o/new', '--path', dir], { home }).code, 0);
    assert.match(runCli(['project', 'list'], { home }).out, /__proto__ +github/);
    assert.equal(runCli(['steps', '--project', '__proto__'], { home }).code, 0);
  });

  test('list prints the path in its platform form and the no-projects line', () => {
    assert.equal(runCli(['project', 'list'], { home }).out, 'no projects (add one with: factory project add <name> --repo owner/name --path DIR)\n');
    writeFile(path.join(home, 'config.json'), JSON.stringify({ projects: { b: { repo: 'o/b', path: '~/x//y/' } } }));
    const row = runCli(['project', 'list'], { home }).out.split('\n')[1];
    assert.ok(row.endsWith(path.join(process.env.USERPROFILE ?? process.env.HOME, 'x', 'y')), row);
  });

  test('add keeps the other keys of the file and of the entry', () => {
    writeFile(path.join(home, 'config.json'), '{"host": "h", "projects": {"app": {"repo": "old", "max_tickets": 1}}}\n');
    runCli(['project', 'add', 'app', '--repo', 'o/app', '--path', checkout()], { home });
    const config = readConfig();
    assert.equal(config.host, 'h');
    assert.equal(config.projects.app.max_tickets, 1);
    assert.equal(config.projects.app.repo, 'o/app');
    assert.deepEqual(Object.keys(config.projects.app), ['repo', 'max_tickets', 'path', 'tracker']);
  });

  test('a float in the config keeps its form when the file is rewritten', () => {
    writeFile(path.join(home, 'config.json'), '{"limits": {"day_budget_usd": 100.0}}\n');
    runCli(['project', 'add', 'app', '--repo', 'o/app', '--path', checkout()], { home });
    assert.match(fs.readFileSync(path.join(home, 'config.json'), 'utf8'), /"day_budget_usd": 100\.0\n/);
  });

  test('a path that is not a git checkout adds a warning on stderr and still exits 0', () => {
    const dir = tempDir();
    const { code, err } = runCli(['project', 'add', 'app', '--repo', 'o/app', '--path', dir], { home });
    assert.deepEqual([code, err], [0, `warning: ${dir} is not a git checkout\n`]);
  });

  test('a path is stored with dots removed and as a path that does not exist yet', () => {
    const dir = checkout();
    runCli(['project', 'add', 'a', '--repo', 'o/a', '--path', path.join(dir, 'x', '..', '.')], { home });
    assert.equal(readConfig().projects.a.path, dir);
    runCli(['project', 'add', 'b', '--repo', 'o/b', '--path', path.join(dir, 'missing', 'deeper')], { home });
    assert.equal(readConfig().projects.b.path, path.join(dir, 'missing', 'deeper'));
  });

  test('a missing --repo or --path, or another tracker, exits 2 and writes nothing', () => {
    for (const args of [['app', '--repo', 'o/app'], ['app', '--path', '/x'], ['--repo', 'o/app', '--path', '/x'],
      ['app', '--repo', 'o/app', '--path', '/x', '--tracker', 'gitlab']]) {
      const { code, out, err } = runCli(['project', 'add', ...args], { home });
      assert.deepEqual([code, out], [2, ''], args.join(' '));
      assert.match(err, /^usage: factory project add .*\nfactory: error: /s);
      assert.equal(fs.existsSync(path.join(home, 'config.json')), false);
    }
  });

  test('project with no subcommand prints usage naming add and list on stdout and exits 2', () => {
    const { code, out } = runCli(['project'], { home });
    assert.equal(code, 2);
    assert.match(out, /\badd\b/);
    assert.match(out, /\blist\b/);
  });

  test('project init is a later child; an unknown subcommand is a usage error', () => {
    const init = runCli(['project', 'init'], { home });
    assert.equal(init.code, 2);
    assert.match(init.err, /not in the Node factory yet.*bin\/factory/);
    assert.equal(runCli(['project', 'bogus'], { home }).code, 2);
  });

  test('a project entry that is not an object is one factory: line and exit 1', () => {
    writeFile(path.join(home, 'config.json'), '{"projects":{"x":5}}');
    const { code, out, err } = runCli(['project', 'list'], { home });
    assert.deepEqual([code, out], [1, '']);
    assert.match(err, /^factory: .*\n$/);
  });
});
