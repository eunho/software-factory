// A notify command for the tests, run with the node executable so that no shell is needed.
//   node notify.js sink <file> <args...>   append the args, joined by "|", to the file
//   node notify.js exit <code>             exit with that code, after writing to stderr
//   node notify.js sleep <seconds>         do nothing for that long
//   node notify.js grandchild              leave a process behind that holds this one's pipes, and exit at once
import { spawn } from 'node:child_process';
import fs from 'node:fs';

const [mode, ...args] = process.argv.slice(2);
if (mode === 'sink') {
  const [file, ...rest] = args;
  fs.appendFileSync(file, rest.join('|') + '\n');
} else if (mode === 'exit') {
  process.stderr.write('notify failed on purpose\n');
  process.exitCode = Number(args[0]);
} else if (mode === 'sleep') {
  setTimeout(() => {}, Number(args[0]) * 1000);
} else if (mode === 'grandchild') {
  spawn(process.execPath, ['-e', 'setTimeout(() => {}, 6000)'], { stdio: 'inherit', detached: true }).unref();
}
