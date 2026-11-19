// Port of factory/config.py: load and merge the configuration; resolve a step to agent, model and effort.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { dumps, isDict, loads, pyRepr, pyStr, truthy } from './pyjson.js';
import { getLogger } from './log.js';

const log = getLogger('factory.config');

export const REPO_ROOT = fs.realpathSync.native(fileURLToPath(new URL('../', import.meta.url)));
export const DEFAULTS_PATH = pyPath(path.join(REPO_ROOT, 'config', 'defaults.json'));

export const STEPS = ['triage', 'define', 'plan', 'build', 'verify', 'review', 'ship', 'retro', 'answer'];
export const RISKS = ['low', 'medium', 'high'];
export const DEFAULT_RISK = 'medium';
export const JUDGE_STEPS = ['verify', 'review'];
export const PROJECT_MERGE_KEYS = ['steps', 'risk_overrides', 'limits', 'approvers', 'autonomy'];

export class ConfigError extends Error {}

export class FamilySplitError extends ConfigError {
  constructor(problems) {
    super('author and judge share a family:\n  ' + problems.join('\n  '));
    this.problems = problems;
  }
}

// ---------------------------------------------------------------- paths

// pathlib's form of a path: `~` expanded, the platform's separators, no `.` parts, no doubled or trailing slashes.
export function pyPath(p) {
  if (typeof p !== 'string') throw new TypeError(`expected a path string, not ${pyRepr(p)}`);
  if (p === '~' || p.startsWith('~/') || p.startsWith('~\\')) p = os.homedir() + p.slice(1);
  const sep = path.sep;
  const { root } = path.parse(p);
  const parts = p.slice(root.length).split(sep === '\\' ? /[\\/]+/ : /\/+/).filter((s) => s && s !== '.');
  const joined = root.split(/[\\/]/).join(sep) + parts.join(sep);
  return joined || '.';
}

// Path(p).resolve(): absolute, symlinks (and Windows short names) resolved as far as the path exists, the rest kept.
export function pyResolve(p) {
  let current = path.resolve(p);
  const rest = [];
  for (;;) {
    try {
      return path.join(fs.realpathSync.native(current), ...rest.reverse());
    } catch {
      const parent = path.dirname(current);
      if (parent === current) return path.resolve(p);
      rest.push(path.basename(current));
      current = parent;
    }
  }
}

export function factoryHome() {
  return pyPath(process.env.FACTORY_HOME || '~/.factory');
}
export const userConfigPath = () => path.join(factoryHome(), 'config.json');
export const stateDir = () => path.join(factoryHome(), 'state');
export const ledgerDir = () => path.join(factoryHome(), 'ledger');
export const eventsPath = () => path.join(factoryHome(), 'events.jsonl');

// ---------------------------------------------------------------- loading

function clone(v) {
  if (Array.isArray(v)) return v.map(clone);
  if (isDict(v)) return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, clone(x)]));
  return v;
}

export function deepMerge(base, override) {
  if (isDict(base) && isDict(override)) {
    const merged = clone(base);
    for (const [key, value] of Object.entries(override)) {
      const next = Object.hasOwn(merged, key) ? deepMerge(merged[key], value) : clone(value);
      // defineProperty, not assignment: a key like __proto__ must stay an ordinary key.
      Object.defineProperty(merged, key, { value: next, enumerable: true, writable: true, configurable: true });
    }
    return merged;
  }
  return clone(override);
}

export function readJsonFile(file) {
  let data;
  try {
    data = loads(fs.readFileSync(file, 'utf8'));
  } catch (err) {
    // V8's message quotes the input, which may hold a token; say only that it is invalid.
    if (err instanceof SyntaxError) throw new ConfigError(`${file}: invalid JSON: syntax error (text withheld)`);
    throw err;
  }
  if (!isDict(data)) throw new ConfigError(`${file}: expected a JSON object`);
  return data;
}

export const loadDefaults = () => readJsonFile(DEFAULTS_PATH);

export function loadUserConfig() {
  const file = userConfigPath();
  return fs.existsSync(file) ? readJsonFile(file) : {};
}

// Write JSON atomically (a temp file in the same directory, then a rename) in Python's `json.dump(indent=2)` form.
export function writeJson(file, data) {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  const tmp = path.join(path.dirname(file), `.${path.basename(file)}.${process.pid}.${Math.random().toString(36).slice(2, 10)}`);
  // Created 0600 before any byte is written: the file may hold tokens.
  const fd = fs.openSync(tmp, 'wx', 0o600);
  try {
    try {
      fs.writeFileSync(fd, dumps(data, { indent: 2 }) + '\n');
    } finally {
      fs.closeSync(fd);
    }
    fs.renameSync(tmp, file);
  } catch (err) {
    fs.rmSync(tmp, { force: true });
    throw err;
  }
}

