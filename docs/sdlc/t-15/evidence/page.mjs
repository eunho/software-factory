// Drives the dashboard's own files in headless Chrome against recorded data.
// Usage, from the repository root:
//   node docs/sdlc/t-15/evidence/page.mjs [web-dir] [screenshot-dir]
// CHROME names another browser. Needs Node 22 or later; takes about 20 s.
// It never contacts a hub. Every check prints; the exit code is 1 when one fails.
import http from 'node:http';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {spawn} from 'node:child_process';

const web = path.resolve(process.argv[2] || 'src/web'), shots = process.argv[3];
const CHROME = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const sleep = ms => new Promise(done => setTimeout(done, ms));
const role = (name, setting, per_run = true, from = 'default') => ({role: name, about: name + ' seat', per_run, from, setting});
const CODEX = ['gpt-6.3-astra', 'gpt-6.2-astra', 'gpt-6.1-terra', 'gpt-5.6-luna'], CLAUDE = ['fable', 'opus', 'sonnet', 'haiku'];
let state, posts, refuse, draws = 0;
function reset() {
  posts = []; refuse = null;
  const roles = [
    role('lead', {harness: 'claude-code', model: 'claude-opus-5-6', effort: 'high'}, false),
    role('plan', {harness: 'claude-code', model: 'opus', effort: 'high'}),
    role('build', {harness: 'claude-code', model: 'claude-opus-5-6', effort: 'high', retry_model: 'claude-opus-5-6', capacity: 2}),
    role('verify', {harness: 'codex', model: 'gpt-6.3-astra', effort: 'high'}),
    role('ship', {harness: 'codex', model: 'team-own-name'}, true, 'team'),
  ];
  state = {machine: 'example', agents: {defaults: Object.fromEntries(roles.filter(r => r.from === 'default').map(r => [r.role, r.setting])), projects: {shop: {team: 'sdlc-factory', roles}}, models: {'claude-code': CLAUDE, codex: CODEX}, efforts: ['low', 'medium', 'high', 'xhigh', 'max'], max_at_once: 10}};
}
reset();
const types = {'.js': 'text/javascript', '.css': 'text/css', '.html': 'text/html'};
const server = http.createServer((req, res) => {
  const url = new URL(req.url, 'http://x').pathname;
  const json = (body, code = 200) => { res.writeHead(code, {'Content-Type': 'application/json'}); res.end(JSON.stringify(body)); };
  if (req.method === 'POST') {
    let text = '';
    req.on('data', part => text += part).on('end', () => {
      const body = JSON.parse(text);
      if (url === '/api/do/inspect') return json({repository: 'shop', path: '/srv/shop', base: 'main', name: 'shop', configured: true, commands: {lint: 'make lint', test: 'make test'}});
      posts.push(body);
      if (refuse) return json({error: refuse}, refuse === 'locked' ? 403 : 400);
      for (const [name, setting] of Object.entries(body.roles)) {
        if (setting) state.agents.defaults[name] = setting; else delete state.agents.defaults[name];
        const r = state.agents.projects.shop.roles.find(one => one.role === name);
        if (setting) { r.setting = setting; r.from = body.project ? 'project' : 'default'; }
      }
      json({waiting: []});
    });
    return;
  }
  if (url === '/api/board') return json({generated_at: Date.now(), machine: state.machine, attention: [], proposals: [], dispatcher: null, instances: [{name: 'shop', status: 'running', seats: []}]});
  if (url === '/api/work') return json({work: []});
  if (url === '/api/agents') return json(state.agents);
  if (url === '/api/projects') return json({teams: [{name: 'sdlc-factory'}], projects: []});
  if (url === '/api/machines') return json({machines: []});
  const file = path.join(web, url === '/' ? 'dashboard.html' : path.basename(url));
  if (!fs.existsSync(file)) return json({error: 'not found'}, 404);
  res.writeHead(200, {'Content-Type': types[path.extname(file)]}); res.end(fs.readFileSync(file));
});
await new Promise(done => server.listen(0, '127.0.0.1', done));
const origin = 'http://127.0.0.1:' + server.address().port;

