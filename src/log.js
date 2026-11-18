// The stderr logger: "LEVEL name: message" (warnings by default, -v for info, -vv for debug).
import { writeErr } from './out.js';

const LEVELS = { DEBUG: 10, INFO: 20, WARNING: 30, ERROR: 40 };
let threshold = LEVELS.WARNING;

export function setVerbosity(count) {
  threshold = LEVELS.WARNING - 10 * Math.min(count, 2);
}

function emit(level, name, message) {
  if (LEVELS[level] >= threshold) writeErr(`${level} ${name}: ${message}`);
}

export function getLogger(name) {
  return {
    debug: (m) => emit('DEBUG', name, m),
    info: (m) => emit('INFO', name, m),
    warning: (m) => emit('WARNING', name, m),
    error: (m) => emit('ERROR', name, m),
  };
}