// Write `$FACTORY_HOME/config.json` atomically and return its path.
export function saveUserConfig(data) {
  const file = userConfigPath();
  writeJson(file, data);
  return file;
}

export function loadConfig(overrides) {
  let config = deepMerge(loadDefaults(), loadUserConfig());
  if (overrides) config = deepMerge(config, overrides);
  return config;
}

const orEmpty = (v) => (truthy(v) ? v : {});
const get = (obj, key, dflt) => (Object.hasOwn(obj, key) ? obj[key] : dflt);

export function projectEntry(config, name) {
  const projects = orEmpty(config.projects);
  if (!Object.hasOwn(projects, name)) {
    throw new ConfigError(`unknown project ${pyRepr(name)} (known: ${Object.keys(projects).sort().join(', ') || 'none'})`);
  }
  const entry = clone(projects[name]);
  if (!isDict(entry)) throw new ConfigError(`project ${pyRepr(name)} must be a JSON object, not ${pyRepr(entry)}`);
  if (truthy(entry.path)) entry.path = pyPath(entry.path);
  return entry;
}

export function effectiveConfig(config, project, overrides) {
  let merged = clone(config);
  if (project) {
    const entry = projectEntry(config, project);
    for (const key of PROJECT_MERGE_KEYS) {
      if (Object.hasOwn(entry, key)) merged[key] = deepMerge(get(merged, key, {}), entry[key]);
    }
  }
  if (overrides) merged = deepMerge(merged, overrides);
  return merged;
}

export function hostName(config) {
  if (process.env.FACTORY_HOST) return process.env.FACTORY_HOST;
  if (config && truthy(config.host)) return pyStr(config.host);
  return os.hostname().split('.')[0];
}

// ---------------------------------------------------------------- resolving a step

export function normalizeRisk(risk) {
  return RISKS.includes(risk) ? risk : DEFAULT_RISK;
}

function ladderUp(value, ladder) {
  const index = ladder.indexOf(value);
  return index >= 0 && index + 1 < ladder.length ? ladder[index + 1] : value;
}

export function resolveStep(config, project, step, risk, attempt = 1) {
  const eff = effectiveConfig(config, project);
  const steps = orEmpty(eff.steps);
  if (!Object.hasOwn(steps, step)) throw new ConfigError(`no configuration for step ${pyRepr(step)}`);
  const spec = { ...steps[step] };
  const byRisk = orEmpty(eff.risk_overrides);
  const forRisk = Object.hasOwn(byRisk, normalizeRisk(risk)) ? byRisk[normalizeRisk(risk)] : undefined;
  const override = truthy(forRisk) ? get(forRisk, step, undefined) : undefined;
  if (truthy(override)) Object.assign(spec, override);

  const agent = spec.agent;
  const agents = orEmpty(eff.agents);
  if (typeof agent !== 'string' || !Object.hasOwn(agents, agent)) {
    throw new ConfigError(`step ${pyRepr(step)} names unknown agent ${pyRepr(agent)}`);
  }
  let model = pyStr(get(spec, 'model', ''));
  let effort = pyStr(get(spec, 'effort', ''));

  const escalation = orEmpty(eff.escalation);
  if (attempt >= 2) effort = ladderUp(effort, [...(truthy(escalation.effort_ladder) ? escalation.effort_ladder : [])]);
  if (attempt >= 3) {
    const ladders = orEmpty(escalation.model_ladder);
    model = ladderUp(model, [...(truthy(ladders[agent]) && Object.hasOwn(ladders, agent) ? ladders[agent] : [])]);
  }
  const family = pyStr(truthy(agents[agent].family) ? agents[agent].family : agent);
  return { agent, model, effort, family };
}

// ---------------------------------------------------------------- family split

export function familyProblems(config) {
  const problems = [];
  const scopes = [null, ...Object.keys(orEmpty(config.projects)).sort()];
  for (const project of scopes) {
    const eff = effectiveConfig(config, project);
    const risks = [...new Set([...RISKS, ...Object.keys(orEmpty(eff.risk_overrides))])].sort();
    const scope = project ? `project ${project}` : 'global';
    for (const risk of risks) {
      const build = resolveStep(config, project, 'build', risk, 1);
      for (const judge of JUDGE_STEPS) {
        const choice = resolveStep(config, project, judge, risk, 1);
        if (choice.family === build.family) {
          problems.push(`${scope}, risk ${risk}: ${judge} (${choice.agent}) and build (${build.agent}) are both family ${build.family}`);
        }
      }
    }
  }
  return problems;
}

export function checkFamilySplit(config) {
  const problems = familyProblems(config);
  if (problems.length && get(config, 'family_split', 'error') === 'error') throw new FamilySplitError(problems);
  for (const problem of problems) log.warning(`family split: ${problem}`);
  return problems;
}
