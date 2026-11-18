// Review probes for new writer failure paths; product files remain untouched.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { writeJson } from '../../../../../src/config.js';

const root = fs.realpathSync.native(fs.mkdtempSync(path.join(os.tmpdir(), 'gh3-review-write-')));
const target = path.join(root, 'settings.json');
const original = '{"unchanged":true}\n';
const results = [];
try {
  fs.writeFileSync(target, original);
  const cyclic = {};
  cyclic.self = cyclic;
  let serializationError;
  try { writeJson(target, cyclic); } catch (error) { serializationError = error; }
  assert.ok(serializationError instanceof RangeError);
  assert.equal(fs.readFileSync(target, 'utf8'), original);
  assert.deepEqual(fs.readdirSync(root), ['settings.json']);
  results.push({ case: 'serialization failure closes/removes the temporary file and preserves destination',
    error: serializationError.name, verdict: 'PASS' });

  const oldRandom = Math.random;
  const suffix = (0.5).toString(36).slice(2, 10);
  const collision = path.join(root, `.settings.json.${process.pid}.${suffix}`);
  const sentinel = 'synthetic pre-existing file';
  fs.writeFileSync(collision, sentinel);
  let collisionError;
  Math.random = () => 0.5;
  try { writeJson(target, { replacement: true }); }
  catch (error) { collisionError = error; }
  finally { Math.random = oldRandom; }
  assert.equal(collisionError?.code, 'EEXIST');
  assert.equal(fs.readFileSync(collision, 'utf8'), sentinel);
  assert.equal(fs.readFileSync(target, 'utf8'), original);
  assert.deepEqual(fs.readdirSync(root).sort(), [path.basename(collision), 'settings.json'].sort());
  results.push({ case: 'exclusive-create collision preserves both existing files',
    error: collisionError.code, verdict: 'PASS' });
} finally {
  const resolved = fs.realpathSync.native(root);
  assert.equal(path.dirname(resolved), fs.realpathSync.native(os.tmpdir()));
  assert.ok(path.basename(resolved).startsWith('gh3-review-write-'));
  fs.rmSync(resolved, { recursive: true, force: true });
}
const receipt = { platform: process.platform, node: process.version, results,
  temporaryRootRemoved: !fs.existsSync(root) };
const output = fileURLToPath(new URL('write-failures.json', import.meta.url));
fs.writeFileSync(output, JSON.stringify(receipt, null, 2) + '\n');
console.log(JSON.stringify(receipt));
