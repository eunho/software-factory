import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../', import.meta.url));

test('DESIGN.md config block equals config/defaults.json', () => {
  const design = readFileSync(root + 'docs/DESIGN.md', 'utf8');
  const section = design.split('## Configuration')[1];
  const block = /```json\r?\n([\s\S]*?)```/.exec(section)[1];
  const defaults = JSON.parse(readFileSync(root + 'config/defaults.json', 'utf8'));
  assert.deepEqual(JSON.parse(block), defaults);
});
