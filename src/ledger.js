// Port of factory/ledger.py: the append-only ledger, one JSON line per run, gate, triage or event, per project.
// `$FACTORY_HOME/ledger/<project>.jsonl`. Summaries take an array of records so one read can feed several.
import fs from 'node:fs';
import path from 'node:path';
import { hostName, ledgerDir } from './config.js';
import { getLogger } from './log.js';
import { dumps, isDict, loads, toFloat, truthy } from './pyjson.js';
import { parseTime, utcDay, utcNowIso } from './timeutil.js';

const log = getLogger('factory.ledger');

export const KINDS = ['run', 'gate', 'triage', 'event'];
export const STEP_FIELDS = ['step', 'agent', 'model', 'effort', 'result', 'cost_usd', 'duration_s', 'at', 'host'];

export function ledgerFile(project, directory) {
  return path.join(directory || ledgerDir(), `${project}.jsonl`);
}

// Append one record (it must name `project`); fills `at` and `host` when missing. Returns what was written.
// No lock: the whole line goes out in one append-mode write, which keeps lines whole against other appenders,
// Python's own (locked) writers included. See DESIGN.md, "The ledger".
export function append(record, { directory, config } = {}) {
  if (!truthy(record.project)) throw new Error('a ledger record needs a project');
  const full = { at: null, host: null, ...record };
  if (!truthy(full.at)) full.at = utcNowIso();
  if (!truthy(full.host)) full.host = hostName(config);
  const file = ledgerFile(full.project, directory);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  const line = Buffer.from(dumps(full, { separators: [',', ':'], ensureAscii: false }) + '\n', 'utf8');
  const fd = fs.openSync(file, 'a');
  try {
    for (let done = 0; done < line.length; ) done += fs.writeSync(fd, line, done);
  } finally {
    fs.closeSync(fd);
  }
  return full;
}

// Python's str.strip(): all whitespace, but not the byte order mark that JavaScript's trim() also removes.
const strip = (s) => s.replace(/^[^\S﻿]+|[^\S﻿]+$/g, '');

function listFiles(base) {
  let names;
  try {
    names = fs.readdirSync(base).filter((n) => n.endsWith('.jsonl') && fs.statSync(path.join(base, n)).isFile());
  } catch {
    return [];
  }
  const key = (n) => (process.platform === 'win32' ? n.toUpperCase() : n);
  return names.sort((a, b) => (key(a) < key(b) ? -1 : key(a) > key(b) ? 1 : 0)).map((n) => path.join(base, n));
}

// Every record of one project, or of all projects when `project` is empty. Bad lines are skipped.
export function* iterRecords(project = null, { directory } = {}) {
  const base = directory || ledgerDir();
  const files = project ? [ledgerFile(project, base)] : listFiles(base);
  for (const file of files) {
    let text;
    try {
      text = fs.readFileSync(file, 'utf8');
    } catch (err) {
      if (err.code === 'ENOENT') continue;
      throw err;
    }
    const lines = text.split(/\r\n|\r|\n/);
    for (let i = 0; i < lines.length; i++) {
      const line = strip(lines[i]);
      if (!line) continue;
      let record;
      try {
        record = loads(line);
      } catch {
        log.warning(`${file}:${i + 1}: skipping malformed ledger line`);
        continue;
      }
      if (isDict(record)) yield record;
    }
  }
}

export const readRecords = (project = null, options = {}) => [...iterRecords(project, options)];

// Records matching every given field (a field that is null or undefined is not matched).
export function filterRecords(records, { project, ticket, kind, step, host } = {}) {
  const wanted = Object.entries({ project, ticket, kind, step, host }).filter(([, v]) => v !== null && v !== undefined);
  return records.filter((r) => wanted.every(([k, v]) => r[k] === v));
}

// float(record.get("cost_usd") or 0), and 0.0 for what float() refuses.
function cost(record) {
  if (!truthy(record.cost_usd)) return 0;
  try {
    return toFloat(record.cost_usd);
  } catch {
    return 0;
  }
}

// ---------------------------------------------------------------- summaries

// Total cost per [project, ticket], as [[project, ticket], cost] pairs in the order first met.
export function costByTicket(records) {
  const totals = new Map();
  for (const r of records) {
    if (!truthy(r.ticket)) continue;
    const key = JSON.stringify([r.project ?? '', r.ticket]);
    totals.set(key, (totals.get(key) ?? 0) + cost(r));
  }
  return [...totals].map(([key, total]) => [JSON.parse(key), total]);
}

// Total cost per [project, UTC day `YYYY-MM-DD`], as [[project, day], cost] pairs.
export function costByProjectDay(records) {
  const totals = new Map();
  for (const r of records) {
    const day = utcDay(r.at);
    if (!day) continue;
    const key = JSON.stringify([r.project ?? '', day]);
    totals.set(key, (totals.get(key) ?? 0) + cost(r));
  }
  return [...totals].map(([key, total]) => [JSON.parse(key), total]);
}

// Total cost per UTC day across all projects, as { 'YYYY-MM-DD': cost }.
export function costByDay(records) {
  const totals = {};
  for (const r of records) {
    const day = utcDay(r.at);
    if (day) totals[day] = (totals[day] ?? 0) + cost(r);
  }
  return totals;
}

export function ticketCost(records, project, ticket) {
  return records.filter((r) => r.project === project && r.ticket === ticket).reduce((sum, r) => sum + cost(r), 0);
}

// Cost on one UTC day (default today), for one project or all.
export function dayCost(records, day = null, project = null) {
  const wanted = day || utcDay(utcNowIso());
  return records
    .filter((r) => utcDay(r.at) === wanted && (project === null || r.project === project))
    .reduce((sum, r) => sum + cost(r), 0);
}

export function lastRecord(records, match = {}) {
  const found = filterRecords(records, match);
  return found.length ? found[found.length - 1] : null;
}

// The ticket's run history in the board's `steps` shape (gates too when asked).
export function ticketSteps(records, project, ticket, includeGates = false) {
  const kinds = includeGates ? ['run', 'gate'] : ['run'];
  return records
    .filter((r) => r.project === project && r.ticket === ticket && kinds.includes(r.kind))
    .map((r) => Object.fromEntries(STEP_FIELDS.map((k) => [k, r[k] ?? null])));
}

// Wall time in seconds from the ticket's first recorded start to its last recorded end.
export function ticketElapsedS(records, project, ticket) {
  const starts = [];
  const ends = [];
  for (const r of records) {
    if (r.project !== project || r.ticket !== ticket) continue;
    const at = parseTime(r.at);
    if (at === null) continue;
    starts.push(at.getTime());
    ends.push(at.getTime() + toFloat(truthy(r.duration_s) ? r.duration_s : 0) * 1000);
  }
  return starts.length ? (Math.max(...ends) - Math.min(...starts)) / 1000 : 0;
}
