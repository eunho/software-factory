// Console output. Python writes `\r\n` on a Windows console, so the CLI does too (files keep `\n`).
const EOL = process.platform === 'win32' ? '\r\n' : '\n';
const lines = (text) => text.split('\n').join(EOL) + EOL;

export function writeOut(text = '') {
  process.stdout.write(lines(text));
}

export function writeErr(text = '') {
  process.stderr.write(lines(text));
}
