// Run with Node 22+ from the repository root. CHROME may override the executable.
import assert from 'node:assert/strict';
import {execFileSync, spawn} from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import {setTimeout as pause} from 'node:timers/promises';
import {pathToFileURL} from 'node:url';

const binary = path.resolve(process.argv[2] || 'target/debug/factory');
const chrome = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const root = fs.mkdtempSync(path.join(os.tmpdir(), 't17-verify-'));
const children = new Set();
const put = (file, contents, mode) => {
  fs.mkdirSync(path.dirname(file), {recursive: true});
  fs.writeFileSync(file, contents, {mode});
};
const json = (file, value) => put(file, JSON.stringify(value));
const now = new Date().toISOString();
let failed = 0;
let socket;
function start(file, args, options) {
  const child = spawn(file, args, options);
  children.add(child);
  child.on('exit', () => children.delete(child));
  return child;
}
async function until(fn, label, ms = 8000) {
  const deadline = Date.now() + ms;
  do {
    try { const value = await fn(); if (value) return value; } catch { /* waiting for readiness */ }
    await pause(50);
  } while (Date.now() < deadline);
  throw new Error('Timed out waiting for ' + label);
}
async function check(name, fn) {
  try { console.log('ok ' + name + ' ' + (await fn() || '')); }
  catch (error) { failed++; console.log('FAIL ' + name + ' ' + error.message); }
}
function seed(home, repo, env) {
  fs.mkdirSync(repo, {recursive: true});
  const git = (...args) => execFileSync('git', ['-C', repo, ...args], {env, stdio: 'ignore'});
  git('init', '-b', 'main');
  json(path.join(repo, 'docs/sdlc/config.json'), {base_branch: 'main', artifact_dir: 'docs/sdlc', tracker: 'local'});
  git('add', 'docs');
  const commit = message => git('-c', 'user.name=Verifier', '-c', 'user.email=verify@example.invalid', 'commit', '-m', message);
  commit('fixture base');
  git('checkout', '-b', 't-1');
  put(path.join(repo, 'docs/sdlc/t-1/spec.md'), '# Fixture file\n');
  json(path.join(repo, 'docs/sdlc/t-1/status.json'), {ticket: 't-1', phase: 'define', status: 'blocked', next: 'human',
    questions: [{id: 'q1', question: 'Keep the wording?', recommendation: 'Keep it.'}]});
  git('add', 'docs');
  commit('fixture ticket');
  git('checkout', 'main');
  git('checkout', '-b', 't-3');
  put(path.join(repo, 'docs/sdlc/t-3/spec.md'), '# Fixture file without a question\n');
  git('add', 'docs');
  commit('fixture ticket without a question');
  git('checkout', 'main');
  const instance = path.join(home, 'instances/fixture');
  json(path.join(instance, 'instance.json'), {name: 'fixture', spec_name: 'sdlc-factory', spec_ref: 'builtin:sdlc-factory',
    cwd: repo, host: 'fixture', created_at: now, updated_at: now, status: 'running', paused: true, seats: []});
  for (const [id, state] of [['t-1', 'blocked'], ['t-2', 'proposed'], ['t-3', 'in-progress']]) {
    json(path.join(instance, 'tickets', id + '.json'), {id, title: 'Fixture ' + id, state, repo, created_at: now, updated_at: now});
  }
  json(path.join(instance, 'queue.json'), {next_id: 2, items: [{
    id: 'q-0001', ticket: 't-1', summary: 'Fixture question', status: 'queued',
    destination: 'human@fixture', created_at: now, updated_at: now,
  }]});
}
async function hub(name, useFixture = false, opener = 'exit 0', host = '127.0.0.1') {
  const folder = path.join(root, name), home = path.join(folder, 'home'), bin = path.join(folder, 'bin');
  const env = {PATH: bin + ':' + process.env.PATH, HOME: path.join(folder, 'user'), FACTORY_HOME: home,
    FACTORY_CLAUDE_SKILLS_DIR: path.join(home, 'skills'), FACTORY_AGENTS_SKILLS_DIR: path.join(home, 'skills'),
    SHELL: path.join(bin, 'fixture-shell'), GIT_CONFIG_NOSYSTEM: '1', GIT_CONFIG_GLOBAL: '/dev/null'};
  const calls = path.join(folder, 'calls'), log = path.join(folder, 'hub.log'), door = path.join(home, 'state/open.html');
  for (const name of ['open', 'xdg-open']) put(path.join(bin, name), `#!/bin/sh
printf '%s\\n' "$@" >> "${calls}"
cat "$1"
cat "$1" >&2
${opener}
`, 0o755);
  put(path.join(bin, 'fixture-shell'), '#!/bin/sh\ncat >/dev/null\nprintf "@factory@ end\\n"\n', 0o755);
  fs.mkdirSync(env.HOME, {recursive: true});
  json(path.join(home, 'config.json'), {daemon: {port: 4790, poll_seconds: 3600, ...(host === '127.0.0.1' ? {} : {token: 'fixture-token'})}});
  if (useFixture) seed(home, path.join(folder, 'repo'), env);
  const port = await new Promise((resolve, reject) => {
    const s = net.createServer().listen(0, '127.0.0.1');
    s.on('error', reject); s.on('listening', () => {const p = s.address().port; s.close(() => resolve(p));});
  });
  const out = fs.openSync(log, 'w');
  const child = start(binary, ['serve', '--host', host, '--port', String(port)], {env, stdio: ['ignore', out, out]});
  fs.closeSync(out);
  const base = 'http://127.0.0.1:' + port + '/';
  // Starting the fixture server has a separate budget from the action under test.
  try {
    await until(async () => (await fetch(base + 'healthz', {signal: AbortSignal.timeout(1000)})).ok, 'fixture hub health', 30000);
  } catch (error) {
    child.kill();
    throw error;
  }
  return {base, port, home, calls, log, door, child};
}
function connect(url) {
  socket = new WebSocket(url);
  return new Promise((ok, fail) => {socket.addEventListener('open', ok, {once: true}); socket.addEventListener('error', fail, {once: true});});
}
let serial = 0;
const pending = new Map();
function send(method, params = {}, sessionId) {
  const id = ++serial;
  return new Promise((ok, fail) => {
    const timeout = setTimeout(() => {pending.delete(id); fail(new Error('CDP timeout for ' + method));}, 8000);
    pending.set(id, message => {
      clearTimeout(timeout);
      if (message.error) fail(new Error('CDP failed for ' + method)); else ok(message.result);
    });
    socket.send(JSON.stringify({id, method, params, sessionId}));
  });
}
async function tab(url) {
  const {targetId} = await send('Target.createTarget', {url: 'about:blank'});
  const {sessionId} = await send('Target.attachToTarget', {targetId, flatten: true});
  const cdp = (method, params) => send(method, params, sessionId);
  await cdp('Page.enable');
  await cdp('Network.enable');
  const addresses = [];
  const network = event => {
    const message = JSON.parse(event.data);
    if (message.sessionId === sessionId && message.method === 'Network.requestWillBeSent') addresses.push(message.params.request.url);
  };
  socket.addEventListener('message', network);
  await cdp('Page.navigate', {url});
  const evaluate = async expression => {
    const got = await cdp('Runtime.evaluate', {expression, returnByValue: true});
    if (got.exceptionDetails) throw new Error('Browser evaluation failed');
    return got.result.value;
  };
  await until(() => evaluate('!!document.querySelector("main h1")'), 'dashboard heading');
  return {evaluate, cdp, addresses, close: async () => {
    socket.removeEventListener('message', network);
    await send('Target.closeTarget', {targetId});
  }};
}
const cardControls = `[...document.querySelectorAll('textarea, .actions button')].filter(e => e.textContent !== 'Unlock').map(e => [e.placeholder || e.textContent, e.disabled])`;
const answer = 'document.querySelector("main textarea")';
const unlock = '[...document.querySelectorAll("main button")].find(b => b.textContent === "Unlock")';
async function click(tab) {
  const [x, y] = await tab.evaluate(`(b => {const r = b.getBoundingClientRect(); return [r.x+r.width/2,r.y+r.height/2]})((${unlock}))`);
  for (const type of ['mousePressed', 'mouseReleased']) await tab.cdp('Input.dispatchMouseEvent', {type, x, y, button: 'left', clickCount: 1});
}
async function follow(h, place, fileText) {
  const arg = await until(() => fs.existsSync(h.calls) && fs.readFileSync(h.calls, 'utf8').trim(), 'opener invocation');
  assert.equal(arg === h.door, true, 'sole opener argument is the private file');
  const opened = await tab(pathToFileURL(arg).href);
  try {
    const key = fs.readFileSync(path.join(h.home, 'state/page.key'), 'utf8');
    assert.equal(await opened.evaluate('location.hash'), place);
    if (fileText) {
      await until(() => opened.evaluate('document.querySelector("main .files").textContent.includes(' + JSON.stringify(fileText) + ')'), 'opened fixture artifact contents');
      assert.equal(await opened.evaluate(`!!(${unlock})`), false, 'opened Files page has no Unlock button');
    }
    assert.equal(await opened.evaluate('localStorage.getItem("factory-key") === ' + JSON.stringify(key)), true);
    const history = await opened.cdp('Page.getNavigationHistory');
    assert.equal(history.entries.some(e => e.url.includes(key)), false, 'tab navigation history holds no key');
    assert.equal(opened.addresses.some(url => url.startsWith('http') && (url.includes(key) || url.includes('#'))), false);
    assert.equal(fs.readFileSync(h.log, 'utf8').includes(key), false, 'opener stdout and stderr discarded');
    return await opened.evaluate('location.origin');
  } finally { await opened.close(); }
}
const count = file => fs.existsSync(file) ? fs.readFileSync(file, 'utf8').trim().split('\n').length : 0;
function call(h, place, extra = {}) {
  const body = JSON.stringify({place, ...extra.body});
  const headers = {'Content-Type': 'application/json', 'Content-Length': Buffer.byteLength(body), ...extra.headers};
  return new Promise((resolve, reject) => {
    const req = http.request(h.base + 'api/do/unlock', {method: 'POST', headers, signal: AbortSignal.timeout(9500)}, res => {
      let data = '';
      res.setEncoding('utf8');
      res.on('data', chunk => {data += chunk;});
      res.on('error', reject);
      res.on('end', () => {
        try {resolve([res.statusCode, JSON.parse(data)]);}
        catch {reject(new Error('Non-JSON unlock response with HTTP status ' + res.statusCode));}
      });
    });
    req.on('error', reject);
    req.end(body);
  });
}

