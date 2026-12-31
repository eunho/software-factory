// Drives the dashboard's own files in headless Chrome against made-up data.
// Usage, from the repository root:
//   node docs/sdlc/t-18/evidence/page.mjs [web-dir] [screenshot-dir]
// CHROME names another browser. Needs Node 22 or later; takes about 15 s.
// It contacts no hub. Every check prints; the exit code is 1 when one fails.
import http from 'node:http';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {spawn} from 'node:child_process';

const web = path.resolve(process.argv[2] || 'src/web'), shots = process.argv[3];
const CHROME = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const sleep = ms => new Promise(done => setTimeout(done, ms));
const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'page-'));
const KEY = 'ab'.repeat(32), T = '2026-01-01T00:00:00Z';

// ---- made-up data
const REASON = 'codex built the code (run q-0001-r3)';
const run = (id, phase, more) => ({id, item: id.slice(0, 6), ticket: 't-1', phase, seat: 'delivery-' + phase + '@shop', started_at: T, heartbeat_at: T, ...more});
const RUNS = [
  run('q-0000-r1', 'plan', {outcome: 'done', ended_at: T}),
  run('q-0001-r1', 'build', {runtime: 'claude-code', model: 'opus', effort: 'high', outcome: 'launch-failed', ended_at: T, fallback_set: true}),
  run('q-0001-r3', 'build', {runtime: 'codex', model: 'gpt-6-astra', effort: 'low', fallback: '2 failed starts on claude-code in a row (last run q-0001-r2)', outcome: 'done', ended_at: T, fallback_set: true}),
  run('q-0002-r1', 'verify', {runtime: 'claude-code', fallback: REASON, fallback_set: true}),
];
const seat = (name, more) => ({address: name + '@shop', runtime: 'codex', model: 'seat-model', recorded_status: 'per-run', live: false, queued: 0, ...more});
const SEATS = [seat('delivery-build', {runtime: 'claude-code', model: 'opus'}), seat('delivery-verify'), seat('delivery-review')];
const SHOP = {
  lead: {harness: 'claude-code', model: 'opus'},
  plan: {harness: 'claude-code', model: 'opus', effort: 'high', retry_effort: 'max', capacity: 2},
  build: {harness: 'claude-code', model: 'opus', effort: 'high', retry_model: 'fable', retry_effort: 'max', capacity: 3},
  verify: {harness: 'codex', model: 'gpt-6-astra', effort: 'low', fallback: {harness: 'claude-code', model: 'my-own', effort: 'medium'}, capacity: 1},
  review: {harness: 'codex', retry_model: 'gpt-old', fallback: {harness: 'claude-code'}},
};
const role = ([name, setting]) => ({role: name, about: name, per_run: name !== 'lead', from: 'project', setting});
let posts = [], draws = 0;
const work = (n, more) => ({instance: 'shop', ticket: 'T-' + n, title: 'Ticket ' + n, state: 'in-progress', repo: '/srv/shop', column: 'verify', activity: 'working', since: T, attempts: 1, created_at: T, ...more});
const WORK = [work(1, {run: RUNS[3]}), work(2, {run: run('q-0005-r1', 'review', {ticket: 't-2'})})];
const types = {'.js': 'text/javascript', '.css': 'text/css', '.html': 'text/html'};
const server = http.createServer((req, res) => {
  const url = new URL(req.url, 'http://x'), at = url.pathname;
  const json = (body, code = 200) => { res.writeHead(code, {'Content-Type': 'application/json'}); res.end(JSON.stringify(body)); };
  if (req.method === 'POST') {
    let text = '';
    req.on('data', part => text += part).on('end', () => { posts.push([at.replace('/api/do/', ''), JSON.parse(text)]); json({waiting: []}); });
    return;
  }
  if (at === '/api/board') return json({generated_at: Date.now(), machine: 'example ' + draws, attention: [], proposals: [], events: [], dispatcher: null, instances: [{name: 'shop', status: 'running', cwd: '/srv/shop', spec: 'sdlc-factory', seats: SEATS}]});
  if (at === '/api/work') return json({work: WORK});
  if (at === '/api/projects') return json({teams: [], projects: []});
  if (at === '/api/machines') return json({machines: []});
  if (at === '/api/agents') return json({defaults: {verify: SHOP.verify}, projects: {shop: {team: 'sdlc-factory', roles: Object.entries(SHOP).map(role)}}, models: {'claude-code': ['fable', 'opus', 'sonnet'], codex: ['gpt-6-astra', 'gpt-6-mini']}, efforts: ['low', 'medium', 'high', 'max'], max_at_once: 10});
  // Two sessions at once: the terminal is that of another run than the ticket's.
  if (at === '/api/terminal') return json({seat: url.searchParams.get('seat'), session: 's', live: true, text: 'hello', run: url.searchParams.get('seat').startsWith('delivery-build') ? run('q-0009-r2', 'build', {runtime: 'codex', model: 'gpt-6-mini', effort: 'max', fallback: 'x'}) : null});
  if (at === '/api/ticket') return json({work: WORK[0], text: '# x', runs: RUNS, history: [], gates: [], verdicts: {}, files: [], status: {phase: 'verify', status: 'running'}, questions: []});
  const file = path.join(web, at === '/' ? 'dashboard.html' : path.basename(at));
  if (!fs.existsSync(file)) return json({error: 'not found'}, 404);
  const headers = {'Content-Type': types[path.extname(file)]};
  if (at === '/') headers['Content-Security-Policy'] = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
  res.writeHead(200, headers); res.end(fs.readFileSync(file));
});
await new Promise(done => server.listen(0, '127.0.0.1', done));
const origin = 'http://127.0.0.1:' + server.address().port;