const profile = fs.mkdtempSync(path.join(os.tmpdir(), 'page-'));
const chrome = spawn(CHROME, ['--headless=new', '--remote-debugging-port=0', '--user-data-dir=' + profile, '--no-first-run', '--window-size=1280,900', 'about:blank'], {stdio: 'ignore'});
let port;
for (let i = 0; i < 100 && !port; i++) { await sleep(100); try { port = fs.readFileSync(path.join(profile, 'DevToolsActivePort'), 'utf8').split('\n')[0]; } catch { /* not up yet */ } }
const target = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find(t => t.type === 'page');
const socket = new WebSocket(target.webSocketDebuggerUrl);
await new Promise(done => socket.addEventListener('open', done));
let last = 0; const waiting = new Map();
socket.addEventListener('message', event => { const got = JSON.parse(event.data); if (waiting.has(got.id)) { waiting.get(got.id)(got); waiting.delete(got.id); } });
const cdp = (method, params = {}) => new Promise((done, fail) => { waiting.set(++last, got => got.error ? fail(new Error(method + ': ' + got.error.message)) : done(got.result)); socket.send(JSON.stringify({id: last, method, params})); });
const run = async code => { const got = await cdp('Runtime.evaluate', {expression: `(() => { ${HELPERS}; return (${code}); })()`, returnByValue: true}); if (got.exceptionDetails) throw new Error(got.exceptionDetails.exception.description); return got.result.value; };
const HELPERS = `
  const el = name => [...document.querySelectorAll('#main [aria-label]')].find(e => e.getAttribute('aria-label') === name);
  const entries = name => [...el(name).options].map(o => o.textContent);
  const shown = name => el(name).tagName === 'SELECT' ? el(name).selectedOptions[0].textContent : 'text:' + el(name).value;
  const pick = (name, words) => { const e = el(name); e.focus(); e.selectedIndex = entries(name).indexOf(words); e.dispatchEvent(new Event('input', {bubbles: true})); e.dispatchEvent(new Event('change', {bubbles: true})); };
  const save = () => [...document.querySelectorAll('#main > .actions .act')].at(-1);
  const line = name => [...document.querySelectorAll('#main .role')].find(e => e.querySelector('b')?.textContent === name);
  const inLine = (name, words) => [...line(name).querySelectorAll('button')].find(b => b.textContent === words);
  const extraField = name => [...line(name).querySelectorAll('input:not([type=number])')].length;`;
async function press(code) {
  const at = await run(`(e => { e.scrollIntoView({block: 'center', inline: 'center'}); const b = e.getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; })(${code})`);
  const mouse = type => cdp('Input.dispatchMouseEvent', {type, x: at[0], y: at[1], button: 'left', clickCount: 1});
  await mouse('mousePressed'); await sleep(120); await mouse('mouseReleased'); await sleep(350);
}
const write = text => cdp('Input.insertText', {text});
async function open(hash, unlocked = true) {
  await cdp('Page.navigate', {url: origin + '/healthz-blank'}); await sleep(100);
  await run(unlocked ? `localStorage.setItem('factory-key', 'ab')` : `localStorage.clear()`);
  await cdp('Page.navigate', {url: origin + '/' + hash}); await sleep(700);
}
async function shot(name) { if (!shots) return; fs.mkdirSync(shots, {recursive: true}); fs.writeFileSync(path.join(shots, name + '.png'), Buffer.from((await cdp('Page.captureScreenshot')).data, 'base64')); }
let failed = 0;
async function check(name, body) {
  let said; try { said = await body(); } catch (error) { said = 'threw: ' + error.message.split('\n')[0]; }
  if (said !== true) failed++;
  console.log((said === true ? 'ok    ' : 'FAIL  ') + name + (said === true ? '' : '  -> ' + JSON.stringify(said)));
}
const same = (got, want) => JSON.stringify(got) === JSON.stringify(want) || {got, want};
const redraw = async () => { state.machine = 'example ' + ++draws; state.agents.projects.shop.roles[0].about += '.';
  // The page refreshes when it is shown again; news makes that refresh draw.
  await run(`(window.was = document.querySelector('.roles'), document.dispatchEvent(new Event('visibilitychange')), 1)`); await sleep(400);
  if (await run(`window.was === document.querySelector('.roles')`)) throw new Error('the page was not drawn again'); };
