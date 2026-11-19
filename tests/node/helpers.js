// Shared test scaffolding: an isolated FACTORY_HOME and a way to run the CLI as a child process.
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const ROOT = fileURLToPath(new URL('../../', import.meta.url));
export const ENTRY = path.join(ROOT, 'bin', 'factory.js');

export function tempDir(prefix = 'factory-test-') {
  return fs.realpathSync.native(fs.mkdtempSync(path.join(os.tmpdir(), prefix)));
}

// A fresh factory home; sets FACTORY_HOME and FACTORY_HOST for this process too.
export function useHome() {
  const home = tempDir();
  process.env.FACTORY_HOME = home;
  process.env.FACTORY_HOST = 'testhost';
  return home;
}

export const lf = (text) => text.replace(/\r\n/g, '\n');

export function writeFile(file, text) {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, text);
  return file;
}

// Run `node bin/factory.js args` with a given home. Output has its line endings normalised.
export function runCli(args, { home, env = {}, cwd = ROOT, input } = {}) {
  const result = spawnSync(process.execPath, [ENTRY, ...args], {
    cwd,
    input,
    encoding: 'utf8',
    env: { ...process.env, FACTORY_HOME: home, FACTORY_HOST: 'testhost', ...env },
    timeout: 60_000,
  });
  return { code: result.status, out: lf(result.stdout), err: lf(result.stderr), rawOut: result.stdout, rawErr: result.stderr };
}
