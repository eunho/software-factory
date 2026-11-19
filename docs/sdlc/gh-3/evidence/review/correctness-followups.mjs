// Correctness follow-ups outside the VERIFIED scenarios. No agents, terminals, or network.
// The rotation case controls one filesystem interleaving; the rename case uses a real destination error.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';
import { pathToFileURL } from 'node:url';

const repo = path.resolve(process.argv[2] || '.');
const home = fs.mkdtempSync(path.join(os.tmpdir(), 'gh3-correctness-followups-'));
const tempBase = fs.realpathSync.native(os.tmpdir());
assert.ok(fs.realpathSync.native(home).startsWith(tempBase + path.sep));
process.env.FACTORY_HOME = home;
process.env.FACTORY_HOST = 'correctness-review';
const cfg = await import(pathToFileURL(path.join(repo, 'src/config.js')));
const events = await import(pathToFileURL(path.join(repo, 'src/events.js')));
const result = { platform: process.platform, product: 'e93a678', cases: [] };
try {
  const target = path.join(home, 'blocked.json');
  fs.mkdirSync(target);
  let failure;
  try { cfg.writeJson(target, { sample: 'pending write' }); }
  catch (error) { failure = { code: error.code, message: error.message }; }
  const leftovers = fs.readdirSync(home).filter(name => name.startsWith('.blocked.json.'));
  assert.ok(failure);
  assert.equal(leftovers.length, 1);
  result.cases.push({ name: 'atomic rename failure leaves the completed temp file', error: failure,
    destinationStillDirectory: fs.statSync(target).isDirectory(),
    leftovers: leftovers.map(name => ({ name, contents: fs.readFileSync(path.join(home, name), 'utf8') })) });

  const eventFile = path.join(home, 'events.jsonl');
  fs.writeFileSync(eventFile, '');
  const controller = new AbortController();
  const originalStat = fs.statSync;
  let armed = false;
  let renamed = false;
  // Model an emitter rotating after the follower stats the old file and before it opens the path.
  fs.statSync = (file, ...args) => {
    const stat = originalStat(file, ...args);
    if (armed && String(file) === eventFile && stat.size > 0) {
      armed = false;
      renamed = true;
      fs.renameSync(eventFile, eventFile + '.1');
    }
    return stat;
  };
  const follower = events.follow({ pollMs: 5, signal: controller.signal });
  const outcome = follower.next().then(value => ({ value }), error => ({ error: { code: error.code, message: error.message } }));
  try {
    fs.writeFileSync(eventFile, JSON.stringify({ event: 'info', message: 'pending event' }) + '\n');
    armed = true;
    const observed = await Promise.race([outcome, new Promise(resolve => setTimeout(() => resolve({ deadline: true }), 1000))]);
    assert.equal(renamed, true);
    assert.equal(observed.error?.code, 'ENOENT');
    fs.writeFileSync(eventFile, JSON.stringify({ event: 'info', message: 'later event' }) + '\n');
    const afterReplacement = await follower.next();
    assert.equal(afterReplacement.done, true);
    result.cases.push({ name: 'rotation between follower stat and open ends the iterator', controlledInterleaving: true,
      observed, afterReplacement });
  } finally {
    controller.abort();
    fs.statSync = originalStat;
    await follower.return();
  }
} finally {
  fs.rmSync(home, { recursive: true, force: true });
}
console.log(JSON.stringify(result, null, 2));
