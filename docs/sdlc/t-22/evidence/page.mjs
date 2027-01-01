// Drives the dashboard's own files in headless Chrome against made-up data, and
// with a built `factory` also a real hub of its own with a stand-in opener.
// Usage, from the repository root:
//   node docs/sdlc/t-22/evidence/page.mjs [web-dir] [factory-binary] [screenshot-dir]
// CHROME names another browser. Needs Node 22 or later; takes about 40 s.
// From T-17, whose checks it keeps. Added for T-22: the merge setting, the merge
// card, the mark of a merge, and with a binary two whole tickets on a hub, a
// home, and a remote of their own.
// It contacts no other hub and opens no window. Every check prints; the exit
// code is 1 when one fails.
import http from 'node:http';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {execFile, execFileSync, spawn} from 'node:child_process';
import {promisify} from 'node:util';

const web = path.resolve(process.argv[2] || 'src/web'), binary = process.argv[3] && path.resolve(process.argv[3]), shots = process.argv[4];
const CHROME = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const sleep = ms => new Promise(done => setTimeout(done, ms));
const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'page-'));
const KEY = 'ab'.repeat(32), LONG = Array.from({length: 40}, (_, n) => 'Line ' + n + ' of a long recommendation.').join('\n');

// ---- made-up data
const PROOF = {commit: 'c'.repeat(40), base: 'b'.repeat(40), checks: ['lint', 'test'], checked_at: '2026-01-04T00:00:00Z', verify: {run: 'q-0005-r1', harness: 'codex', at: '2026-01-04T00:00:00Z'}, review: {run: 'q-0006-r1', harness: 'codex', at: '2026-01-04T00:00:00Z'}, risks: [{phase: 'define', value: 'low'}], minor: [{id: 'm1', title: 'A <i>small</i> thing'}]};
let note, asks, posts, refuse, unlocking, merging, merge, marks, slow, draws = 0;
function reset() {
  note = null; posts = []; refuse = null; unlocking = {opened: 'now'}; slow = 0;
  merging = {choice: null, now: 'ask', by: 'file', at: null, why: null};
  merge = {question: 'q-6', commit: 'c'.repeat(40), changed: false, pull_request: 'https://example.invalid/pull/6', cases: [{kind: 'every-merge'}, {kind: 'protected-path', about: ['ci/<b>run</b>.sh', 'Cargo.toml']}, {kind: 'human-risk', about: ['high']}, {kind: 'tries', about: ['build']}], proof: PROOF};
  const mark = (name, more) => ({ticket: 't-8', mark: name, step: true, commit: 'c'.repeat(40), merged: 'd'.repeat(40), at: '2026-02-01T00:00:00Z', judged: {now: {merge: 'proven', by: 'person', at: '2026-01-05T00:00:00Z'}, cases: [], approval: null}, proof: PROOF, ...more});
  marks = {8: mark('alone'), 10: mark('outside', {step: false}), 11: mark('approved', {judged: {now: {merge: 'ask', by: 'file'}, cases: [], approval: {by: 'casey', at: '2026-01-06T00:00:00Z', commit: 'c'.repeat(40), question: 'q-9'}}})};
  asks = {1: [{id: 'a', question: 'Which colour?', recommendation: 'Blue, as elsewhere.'}],
    2: [{id: 'a', question: 'Keep the old name?', recommendation: 'Yes, keep it.'}, {id: 'b', question: 'Drop the flag?', recommendation: 'No.\r\nIt is used.'}],
    3: [{id: 'a', question: 'Is this right?'}], 4: [{id: 'a', question: 'Long?', recommendation: LONG}]};
}
reset();
const work = (n, more) => ({instance: 'shop', ticket: 'T-' + n, title: 'Ticket ' + n, state: 'blocked', repo: '/srv/shop', column: 'human', activity: 'waiting', since: '2026-01-01T00:00:00Z', attempts: 1, created_at: '2026-01-01T00:00:00Z', ...more});
const WORK = [1, 2, 3, 4].map(n => work(n)).concat(work(9, {column: 'proposed', state: 'proposed'}), work(5, {column: 'build', state: 'active'}), work(6, {title: 'Six <b>bold</b>'}), [8, 10, 11].map(n => work(n, {column: 'done', state: 'done'})));
// One question as `/api/questions` and `/api/ticket` give it.
const question = n => ({id: 'q-' + n, instance: 'shop', ticket: n === 7 ? null : 'T-' + n, summary: n === 7 ? 'No ticket' : 'A question', phase: 'answer', created_at: '2026-01-01T00:00:00Z', reason: n === 6 ? 'The ticket is ready to merge, and the merge needs you.' : 'The define step is blocked and waits for your answer.', finding: null, body: null, file: null, status_summary: null, findings: [], step: n === 7 ? null : n === 6 ? 'ship' : 'define', questions: asks[n] || [], note: n === 6 ? note : null, looking: false, merge: n === 6 ? merge : null});
const types = {'.js': 'text/javascript', '.css': 'text/css', '.html': 'text/html'};
const server = http.createServer((req, res) => {
  const url = new URL(req.url, 'http://x'), at = url.pathname;
  const json = (body, code = 200) => { res.writeHead(code, {'Content-Type': 'application/json'}); res.end(JSON.stringify(body)); };
  if (req.method === 'POST') {
    let text = '';
    req.on('data', part => text += part).on('end', () => {
      posts.push([at.replace('/api/do/', ''), JSON.parse(text)]);
      if (at === '/api/do/unlock') return unlocking.error ? json(unlocking, 500) : json(unlocking);
      if (refuse) return json({error: refuse}, 403);
      if (at === '/api/do/merging') return setTimeout(() => { const {to} = JSON.parse(text); merging = {...merging, choice: to === 'file' ? null : to, now: to === 'proven' ? 'proven' : 'ask', by: to === 'file' ? 'file' : 'person', at: to === 'file' ? null : '2026-01-05T00:00:00Z'}; json({project: 'shop', to, waited_for: slow ? ['T-5'] : []}); }, slow);
      json({ticket: 'T-1'});
    });
    return;
  }
  if (at === '/api/board') return json({generated_at: Date.now(), machine: 'example ' + draws, attention: [1, 2, 3, 4, 6].map(n => ({id: 'q-' + n, ticket: 't-' + n, destination: 'human@shop', summary: 'A question', created_at: '2026-01-01T00:00:00Z'})).concat({id: 'q-7', ticket: null, destination: 'human@shop', summary: 'No ticket', created_at: '2026-01-01T00:00:00Z'}), proposals: [{instance: 'shop', ticket: 'T-9'}], events: [], dispatcher: null, instances: [{name: 'shop', status: 'running', cwd: '/srv/shop', spec: 'sdlc-factory', seats: []}]});
  if (at === '/api/questions') return json({questions: [1, 2, 3, 4, 6, 7].map(question)});
  if (at === '/api/work') return json({work: WORK});
  if (at === '/api/projects') return json({teams: [], projects: [{name: 'shop', merging}]});
  if (at === '/api/merged') return json({merged: Array.from({length: 10}, (_, n) => ({instance: 'shop', ticket: n ? 'T-' + (100 + n) : 'T-8', title: 'Done ' + n, mark: n === 1 ? 'outside' : 'alone', at: '2026-01-0' + (9 - Math.min(n, 8)) + 'T00:00:00Z'}))});
  if (at === '/api/machines') return json({machines: []});
  if (at === '/api/agents') return json({defaults: {}, projects: {shop: {team: 'sdlc-factory', roles: []}}, models: {}, efforts: [], max_at_once: 10});
  if (at === '/api/ticket') {
    const ref = url.searchParams.get('ticket'), n = ref.slice(2);
    if (n === '6') return json({work: WORK.find(w => w.ticket === ref), text: '# x', runs: [], history: [], gates: [], verdicts: {}, files: [], status: {phase: 'ship', status: 'blocked', questions: []}, questions: [question(6)], merge, merged: null});
    if (marks[n]) return json({work: WORK.find(w => w.ticket === ref), text: '# x', runs: [], history: [], gates: [], verdicts: {}, files: [], status: {phase: 'ship', status: 'pass'}, questions: [], merge: null, merged: marks[n]});
    return json({work: WORK.find(w => w.ticket === ref), text: '# x', runs: [], history: [], gates: [], verdicts: {}, files: ['spec.md'], status: {phase: 'define', status: 'blocked', questions: asks[n] || []}, questions: asks[n] ? [question(+n)] : []});
  }
  if (at === '/api/artifact') { res.writeHead(200, {'Content-Type': 'text/plain'}); return res.end('# The file'); }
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
let last = 0, dialogs = [], accept = true; const waiting = new Map();
const cdp = (method, params = {}, sessionId) => new Promise((done, fail) => { waiting.set(++last, got => got.error ? fail(new Error(method + ': ' + got.error.message)) : done(got.result)); socket.send(JSON.stringify({id: last, method, params, sessionId})); });
socket.addEventListener('message', event => {
  const got = JSON.parse(event.data);
  if (waiting.has(got.id)) { waiting.get(got.id)(got); waiting.delete(got.id); }
  if (got.method === 'Page.javascriptDialogOpening') { dialogs.push(got.params.message); cdp('Page.handleJavaScriptDialog', {accept}, got.sessionId); }
});
const HELPERS = `
  const main = document.getElementById('main');
  const card = ref => [...main.querySelectorAll('.card')].find(c => c.querySelector('.row .ref')?.textContent === ref);
  const button = (words, within = main) => [...(within || main).querySelectorAll('button')].find(b => b.textContent === words);
  const answer = n => card('T-' + n).querySelector('textarea');
  const words = () => main.textContent;`;
async function tab(url) {
  const {targetId} = await cdp('Target.createTarget', {url: 'about:blank'}), {sessionId} = await cdp('Target.attachToTarget', {targetId, flatten: true});
  const send = (method, params) => cdp(method, params, sessionId);
  await send('Page.enable'); await send('Emulation.setFocusEmulationEnabled', {enabled: true}); await send('Emulation.setDeviceMetricsOverride', {width: 1280, height: 900, deviceScaleFactor: 1, mobile: false});
  const run = async code => { const got = await send('Runtime.evaluate', {expression: `(() => { ${HELPERS}; return (${code}); })()`, returnByValue: true}); if (got.exceptionDetails) throw new Error(got.exceptionDetails.exception.description); return got.result.value; };
  const press = async code => {
    const at = await run(`(e => { e.scrollIntoView({block: 'center'}); const b = e.getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; })(${code})`);
    for (const type of ['mousePressed', 'mouseReleased']) { await send('Input.dispatchMouseEvent', {type, x: at[0], y: at[1], button: 'left', clickCount: 1}); await sleep(40); }
    await sleep(200);
  };
  const until = async (code, ms = 6000) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(50)) if (await run(code).catch(() => false)) return true; return 'not within ' + ms + ' ms: ' + code; };
  // Loaded, and drawn with its details.
  const go = async (to, blank) => { await send('Page.navigate', {url: to}); await sleep(50); await until(`document.readyState === 'complete'` + (blank ? '' : ` && !!main.querySelector('h1') && !/Loading/.test(words())`)); if (!blank) await sleep(150); };
  const redraw = async () => { draws++; await run(`(window.was = main.querySelector('.card'), document.dispatchEvent(new Event('visibilitychange')), 1)`); const drawn = await until(`window.was !== main.querySelector('.card')`); if (drawn !== true) throw new Error('the page was not drawn again'); };
  const shot = async name => { if (!shots) return; fs.mkdirSync(shots, {recursive: true}); fs.writeFileSync(path.join(shots, name + '.png'), Buffer.from((await send('Page.captureScreenshot')).data, 'base64')); };
  if (url) await go(url);
  return {send, run, press, go, until, redraw, shot, write: text => send('Input.insertText', {text}), close: () => cdp('Target.closeTarget', {targetId})};
}
const one = await tab();
const open = async (hash, unlocked = true) => { dialogs = []; accept = true; await one.go(origin + '/nothing', true); await one.run(unlocked ? `localStorage.setItem('factory-key', '${KEY}')` : 'localStorage.clear()'); await one.go(origin + '/' + hash); };
let failed = 0;
async function check(name, body) {
  let said; try { said = await body(); } catch (error) { said = 'threw: ' + error.message.split('\n')[0]; }
  if (said !== true) failed++;
  console.log((said === true ? 'ok    ' : 'FAIL  ') + name + (said === true ? '' : '  -> ' + JSON.stringify(said)));
}
const same = (got, want) => JSON.stringify(got) === JSON.stringify(want) || {got, want};
const {run, press, write, redraw, shot} = one;

