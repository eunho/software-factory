// Drives the dashboard of a built `factory` in headless Chrome, with a profile, a
// home, a hub, a repository, and a remote of its own. For T-34: what a person sees
// of a criterion that was proven with a stand-in only.
// Usage, from the repository root:
//   node docs/sdlc/t-34/evidence/page.mjs [web-dir] [factory-binary] [screenshot-dir]
// The binary must hold the files of web-dir. CHROME names another browser. Needs
// Node 22 or later. The browser and hub helpers are T-22's. It contacts no other
// hub. Every check prints; the exit code is 1 when one fails.
import http from 'node:http';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {execFile, spawn} from 'node:child_process';
import {promisify} from 'node:util';

const web = path.resolve(process.argv[2] || 'src/web'), binary = path.resolve(process.argv[3] || 'target/debug/factory'), shots = process.argv[4];
const CHROME = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const sleep = ms => new Promise(done => setTimeout(done, ms));
const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'page-'));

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
  const shot = async name => { if (!shots) return; fs.mkdirSync(shots, {recursive: true}); fs.writeFileSync(path.join(shots, name + '.png'), Buffer.from((await send('Page.captureScreenshot')).data, 'base64')); };
  if (url) await go(url);
  return {send, run, press, go, until, shot};
}
let failed = 0;
async function check(name, body) {
  let said; try { said = await body(); } catch (error) { said = 'threw: ' + error.message.split('\n')[0]; }
  if (said !== true) failed++;
  console.log((said === true ? 'ok    ' : 'FAIL  ') + name + (said === true ? '' : '  -> ' + JSON.stringify(said)));
}
const same = (got, want) => JSON.stringify(got) === JSON.stringify(want) || {got, want};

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
    // `says`: what each phase adds to its status; `seen`: what to do after verify passed.
    const toShip = async (says, seen = async () => {}) => {
      await factory(null, 'add', 'A small thing', '--repo', at('repo')); const triage = await due(seat('triage')); await factory(null, 'ticket', 'state', 'T-1', 'ready-for-agent'); await factory(null, 'queue', 'complete', triage.id);
      await phase('define', 'plan', {risk: 'low', ...says.define}); await phase('plan', 'build'); await phase('build', 'verify', {}, {'src/thing.rs': 'pub fn thing() {}\n'}); await phase('verify', 'review', says.verify);
      await due(seat('review')); await seen(); await phase('review', 'ship', says.review);
      const held = await claim('ship'); await push({phase: 'ship', status: 'running'}); return held;
    };
    const merge = async held => { try { const oid = (await git('work', 'ls-remote', 'origin', 'refs/heads/t-1')).split(/\s/)[0]; return [0, await factory(seat('ship'), '--run', held.run, '--json', 'merge', 'T-1', '--', 'git', '-C', at('work'), 'push', '-q', 'origin', oid + ':refs/heads/main')]; } catch (error) { return [error.code, error.stdout]; } };
    const finish = async (held, said, more) => { await push({phase: 'ship', status: 'pass', next: 'done', merged_sha: JSON.parse(said[1]).merged_sha, ...more}); await done('ship', held); for (const end = Date.now() + 30000; Date.now() < end; await sleep(300)) if ((await json('ticket', 'show', 'T-1')).ticket.state === 'done') return true; return 'not closed'; };
    const asked = async () => (await json('queue', 'list')).filter(item => item.destination === 'human@demo').length;
    return await body({page, base, toShip, merge, finish, claim, push, asked, due, seat, factory});
  } finally { hub.kill(); }
}
const CARD = `[...main.querySelectorAll('.card')].find(c => c.querySelector('h2')?.textContent === 'Not tried for real')`;
const LIST = within => `[...(${within}?.querySelectorAll('li') || [])].map(l => l.textContent)`;
const WHY = 'A <b>stand-in</b> <img src=x onerror="document.title=1">, no account';
const LINES = ['AC1: ' + WHY, 'AC2: seen by review', 'AC10: proven with a stand-in only, and no reason was given', 'AC3, AC4: verify did not say how they were proven'];
const proofs = [
  check('the binary serves the files of ' + path.relative('.', web), () => realTicket('files', async f => same(await (await fetch(f.base + 'app.js')).text() === fs.readFileSync(path.join(web, 'app.js'), 'utf8'), true))),
  check('AC13 AC14 page after verify, card, and page after the merge show the same lines, as text', () => realTicket('stand-in', async f => {
    await f.page.until(`!!button('Merge it when it is proven')`); const rule = await f.page.run(`/rests on something outside that is not on record as tried for real/.test(words())`);
    await f.page.press(`button('Merge it when it is proven')`); await f.page.until(`/chosen by a person/.test(words())`);
    let after; const ticket = async () => { await f.page.go(f.base + '#/work/demo/T-1'); await f.page.run('(location.reload(), 1)'); await sleep(300); await f.page.until(`/Latest word|Proof/.test(words())`); };
    const look = () => f.page.run(`[${LIST(CARD)}, !!${CARD}?.querySelector('b, img')]`);
    let held = await f.toShip({define: {outside: {AC1: ['A service'], AC2: [], AC3: [], AC4: [], AC10: []}}, verify: {proofs: {AC1: {how: 'stand-in', why: WHY}, AC2: {how: 'real'}, AC4: {how: 'fake'}, AC10: {how: 'stand-in'}}}, review: {proofs: {AC2: {how: 'stand-in', why: 'seen by review'}}}},
      async () => { await ticket(); after = await look(); await f.page.shot('after-verify'); });
    const first = await f.merge(held); await f.push({phase: 'ship', status: 'blocked', next: 'human'}); await f.factory(f.seat('ship'), 'queue', 'block', held.id, '--reason', 'waits', '--run', held.run);
    await f.due('human@demo'); await f.page.run(`(location.hash = '#/needs', 1)`); await f.page.until(`!!button('Merge it', card('T-1'))`); await f.page.shot('card');
    const asked = await f.page.run(`[card('T-1').querySelector('.cases > li').firstChild.textContent, ${LIST(`card('T-1').querySelector('.cases .cases')`)}, !!card('T-1').querySelector('b, img')]`);
    await f.page.press(`button('Merge it', card('T-1'))`); held = await f.claim('ship'); await f.push({phase: 'ship', status: 'running', answers_consumed: 1});
    const said = await f.merge(held), closed = await f.finish(held, said, {answers_consumed: 1}); await ticket(); await f.page.until(`/Approved by casey/.test(words())`); const merged = await look(); await f.page.shot('merged');
    const early = [LINES[0], LINES[2], 'AC3, AC4: verify did not say how they were proven'];
    return same([rule, after, first[0], asked, said[0], closed, merged, await f.page.run('document.title === "1"')],
      [true, [early, false], 3, ['Not everything it rests on outside is on record as tried for real:', LINES, false], 0, true, [LINES, false], false]);
  })),
  check('AC12 AC14 nothing outside: nobody is asked and nothing is shown', () => realTicket('none', async f => {
    await f.page.until(`!!button('Merge it when it is proven')`); await f.page.press(`button('Merge it when it is proven')`); await f.page.until(`/chosen by a person/.test(words())`);
    const held = await f.toShip({define: {outside: {AC1: []}}}), said = await f.merge(held), closed = await f.finish(held, said);
    await f.page.go(f.base + '#/work/demo/T-1'); await f.page.run('(location.reload(), 1)'); const shown = await f.page.until(`/Merged without a person/.test(words())`);
    return same([said[0], closed, await f.asked(), shown, await f.page.run(`!${CARD}`)], [0, true, 0, true, true]);
  }))];
await Promise.all(proofs);
console.log(failed ? failed + ' failed' : 'all passed');
socket.close(); chrome.kill();
await sleep(500); fs.rmSync(temp, {recursive: true, force: true, maxRetries: 5});
process.exit(failed ? 1 : 0);