// ---- the browser
const chrome = spawn(CHROME, ['--headless=new', '--remote-debugging-port=0', '--user-data-dir=' + path.join(temp, 'profile'), '--no-first-run', '--window-size=1280,900', 'about:blank'], {stdio: 'ignore'});
let port;
for (let i = 0; i < 150 && !port; i++) { await sleep(100); try { port = fs.readFileSync(path.join(temp, 'profile', 'DevToolsActivePort'), 'utf8').split('\n')[0]; } catch { /* not up yet */ } }
const socket = new WebSocket((await (await fetch(`http://127.0.0.1:${port}/json/version`)).json()).webSocketDebuggerUrl);
await new Promise(done => socket.addEventListener('open', done));
let last = 0; const waiting = new Map(), thrown = [];
const cdp = (method, params = {}, sessionId) => new Promise((done, fail) => { waiting.set(++last, got => got.error ? fail(new Error(method + ': ' + got.error.message)) : done(got.result)); socket.send(JSON.stringify({id: last, method, params, sessionId})); });
socket.addEventListener('message', event => {
  const got = JSON.parse(event.data);
  if (waiting.has(got.id)) { waiting.get(got.id)(got); waiting.delete(got.id); }
  if (got.method === 'Runtime.exceptionThrown') thrown.push(got.params.exceptionDetails.exception?.description);
});
const HELPERS = `
  const main = document.getElementById('main');
  const words = () => main.textContent;
  const button = text => [...main.querySelectorAll('button')].find(b => b.textContent === text || text instanceof RegExp && text.test(b.textContent));
  const line = role => [...main.querySelectorAll('.role:not(.head)')].find(l => l.querySelector('b').textContent === role);
  const at = (role, label) => [...line(role).querySelectorAll('select, input')].find(e => e.getAttribute('aria-label') === role + ' ' + label);
  const chosen = e => e.tagName === 'SELECT' ? e.selectedOptions[0].textContent : e.value;
  const options = e => [...e.options].map(o => o.textContent);
  const pick = (e, text) => { e.selectedIndex = options(e).indexOf(text); if (e.selectedIndex < 0) throw new Error('no entry ' + text); e.dispatchEvent(new Event('input', {bubbles: true})); e.dispatchEvent(new Event('change', {bubbles: true})); return 1; };
  const row = role => [...line(role).querySelectorAll('select, input')].map(chosen);
  const row_of = id => [...main.querySelectorAll('.row')].find(r => r.querySelector('.ref')?.textContent === id);`;
