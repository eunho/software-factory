// Port of factory/timeutil.py. Every timestamp the factory writes is ISO-8601 with `Z`.

// `YYYY-MM-DDTHH:MM:SSZ` (no fraction).
export function iso(date) {
  return date.toISOString().slice(0, 19) + 'Z';
}

export const utcNowIso = () => iso(new Date());

// What Python 3.11+'s datetime.fromisoformat takes in the extended form the factory meets:
// a date, or a date and a time (separated by any one character) with an optional fraction and offset.
const ISO = new RegExp(
  '^(\\d{4})-(\\d{2})-(\\d{2})' +
    '(?:.(\\d{2})(?::(\\d{2})(?::(\\d{2})(?:[.,](\\d+))?)?)?' +
    '(?:([+-])(\\d{2})(?::?(\\d{2})(?::?(\\d{2})(?:[.,](\\d+))?)?)?)?)?$',
  's',
);

// The time as a Date (UTC), or null when absent or invalid. A value with no offset is UTC.
export function parseTime(value) {
  if (typeof value !== 'string' || !value.trim()) return null;
  let text = value.trim();
  if (text.endsWith('Z') || text.endsWith('z')) text = text.slice(0, -1) + '+00:00';
  const m = ISO.exec(text);
  if (!m) return null;
  const [year, month, day] = [Number(m[1]), Number(m[2]), Number(m[3])];
  const hour = m[4] === undefined ? 0 : Number(m[4]);
  const minute = m[5] === undefined ? 0 : Number(m[5]);
  const second = m[6] === undefined ? 0 : Number(m[6]);
  const millis = m[7] === undefined ? 0 : Number(m[7].slice(0, 3).padEnd(3, '0'));
  if (year < 1 || month < 1 || month > 12 || hour > 23 || minute > 59 || second > 59) return null;
  const date = new Date(0);
  date.setUTCFullYear(year, month - 1, day);
  if (date.getUTCMonth() !== month - 1 || date.getUTCDate() !== day) return null;
  date.setUTCHours(hour, minute, second, millis);
  if (m[8] !== undefined) {
    const offHours = Number(m[9]);
    const offMinutes = m[10] === undefined ? 0 : Number(m[10]);
    const offSeconds = m[11] === undefined ? 0 : Number(m[11]);
    if (offHours > 23 || offMinutes > 59 || offSeconds > 59) return null;
    const offset = ((offHours * 60 + offMinutes) * 60 + offSeconds) * 1000;
    date.setTime(date.getTime() - (m[8] === '-' ? -offset : offset));
  }
  return date;
}

// The UTC calendar day (`YYYY-MM-DD`) of a Date or a timestamp string, or null.
export function utcDay(value) {
  const date = value instanceof Date ? value : parseTime(value);
  return date === null ? null : iso(date).slice(0, 10);
}