// ---- a project with a question, a proposal, and a file on a ticket branch
function seed(home, repo, env) {
  const put = (file, text) => { fs.mkdirSync(path.dirname(file), {recursive: true}); fs.writeFileSync(file, typeof text === 'string' ? text : JSON.stringify(text)); };
  const git = (...args) => execFileSync('git', ['-C', repo, '-c', 'user.name=Page', '-c', 'user.email=page@example.invalid', ...args], {env, stdio: 'ignore'});
  const commit = words => { git('add', 'docs'); git('commit', '-m', words); }, at = new Date().toISOString(), folder = path.join(home, 'instances/shop');
  fs.mkdirSync(repo, {recursive: true}); git('init', '-b', 'main');
  put(path.join(repo, 'docs/sdlc/config.json'), {base_branch: 'main', artifact_dir: 'docs/sdlc', tracker: 'local'}); commit('base');
  git('checkout', '-b', 't-1'); put(path.join(repo, 'docs/sdlc/t-1/spec.md'), '# The file\n');
  put(path.join(repo, 'docs/sdlc/t-1/status.json'), {ticket: 't-1', phase: 'define', status: 'blocked', next: 'human', questions: [{id: 'a', question: 'Which colour?', recommendation: 'Blue.'}]}); commit('ticket');
  git('checkout', 'main');
  put(path.join(folder, 'instance.json'), {name: 'shop', spec_name: 'sdlc-factory', spec_ref: 'builtin:sdlc-factory', cwd: repo, host: 'example', created_at: at, updated_at: at, status: 'running', paused: true, seats: []});
  for (const [id, state] of [['t-1', 'blocked'], ['t-2', 'proposed']]) put(path.join(folder, 'tickets', id + '.json'), {id, title: 'Ticket ' + id, state, repo, created_at: at, updated_at: at});
  put(path.join(folder, 'queue.json'), {next_id: 2, items: [{id: 'q-0001', ticket: 't-1', summary: 'A question', status: 'queued', destination: 'human@shop', created_at: at, updated_at: at}]});
}