try {
  const profile = path.join(root, 'profile'), discovery = path.join(profile, 'DevToolsActivePort');
  start(chrome, ['--headless=new', '--remote-debugging-port=0', '--user-data-dir=' + profile,
    '--no-first-run', '--disable-background-networking', '--window-size=1280,900', 'about:blank'], {stdio: 'ignore'});
  const port = await until(() => fs.readFileSync(discovery, 'utf8').split('\n')[0], 'headless Chrome');
  await connect((await (await fetch('http://127.0.0.1:' + port + '/json/version')).json()).webSocketDebuggerUrl);
  socket.addEventListener('message', event => {
    const message = JSON.parse(event.data);
    if (pending.has(message.id)) {pending.get(message.id)(message); pending.delete(message.id);}
  });
  const openingRoutes = [
    ['#/needs'], ['#/new/fixture'], ['#/settings/fixture'],
    ['#/work/fixture/T-1/files/spec.md', 'Fixture file'],
    ['#/work/fixture/T-3/files/spec.md', 'Fixture file without a question'],
  ];
  for (const [index, [place, fileText]] of openingRoutes.entries()) {
    await check('AC1 real hub at ' + place, async () => {
      const h = await hub('page-' + index, true);
      const asker = await tab(h.base + place);
      try {
        if (index === 0) {
          await until(() => asker.evaluate('document.querySelector("main").textContent.includes("Keep it.")'), 'pushed question details');
          const controls = await asker.evaluate(cardControls);
          assert.deepEqual(controls, [['Your answer', true], ['Go with the recommendation', true], ['Edit the recommendation', true], ['Send my answer', true], ['Approve', true], ['Decline', true]]);
          console.log('ok AC13 AC14 real Needs you shows the question and proposal controls disabled');
        }
        if (fileText) await until(() => asker.evaluate('document.querySelector("main .files").textContent.includes(' + JSON.stringify(fileText) + ')'), 'real fixture artifact contents');
        assert.equal(await asker.evaluate('localStorage.getItem("factory-key")'), null, 'asking tab begins locked');
        assert.equal(count(h.calls), 0, 'opener has not run before the click');
        assert.equal(await asker.evaluate(`!!(${unlock})`), true, 'Unlock button on the page itself');
        await click(asker);
        assert.equal(await follow(h, place, fileText) + '/', h.base);
        assert.equal(count(h.calls), 1, 'one click starts one opener');
        await until(() => asker.evaluate('document.querySelector("main").textContent.includes("An unlocked page was opened")'), 'success notice');
        assert.equal(await asker.evaluate('location.hash'), place);
        if (index === 0) {
          await until(() => asker.evaluate(`!(${answer}).disabled`), 'same-origin storage event');
          const enabled = await asker.evaluate(cardControls);
          assert.deepEqual(enabled, ['Your answer', 'Go with the recommendation', 'Edit the recommendation', 'Send my answer', 'Approve', 'Decline'].map(label => [label, false]));
          await asker.evaluate(`window.fixturePage = 1; (${answer}).focus()`);
          await asker.cdp('Input.insertText', {text: '  A draft answer.  '});
          const other = await tab(h.base + '#/home');
          try {
            const selectHeading = `(() => {
              const heading = document.querySelector("main h1");
              const range = document.createRange();
              range.selectNodeContents(heading);
              const selection = getSelection();
              selection.removeAllRanges();
              selection.addRange(range);
              return selection.toString();
            })()`;
            assert.ok(await asker.evaluate(selectHeading), 'the first tab has selected page text before relock');
            const beforeRelock = await asker.evaluate(`(window.beforeRelock = ${answer}, window.beforeRelock.disabled)`);
            assert.equal(beforeRelock, false);
            await other.evaluate('localStorage.removeItem("factory-key")');
            await until(() => asker.evaluate(`(${answer}).disabled && (${answer}) !== window.beforeRelock`), 'other tab removed key while heading was selected');
            assert.equal(await asker.evaluate(`(${answer}).value`), '  A draft answer.  ');
            assert.ok(await asker.evaluate(selectHeading), 'the first tab has selected page text before unlock');
            await asker.evaluate(`(window.beforeUnlock = ${answer}, true)`);
            await follow(h, place);
            await until(() => asker.evaluate(`!(${answer}).disabled && (${answer}) !== window.beforeUnlock`), 'other tab restored key while heading was selected');
            assert.equal(await asker.evaluate(`location.hash === '#/needs' && window.fixturePage === 1 && (${answer}).value === '  A draft answer.  '`), true);
            console.log('ok AC5 r3 selecting page text did not prevent either redraw; the draft, route, and document survived');
          } finally {await other.close();}
        }
        return fileText
          ? 'one click restores the selected file and removes Unlock; tab history holds no key'
          : 'one click opens the same place; tab history holds no key';
      } finally {await asker.close(); h.child.kill();}
    });
  }
  await check('AC3 AC10 localhost tab with listener port override', async () => {
    const h = await hub('alias');
    const place = '#/new';
    const asker = await tab('http://localhost:' + h.port + '/' + place);
    try {
      await click(asker);
      assert.equal(await follow(h, place) + '/', h.base);
      await until(() => asker.evaluate('document.querySelector("main").textContent.includes("An unlocked page was opened")'), 'success notice');
      assert.equal(await asker.evaluate(`localStorage.getItem('factory-key') === null && !!(${unlock})`), true);
      return 'asking tab stays locked; opened identity is the actual 127.0.0.1 listener';
    } finally {await asker.close(); h.child.kill();}
  });
  await check('AC4 a real failed opener allows a second click', async () => {
    const h = await hub('failed', false, 'exit 7');
    const asker = await tab(h.base + '#/new');
    try {
      for (let n = 1; n <= 2; n++) {
        await click(asker);
        await until(() => asker.evaluate(`document.querySelector("main").textContent.includes("No browser could be opened. Run \`factory open\`") && !(${unlock}).disabled`), 'failed opener notice');
        assert.equal(count(h.calls), n);
      }
      return 'two attempts recorded, both show the terminal fallback';
    } finally {await asker.close(); h.child.kill();}
  });
  await check('AC6 a non-loopback listener rejects unlock with a valid hub token', async () => {
    const h = await hub('beyond', false, 'exit 0', '0.0.0.0');
    try {
      const [status, body] = await call(h, '#/needs', {headers: {Authorization: 'Bearer fixture-token'}});
      assert.equal(status, 403);
      assert.equal(fs.existsSync(h.door) || fs.existsSync(h.calls), false);
      return 'HTTP ' + status + ' ' + body.error + '; no side effects';
    } finally {h.child.kill();}
  });
  await check('AC8 AC10 AC11 20 concurrent HTTP requests and intact private file', async () => {
    const h = await hub('concurrency', false, 'sleep 0.2');
    try {
      const caller = 'localhost:' + h.port;
      const extra = {headers: {Host: caller, Origin: 'http://' + caller}, body: {host: 'fixture.invalid', port: 4790}};
      const all = await Promise.all(Array.from({length: 20}, () => call(h, '#/needs', extra)));
      assert.equal(all.filter(([s, b]) => s === 200 && b.opened === 'now').length, 1, 'one now response; HTTP statuses ' + [...new Set(all.map(([status]) => status))]);
      assert.equal(all.filter(([s, b]) => s === 200 && b.opened === 'before').length, 19);
      assert.equal(count(h.calls), 1);
      const file = fs.readFileSync(h.door, 'utf8'), mtime = fs.statSync(h.door).mtimeMs;
      assert(file.includes(h.base + '#key=') && file.endsWith('&place=/needs")</script>'));
      assert.equal(fs.statSync(h.door).mode & 0o777, 0o600);
      assert.deepEqual(await call(h, '#/settings', extra), [200, {opened: 'before'}]);
      assert.equal(fs.readFileSync(h.door, 'utf8') === file && fs.statSync(h.door).mtimeMs === mtime, true);
      const key = fs.readFileSync(path.join(h.home, 'state/page.key'), 'utf8');
      assert.equal([all, fs.readFileSync(h.log, 'utf8'), fs.readFileSync(h.calls, 'utf8')].some(data => JSON.stringify(data).includes(key)), false);
      assert.equal(JSON.stringify(all).includes(h.door), false);
      return 'one now, 19 before, one opener, mode 0600, no key in observed outputs';
    } finally {h.child.kill();}
  });
  await check('AC12 a slow opener is still running when the hub replies', async () => {
    const h = await hub('slow', false, 'sleep 6; touch "$1.finished"');
    try {
      const started = performance.now();
      assert.deepEqual(await call(h, '#/needs'), [200, {opened: 'now'}]);
      const elapsed = Math.round(performance.now() - started);
      assert(elapsed < 10000, 'unlock reply exceeded ten seconds');
      assert.equal(fs.existsSync(h.door + '.finished'), false, 'opener had not finished when the hub replied');
      await until(() => fs.existsSync(h.door + '.finished'), 'opener finishing on its own');
      return 'reply at ' + elapsed + ' ms; opener completed afterward';
    } finally {h.child.kill();}
  });
} finally {
  socket?.close();
  for (const child of children) child.kill();
  await pause(600);
  fs.rmSync(root, {recursive: true, force: true, maxRetries: 5});
}
process.exitCode = failed ? 1 : 0;
