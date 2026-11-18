// Python's view of JSON values: what str() and repr() print, and how json.loads tells an int from a float.

// A number whose JSON source was a float (`120.0`, `1e3`). It prints as Python prints a float.
export class PyFloat {
  constructor(value) {
    this.value = value;
  }
  valueOf() {
    return this.value;
  }
}

export function isDict(v) {
  return v !== null && typeof v === 'object' && !Array.isArray(v) && !(v instanceof PyFloat);
}

// Python truthiness of a JSON value.
export function truthy(v) {
  if (v === null || v === undefined || v === false || v === 0 || v === 0n || v === '') return false;
  if (v instanceof PyFloat) return v.value !== 0;
  if (Array.isArray(v)) return v.length > 0;
  if (isDict(v)) return Object.keys(v).length > 0;
  return true;
}

export function loads(text) {
  return JSON.parse(text, (_key, value, context) => {
    if (typeof value !== 'number' || !context) return value;
    if (/[.eE]/.test(context.source)) return new PyFloat(value);
    // An integer past 2**53 keeps every digit, as a Python int does.
    return Number.isSafeInteger(value) ? value : BigInt(context.source);
  });
}

// repr(float): the shortest digits that round-trip, in fixed notation unless the exponent is < -4 or >= 16.
export function floatRepr(x) {
  if (Number.isNaN(x)) return 'nan';
  if (!Number.isFinite(x)) return x < 0 ? '-inf' : 'inf';
  if (x === 0) return Object.is(x, -0) ? '-0.0' : '0.0';
  const [mant, exp] = x.toExponential().split('e');
  const e = Number(exp);
  const sign = mant.startsWith('-') ? '-' : '';
  const digits = mant.replace('-', '').replace('.', '');
  if (e < -4 || e >= 16) {
    const m = digits.length > 1 ? `${digits[0]}.${digits.slice(1)}` : digits;
    return `${sign}${m}e${e < 0 ? '-' : '+'}${String(Math.abs(e)).padStart(2, '0')}`;
  }
  if (e < 0) return `${sign}0.${'0'.repeat(-e - 1)}${digits}`;
  if (digits.length <= e + 1) return `${sign}${digits}${'0'.repeat(e + 1 - digits.length)}.0`;
  return `${sign}${digits.slice(0, e + 1)}.${digits.slice(e + 1)}`;
}

function numberStr(n) {
  return Number.isInteger(n) ? String(n) : floatRepr(n);
}

const UNPRINTABLE = /[\p{Cc}\p{Cf}\p{Cs}\p{Co}\p{Cn}\p{Zl}\p{Zp}\p{Zs}]/u;

function strRepr(s) {
  const quote = s.includes("'") && !s.includes('"') ? '"' : "'";
  let out = quote;
  for (const ch of s) {
    const code = ch.codePointAt(0);
    if (ch === quote || ch === '\\') out += '\\' + ch;
    else if (ch === '\n') out += '\\n';
    else if (ch === '\r') out += '\\r';
    else if (ch === '\t') out += '\\t';
    else if (ch !== ' ' && UNPRINTABLE.test(ch)) {
      const hex = code.toString(16);
      if (code < 0x100) out += '\\x' + hex.padStart(2, '0');
      else if (code < 0x10000) out += '\\u' + hex.padStart(4, '0');
      else out += '\\U' + hex.padStart(8, '0');
    } else out += ch;
  }
  return out + quote;
}

// repr() of a JSON value: None, True, 120.0, 'x', {'a': 1}
export function pyRepr(v) {
  if (v === null || v === undefined) return 'None';
  if (v === true) return 'True';
  if (v === false) return 'False';
  if (typeof v === 'string') return strRepr(v);
  if (typeof v === 'number') return numberStr(v);
  if (typeof v === 'bigint') return String(v);
  if (v instanceof PyFloat) return floatRepr(v.value);
  if (Array.isArray(v)) return '[' + v.map(pyRepr).join(', ') + ']';
  return '{' + Object.entries(v).map(([k, x]) => `${strRepr(k)}: ${pyRepr(x)}`).join(', ') + '}';
}

// str() of a JSON value: like repr() except that a string is itself.
export function pyStr(v) {
  return typeof v === 'string' ? v : pyRepr(v);
}

// ---------------------------------------------------------------- json.dumps

