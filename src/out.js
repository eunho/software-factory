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

export function writeOut(text = '') {
  process.stdout.write(lines(text));
}

export function writeErr(text = '') {
  process.stderr.write(lines(text));
}
