// The operator's switches, from factory/daemon.py: `state/paused` and `state/breaker.json`.
import fs from 'node:fs';
import path from 'node:path';
import { hostName, stateDir, writeJson } from './config.js';
import { isDict, loads, pyStr, truthy } from './pyjson.js';
import { utcNowIso } from './timeutil.js';

export { writeJson };

// While it exists, dispatch starts nothing new.
export const pausePath = () => path.join(stateDir(), 'paused');
// The breaker's reason; dispatch stops while it exists.
export const breakerPath = () => path.join(stateDir(), 'breaker.json');

export const isPaused = () => fs.existsSync(pausePath());

// Write `state/paused`. The host never comes from the config, as in Python.
export function pause(host = null) {
  writeJson(pausePath(), { since: utcNowIso(), host: host || hostName() });
}

// A JSON file's content, or null when it is missing or unreadable.
function readJson(file) {
  try {
    return loads(fs.readFileSync(file, 'utf8'));
  } catch {
    return null;
  }
}

// `{ reason, since }` when the breaker is tripped, else null. A file that cannot be read has the reason `breaker tripped`.
export function readBreaker() {
  if (!fs.existsSync(breakerPath())) return null;
  const data = readJson(breakerPath());
  const fields = isDict(data) ? data : {};
  return {
    reason: truthy(fields.reason) ? pyStr(fields.reason) : 'breaker tripped',
    since: truthy(fields.since) ? pyStr(fields.since) : '',
  };
}

// Remove the pause file and the breaker. Returns what was cleared.
export function resume() {
  const cleared = { paused: isPaused(), breaker: readBreaker() };
  for (const file of [pausePath(), breakerPath()]) fs.rmSync(file, { force: true });
  return cleared;
}