// ---- a real hub, for each place its own: one opens one page in 30 seconds
async function realHub(place, n) {
  const root = path.join(temp, 'hub-' + n), home = path.join(root, 'home'), bin = path.join(root, 'bin'), calls = path.join(root, 'calls'), log = path.join(root, 'log');
  for (const dir of [home, bin, path.join(root, 'user')]) fs.mkdirSync(dir, {recursive: true});
  const program = (name, text) => fs.writeFileSync(path.join(bin, name), '#!/bin/sh\n' + text, {mode: 0o755});
  for (const name of ['open', 'xdg-open']) program(name, `echo "$@" >>'${calls}'\ncat "$1"\n`);
  program('quiet', `[ "$2" = 'exec sh -s' ] || exec /bin/sh "$@"\ncat >/dev/null\necho '@factory@ end'\n`);
  const at = await new Promise(done => { const s = http.createServer().listen(0, '127.0.0.1', () => { const {port} = s.address(); s.close(() => done(port)); }); });
  const out = fs.openSync(log, 'a'), env = {PATH: bin + ':' + process.env.PATH, HOME: path.join(root, 'user'), FACTORY_HOME: home, FACTORY_CLAUDE_SKILLS_DIR: path.join(root, 's1'), FACTORY_AGENTS_SKILLS_DIR: path.join(root, 's2'), SHELL: path.join(bin, 'quiet'), GIT_CONFIG_NOSYSTEM: '1', GIT_CONFIG_GLOBAL: '/dev/null'};
  seed(home, path.join(root, 'repo'), env);
  const hub = spawn(binary, ['serve', '--port', String(at)], {env, stdio: ['ignore', out, out]}), base = 'http://127.0.0.1:' + at + '/';
  try {
    for (let i = 0; i < 300; i++) { try { await fetch(base + 'healthz'); break; } catch { await sleep(100); } }
    const asker = await tab(); await asker.go(base + place);
    // On the page itself, once it shows what it is about.
    const [ready, offered] = [await asker.until(place.includes('/files/') ? `words().includes('The file')` : `!!main.querySelector('h1')`), await asker.until(`!!button('Unlock')`)];
    if (ready !== true || offered !== true) return {ready, offered};
    await asker.press(`button('Unlock')`);
    for (let i = 0; i < 100 && !fs.existsSync(calls); i++) await sleep(50);
    await sleep(100);
    const [file, more] = fs.readFileSync(calls, 'utf8').trim().split('\n'), key = fs.readFileSync(path.join(home, 'state/page.key'), 'utf8');
    const opened = await tab(); await opened.go('file://' + file);
    await opened.until(`location.hash === '${place}'`);
    const got = await opened.run(`[location.origin + '/', location.hash, localStorage.getItem('factory-key') === '${key}', !!button('Unlock')]`);
    const seen = (await opened.send('Page.getNavigationHistory')).entries.map(e => e.url);
    const follows = await asker.until(`!button('Unlock')`);
    const leaks = [fs.readFileSync(log, 'utf8'), seen.join(), file].map(text => text.includes(key));
    return same([got, more, seen.filter(u => u.startsWith('http')), follows, leaks], [[base, place, true, false], undefined, [base + place], true, [false, false, false]]);
  } finally { hub.kill(); }
}
const hubs = binary ? ['#/needs', '#/new/shop', '#/settings/shop', '#/work/shop/T-1/files/spec.md'].map((place, n) => check('AC1 one click on a real hub, ' + place, () => realHub(place, n))) : [];

