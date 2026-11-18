// Port of factory/cli.py for the commands the Node factory has so far.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import * as cfg from './config.js';
import * as events from './events.js';
import * as ledger from './ledger.js';
import { setVerbosity } from './log.js';
import * as state from './state.js';
import { writeErr, writeOut } from './out.js';
import { dumps, format2f, isDict, pyRepr, pyStr, truthy } from './pyjson.js';

const VERSION = JSON.parse(fs.readFileSync(fileURLToPath(new URL('../package.json', import.meta.url)), 'utf8')).version;

// Commands of later children of the Node rebuild: recognised, but not here yet.
const LATER = ['doctor', 'run', 'serve', 'status', 'add', 'approve', 'logs', '_exec', 'service', 'takeover'];

class UsageError extends Error {
  constructor(message, usage) {
    super(message);
    this.usage = usage;
  }
}

// ---------------------------------------------------------------- argparse in miniature

const NEGATIVE_NUMBER = /^-(\d+|\d*\.\d+)$/;
const looksLikeOption = (arg) => arg.startsWith('-') && arg !== '-' && !NEGATIVE_NUMBER.test(arg);

function toInt(text) {
  if (!/^\s*[+-]?\d+(_\d+)*\s*$/.test(text)) return null;
  return Number(text.replace(/_/g, '').trim());
}

// spec: { options: [{flags, dest, kind: 'flag'|'str'|'int'|'choice', choices, default, required}], positionals: [dest] }
export function parseArgs(spec, argv, usage) {
  const options = spec.options ?? [];
  const result = {};
  for (const opt of options) result[opt.dest] = opt.default;
  const positionals = [];
  const label = (opt) => opt.flags.join('/');
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--') {
      positionals.push(...argv.slice(i + 1));
      break;
    }
    if (!looksLikeOption(arg)) {
      positionals.push(arg);
      continue;
    }
    let flag = arg;
    let inline;
    if (arg.startsWith('--') && arg.includes('=')) {
      flag = arg.slice(0, arg.indexOf('='));
      inline = arg.slice(arg.indexOf('=') + 1);
    }
    let opt = options.find((o) => o.flags.includes(flag));
    if (!opt && /^-[^-]./.test(arg)) {
      opt = options.find((o) => o.kind !== 'flag' && o.flags.includes(arg.slice(0, 2)));
      if (opt) inline = arg.slice(2);
    }
    if (!opt) throw new UsageError(`unrecognized arguments: ${arg}`, usage);
    if (opt.kind === 'flag') {
      result[opt.dest] = true;
      continue;
    }
    let value = inline;
    if (value === undefined) {
      if (i + 1 >= argv.length || looksLikeOption(argv[i + 1])) {
        throw new UsageError(`argument ${label(opt)}: expected one argument`, usage);
      }
      value = argv[++i];
    }
    if (opt.kind === 'int') {
      const n = toInt(value);
      if (n === null) throw new UsageError(`argument ${label(opt)}: invalid int value: ${pyRepr(value)}`, usage);
      value = n;
    } else if (opt.kind === 'choice' && !opt.choices.includes(value)) {
      const choices = opt.choices.map((c) => `'${c}'`).join(', ');
      throw new UsageError(`argument ${label(opt)}: invalid choice: '${value}' (choose from ${choices})`, usage);
    }
    result[opt.dest] = value;
  }
  const wanted = spec.positionals ?? [];
  if (positionals.length > wanted.length) {
    throw new UsageError(`unrecognized arguments: ${positionals.slice(wanted.length).join(' ')}`, usage);
  }
  wanted.forEach((dest, i) => {
    result[dest] = positionals[i];
  });
  const missing = [
    ...wanted.slice(positionals.length),
    ...options.filter((o) => o.required && result[o.dest] === undefined).map((o) => o.flags[o.flags.length - 1]),
  ];
  if (missing.length) throw new UsageError(`the following arguments are required: ${missing.join(', ')}`, usage);
  return result;
}