const {targetId} = await cdp('Target.createTarget', {url: 'about:blank'}), {sessionId} = await cdp('Target.attachToTarget', {targetId, flatten: true});
const send = (method, params) => cdp(method, params, sessionId);
await send('Page.enable'); await send('Runtime.enable'); await send('Emulation.setFocusEmulationEnabled', {enabled: true});
await send('Emulation.setDeviceMetricsOverride', {width: 1280, height: 900, deviceScaleFactor: 1, mobile: false});
const ask = async code => { const got = await send('Runtime.evaluate', {expression: `(() => { ${HELPERS}; return (${code}); })()`, returnByValue: true}); if (got.exceptionDetails) throw new Error(got.exceptionDetails.exception.description); return got.result.value; };
const until = async (code, ms = 6000) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(50)) if (await ask(code).catch(() => false)) return true; throw new Error('not within ' + ms + ' ms: ' + code); };
const go = async to => { await send('Page.navigate', {url: to}); await sleep(50); await until(`document.readyState === 'complete'`); };
const open = async (hash, unlocked = true) => {
  posts = [];
  await go(origin + '/nothing'); await ask(unlocked ? `localStorage.setItem('factory-key', '${KEY}')` : 'localStorage.clear()');
  await go(origin + '/' + hash); await until(`!!main.querySelector('h1') && !/Loading/.test(words())`); await sleep(100);
};
const redraw = async () => { draws++; await ask(`(window.was = main.firstChild, document.dispatchEvent(new Event('visibilitychange')), 1)`); await until(`window.was !== main.firstChild`); };
const press = async text => { await ask(`(button(${text}).click(), 1)`); await sleep(250); };
const pick = async (role, label, text) => { await ask(`pick(at('${role}', '${label}'), '${text}')`); await sleep(30); };
const saved = async () => { await press('/^Save/'); return posts.length === 1 && posts[0][0] === 'agents' ? posts[0][1].roles : {posts}; };
const shot = async name => { if (!shots) return; fs.mkdirSync(shots, {recursive: true}); fs.writeFileSync(path.join(shots, name + '.png'), Buffer.from((await send('Page.captureScreenshot')).data, 'base64')); };
let failed = 0;
async function check(name, body) {
  let said; try { said = await body(); } catch (error) { said = 'threw: ' + error.message.split('\n')[0]; }
  if (said !== true) failed++;
  console.log((said === true ? 'ok    ' : 'FAIL  ') + name + (said === true ? '' : '  -> ' + JSON.stringify(said)));
}
// Key order says nothing; a missing value and null do differ.
const sorted = v => v && typeof v === 'object' && !Array.isArray(v) ? Object.fromEntries(Object.keys(v).sort().map(k => [k, sorted(v[k])])) : Array.isArray(v) ? v.map(sorted) : v;
const same = (got, want) => JSON.stringify(sorted(got)) === JSON.stringify(sorted(want)) || {got, want};

// ---- AC10: runs and agents
await open('#/work/shop/T-1/runs');
await check('AC10 a run shows its harness, model, and effort', () => ask(`row_of('q-0001-r1').textContent.includes('claude-code · opus · high')`));
await check('AC10 a fallback run is marked, with its reason to read', () => ask(`(r => r.textContent.includes('codex · gpt-6-astra · low') && [...r.querySelectorAll('.pill')].some(p => p.textContent === 'fallback') && r.querySelector('.why').textContent === 'On the fallback: 2 failed starts on claude-code in a row (last run q-0001-r2)' && r.querySelector('.why').offsetHeight > 0)(row_of('q-0001-r3'))`));
await check('AC10 a value left to the harness is left out', () => ask(`(t => t.includes('claude-code') && !/claude-code ·|undefined|null/.test(t))(row_of('q-0002-r1').textContent)`));
await check('AC10 a run on the main has no mark', () => ask(`!row_of('q-0001-r1').querySelector('.why') && !/fallback/i.test(row_of('q-0001-r1').textContent)`));
await check('AC10 an older record still shows', () => ask(`(t => t.includes('plan · delivery-plan') && t.includes('done') && !/undefined|null|fallback/i.test(t))(row_of('q-0000-r1').textContent)`));
await shot('runs');
await open('#/agents');
await check('AC10 the agent list shows what the open run uses', async () => same(await ask(`[...main.querySelectorAll('a.row')].map(r => [r.querySelector('.brand').title, r.querySelector('.uses')?.textContent])`), [['claude-code', null], ['claude-code', 'claude-code'], ['codex', 'codex · seat-model']]));
await check('AC10 the side list too', async () => same(await ask(`[...document.querySelectorAll('#side .brand')].map(b => b.title)`), ['claude-code', 'claude-code', 'codex']));
await shot('agents');
await open('#/agents/shop/delivery-verify@shop');
await check('AC10 the agent page shows what the open run uses', async () => same(await ask(`[main.querySelector('.title .brand').title, main.querySelector('.title .sub').textContent]`), ['claude-code', 'claude-code · fallback · shop']));
await open('#/agents/shop/delivery-build@shop');
await check('AC10 it is the run whose terminal is shown', async () => same(await ask(`[main.querySelector('.title .brand').title, main.querySelector('.title .sub').textContent]`), ['codex', 'codex · gpt-6-mini · max · fallback · shop']));
// One agent at work on two tickets, whichever comes first in the list.
const both = [work(4, {title: 'Newer', run: run('q-0010-r1', 'build', {ticket: 't-4', runtime: 'claude-code', model: 'opus'})}), work(3, {title: 'Older', run: run('q-0009-r2', 'build', {ticket: 't-3', runtime: 'codex'})})];
for (const [order, jobs] of [['newer first', both], ['older first', [...both].reverse()]]) {
  WORK.push(...jobs);
  await open('#/agents/shop/delivery-build@shop');
  await check('AC10 the ticket is that of the terminal\'s run, ' + order, async () => same(await ask(`[main.querySelector('.title .sub').textContent, main.querySelector('.title .ref')?.getAttribute('href'), main.querySelector('.title p.green')?.textContent]`), ['codex · gpt-6-mini · max · fallback · shop', '#/work/shop/T-3', 'Working on T-3 Older']));
  WORK.splice(-2);
}

