// Port of factory/cli.py for the commands the Node factory has so far.
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';
import * as cfg from './config.js';
import * as events from './events.js';
import * as ledger from './ledger.js';
import { setVerbosity } from './log.js';
import { writeErr, writeOut } from './out.js';
import { dumps, format2f, pyRepr, pyStr, truthy } from './pyjson.js';

const VERSION = JSON.parse(fs.readFileSync(fileURLToPath(new URL('../package.json', import.meta.url)), 'utf8')).version;

// Commands of later children of the Node rebuild: recognised, but not here yet.
const LATER = ['doctor', 'run', 'serve', 'status', 'add', 'approve', 'logs', '_exec', 'service', 'takeover', 'project'];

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
    if (rest.includes('-h') || rest.includes('--help')) {
      writeOut(`${command.usage}\n\n${command.help}`);
      return 0;
    }
    return Number(await command.run(parseArgs(command.spec, rest, command.usage))) || 0;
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