// ---------------------------------------------------------------- helpers

const width = (s) => [...s].length;

export function table(headers, rows) {
  const cells = [headers.map(String), ...rows.map((row) => row.map((v) => (v === null || v === undefined ? '' : pyStr(v))))];
  const widths = headers.map((_, i) => Math.max(...cells.map((row) => width(row[i]))));
  return cells
    .map((row) => row.map((v, i) => v + ' '.repeat(widths[i] - width(v))).join('  ').replace(/\s+$/, ''))
    .join('\n');
}

// ---------------------------------------------------------------- commands

const COMMANDS = {};

COMMANDS.steps = {
  help: 'show the agent, model and effort each step resolves to',
  usage: 'usage: factory steps [-h] [--project PROJECT] [--risk RISK] [--attempt ATTEMPT]',
  spec: {
    options: [
      { flags: ['--project'], dest: 'project', kind: 'str', default: null },
      { flags: ['--risk'], dest: 'risk', kind: 'str', default: 'medium' },
      { flags: ['--attempt'], dest: 'attempt', kind: 'int', default: 1 },
    ],
  },
  run(args) {
    const config = cfg.loadConfig();
    if (args.project) cfg.projectEntry(config, args.project);
    const rows = cfg.STEPS.map((step) => {
      const choice = cfg.resolveStep(config, args.project, step, args.risk, args.attempt);
      return [step, choice.agent, choice.model, choice.effort, choice.family];
    });
    writeOut(`risk ${cfg.normalizeRisk(args.risk)}, attempt ${args.attempt}` + (args.project ? `, project ${args.project}` : ''));
    writeOut(table(['step', 'agent', 'model', 'effort', 'family'], rows));
    return 0;
  },
};

COMMANDS.ledger = {
  help: 'show recorded runs and costs',
  usage: 'usage: factory ledger [-h] [--project PROJECT] [--ticket TICKET] [--json]',
  spec: {
    options: [
      { flags: ['--project'], dest: 'project', kind: 'str', default: null },
      { flags: ['--ticket'], dest: 'ticket', kind: 'str', default: null },
      { flags: ['--json'], dest: 'json', kind: 'flag', default: false },
    ],
  },
  run(args) {
    const records = ledger.filterRecords(ledger.readRecords(args.project), { ticket: args.ticket });
    if (args.json) {
      for (const record of records) writeOut(dumps(record));
      return 0;
    }
    if (!records.length) {
      writeOut('no ledger records');
      return 0;
    }
    const rows = records.map((r) => [
      r.at, r.project, r.ticket, r.kind, r.step, r.attempt, r.agent, r.model, r.effort, r.result,
      format2f(truthy(r.cost_usd) ? r.cost_usd : 0), r.duration_s,
    ]);
    writeOut(table(['at', 'project', 'ticket', 'kind', 'step', 'try', 'agent', 'model', 'effort', 'result', 'usd', 'secs'], rows));
    writeOut();
    const byKey = ([a], [b]) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : a[1] < b[1] ? -1 : a[1] > b[1] ? 1 : 0);
    const perTicket = ledger.costByTicket(records).sort(byKey);
    writeOut(table(['project', 'ticket', 'usd'], perTicket.map(([[p, t], c]) => [p, t, format2f(c)])));
    writeOut();
    const perDay = ledger.costByProjectDay(records).sort(byKey);
    writeOut(table(['project', 'day', 'usd'], perDay.map(([[p, d], c]) => [p, d, format2f(c)])));
    return 0;
  },
};