// ---- AC13: the settings
const S = '#/settings/shop';
await open(S);
await check('AC13 a fallback in place of the second-try fields', async () => same(await ask(`[[...main.querySelectorAll('.role.head span')].map(s => s.textContent), [...line('build').querySelectorAll('select, input')].map(e => e.getAttribute('aria-label'))]`), [['Role', 'Harness', 'Model', 'Effort', 'Fallback', 'Fallback model', 'Fallback effort', 'At once', ''], ['build harness', 'build model', 'build effort', 'build fallback', 'build fallback model', 'build fallback effort', 'build at once']]));
await check('AC13 none or the other harness', async () => same(await ask(`[options(at('build', 'fallback')), options(at('verify', 'fallback'))]`), [['none', 'Codex'], ['none', 'Claude Code']]));
await check('AC13 without a fallback its model and effort are off', () => ask(`at('build', 'fallback model').disabled && at('build', 'fallback effort').disabled && !at('verify', 'fallback model').disabled && !at('verify', 'fallback effort').disabled`));
await check('AC13 a saved fallback shows', async () => same(await ask(`row('verify')`), ['Codex', 'gpt-6-astra', 'low', 'Claude Code', 'my-own', 'medium', '1']));
await check('AC13 the lead gets no fallback', () => ask(`line('lead').querySelectorAll('select, input').length === 3 && !/fallback/i.test(line('lead').innerHTML)`));
await check('AC13 every cell is under its head', () => ask(`(tops => tops.every(([a, b]) => Math.abs(a - b) < 2))([...main.querySelectorAll('.role:not(.head)')].flatMap(l => [...l.children].slice(0, 9).map((c, n) => [c.getBoundingClientRect().left, main.querySelectorAll('.role.head > *')[n].getBoundingClientRect().left])))`));
await check('AC13 the whole table fits a window of 1280', () => ask(`(e => e.scrollWidth <= e.clientWidth || [e.scrollWidth, e.clientWidth])(main.querySelector('.roles'))`));
await shot('settings');
await check('AC13 a fallback with model and effort is posted', async () => { await pick('build', 'fallback', 'Codex'); await pick('build', 'fallback model', 'gpt-6-mini'); await pick('build', 'fallback effort', 'max'); await redraw(); return same([await ask(`row('build')`), await saved()], [['Claude Code', 'opus', 'high', 'Codex', 'gpt-6-mini', 'max', '3'], {build: {harness: 'claude-code', model: 'opus', effort: 'high', fallback: {harness: 'codex', model: 'gpt-6-mini', effort: 'max'}, capacity: 3}}]); });
await open(S);
await check('AC13 the model list is that of the fallback harness', async () => { await pick('build', 'fallback', 'Codex'); return same(await ask(`[options(at('build', 'fallback model')), options(at('verify', 'fallback model'))]`), [['its default', 'gpt-6-astra', 'gpt-6-mini', 'Other…'], ['its default', 'fable', 'opus', 'sonnet', 'my-own', 'Other…']]); });
await check('AC13 Other… without a name is not saved', async () => { await pick('build', 'fallback model', 'Other…'); await press('/^Save/'); return same([posts, await ask(`words().includes('build fallback model: write a name')`)], [[], true]); });
await check('AC13 Other… with a name is', async () => { await ask(`(e => { e.value = 'gpt-new'; e.dispatchEvent(new Event('input', {bubbles: true})); return 1; })([...line('build').querySelectorAll('input')].find(e => e.getAttribute('aria-label') === 'build fallback model, name'))`); await redraw(); return same((await saved()).build.fallback, {harness: 'codex', model: 'gpt-new', effort: null}); });
await open(S);
await check('AC13 changing the main harness moves the fallback and empties its model', async () => { await pick('verify', 'harness', 'Claude Code'); return same([await ask(`row('verify')`), (await saved()).verify], [['Claude Code', 'its default', 'low', 'Codex', 'its default', 'medium', '1'], {harness: 'claude-code', model: null, effort: 'low', retry_model: null, retry_effort: null, fallback: {harness: 'codex', model: null, effort: 'medium'}, capacity: 1}]); });
await open(S);
await check('AC13 without a fallback it adds none', async () => { await pick('plan', 'harness', 'Codex'); return same((await saved()).plan.fallback, null); });
await open(S);
await check('AC13 none takes the fallback away', async () => { await pick('verify', 'fallback', 'none'); return same([await ask(`[row('verify').slice(3, 6), at('verify', 'fallback model').disabled]`), (await saved()).verify.fallback], [[['none', '–', '–'], true], null]); });
await open(S);
await check('AC13 none and back again is no change', async () => { await pick('verify', 'fallback', 'none'); await pick('verify', 'fallback', 'Claude Code'); await press('/^Save/'); return same([posts, await ask(`words().includes('Nothing changed')`)], [[], true]); });
await open(S);
await check('AC13 the lead is posted without one', async () => { await pick('lead', 'model', 'fable'); return same(await saved(), {lead: {harness: 'claude-code', model: 'fable', effort: null}}); });
await open('#/settings');
await check('AC13 for every project: Set starts from the team, fallback included', async () => { await ask(`([...line('review').querySelectorAll('button')].find(b => b.textContent === 'Set').click(), 1)`); await sleep(50); return same([await ask(`row('review')`), (await saved()).review], [['Codex', 'its default', 'its default', 'Claude Code', 'its default', 'its default', '1'], {harness: 'codex', model: null, effort: null, retry_model: 'gpt-old', retry_effort: null, fallback: {harness: 'claude-code', model: null, effort: null}, capacity: 1}]); });
await open(S, false);
await check('AC13 a locked page shows it switched off', () => ask(`[...main.querySelectorAll('.role select, .role input')].length > 20 && [...main.querySelectorAll('.role select, .role input')].every(e => e.disabled)`));

