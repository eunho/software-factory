// Inspect pinned blobs; report locations/categories only, never candidate values.
import fs from 'node:fs';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
const base = '84b46e37f15401dbf81111eaa760ec6ee22a8e7e';
const head = '7c507188d5b97c0c99add93c5c2615dd881001aa';
const files = execFileSync('git', ['diff', '--name-only', '--diff-filter=ACMR', base, head],
  { encoding: 'utf8' }).trim().split(/\r?\n/).filter(Boolean);
const patterns = [
  ['private-key', /-----BEGIN (?:RSA |EC |OPENSSH |DSA )?PRIVATE KEY-----/],
  ['github-token', /\b(?:gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{30,})\b/],
  ['provider-token', /\bsk-(?:ant-)?[A-Za-z0-9_-]{30,}\b/],
  ['aws-access-key', /\b(?:AKIA|ASIA)[A-Z0-9]{16}\b/],
  ['credential-url', /https?:\/\/[^\s"'<>/@:]+:[^\s"'<>/@]+@/],
  ['environment-output', /(?:console\.(?:log|error)|JSON\.stringify|print)\s*\(\s*(?:process\.env|os\.environ)\s*[,)]/],
];
const candidates = [];
for (const file of files) {
  const text = execFileSync('git', ['show', `${head}:${file}`],
    { encoding: 'utf8', maxBuffer: 32 * 1024 * 1024 });
  for (const [i, line] of text.split(/\r?\n/).entries()) {
    for (const [category, pattern] of patterns) {
      if (pattern.test(line)) candidates.push({ file, line: i + 1, category });
    }
  }
}
const result = { base, head, changedBlobsScanned: files.length, candidates,
  method: patterns.map(([name]) => name),
  limitation: 'Signature scan plus manual source/evidence review; no claim to detect every possible credential.' };
fs.writeFileSync(fileURLToPath(new URL('security-scan.json', import.meta.url)),
  JSON.stringify(result, null, 2) + '\n');
console.log(JSON.stringify(result));
process.exitCode = candidates.length ? 1 : 0;