const ESCAPES = { '"': '\\"', '\\': '\\\\', '\n': '\\n', '\r': '\\r', '\t': '\\t', '\b': '\\b', '\f': '\\f' };

function dumpString(s, ensureAscii) {
  const pattern = ensureAscii ? /["\\]|[^ -~]/g : /["\\\u0000-\u001f]/g;
  return '"' + s.replace(pattern, (c) => ESCAPES[c] ?? '\\u' + c.charCodeAt(0).toString(16).padStart(4, '0')) + '"';
}

// json.dumps(value, ...): `, ` and `: ` separators, non-ASCII escaped, unless told otherwise.
export function dumps(value, { indent = null, sortKeys = false, ensureAscii = true, separators = null } = {}) {
  const [itemSep, keySep] = separators ?? (indent === null ? [', ', ': '] : [',', ': ']);
  const walk = (v, level) => {
    if (v === null || v === undefined) return 'null';
    if (v === true) return 'true';
    if (v === false) return 'false';
    if (typeof v === 'string') return dumpString(v, ensureAscii);
    if (typeof v === 'number') return numberStr(v);
    if (typeof v === 'bigint') return String(v);
    if (v instanceof PyFloat) return floatRepr(v.value);
    const pad = indent === null ? '' : '\n' + ' '.repeat(indent * (level + 1));
    const close = indent === null ? '' : '\n' + ' '.repeat(indent * level);
    const sep = indent === null ? itemSep : itemSep + pad;
    if (Array.isArray(v)) return v.length ? '[' + pad + v.map((x) => walk(x, level + 1)).join(sep) + close + ']' : '[]';
    let entries = Object.entries(v);
    if (sortKeys) entries = entries.sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0));
    if (!entries.length) return '{}';
    return '{' + pad + entries.map(([k, x]) => dumpString(k, ensureAscii) + keySep + walk(x, level + 1)).join(sep) + close + '}';
  };
  return walk(value, 0);
}

// ---------------------------------------------------------------- float()

// float(v) for a JSON value: a number, a numeric string, or a boolean. Anything else is an Error, as in Python.
export function toFloat(v) {
  if (typeof v === 'number') return v;
  if (typeof v === 'bigint') return Number(v);
  if (v instanceof PyFloat) return v.value;
  if (typeof v === 'boolean') return v ? 1 : 0;
  if (typeof v === 'string') {
    const text = v.trim();
    if (/^[+-]?(\d+(_\d+)*)?(\.\d+(_\d+)*|\d\.)?([eE][+-]?\d+(_\d+)*)?$/.test(text) && /\d/.test(text)) {
      return Number(text.replace(/_/g, ''));
    }
    if (/^[+-]?(inf|infinity)$/i.test(text)) return text.startsWith('-') ? -Infinity : Infinity;
    if (/^[+-]?nan$/i.test(text)) return NaN;
    throw new Error(`could not convert string to float: ${pyRepr(v)}`);
  }
  const kind = v === null || v === undefined ? 'NoneType' : Array.isArray(v) ? 'list' : 'dict';
  throw new Error(`float() argument must be a string or a real number, not '${kind}'`);
}

// f"{float(v):.2f}": round half to even on the exact binary value.
export function format2f(v) {
  const x = toFloat(v);
  if (Number.isNaN(x)) return 'nan';
  if (!Number.isFinite(x)) return x < 0 ? '-inf' : 'inf';
  const view = new DataView(new ArrayBuffer(8));
  view.setFloat64(0, x);
  const bits = view.getBigUint64(0);
  const negative = bits >> 63n === 1n;
  const exponent = Number((bits >> 52n) & 0x7ffn);
  let mantissa = bits & 0xfffffffffffffn;
  if (exponent === 0) mantissa <<= 1n;
  else mantissa |= 1n << 52n;
  const shift = (exponent === 0 ? 1 : exponent) - 1075; // x = mantissa * 2^shift
  let scaled = mantissa * 100n;
  if (shift >= 0) scaled <<= BigInt(shift);
  else {
    const divisor = 1n << BigInt(-shift);
    const quotient = scaled / divisor;
    const twiceRemainder = (scaled % divisor) * 2n;
    scaled = twiceRemainder > divisor || (twiceRemainder === divisor && quotient % 2n === 1n) ? quotient + 1n : quotient;
  }
  const digits = scaled.toString().padStart(3, '0');
  return `${negative ? '-' : ''}${digits.slice(0, -2)}.${digits.slice(-2)}`;
}
