// Port of tests/test_config.py: merge, load and resolve scenarios.
import { test, describe, beforeEach } from 'node:test';
import assert from 'node:assert/strict';
import path from 'node:path';
import * as cfg from '../../src/config.js';
import { floatRepr, pyRepr, pyStr } from '../../src/pyjson.js';
import { tempDir, useHome, writeFile } from './helpers.js';

describe('paths', () => {
  test('paths follow FACTORY_HOME', () => {
    const home = useHome();
    assert.equal(cfg.factoryHome(), home);
    assert.equal(cfg.ledgerDir(), path.join(home, 'ledger'));
    assert.equal(cfg.stateDir(), path.join(home, 'state'));
    assert.equal(cfg.eventsPath(), path.join(home, 'events.jsonl'));
  });

  test('pyPath drops dots, doubled and trailing separators and uses the platform separator', () => {
    const base = tempDir();
    assert.equal(cfg.pyPath(`${base}//a/./b/`), path.join(base, 'a', 'b'));
    assert.equal(cfg.pyPath('~'), cfg.pyPath(process.env.USERPROFILE ?? process.env.HOME));
  });
});

describe('merge', () => {
  test('deepMerge: objects merge, lists replace, the base is untouched', () => {
    const base = { a: { x: 1, y: [1, 2] }, b: 1 };
    const merged = cfg.deepMerge(base, { a: { y: [3], z: 2 }, c: null });
    assert.deepEqual(merged, { a: { x: 1, y: [3], z: 2 }, b: 1, c: null });
    assert.deepEqual(base.a.y, [1, 2]);
  });

  test('user config, overrides and project entries', () => {
    const home = useHome();
    writeFile(
      path.join(home, 'config.json'),
      JSON.stringify({
        limits: { ticket_budget_usd: 5 },
        protected_paths: ['only/this'],
        projects: { app: { repo: 'o/app', path: '~/code/app', steps: { build: { effort: 'high' } }, limits: { day_budget_usd: 7 } } },
      }),
    );
    const config = cfg.loadConfig({ poll_seconds: 5 });
    assert.equal(config.limits.ticket_budget_usd, 5);
    assert.equal(config.limits.day_budget_usd, 100);
    assert.deepEqual(config.protected_paths, ['only/this']);
    assert.equal(config.poll_seconds, 5);
    const eff = cfg.effectiveConfig(config, 'app', { limits: { day_budget_usd: 9 } });
    assert.equal(eff.steps.build.effort, 'high');
    assert.equal(eff.steps.build.model, 'claude-opus-5-5');
    assert.equal(eff.limits.day_budget_usd, 9);
    assert.equal(cfg.effectiveConfig(config, 'app').limits.day_budget_usd, 7);
    assert.ok(!cfg.projectEntry(config, 'app').path.startsWith('~'));
  });

  test('an unknown project names the known ones, sorted', () => {
    useHome();
    assert.throws(() => cfg.projectEntry(cfg.loadConfig(), 'nope'), { message: "unknown project 'nope' (known: none)" });
    const config = { projects: { b: {}, a: {} } };
    assert.throws(() => cfg.projectEntry(config, 'x'), { message: "unknown project 'x' (known: a, b)" });
  });

  test('a user config that is not JSON, or not an object, is a ConfigError', () => {
    const home = useHome();
    const file = writeFile(path.join(home, 'config.json'), '{not json');
    assert.throws(() => cfg.loadConfig(), (e) => e instanceof cfg.ConfigError && e.message.startsWith(`${file}: invalid JSON: `));
    writeFile(file, '[]');
    assert.throws(() => cfg.loadConfig(), { message: `${file}: expected a JSON object` });
  });

  test('a project entry that is not an object is a ConfigError, not a crash', () => {
    assert.throws(() => cfg.projectEntry({ projects: { x: 5 } }, 'x'), cfg.ConfigError);
  });
});