COMMANDS.events = {
  help: 'what happened, one line per event (--follow to keep watching)',
  usage: 'usage: factory events [-h] [-n N] [--follow] [--json]',
  spec: {
    options: [
      { flags: ['-n'], dest: 'n', kind: 'int', default: 20 },
      { flags: ['--follow', '-f'], dest: 'follow', kind: 'flag', default: false },
      { flags: ['--json'], dest: 'json', kind: 'flag', default: false },
    ],
  },
  async run(args) {
    const show = (record) => {
      if (args.json) writeOut(dumps(record, { sortKeys: true }));
      else writeOut(`${pyStr(Object.hasOwn(record, 'at') ? record.at : '')}  ${truthy(record.message) ? pyStr(record.message) : events.message(record)}`);
    };
    for (const record of args.n > 0 ? events.read(args.n) : []) show(record);
    if (args.follow) {
      process.once('SIGINT', () => process.exit(130));
      for await (const record of events.follow()) show(record);
    }
    return 0;
  },
};

COMMANDS.pause = {
  help: 'start nothing new (running steps finish)',
  usage: 'usage: factory pause [-h]',
  spec: {},
  run() {
    state.pause();
    writeOut(`paused: dispatch starts nothing new (${state.pausePath()})`);
    return 0;
  },
};

COMMANDS.resume = {
  help: 'lift the pause and clear the breaker',
  usage: 'usage: factory resume [-h]',
  spec: {},
  run() {
    const cleared = state.resume();
    const done = [];
    if (cleared.paused) done.push('pause lifted');
    if (cleared.breaker) done.push(`breaker cleared (${cleared.breaker.reason})`);
    writeOut(done.length ? done.join('; ') : 'nothing to resume: not paused, breaker not tripped');
    return 0;
  },
};

const PROJECT_COMMANDS = {
  add: {
    help: 'add or update a project',
    usage: 'usage: factory project add [-h] --repo REPO --path PATH [--tracker {github,local}] name',
    spec: {
      positionals: ['name'],
      options: [
        { flags: ['--repo'], dest: 'repo', kind: 'str', required: true },
        { flags: ['--path'], dest: 'path', kind: 'str', required: true },
        { flags: ['--tracker'], dest: 'tracker', kind: 'choice', choices: ['github', 'local'], default: 'github' },
      ],
    },
    // Write the project entry into $FACTORY_HOME/config.json, keeping its other keys.
    run(args) {
      const data = cfg.loadUserConfig();
      if (!Object.hasOwn(data, 'projects')) data.projects = {};
      if (!isDict(data.projects)) throw new TypeError(`'projects' in the user config must be a JSON object, not ${pyRepr(data.projects)}`);
      const projectPath = args.path.startsWith('~') ? args.path : cfg.pyResolve(args.path);
      const existing = Object.hasOwn(data.projects, args.name) && truthy(data.projects[args.name]) ? data.projects[args.name] : {};
      if (!isDict(existing)) throw new TypeError(`project ${pyRepr(args.name)} in the user config must be a JSON object`);
      // defineProperty, not assignment: a name like __proto__ must become an ordinary key.
      Object.defineProperty(data.projects, args.name, { value: { ...existing, repo: args.repo, path: projectPath, tracker: args.tracker }, enumerable: true, writable: true, configurable: true });
      const written = cfg.saveUserConfig(data);
      writeOut(`project ${args.name}: ${args.repo} at ${projectPath} (${args.tracker}) -> ${written}`);
      if (!fs.existsSync(path.join(cfg.pyPath(projectPath), '.git'))) writeErr(`warning: ${projectPath} is not a git checkout`);
      return 0;
    },
  },
  list: {
    help: 'list projects',
    usage: 'usage: factory project list [-h]',
    spec: {},
    run() {
      const config = cfg.loadConfig();
      const names = Object.keys(truthy(config.projects) ? config.projects : {}).sort();
      if (!names.length) {
        writeOut('no projects (add one with: factory project add <name> --repo owner/name --path DIR)');
        return 0;
      }
      const rows = names.map((name) => {
        const entry = cfg.projectEntry(config, name);
        const field = (key, dflt) => (Object.hasOwn(entry, key) ? entry[key] : dflt);
        return [name, field('tracker', 'github'), field('repo', ''), field('path', '')];
      });
      writeOut(table(['project', 'tracker', 'repo', 'path'], rows));
      return 0;
    },
  },
};

