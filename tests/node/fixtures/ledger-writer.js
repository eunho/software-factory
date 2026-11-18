// A child process for the concurrent-writer tests: appends records of more than 2,000 characters.
// usage: node ledger-writer.js <ticket> [count]
import { append } from '../../../src/ledger.js';

const [ticket, count = '50'] = process.argv.slice(2);
for (let i = 0; i < Number(count); i++) {
  append({ project: 'app', ticket: `gh-${ticket}`, kind: 'event', note: 'x'.repeat(2000) });
}