// ---- cards
const SHAPE = `[...main.querySelectorAll('.card')].filter(c => c.querySelector('.pill')).map(c => [c.querySelector('.pill').textContent, [...c.querySelectorAll('textarea, .actions button')].map(e => e.tagName + ' ' + (e.placeholder || e.textContent))])`;
for (const hash of ['#/needs', '#/work/shop/T-1', '#/work/shop/T-9']) {
  reset(); await open(hash); const on = await run(SHAPE);
  await check('unlocked cards can be used, ' + hash, () => run(`[...main.querySelectorAll('textarea, .actions button')].length > 0 && [...main.querySelectorAll('textarea, .actions button')].every(e => !e.disabled)`));
  await open(hash, false);
  await check('AC13 AC14 locked cards have the same controls, ' + hash, async () => same(await run(SHAPE), on));
  await check('AC13 AC14 all are switched off, no command, ' + hash, () => run(`[...main.querySelectorAll('.card')].filter(c => c.querySelector('.pill') && c.querySelector('.ref')).every(c => !c.querySelector('.cmd') && c.querySelector('button') && [...c.querySelectorAll('textarea, button')].every(e => e.disabled))`));
  await shot('locked' + hash.replace(/\W+/g, '-'));
}
await open('#/needs', false);
await check('Edge: a question without a ticket keeps its command', () => run(`words().includes('queue show q-7')`));

// ---- the notice
for (const hash of ['#/needs', '#/new/shop', '#/add', '#/machines', '#/settings/shop', '#/work/shop/T-1', '#/work/shop/T-9', '#/work/shop/T-1/files', '#/work/shop/T-1/files/spec.md', '#/work/shop/T-5/files/spec.md']) {
  await open(hash, false);
  await check('AC2 notice, ' + hash, () => run(`!!button('Unlock') && !button('Unlock').disabled && /nothing can be changed/i.test(words()) && !/hidden/i.test(words()) && [...main.querySelectorAll('.cmd code')].some(c => c.textContent === 'factory open --print') || words().slice(0, 300)`));
}
for (const n of [1, 5]) {
  reset(); await open('#/work/shop/T-' + n + '/files/spec.md', false); await shot('locked-file-' + n);
  await check('AC1 Unlock beside a file, ticket ' + (n === 1 ? 'with' : 'without') + ' a question', async () => { const file = await run(`words().includes('The file')`); await press(`button('Unlock')`); return same([file, posts], [true, [['unlock', {place: '#/work/shop/T-' + n + '/files/spec.md'}]]]); });
  await open('#/work/shop/T-' + n + '/files/spec.md');
  await check('unlocked, a file page has no notice, ticket ' + n, () => run(`words().includes('The file') && !button('Unlock')`));
}
await open('#/projects');
await check('AC2 after an action was refused as locked', async () => { refuse = 'locked'; await press(`button('Pause')`); refuse = null; return run(`!!button('Unlock') && !/factory open(?! --print)/.test(words()) || words().slice(0, 300)`); });
await check('AC3 what a click that worked says', async () => { await press(`button('Unlock')`); return run(`/unlocked page was opened in the default browser of the computer the factory runs on/i.test(words()) || words().slice(0, 400)`); });
reset(); unlocking = {error: 'No browser could be opened. Run \`factory open\`.'}; await open('#/new/shop', false);
await check('AC4 no browser: the page says so, and Unlock can be clicked again', async () => { await press(`button('Unlock')`); const said = await run(`words().includes('No browser could be opened') && !button('Unlock').disabled`); await press(`button('Unlock')`); return same([said, posts], [true, [['unlock', {place: '#/new/shop'}], ['unlock', {place: '#/new/shop'}]]]); });

