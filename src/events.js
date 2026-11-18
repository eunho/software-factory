// Port of factory/events.py: the event stream and the notify hook that pings a person.
//
// `emit` appends to `$FACTORY_HOME/events.jsonl` (what `factory events` prints) and, for the events named in
// `notify.events`, runs `notify.command`. The message a ping carries is built here from the factory's own words:
// the ticket reference, the reason, counts and the issue link. Issue text never goes in.
// Nothing in this module throws: a trail or a ping must never stop a ticket.
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { eventsPath, hostName } from './config.js';
import { getLogger } from './log.js';
import { dumps, isDict, loads, pyStr, truthy } from './pyjson.js';
import { utcNowIso } from './timeutil.js';

const log = getLogger('factory.events');

export const EVENTS = ['step-started', 'step-finished', 'triage', 'answered', 'needs-you', 'reminder', 'done', 'failed', 'info'];
// What the notify hook is asked about; a `reminder` is sent whenever `needs-you` is.
const NOTIFY_ALIASES = { reminder: 'needs-you' };
export const NOTIFY_TIMEOUT_MS = 20_000;
export const MAX_BYTES = 5_000_000; // the file is rotated once to `events.jsonl.1` past this size

const text = (v) => (truthy(v) ? pyStr(v) : '');

function rotate(file) {
  try {
    if (fs.statSync(file).size > MAX_BYTES) fs.renameSync(file, file + '.1');
  } catch {
    // no file yet, or it cannot be moved: nothing to rotate
  }
}

// The one-line text of an event, as a person (or their agent) should read it.
export function message(record) {
  const who = [record.project, truthy(record.ref) ? record.ref : record.ticket].filter(truthy).map(pyStr).join(' ');
  const event = record.event;
  const detail = text(record.detail);
  const url = truthy(record.url) ? ` ${pyStr(record.url)}` : '';
  if (event === 'needs-you' || event === 'reminder') {
    const head = event === 'reminder' ? 'still needs you' : 'needs you';
    const how =
      truthy(record.project) && truthy(record.issue)
        ? ` Answer on the issue, or run: factory approve ${pyStr(record.project)} ${pyStr(record.issue)}`
        : '';
    return `factory: ${who} ${head} (${detail}).${url}${how}`.replaceAll(' ()', '');
  }
  if (event === 'done') return `factory: ${who} is done (${detail}).${url}`.replaceAll(' ()', '');
  if (event === 'failed') return `factory: ${who || 'the factory'} failed: ${detail}${url}`;
  if (event === 'answered') return `factory: answered for you on ${who}: ${detail}${url}`;
  const step = truthy(record.step) ? ` ${pyStr(record.step)}` : '';
  return `factory: ${who}${step} ${pyStr(event)}${detail ? ': ' + detail : ''}`;
}

// Record one event and run the notify hook when it asks for this kind. The line is appended before this returns;
// the promise settles after the notify hook. It never rejects.
export async function emit(event, project = null, ticket = null, fields = {}, { config, notifyTimeoutMs } = {}) {
  const record = { at: utcNowIso(), event, project, ticket };
  for (const [key, value] of Object.entries(fields)) if (value !== null && value !== undefined) record[key] = value;
  try {
    if (!Object.hasOwn(record, 'host')) record.host = hostName(config);
    record.message = message(record);
    const file = eventsPath();
    fs.mkdirSync(path.dirname(file), { recursive: true });
    rotate(file);
    fs.appendFileSync(file, dumps(record, { sortKeys: true }) + '\n');
  } catch (err) {
    log.error(`recording event ${event}: ${err.message}`);
  }
  try {
    await notify(config, record, { timeoutMs: notifyTimeoutMs });
  } catch (err) {
    log.error(`notifying about ${event}: ${err.message}`);
  }
  return record;
}

