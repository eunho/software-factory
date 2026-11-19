import { spawnSync } from 'node:child_process';
import path from 'node:path';

// Console output. Python writes `\r\n` on a Windows console, so the CLI does too (files keep `\n`).
const EOL = process.platform === 'win32' ? '\r\n' : '\n';

// A reader that went away (`events | head -1`) ends the command quietly, as Python's BrokenPipeError handler does.
for (const stream of [process.stdout, process.stderr]) {
  stream.on('error', (err) => {
    if (err.code === 'EPIPE' || err.code === 'ERR_STREAM_DESTROYED') process.exit(0);
    throw err;
  });
}
const lines = (text) => text.split('\n').join(EOL) + EOL;
// Python writes a pipe or file in the Windows ANSI code page (cp1252, ...), not UTF-8, so the CLI does too. A
// single-byte page is read back from the runtime's decoder; any other page, or a failed lookup, stays UTF-8.
let ansi;
function ansiEncoder() {
  if (ansi !== undefined) return ansi;
  ansi = null;
  try {
    const key = String.raw`HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Nls\CodePage`;
    // By absolute path: a reduced PATH (node, git and shell tools only) does not carry reg.
    const reg = spawnSync(path.join(process.env.SystemRoot ?? 'C:\\Windows', 'System32', 'reg.exe'), ['query', key, '/v', 'ACP'], { encoding: 'utf8' });
    const page = /ACP\s+REG_SZ\s+(\d+)/.exec(reg.stdout)?.[1];
    const bytes = Uint8Array.from({ length: 256 }, (_, i) => i);
    const table = [...new TextDecoder(`windows-${page}`, { fatal: true }).decode(bytes)];
    if (table.length === 256) ansi = new Map(table.map((ch, i) => [ch, i]));
  } catch {
    ansi = null;
  }
  return ansi;
}

// Python's stdout raises UnicodeEncodeError on text the page cannot hold (exit 1, nothing of that line written);
// its stderr writes a backslash escape instead.
const escape = (code) => (code < 0x100 ? `\\x${code.toString(16).padStart(2, '0')}` : code < 0x10000 ? `\\u${code.toString(16).padStart(4, '0')}` : `\\U${code.toString(16).padStart(8, '0')}`);

function emit(stream, text) {
  const table = process.platform === 'win32' && !stream.isTTY ? ansiEncoder() : null;
  if (!table) return stream.write(lines(text));
  const bytes = [];
  for (const ch of lines(text)) {
    const byte = table.get(ch);
    if (byte !== undefined) bytes.push(byte);
    else if (stream === process.stdout) throw new Error(`'charmap' codec can't encode character '${escape(ch.codePointAt(0))}'`);
    else bytes.push(...Buffer.from(escape(ch.codePointAt(0))));
  }
  return stream.write(Buffer.from(bytes));
}

export function writeOut(text = '') {
  emit(process.stdout, text);
}

export function writeErr(text = '') {
  emit(process.stderr, text);
}