// ---- the answer
reset(); await open('#/needs');
await check('AC15 offered only where the recommendation is', () => run(`[1, 2, 3, 4].map(n => !!button('Edit the recommendation', card('T-' + n))).join() === 'true,true,false,true' && !!button('Go with the recommendation', card('T-1'))`));
await check('AC15 one question: the recommendation alone, focus, nothing sent', async () => { await press(`button('Edit the recommendation', card('T-1'))`); return same([await run(`[answer(1).value, document.activeElement === answer(1)]`), posts, dialogs], [['Blue, as elsewhere.', true], [], []]); });
const BOTH = 'Keep the old name?\nYes, keep it.\n\nDrop the flag?\nNo.\nIt is used.';
await check('AC15 several questions: each with its answer', async () => { await press(`button('Edit the recommendation', card('T-2'))`); return same(await run(`answer(2).value`), BOTH); });
await check('AC16 the same text again asks nothing', async () => { dialogs = []; await press(`button('Edit the recommendation', card('T-2'))`); return same([dialogs, await run(`answer(2).value`)], [[], BOTH]); });
await check('AC16 refusing keeps the text', async () => { accept = false; await run(`(answer(1).focus(), answer(1).setSelectionRange(0, 0), 1)`); await write('Mine. '); await press(`button('Edit the recommendation', card('T-1'))`); return same([dialogs.length, await run(`answer(1).value`)], [1, 'Mine. Blue, as elsewhere.']); });
await check('AC16 agreeing replaces it', async () => { accept = true; await press(`button('Edit the recommendation', card('T-1'))`); return same([dialogs.length, await run(`answer(1).value`)], [2, 'Blue, as elsewhere.']); });
await check('AC16 blank space is replaced without asking', async () => { dialogs = []; await run(`(answer(1).focus(), answer(1).select(), 1)`); await write('  \n '); await press(`button('Edit the recommendation', card('T-1'))`); return same([dialogs, await run(`answer(1).value`)], [[], 'Blue, as elsewhere.']); });
await check('AC18 only blank space is not sent', async () => { await run(`(answer(3).focus(), 1)`); await write(' \n '); await press(`button('Send my answer', card('T-3'))`); return same([posts, await run(`/write an answer first/i.test(card('T-3').textContent)`)], [[], true]); });
await check('AC18 sent unchanged, ends included', async () => { await run(`(answer(3).focus(), answer(3).select(), 1)`); await write('  Yes.\n\n'); await redraw(); await press(`button('Send my answer', card('T-3'))`); return same(posts, [['answer', {project: 'shop', ticket: 'T-3', question: 'q-3', text: '  Yes.\n\n'}]]); });
await check('AC18 the recommendation is sent as today, whatever the field holds', async () => { posts = []; await press(`button('Go with the recommendation', card('T-2'))`); return same(posts, [['answer', {project: 'shop', ticket: 'T-2', question: 'q-2', text: asks[2].map(q => q.question + ' Go with the recommendation: ' + q.recommendation).join('\n')}]]); });
await shot('unlocked-needs');
for (const focused of [true, false]) await check('AC17 a redraw keeps text, selection, scroll, and height' + (focused ? '' : ', field without focus'), async () => {
  reset(); await open('#/needs'); await press(`button('Edit the recommendation', card('T-4'))`);
  await run(`(answer(4).style.height = '260px', answer(4).setSelectionRange(${focused ? "5, 50, 'backward'" : '7, 7'}), answer(4).scrollTop = 300, ${focused ? '' : 'answer(4).blur(),'} window.earlier = answer(4), 1)`);
  await redraw(); await redraw();
  return same(await run(`(a => [a !== window.earlier, a.value.length, document.activeElement === a, a.scrollTop, a.offsetHeight, a.selectionStart, a.selectionEnd].concat(${focused} ? a.selectionDirection : []))(answer(4))`), [true, LONG.length, focused, 300, 260].concat(focused ? [5, 50, 'backward'] : [7, 7]));
});
await check('AC17 a redraw keeps the selection of each answer', async () => {
  reset(); await open('#/needs'); await press(`button('Edit the recommendation', card('T-4'))`);
  await run(`(answer(4).setSelectionRange(5, 50, 'backward'), answer(3).focus(), 1)`); await write('Mine, too.'); await run(`(answer(3).setSelectionRange(2, 4, 'forward'), 1)`);
  await redraw(); await redraw();
  return same(await run(`[4, 3].map(n => [answer(n).selectionStart, answer(n).selectionEnd, answer(n).selectionDirection]).concat(document.activeElement === answer(3))`), [[5, 50, 'backward'], [2, 4, 'forward'], true]);
});
await check('AC17 news does not end a drag of the corner', async () => {
  reset(); await open('#/needs');
  const [x, y] = await run(`(e => { e.scrollIntoView({block: 'center'}); window.earlier = e; const b = e.getBoundingClientRect(); return [b.right - 5, b.bottom - 5]; })(answer(3))`);
  const mouse = (type, by) => one.send('Input.dispatchMouseEvent', {type, x, y: y + by, button: 'left', buttons: type === 'mouseReleased' ? 0 : 1, clickCount: 1});
  await mouse('mousePressed', 0); await mouse('mouseMoved', 20); draws++; await run(`(document.dispatchEvent(new Event('visibilitychange')), 1)`); await sleep(400);
  const held = await run(`answer(3) === window.earlier`); await mouse('mouseMoved', 100); await mouse('mouseReleased', 100);
  const height = await run(`answer(3).offsetHeight`); await redraw();
  return same([held, height > 150, await run(`answer(3).offsetHeight`)], [true, true, height]);
});