await cdp('Emulation.setDeviceMetricsOverride', {width: 1280, height: 900, deviceScaleFactor: 1, mobile: false});

// The look of a control; contrast is against its own or the nearest painted background.
const LOOK = `(e => { const c = getComputedStyle(e), rgb = s => s.match(/[\\d.]+/g).map(Number); let b = e; while (b && (rgb(getComputedStyle(b).backgroundColor)[3] ?? 1) === 0) b = b.parentElement;
  let p = e; while (p === e || (p && (rgb(getComputedStyle(p).backgroundColor)[3] ?? 1) === 0)) p = p.parentElement;
  const o = Number(c.opacity), under = rgb(getComputedStyle(p).backgroundColor), mix = s => rgb(s).slice(0, 3).map((v, i) => v * o + under[i] * (1 - o));
  const lum = v => { const [r, g, bl] = v.map(x => (x /= 255) <= .03928 ? x / 12.92 : ((x + .055) / 1.055) ** 2.4); return .2126 * r + .7152 * g + .0722 * bl; };
  const [hi, lo] = [lum(mix(c.color)), lum(mix(getComputedStyle(b).backgroundColor))].sort((x, y) => y - x);
  return {text: c.color, box: c.backgroundColor + ' ' + c.borderStyle + ' ' + c.borderColor, contrast: (hi + .05) / (lo + .05)}; })`;
const differs = (off, on) => off.text !== on.text && off.box !== on.box && off.contrast >= 4.5 || {off, on};

for (const [where, hash] of [['every project', '#/settings'], ['one project', '#/settings/shop']]) {
  reset(); await open(hash, false);
  await check('AC1 notice, ' + where, () => run(`(t => /settings cannot be changed/i.test(t) && t.includes('factory open') && !/buttons are locked/i.test(t) || t)(document.querySelector('#main .card').textContent)`));
  const off = await run(`({select: ${LOOK}(el('build model')), number: ${LOOK}(el('build at once')), all: [...document.querySelectorAll('#main select, #main input')].every(e => e.disabled), area: ${LOOK}((a => (a.disabled = true, document.querySelector('.roles').append(a), a))(document.createElement('textarea')))})`);
  await run(`(document.querySelector('.roles textarea').remove(), 1)`);
  await shot('locked-' + (hash.split('/')[2] || 'every'));
  await open(hash);
  const on = await run(`({select: ${LOOK}(el('build effort')), number: ${LOOK}(el('build at once')), area: ${LOOK}((a => (document.querySelector('.roles').append(a), a))(document.createElement('textarea')))})`);
  await check('AC2 AC3 list, ' + where, () => differs(off.select, on.select));
  await check('AC2 AC3 field, ' + where, () => differs(off.number, on.number));
  await check('AC2 AC3 text area, ' + where, () => differs(off.area, on.area));
  await check('AC2 all controls are off, ' + where, () => off.all);
}
await open('#/add'); await run(`(document.getElementById('f-add-source').focus(), 1)`); await write('/srv/shop'); await press(`[...document.querySelectorAll('.act')].find(b => b.textContent === 'Look at it')`);
await check('AC2 AC3 fixed checks under Add a repository', async () => differs(await run(`${LOOK}(document.querySelector('#main input:disabled'))`), await run(`${LOOK}(document.getElementById('f-set-name'))`)));
await shot('add');

