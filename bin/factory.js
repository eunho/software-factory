#!/usr/bin/env node
// The Node factory's entry point. It checks the Node version before it loads anything else.
const major = Number(process.versions.node.split('.')[0]);
if (major < 24) {
  process.stderr.write(`factory: Node 24 or newer is required (found v${process.versions.node})\n`);
  process.exitCode = 1;
} else {
  const { main } = await import('../src/cli.js');
  process.exitCode = await main(process.argv.slice(2));
}