describe('resolveStep', () => {
  let config;
  beforeEach(() => {
    useHome();
    config = cfg.loadConfig();
  });

  test('medium uses steps', () => {
    assert.deepEqual(cfg.resolveStep(config, null, 'build', 'medium', 1), {
      agent: 'claude',
      model: 'claude-opus-5-5',
      effort: 'medium',
      family: 'anthropic',
    });
  });

  test('an unknown or missing risk is medium', () => {
    for (const risk of [null, undefined, '', 'extreme']) {
      assert.deepEqual(cfg.resolveStep(config, null, 'build', risk, 1), cfg.resolveStep(config, null, 'build', 'medium', 1));
    }
  });

  test('risk overrides', () => {
    assert.equal(cfg.resolveStep(config, null, 'build', 'low', 1).model, 'claude-sonnet-5-5');
    assert.equal(cfg.resolveStep(config, null, 'define', 'low', 1).model, 'claude-opus-5-5');
    assert.equal(cfg.resolveStep(config, null, 'review', 'high', 1).effort, 'xhigh');
    assert.equal(cfg.resolveStep(config, null, 'verify', 'high', 1).effort, 'high');
  });

  test("a project's steps and risk overrides", () => {
    const merged = cfg.deepMerge(config, {
      projects: { p: { path: '/tmp/p', steps: { build: { model: 'claude-fable-5-2' } }, risk_overrides: { low: { build: { effort: 'low' } } } } },
    });
    const medium = cfg.resolveStep(merged, 'p', 'build', 'medium', 1);
    assert.deepEqual([medium.model, medium.effort], ['claude-fable-5-2', 'medium']);
    const low = cfg.resolveStep(merged, 'p', 'build', 'low', 1);
    assert.deepEqual([low.model, low.effort], ['claude-sonnet-5-5', 'low']);
  });

  test('escalation by attempt', () => {
    const at = (n) => cfg.resolveStep(config, null, 'build', 'medium', n);
    assert.deepEqual([at(2).model, at(2).effort], ['claude-opus-5-5', 'high']);
    assert.deepEqual([at(3).model, at(3).effort], ['claude-fable-5-2', 'high']);
    assert.deepEqual([at(5).model, at(5).effort], ['claude-fable-5-2', 'high']);
  });

  test('ladder tops and off-ladder values stay put', () => {
    const review = cfg.resolveStep(config, null, 'review', 'high', 3);
    assert.deepEqual([review.model, review.effort], ['gpt-6.1-sol', 'xhigh']);
    assert.equal(cfg.resolveStep(config, null, 'define', 'medium', 3).model, 'claude-fable-5-2');
    const odd = cfg.resolveStep(cfg.deepMerge(config, { steps: { build: { model: 'custom', effort: 'weird' } } }), null, 'build', 'medium', 3);
    assert.deepEqual([odd.model, odd.effort], ['custom', 'weird']);
  });

  test('an unknown agent or step', () => {
    const ghost = cfg.deepMerge(config, { steps: { build: { agent: 'ghost' } } });
    assert.throws(() => cfg.resolveStep(ghost, null, 'build', 'medium', 1), { message: "step 'build' names unknown agent 'ghost'" });
    assert.throws(() => cfg.resolveStep(config, null, 'deploy', 'medium', 1), { message: "no configuration for step 'deploy'" });
  });

  test('a step whose model is null shows None', () => {
    const odd = cfg.deepMerge(config, { steps: { build: { model: null } } });
    assert.equal(cfg.resolveStep(odd, null, 'build', 'medium', 1).model, 'None');
  });
});

describe('Python formatting', () => {
  test('repr and str of JSON values', () => {
    assert.equal(pyStr(null), 'None');
    assert.equal(pyRepr("it's"), '"it\'s"');
    assert.equal(pyRepr({ a: [1, true, null, 'x'] }), "{'a': [1, True, None, 'x']}");
    assert.equal(pyRepr('é'), "'é'");
  });

  test('float repr follows Python', () => {
    const cases = [
      [120, '120.0'], [0.12, '0.12'], [0.0001, '0.0001'], [0.00001, '1e-05'], [1.5e-7, '1.5e-07'],
      [1e16, '1e+16'], [1e15, '1000000000000000.0'], [123456789.125, '123456789.125'], [-2.5, '-2.5'],
    ];
    for (const [value, text] of cases) assert.equal(floatRepr(value), text);
  });
});

describe('family split', () => {
  const broken = (extra = {}) => cfg.deepMerge(cfg.loadConfig(), extra);
  beforeEach(() => {
    useHome();
  });

  test('the shipped defaults have no problem', () => {
    assert.deepEqual(cfg.checkFamilySplit(cfg.loadConfig()), []);
  });

  test('a review violation is an error with three problems, worded as Python words them', () => {
    const config = broken({ steps: { review: { agent: 'claude' } } });
    assert.throws(() => cfg.checkFamilySplit(config), (e) => {
      assert.ok(e instanceof cfg.FamilySplitError && e instanceof cfg.ConfigError);
      assert.equal(e.problems.length, 3);
      assert.equal(
        e.message,
        'author and judge share a family:\n' +
          '  global, risk high: review (claude) and build (claude) are both family anthropic\n' +
          '  global, risk low: review (claude) and build (claude) are both family anthropic\n' +
          '  global, risk medium: review (claude) and build (claude) are both family anthropic',
      );
      return true;
    });
  });

  test("one risk level of a project gives one problem", () => {
    const config = broken({ projects: { p: { path: '/tmp/p', risk_overrides: { high: { verify: { agent: 'claude' } } } } } });
    assert.throws(() => cfg.checkFamilySplit(config), (e) => {
      assert.deepEqual(e.problems, ['project p, risk high: verify (claude) and build (claude) are both family anthropic']);
      return true;
    });
  });

  test('an extra risk key is checked under its own name; projects come after global, by name', () => {
    const config = broken({
      steps: { verify: { agent: 'claude' } },
      projects: { b: { path: '/b' }, a: { path: '/a', risk_overrides: { urgent: {} } } },
    });
    const scopes = cfg.familyProblems(config).map((p) => p.split(':')[0]);
    assert.deepEqual(scopes, [
      'global, risk high', 'global, risk low', 'global, risk medium',
      'project a, risk high', 'project a, risk low', 'project a, risk medium', 'project a, risk urgent',
      'project b, risk high', 'project b, risk low', 'project b, risk medium',
    ]);
  });

  test('warn mode returns the problems and logs each as a warning', () => {
    const config = broken({ family_split: 'warn', steps: { verify: { agent: 'claude' } } });
    const lines = [];
    const write = process.stderr.write;
    process.stderr.write = (text) => lines.push(String(text));
    let problems;
    try {
      problems = cfg.checkFamilySplit(config);
    } finally {
      process.stderr.write = write;
    }
    assert.equal(problems.length, 3);
    assert.equal(lines.length, 3);
    assert.match(lines[0], /^WARNING factory\.config: family split: global, risk high: verify \(claude\) and build \(claude\) are both family anthropic\r?\n$/);
  });
});