const EMPTY = {model: 'its default', 'model on a second try': 'same'};
for (const [kind, empty] of Object.entries(EMPTY)) {
  const list = 'build ' + kind, key = kind === 'model' ? 'model' : 'retry_model', name = `document.querySelector('[aria-label^="build ${kind}"]:is(input)')`;
  reset(); await open('#/settings');
  await check('AC4 AC5 entries, ' + kind, async () => same(await run(`[entries('${list}'), shown('${list}')]`), [[empty, ...CLAUDE, 'claude-opus-5-6', 'Other…'], 'claude-opus-5-6']));
  await check('AC4 each can be chosen, ' + kind, () => run(`[...entries('${list}')].every(n => { pick('${list}', n); return shown('${list}') === n; })`));
  await check('AC6 field opens empty, focus stays on the list, ' + kind, () => run(`(f => !!f && f.value === '' && f.getAttribute('aria-label') !== '${list}' && document.activeElement === el('${list}'))(${name})`));
  await check('AC10 open without a name survives a redraw, ' + kind, async () => { await run(`(document.getElementById('main').focus(), 1)`); await redraw(); return run(`shown('${list}') === 'Other…' && !!${name}`); });
  await check('AC8 AC11 save without a name, ' + kind, async () => { const marked = await run(`line('build').classList.contains('changed') && save().textContent`); await press('save()'); return same([posts.length, marked, await run(`[/build.*name/i.test(document.querySelector('#main > .actions [role=status]').textContent), shown('${list}')]`)], [0, 'Save 1 change', [true, 'Other…']]); });
  await run(`(${name}.focus(), 1)`); await write('my-custom');
  await check('AC10 name, focus, and cursor survive a redraw, ' + kind, async () => { await run(`(${name}.setSelectionRange(3, 3), 1)`); await run(`(window.before = ${name}, 1)`); await redraw(); return same(await run(`(f => [f !== window.before, f.value, document.activeElement === f, f.selectionStart])(${name})`), [true, 'my-custom', true, 3]); });
  await shot('other-' + key);
  await write('-'); await press('save()');
  await check('AC7 AC13 one click saves the typed name, ' + kind, () => same(posts, [{project: null, roles: {build: {harness: 'claude-code', model: 'claude-opus-5-6', effort: 'high', retry_model: 'claude-opus-5-6', retry_effort: null, capacity: 2, [key]: 'my--custom'}}}]));
  await check('AC7 then it is the selected entry, ' + kind, async () => same(await run(`[shown('${list}'), extraField('build')]`), ['my--custom', 0]));
  await check('AC6 another entry removes the field, ' + kind, () => run(`(pick('${list}', 'Other…'), pick('${list}', 'opus'), extraField('build') === 0 && shown('${list}') === 'opus')`));
}
reset(); await open('#/settings');
await check('AC5 saving the effort keeps the set model', async () => { await run(`(pick('build effort', 'low'), 1)`); await press('save()'); return same([posts.length, posts[0]?.roles.build.model, posts[0]?.roles.build.effort], [1, 'claude-opus-5-6', 'low']); });
await check('AC7 one click saves a number typed under At once', async () => { posts = []; await run(`(el('build at once').focus(), el('build at once').select(), 1)`); await write('4'); const label = await run(`save().textContent`); await press('save()'); return same([label, posts.length, posts[0]?.roles.build.capacity], ['Save 1 change', 1, 4]); });
await check('AC13 empty choice is null, names are trimmed', async () => { posts = []; await run(`(pick('build model', 'its default'), pick('build model on a second try', 'Other…'), document.querySelector('input[aria-label^="build model on"]').focus(), 1)`); await write('  spaced '); await press('save()'); return same([posts[0]?.roles.build.model, posts[0]?.roles.build.retry_model], [null, 'spaced']); });
await check('Edge: a model called other', async () => { posts = []; await run(`(pick('plan model', 'Other…'), document.querySelector('input[aria-label^="plan model,"]').focus(), 1)`); await write('other'); await press('save()'); return same([posts[0]?.roles.plan.model, await run(`[shown('plan model'), extraField('plan')]`)], ['other', ['other', 0]]); });
await check('AC7 a refresh during the click does not lose it', async () => {
  posts = []; await run(`(pick('plan effort', 'low'), document.getElementById('main').focus(), 1)`);
  const at = await run(`(b => [b.x + b.width / 2, b.y + b.height / 2])(save().getBoundingClientRect())`), mouse = type => cdp('Input.dispatchMouseEvent', {type, x: at[0], y: at[1], button: 'left', clickCount: 1});
  await mouse('mousePressed'); state.machine = 'example 2'; await run(`(document.dispatchEvent(new Event('visibilitychange')), 1)`); await sleep(400); await mouse('mouseReleased'); await sleep(350);
  return same(posts.length, 1); });