// ---- AC15: the old second-try values
await open(S);
await check('AC15 no longer offered; a role that has them says so', () => ask(`!/second/i.test(main.querySelector('.role.head').textContent) && line('build').querySelector('.kept').textContent.startsWith('A second try on Claude Code uses model fable and effort max.') && line('plan').querySelector('.kept').textContent.includes('uses effort max.') && !line('verify').querySelector('.kept') && !line('lead').querySelector('.kept')`));
await check('AC15 saving another change keeps them', async () => { await pick('build', 'effort', 'low'); return same(await saved(), {build: {harness: 'claude-code', model: 'opus', effort: 'low', retry_model: 'fable', retry_effort: 'max', fallback: null, capacity: 3}}); });
await open(S);
await check('AC15 also beside a fallback', async () => { await pick('review', 'effort', 'high'); return same(await saved(), {review: {harness: 'codex', model: null, effort: 'high', retry_model: 'gpt-old', retry_effort: null, fallback: {harness: 'claude-code', model: null, effort: null}, capacity: 1}}); });
await open(S);
await check('AC15 setting a fallback removes them, and the page says so', async () => { await pick('build', 'fallback', 'Codex'); const said = await ask(`line('build').querySelector('.kept').textContent`); return same([said, Object.keys((await saved()).build).sort()], ['Saving removes the older setting for a second try.', ['capacity', 'effort', 'fallback', 'harness', 'model']]); });
await open(S);
await check('AC15 changing the harness empties the old retry model', async () => { await pick('build', 'harness', 'Codex'); return same((await saved()).build, {harness: 'codex', model: null, effort: 'high', retry_model: null, retry_effort: 'max', fallback: null, capacity: 3}); });
await check('the page threw nothing', () => same(thrown, []));

console.log(failed ? failed + ' failed' : 'all passed');
socket.close(); chrome.kill(); server.close(); server.closeAllConnections();
await sleep(500); fs.rmSync(temp, {recursive: true, force: true, maxRetries: 5});
process.exit(failed ? 1 : 0);