// ---- several pages of one browser
await check('AC3 the message stays when the page that asked unlocks too', async () => {
  reset(); await open('#/new/shop', false); await press(`button('Unlock')`);
  const other = await tab(origin + '/#key=' + KEY + '&place=/new/shop');
  const done = await one.until(`!!button('Create ticket')`), told = await run(`/unlocked page was opened/i.test(words()) && !button('Unlock')`); await other.close();
  return same([done, told], [true, true]);
});
await check('AC5 another page gets the key: this one unlocks in place', async () => {
  reset(); await open('#/needs'); await run(`(answer(3).focus(), 1)`); await write('half an ans'); refuse = 'locked'; await press(`button('Approve', card('T-9'))`); refuse = null;
  const before = await run(`[answer(3).disabled, answer(3).value]`); await run('(window.stays = 1)');
  const other = await tab(origin + '/#key=' + KEY + '&place=/new/shop'); await other.until(`location.hash === '#/new/shop'`);
  const done = await one.until(`!answer(3).disabled`), after = await run(`[answer(3).value, location.hash, window.stays, !!button('Unlock'), /nothing was changed/i.test(words())]`);
  const there = await other.run(`[location.hash, !!button('Create ticket')]`); await other.close();
  return same([before, done, after, there], [[true, 'half an ans'], true, ['half an ans', '#/needs', 1, false, false], ['#/new/shop', true]]);
});
await check('AC5 text selected on the page does not hold back the unlock, only other news', async () => {
  reset(); await open('#/needs', false); await run(`(getSelection().selectAllChildren(main.querySelector('h1')), window.earlier = answer(3), 1)`);
  draws++; await run(`(document.dispatchEvent(new Event('visibilitychange')), 1)`); await sleep(500);
  const before = await run(`[answer(3) === window.earlier, String(getSelection()).length > 0, !!button('Unlock')]`);
  const other = await tab(origin + '/#key=' + KEY + '&place=/new/shop'), done = await one.until(`!answer(3).disabled && !button('Unlock')`); await other.close();
  return same([before, done], [[true, true, true], true]);
});

// ---- merges
const setting = `main.querySelector('.card .issues')`;
await check('A2 the setting: three choices, what is in effect and by whom', async () => {
  reset(); await open('#/projects');
  const at = await run(`[[...${setting}.querySelectorAll('button')].map(b => b.textContent + ' ' + b.getAttribute('aria-pressed')), /When a ticket is ready to merge: Ask me first · the project's file says so/.test(${setting}.textContent), /asked in any case/.test(${setting}.textContent)]`);
  await shot('setting');
  return same(at, [['Ask me first false', 'Merge it when it is proven false', "As the project's file says true"], true, true]);
});
await check('A2 a choice is sent, shown with its time, and pressed', async () => {
  await press(`button('Merge it when it is proven')`); await one.until(`/chosen by a person/.test(words())`);
  return same([posts, dialogs.length, await run(`[button('Merge it when it is proven').getAttribute('aria-pressed'), /ready to merge: Merge it when it is proven · chosen by a person/.test(${setting}.textContent), !!${setting}.querySelector('.when').title]`)], [[['merging', {project: 'shop', to: 'proven'}]], 1, ['true', true, true]]);
});
await check('A2 A15 while a merge is waited for it says so, then names the ticket', async () => {
  slow = 1200; await press(`button('Ask me first')`); const during = await run(`/A merge under way ends first/.test(words()) && button('Ask me first').disabled`);
  const after = await one.until(`/A merge of T-5 was under way and ended first/.test(words())`); return same([during, after], [true, true]);
});
await check('A2 why it asks', async () => {
  reset(); merging.why = 'main has no docs/sdlc/config.json'; await open('#/projects');
  return run(`/You are asked first: main has no docs/.test(words())`);
});
await check('A2 locked: all of it shown, nothing to change', async () => {
  await open('#/projects', false); return run(`!${setting}.querySelector('button') && /ready to merge: Ask me first/.test(words()) && /asked in any case/.test(words())`);
});
for (const hash of ['#/needs', '#/work/shop/T-6']) {
  await check('A9 the card shows cases, commit, pull request, proof, ' + hash, async () => {
    reset(); await open(hash); await shot('merge' + hash.replace(/\W+/g, '-'));
    return same(await run(`(c => [[...c.querySelectorAll('.cases li')].map(l => l.textContent), c.querySelector('code').title, c.querySelector('a.blue').href, /Checks.*lint, test passed/.test(c.textContent), /Verified.*passed by Codex · q-0005-r1/.test(c.textContent), /Minor findings1 open finding/.test(c.textContent), !!c.querySelector('b, i')])(card('T-6'))`),
      [['You are asked before every merge', 'It changes a protected path: ci/<b>run</b>.sh, Cargo.toml', 'Its risk is kept for people: high', 'A step used up its tries: build'], 'c'.repeat(40), 'https://example.invalid/pull/6', true, true, true, false]);
  });
  await check('A10 Merge it is the main button and sends what is drawn, ' + hash, async () => {
    const main = await run(`[...card('T-6').querySelectorAll('button.main')].map(b => b.textContent)`), other = await run(`[!!button('Go with the recommendation', card('T-6')), /does not approve the merge/.test(card('T-6').textContent)]`);
    await press(`button('Merge it', card('T-6'))`); return same([main, other, posts], [['Merge it'], [false, true], [['approve-merge', {project: 'shop', ticket: 'T-6', question: 'q-6', commit: 'c'.repeat(40)}]]]);
  });
}
await check('A10 an answer in words is an answer, no approval', async () => {
  reset(); await open('#/needs'); await run(`(answer(6).focus(), 1)`); await write('Wait for Monday.'); await press(`button('Send my answer', card('T-6'))`);
  return same(posts, [['answer', {project: 'shop', ticket: 'T-6', question: 'q-6', text: 'Wait for Monday.'}]]);
});
await check('A11 the card says that the code changed since they approved, and is drawn again for other cases', async () => {
  reset(); await open('#/needs'); const before = await run(`/code changed since you approved/.test(card('T-6').textContent)`);
  merge = {...merge, changed: true, cases: [{kind: 'human-risk', about: ['high']}]}; await run(`(document.dispatchEvent(new Event('visibilitychange')), 1)`);
  return same([before, await one.until(`/code changed since you approved/.test(card('T-6').textContent) && card('T-6').querySelectorAll('.cases li').length === 1`)], [false, true]);
});
for (const hash of ['#/needs', '#/work/shop/T-6']) await check('T-20 the reason and the lead\'s note are on the merge card, without its buttons: ' + hash, async () => {
  reset(); note = {seat: 'control-lead@shop', text: 'Look <b>first</b>.', recommendation: 'Merge it on Monday.', at: '2026-01-01T00:00:00Z'}; await open(hash);
  return same(await run(`(c => [/ready to merge, and the merge needs you/.test(c.textContent), c.textContent.includes('Look <b>first</b>.'), c.textContent.includes('Merge it on Monday.'), !!c.querySelector('b'), !!button('Go with the recommendation', c), !!button('Edit the recommendation', c), !!button('Merge it', c)])(card('T-6'))`), [true, true, true, false, false, false, true]);
});
await check('A9 a pull request that is no https address is no link', async () => { reset(); merge.pull_request = 'javascript:alert(1)'; await open('#/needs'); return run(`!card('T-6').querySelector('a.blue')`); });
await check('A19 merged without a person: said, with commits, proof, and whose setting', async () => {
  reset(); await open('#/work/shop/T-8'); await shot('mark');
  return run(`/Merged without a person/.test(words()) && /Allowed by the choice "Merge it when it is proven", made/.test(words()) && [...main.querySelectorAll('.fact + .text code')].map(c => c.title[0]).join('') === 'cd' && /Reviewedpassed by Codex · q-0006-r1/.test(words()) && /Riskdefine: low/.test(words()) && /m1 A <i>small<\\/i> thing/.test(words())`);
});
await check('A19 approved: by whom and when', async () => { await open('#/work/shop/T-11'); return run(`/Approved by casey, .*2026/.test(words()) && !/without a person/.test(words())`); });
await check('A21 merged outside the factory', async () => { await open('#/work/shop/T-10'); return run(`/Merged outside the factory, no approval on record/.test(words())`); });
await check('A20 Home lists eight, newest first, then all; each leads to its ticket', async () => {
  await open('#/home'); await shot('home'); const rows = `[...main.querySelectorAll('.card.alone a.row')]`;
  const first = await run(`[${rows}.length, ${rows}[0].getAttribute('href'), ${rows}[1].querySelector('.pill').textContent, !!${rows}[0].querySelector('.pill')]`);
  await press(`button('Show all 10')`); return same([first, await run(`${rows}.length`)], [[8, '#/work/shop/T-8', 'outside the factory', false], 10]);
});