reset(); await open('#/settings');
await check('AC9 harness there and back', async () => same(await run(`(pick('build model', 'Other…'), pick('build harness', 'Codex'), [entries('build model'), shown('build model'), shown('build model on a second try'), extraField('build'), (pick('build harness', 'Claude Code'), entries('build model').includes('claude-opus-5-6')), shown('build model'), line('build').classList.contains('changed')])`), [['its default', ...CODEX, 'Other…'], 'its default', 'same', 0, true, 'its default', true]));
await check('AC11 a refused save keeps every choice', async () => { refuse = 'not a model name'; await run(`(pick('build model', 'Other…'), document.querySelector('input[aria-label^="build model,"]').focus(), 1)`); await write('?'); await press('save()'); return same(await run(`[shown('build model'), document.querySelector('input[aria-label^="build model,"]').value, document.querySelector('#main > .actions [role=status]').textContent]`), ['Other…', '?', refuse]); });
await check('AC11 Reset clears Other…', async () => { refuse = null; await run(`(pick('plan model', 'Other…'), 1)`); await press(`inLine('plan', 'Reset')`); await run(`(inLine('plan', 'Set').click(), 1)`); return run(`extraField('plan') === 0`); });
await check('AC11 Leave out clears Other…, team model is an entry', async () => { const team = await run(`(inLine('ship', 'Set').click(), shown('ship model'))`); await run(`(pick('ship model', 'Other…'), 1)`); await press(`inLine('ship', 'Leave out')`); await run(`(inLine('ship', 'Set').click(), 1)`); return same([team, await run(`[shown('ship model'), extraField('ship')]`)], ['team-own-name', ['team-own-name', 0]]); });
await check('Edge: key refused with unsaved choices', async () => { refuse = 'locked'; await press('save()'); return run(`/settings cannot be changed/i.test(document.getElementById('main').textContent) && el('build model').disabled && shown('build model') === 'Other…' && document.querySelector('input[aria-label^="build model,"]').value === '?'`); });
reset(); state.agents.models.codex = []; await open('#/settings');
await check('Edge: no known Codex models, no second try', async () => same(await run(`[entries('verify model'), !!el('lead model on a second try')]`), [['its default', 'gpt-6.3-astra', 'Other…'], false]));
await check('Edge: a chosen model a refresh no longer lists', async () => { await run(`(pick('plan model', 'haiku'), document.getElementById('main').focus(), 1)`); state.agents.models['claude-code'] = ['opus']; await redraw(); return same(await run(`[entries('plan model'), shown('plan model')]`), [['its default', 'opus', 'haiku', 'Other…'], 'haiku']); });
reset(); state.agents.projects.shop.roles[3].setting.retry_model = 'gpt-6.2-astra'; await open('#/settings');
await check('AC12 names fit both closed lists at 1280 px', () => run(`(names => { const wrong = []; for (const list of ['build model', 'build model on a second try']) for (const n of names) { const e = el(list), c = getComputedStyle(e), t = document.createElement('select'); t.append(new Option(n)); t.style.cssText = 'width:auto;max-width:none;min-width:0;position:absolute;font:' + c.font + ';padding:' + c.padding + ';border:' + c.border; document.body.append(t); const need = t.getBoundingClientRect().width; t.remove(); if (need > e.getBoundingClientRect().width) wrong.push([list, n, need, e.getBoundingClientRect().width]); } return wrong.length ? wrong : true; })(${JSON.stringify(['claude-opus-5-6', ...CODEX])})`));
await run(`(document.querySelector('.roles').scrollLeft = 0, 1)`); await shot('unlocked');

console.log(failed ? failed + ' failed' : 'all passed');
socket.close(); chrome.kill(); server.close(); server.closeAllConnections();
await sleep(500); fs.rmSync(profile, {recursive: true, force: true, maxRetries: 5});
process.exit(failed ? 1 : 0);
