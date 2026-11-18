import { spawnSync } from 'node:child_process';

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
    const reg = spawnSync('reg', ['query', key, '/v', 'ACP'], { encoding: 'utf8' });
    const page = /ACP\s+REG_SZ\s+(\d+)/.exec(reg.stdout)?.[1];
    const bytes = Uint8Array.from({ length: 256 }, (_, i) => i);
    const table = [...new TextDecoder(`windows-${page}`, { fatal: true }).decode(bytes)];
    if (table.length === 256) ansi = new Map(table.map((ch, i) => [ch, i]));
  } catch {
    ansi = null;
  }
  return ansi;
}

function emit(stream, text) {
  const table = process.platform === 'win32' && !stream.isTTY ? ansiEncoder() : null;
  if (!table) return stream.write(lines(text));
  return stream.write(Buffer.from([...lines(text)].map((ch) => table.get(ch) ?? 0x3f)));
}

export function writeOut(text = '') {
  emit(process.stdout, text);
}

export function writeErr(text = '') {
  emit(process.stderr, text);
}