// ---- whole tickets on a real hub, with a home, a repository, and a remote of their own
const later = promisify(execFile);
async function realTicket(name, body) {
  const root = path.join(temp, 'real-' + name), home = path.join(root, 'home'), at = dir => path.join(root, dir);
  const env = {PATH: process.env.PATH, HOME: at('user'), USER: 'casey', FACTORY_HOME: home, FACTORY_INSTANCE: 'demo', FACTORY_TMUX: '0', FACTORY_CLAUDE_SKILLS_DIR: at('s1'), FACTORY_AGENTS_SKILLS_DIR: at('s2'), FACTORY_GH_BIN: '/nonexistent', TMUX_TMPDIR: root, ...Object.fromEntries(['AUTHOR', 'COMMITTER'].flatMap(who => [['GIT_' + who + '_NAME', 'Page'], ['GIT_' + who + '_EMAIL', 'page@example.invalid']]))};
  for (const dir of [home, at('user'), at('seed'), at('remote.git')]) fs.mkdirSync(dir, {recursive: true});
  const git = async (dir, ...args) => (await later('git', ['-C', at(dir), ...args], {env})).stdout.trim();
  const factory = async (seat, ...args) => (await later(binary, args, {env: seat ? {...env, FACTORY_SEAT: seat} : env, cwd: root})).stdout.trim();
  const json = async (...args) => JSON.parse(await factory(null, '--json', ...args)), put = (file, text) => { fs.mkdirSync(path.dirname(at(file)), {recursive: true}); fs.writeFileSync(at(file), typeof text === 'string' ? text : JSON.stringify(text)); };
  await git('remote.git', 'init', '-q', '--bare', '-b', 'main'); await git('seed', 'init', '-q', '-b', 'main');
  put('seed/docs/sdlc/config.json', {commands: {test: 'true'}, gates: {merge: 'human'}}); await git('seed', 'add', '-A'); await git('seed', 'commit', '-qm', 'seed'); await git('seed', 'push', '-q', at('remote.git'), 'main');
  for (const clone of ['repo', 'work']) await later('git', ['clone', '-q', at('remote.git'), at(clone)], {env});
  const SEATS = {lead: 'control', triage: 'intake', define: 'delivery', plan: 'delivery', build: 'delivery', verify: 'assurance', review: 'assurance', ship: 'delivery'}, seat = role => SEATS[role] + '-' + role + '@demo', stamp = new Date().toISOString();
  put('home/instances/demo/instance.json', {name: 'demo', spec_name: 'sdlc-factory', spec_ref: 'builtin:sdlc-factory', cwd: at('repo'), host: 'example', created_at: stamp, updated_at: stamp, status: 'running', seats: Object.keys(SEATS).map(role => ({address: seat(role), pod: SEATS[role], member: role, role, runtime: ['verify', 'review'].includes(role) ? 'codex' : 'claude-code', cwd: '.', session: 'x-' + role, startup_path: 'startup.md', status: 'running'}))});
  put('home/config.json', {daemon: {poll_seconds: 1}});
  const port = await new Promise(done => { const s = http.createServer().listen(0, '127.0.0.1', () => { const {port} = s.address(); s.close(() => done(port)); }); });
  await factory(null, 'skills', 'install');
  const hub = spawn(binary, ['serve', '--port', String(port)], {env, stdio: 'ignore'}), base = 'http://127.0.0.1:' + port + '/';
  try {
    for (let i = 0; i < 300; i++) { try { await fetch(base + 'healthz'); break; } catch { await sleep(100); } }
    await fetch(base + 'api/do/project', {method: 'POST', headers: {'Content-Type': 'application/json', 'X-Factory-Key': 'none'}, body: '{}'});
    const page = await tab(base + '#key=' + fs.readFileSync(at('home/state/page.key'), 'utf8') + '&place=/projects');
    const open = async destination => (await json('queue', 'list')).find(item => item.destination === destination && item.status === 'queued');
    const due = async destination => { for (const end = Date.now() + 60000; Date.now() < end; await sleep(200)) { const item = await open(destination); if (item) return item; } throw new Error('nothing for ' + destination); };
    const push = async (status, files = {}) => {
      await git('work', 'fetch', '-q', 'origin'); const there = await git('work', 'ls-remote', '--heads', 'origin', 't-1'); await git('work', 'checkout', '-q', '-B', 't-1', there ? 'origin/t-1' : 'origin/main');
      put('work/docs/sdlc/t-1/status.json', {ticket: 't-1', ...status}); for (const [file, text] of Object.entries(files)) put('work/' + file, text);
      await git('work', 'add', '-A'); await git('work', 'commit', '-q', '--allow-empty', '-m', status.phase); await git('work', 'push', '-q', 'origin', 't-1');
    };
    const claim = async role => { const item = await due(seat(role)); return {id: item.id, run: JSON.parse(await factory(seat(role), '--json', 'queue', 'claim', item.id)).run}; };
    const done = (role, held) => factory(seat(role), 'queue', 'complete', held.id, '--run', held.run);
    const phase = async (role, next, more, files) => { const held = await claim(role); await push({phase: role, status: 'pass', next, ...more}, files); await done(role, held); };
    const toShip = async () => {
      await factory(null, 'add', 'A small thing', '--repo', at('repo')); const triage = await due(seat('triage')); await factory(null, 'ticket', 'state', 'T-1', 'ready-for-agent'); await factory(null, 'queue', 'complete', triage.id);
      await phase('define', 'plan', {risk: 'low'}); await phase('plan', 'build'); await phase('build', 'verify', {}, {'src/thing.rs': 'pub fn thing() {}\n', 'tests/thing.rs': '// a test\n'}); await phase('verify', 'review'); await phase('review', 'ship');
      const held = await claim('ship'); await push({phase: 'ship', status: 'running'}); return held;
    };
    const merge = async held => { try { return [0, await factory(seat('ship'), '--run', held.run, '--json', 'merge', 'T-1', '--', 'sh', '-c', `cd '${at('work')}' && git fetch -q && git checkout -q -B main origin/main && git merge -q --no-ff -m merged $1 && git push -q origin main`, 'merge', (await git('work', 'ls-remote', 'origin', 'refs/heads/t-1')).split(/\s/)[0])]; } catch (error) { return [error.code, error.stdout]; } };
    const finish = async (held, said, more) => { await push({phase: 'ship', status: 'pass', next: 'done', merged_sha: JSON.parse(said[1]).merged_sha, ...more}); await done('ship', held); for (const end = Date.now() + 30000; Date.now() < end; await sleep(300)) if ((await json('ticket', 'show', 'T-1')).ticket.state === 'done') return true; return 'not closed'; };
    const asked = async () => (await json('queue', 'list')).filter(item => item.destination === 'human@demo').length;
    return await body({page, base, toShip, merge, finish, claim, push, asked, due, seat, factory});
  } finally { hub.kill(); }
}
const reals = binary ? [
  check('A1 A2 real hub: chosen on the page, a proven ticket is merged and closed without a question', () => realTicket('alone', async f => {
    await f.page.until(`!!button('Merge it when it is proven')`); await f.page.press(`button('Merge it when it is proven')`); const chosen = await f.page.until(`/chosen by a person/.test(words())`);
    const held = await f.toShip(), said = await f.merge(held), closed = await f.finish(held, said);
    await f.page.go(f.base + '#/work/demo/T-1'); await f.page.run('(location.reload(), 1)'); const shown = await f.page.until(`/Merged without a person/.test(words()) && /Checks.*test passed/.test(words()) && /Riskdefine: low/.test(words())`);
    await f.page.run(`(location.hash = '#/home', 1)`); const listed = await f.page.until(`!!main.querySelector('.card.alone a.row')`);
    return same([chosen, said[0], closed, await f.asked(), shown, listed], [true, 0, true, 0, true, true]);
  })),
  check('A10 real hub: Merge it on the page, and the ticket is merged without another question', () => realTicket('approved', async f => {
    let held = await f.toShip(); const first = await f.merge(held); await f.push({phase: 'ship', status: 'blocked', next: 'human'}); await f.factory(f.seat('ship'), 'queue', 'block', held.id, '--reason', 'waits', '--run', held.run);
    await f.due('human@demo'); await f.page.run(`(location.hash = '#/needs', 1)`); const drawn = await f.page.until(`!!button('Merge it', card('T-1'))`); await f.page.press(`button('Merge it', card('T-1'))`);
    held = await f.claim('ship'); await f.push({phase: 'ship', status: 'running', answers_consumed: 1}); const said = await f.merge(held), closed = await f.finish(held, said, {answers_consumed: 1});
    await f.page.run(`(location.hash = '#/work/demo/T-1', 1)`); const shown = await f.page.until(`/Approved by casey/.test(words())`);
    return same([first[0], drawn, said[0], closed, await f.asked(), shown], [3, true, 0, true, 1, true]);
  }))] : [];

await Promise.all(reals);
await Promise.all(hubs);
console.log(failed ? failed + ' failed' : 'all passed');
socket.close(); chrome.kill(); server.close(); server.closeAllConnections();
await sleep(500); fs.rmSync(temp, {recursive: true, force: true, maxRetries: 5});
process.exit(failed ? 1 : 0);