const PROJECT_USAGE = 'usage: factory project [-h] <subcommand> ...';
const projectHelp = () =>
  `${PROJECT_USAGE}\n\nmanage projects in $FACTORY_HOME/config.json\n\nsubcommands:\n` +
  Object.entries(PROJECT_COMMANDS).map(([name, c]) => `  ${name.padEnd(6)} ${c.help}`).join('\n');

COMMANDS.project = {
  help: 'manage projects in $FACTORY_HOME/config.json',
  usage: PROJECT_USAGE,
  raw: true,
  run([name, ...rest]) {
    if (name === undefined) {
      writeOut(projectHelp());
      return 2;
    }
    if (name === '-h' || name === '--help') {
      writeOut(projectHelp());
      return 0;
    }
    const sub = PROJECT_COMMANDS[name];
    if (!sub) {
      if (name === 'init') {
        writeErr('factory: project init: not in the Node factory yet, use bin/factory');
        return 2;
      }
      const choices = [...Object.keys(PROJECT_COMMANDS), 'init'].map((c) => `'${c}'`).join(', ');
      throw new UsageError(`argument <subcommand>: invalid choice: '${name}' (choose from ${choices})`, PROJECT_USAGE);
    }
    if (rest.includes('-h') || rest.includes('--help')) {
      writeOut(`${sub.usage}\n\n${sub.help}`);
      return 0;
    }
    return sub.run(parseArgs(sub.spec, rest, sub.usage));
  },
};

// ---------------------------------------------------------------- main

const TOP_USAGE = 'usage: factory [-h] [--version] [-v] <command> ...';

function topHelp() {
  return `${TOP_USAGE}\n\nTurn labeled issues into merged pull requests.\n\ncommands: ${Object.keys(COMMANDS).sort().join(', ')}`;
}

export async function main(argv) {
  let verbose = 0;
  let i = 0;
  for (; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--version') {
      writeOut(`factory ${VERSION}`);
      return 0;
    }
    if (arg === '-h' || arg === '--help') {
      writeOut(topHelp());
      return 0;
    }
    if (arg === '--verbose') verbose += 1;
    else if (/^-v+$/.test(arg)) verbose += arg.length - 1;
    else break;
  }
  setVerbosity(verbose);
  try {
    if (i >= argv.length) {
      writeOut(topHelp());
      return 2;
    }
    const name = argv[i];
    const rest = argv.slice(i + 1);
    if (looksLikeOption(name)) throw new UsageError(`unrecognized arguments: ${name}`, TOP_USAGE);
    const command = COMMANDS[name];
    if (!command) {
      if (LATER.includes(name)) {
        writeErr(`factory: ${name}: not in the Node factory yet, use bin/factory`);
        return 2;
      }
      const choices = [...Object.keys(COMMANDS), ...LATER].sort().map((c) => `'${c}'`).join(', ');
      throw new UsageError(`argument <command>: invalid choice: '${name}' (choose from ${choices})`, TOP_USAGE);
    }
    if ((rest.includes('-h') || rest.includes('--help')) && !command.raw) {
      writeOut(`${command.usage}\n\n${command.help}`);
      return 0;
    }
    return Number(await (command.raw ? command.run(rest) : command.run(parseArgs(command.spec, rest, command.usage)))) || 0;
  } catch (err) {
    if (err instanceof UsageError) {
      writeErr(err.usage);
      writeErr(`factory: error: ${err.message}`);
      return 2;
    }
    writeErr(`factory: ${err.message}`);
    if (!(err instanceof cfg.ConfigError) && verbose >= 2) writeErr(err.stack);
    return 1;
  }
}