// Run `notify.command` for this event when configured to; true when it ran and exited 0. No shell, stdin empty.
export async function notify(config, record, { timeoutMs = NOTIFY_TIMEOUT_MS } = {}) {
  const settings = truthy(config?.notify) ? config.notify : {};
  let command = settings.command;
  const wanted = NOTIFY_ALIASES[record.event] ?? pyStr(record.event);
  if (!truthy(command) || !(truthy(settings.events) ? settings.events : []).includes(wanted)) return false;
  if (typeof command === 'string') command = [command, '{message}'];
  let argv = command.map(pyStr);
  for (const key of ['message', 'event', 'project', 'ticket', 'url', 'ref']) {
    argv = argv.map((part) => part.split(`{${key}}`).join(text(record[key])));
  }
  let child;
  try {
    child = spawn(argv[0], argv.slice(1), { stdio: ['ignore', 'pipe', 'pipe'], shell: false, windowsHide: true });
  } catch (err) {
    log.warning(`notify command failed: ${err.message}`);
    return false;
  }
  let output = '';
  let errors = '';
  child.stdout.on('data', (chunk) => (output += chunk));
  child.stderr.on('data', (chunk) => (errors += chunk));
  const outcome = await new Promise((resolve) => {
    const timer = setTimeout(() => {
      child.kill('SIGKILL');
      resolve({ timedOut: true });
    }, timeoutMs);
    child.once('error', (err) => {
      clearTimeout(timer);
      resolve({ error: err });
    });
    // Wait on the exit, not on the pipes closing: a grandchild may keep them open.
    child.once('exit', (code, signal) => {
      clearTimeout(timer);
      resolve({ code, signal });
    });
  });
  child.stdout.destroy();
  child.stderr.destroy();
  if (outcome.error) {
    log.warning(`notify command failed: ${outcome.error.message}`);
    return false;
  }
  if (outcome.timedOut) {
    log.warning(`notify command failed: timed out after ${timeoutMs / 1000} seconds`);
    return false;
  }
  if (outcome.code !== 0) {
    const detail = (errors.trim() || output.trim()).slice(-300);
    log.warning(`notify command exited ${outcome.code ?? outcome.signal}: ${detail}`);
    return false;
  }
  return true;
}

// Python's str.splitlines(): a trailing line break does not start another line.
const LINE_BREAKS = new RegExp(String.raw`\r\n|[\n\r\v\f\x1c-\x1e\x85` + String.fromCharCode(0x2028, 0x2029) + ']');

export function splitLines(content) {
  const lines = content.split(LINE_BREAKS);
  if (lines[lines.length - 1] === '') lines.pop();
  return lines;
}

// The recorded events, oldest first (the last `limit` lines of the file when given).
export function read(limit = null) {
  let lines;
  try {
    lines = splitLines(fs.readFileSync(eventsPath(), 'utf8'));
  } catch {
    return [];
  }
  const records = [];
  for (const line of limit ? lines.slice(-limit) : lines) {
    let value;
    try {
      value = loads(line);
    } catch {
      continue;
    }
    if (isDict(value)) records.push(value);
  }
  return records;
}

// Yield events as they are appended, until `signal` aborts (it starts at the end of the file). A file that shrinks or is replaced
// was rotated, so reading starts again from its beginning.
export async function* follow({ pollMs = 1000, signal } = {}) {
  const file = eventsPath();
  const statOf = () => {
    try {
      const { size, ino } = fs.statSync(file);
      return { size, ino };
    } catch {
      return { size: 0, ino: 0 };
    }
  };
  let { size: position, ino } = statOf();
  while (!signal?.aborted) {
    const now = statOf();
    const size = now.size;
    // A smaller file, or a different file at the same path, was rotated: read from its start.
    if (size < position || (now.ino && ino && now.ino !== ino)) position = 0;
    ino = now.ino || ino;
    if (size > position) {
      const buffer = Buffer.alloc(size - position);
      const fd = fs.openSync(file, 'r');
      let got = 0;
      try {
        got = fs.readSync(fd, buffer, 0, buffer.length, position);
      } finally {
        fs.closeSync(fd);
      }
      position += got;
      for (const line of splitLines(buffer.subarray(0, got).toString('utf8'))) {
        let value;
        try {
          value = loads(line);
        } catch {
          continue;
        }
        if (isDict(value)) yield value;
      }
    } else {
      await new Promise((resolve) => {
        const done = () => {
          clearTimeout(timer);
          signal?.removeEventListener('abort', done);
          resolve();
        };
        const timer = setTimeout(done, pollMs);
        signal?.addEventListener('abort', done);
      });
    }
  }
}
