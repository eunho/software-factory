// Verify the pushed dashboard in Chrome against a disposable HTTP fixture.
// Run from the repository root. CHROME can name a different Chrome executable.
// The fixture never contacts a running hub or writes agent settings.
import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {once} from 'node:events';
import {mkdtemp, readFile, rm} from 'node:fs/promises';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import {setTimeout as delay} from 'node:timers/promises';

// Known models observed in the read-only factory api /api/agents response.
const claude = ['fable', 'opus', 'sonnet', 'haiku'];
const codex = ['gpt-6.3-astra', 'gpt-6.2-astra', 'gpt-6.2-sol', 'gpt-6.1-terra',
  'gpt-6.1-sol', 'gpt-6-astra', 'gpt-6-sol', 'gpt-6-luna', 'gpt-5.6-luna'];
const custom = 'claude-opus-5-6';
const setting = {harness: 'claude-code', model: custom, retry_model: 'Opus', capacity: 2};
const agents = {
  defaults: {build: setting},
  projects: {pond: {team: 'test', roles: [{role: 'build', from: 'project', per_run: true, setting}]}},
  models: {'claude-code': claude, codex},
  efforts: ['low', 'high'],
  max_at_once: 10,
};
const board = {
  machine: 'fixture', attention: [{id: 'q-demo', summary: 'Question', destination: 'lead@test'}],
  proposals: [], events: [], instances: [{name: 'pond', status: 'running', seats: []}],
};
const posts = [];
let boardReads = 0;
const payloads = {'/api/board': board, '/api/work': {work: []}, '/api/agents': agents,
  '/api/projects': {teams: [], projects: []}, '/api/machines': {machines: []}};

const server = http.createServer(async (request, response) => {
  const json = (body, status = 200) =>
    response.writeHead(status, {'Content-Type': 'application/json'}).end(JSON.stringify(body));
  if (request.method === 'POST') {
    let body = '';
    for await (const piece of request) body += piece;
    if (request.url === '/api/do/inspect') {
      return json({repository: 'pond', path: '/fixture/pond', name: 'pond', base: 'main',
        configured: true, commands: {typecheck: 'make check', lint: 'make lint', test: 'make test'}});
    }
    posts.push([request.url, JSON.parse(body)]);
    if (request.url !== '/api/do/agents') return json({error: 'Unexpected action'}, 400);
    Object.assign(setting, posts.at(-1)[1].roles.build);
    return json({waiting: []});
  }
  if (request.url === '/api/board') boardReads++;
  if (request.url in payloads) return json(payloads[request.url]);
  const assets = {'/': ['dashboard.html', 'text/html'], '/app.js': ['app.js', 'text/javascript'],
    '/app.css': ['app.css', 'text/css']};
  const asset = assets[request.url];
  if (!asset) return json({ok: true}, 404);
  response.writeHead(200, {'Content-Type': asset[1]}).end(await readFile('src/web/' + asset[0]));
});
server.listen(0, '127.0.0.1');
await once(server, 'listening');
const origin = 'http://127.0.0.1:' + server.address().port;

const profile = await mkdtemp(path.join(os.tmpdir(), 'verify-models-'));
const chrome = spawn(process.env.CHROME ||
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
['--headless=new', '--remote-debugging-port=0', '--no-first-run', '--user-data-dir=' + profile,
  'about:blank'], {stdio: 'ignore'});
let socket;
try {
  let port;
  for (let attempt = 0; attempt < 75 && !port; attempt++) {
    port = await readFile(path.join(profile, 'DevToolsActivePort'), 'utf8')
      .then(body => body.split('\n')[0], () => delay(100));
  }
  assert.ok(port, 'Chrome opened a debugging port');
  const tabs = await (await fetch('http://127.0.0.1:' + port + '/json')).json();
  socket = new WebSocket(tabs.find(tab => tab.type === 'page').webSocketDebuggerUrl);
  await once(socket, 'open');
  let id = 0;
  const pending = new Map();
  socket.addEventListener('message', message => {
    const reply = JSON.parse(message.data);
    const request = pending.get(reply.id);
    if (!request) return;
    pending.delete(reply.id);
    clearTimeout(request.timer);
    if (reply.error) request.reject(Error(JSON.stringify(reply.error)));
    else request.resolve(reply.result);
  });
  const cdp = (method, params = {}) => new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(Error('CDP timeout: ' + method)), 6000);
    pending.set(++id, {timer, resolve, reject});
    socket.send(JSON.stringify({id, method, params}));
  });
  const browser = async expression => {
    const result = await cdp('Runtime.evaluate', {expression, returnByValue: true});
    if (result.exceptionDetails) throw Error(result.exceptionDetails.exception.description);
    return result.result.value;
  };
  const until = async expression => {
    for (let attempt = 0; attempt < 80; attempt++) {
      if (await browser(expression)) return;
      await delay(50);
    }
    throw Error('Browser condition timed out: ' + expression);
  };
  const navigate = async (fragment, ready) => {
    await browser('location.hash = ' + JSON.stringify(fragment));
    await until(ready);
  };
  const on = (label, tag = '') => `document.querySelector(${JSON.stringify(tag + '[aria-label="' + label + '"]')})`;
  const main = 'document.getElementById("main")';
  const title = text => `${main}.querySelector("h1")?.textContent === ${JSON.stringify(text)}`;
  const findButton = text => `[...${main}.querySelectorAll("button")].find(button => button.textContent === ${JSON.stringify(text)})`;
  const save = `[...${main}.querySelectorAll("button")].find(button => button.textContent.startsWith("Save"))`;
  const click = async expression => {
    const [x, y] = await browser(`(() => {
      const element = ${expression};
      element.scrollIntoView({block: 'center', inline: 'center'});
      const box = element.getBoundingClientRect();
      return [box.x + box.width / 2, box.y + box.height / 2];
    })()`);
    for (const type of ['mousePressed', 'mouseReleased']) {
      await cdp('Input.dispatchMouseEvent', {type, x, y, button: 'left', clickCount: 1});
    }
  };
  const key = async (key, code, windowsVirtualKeyCode) => {
    for (const type of ['rawKeyDown', 'keyUp']) {
      await cdp('Input.dispatchKeyEvent', {type, key, code, windowsVirtualKeyCode});
    }
  };
  const pick = (label, value) => browser(`(() => {
    const select = ${on(label, 'select')};
    select.value = ${JSON.stringify(value)};
    select.dispatchEvent(new Event('change', {bubbles: true}));
  })()`);
  const labels = ['build model', 'build model on a second try'];
  const getOptions = label => browser(`[...${on(label, 'select')}.options].map(option => option.textContent)`);

  await cdp('Emulation.setDeviceMetricsOverride', {width: 1280, height: 900, deviceScaleFactor: 1, mobile: false});
  await cdp('Page.navigate', {url: origin + '/#/settings'});
  await until(`Boolean(${on(labels[0])})`);
  const lockedRoutes = [
    ['#/settings', 'Agent settings for every project'], ['#/settings/pond', 'Agent settings for pond'],
    ['#/needs', 'Needs you'], ['#/machines', 'Machines'], ['#/add', 'Add a repository'],
    ['#/new/pond', 'New ticket'],
  ];
  const controlStyles = () => browser(`[...${main}.querySelectorAll('select,input,textarea')].map(element => {
    const style = getComputedStyle(element);
    return {label: element.getAttribute('aria-label'), disabled: element.disabled,
      fill: style.webkitTextFillColor, background: style.backgroundColor,
      border: style.borderStyle, opacity: Number(style.opacity)};
  })`);
  const contrast = style => {
    const luminance = color => color.match(/\d+/g).map(Number).slice(0, 3).reduce((sum, n, i) => {
      const s = n / 255;
      return sum + [0.2126, 0.7152, 0.0722][i] * (s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4);
    }, 0);
    return (luminance(style.fill) + 0.05) / (luminance(style.background) + 0.05);
  };
  const lockedStyles = new Map();
  for (const [fragment, heading] of lockedRoutes) {
    await navigate(fragment, title(heading));
    const notice = await browser(`[...${main}.querySelectorAll("p")].find(p => p.textContent.includes("This browser is locked"))?.textContent`);
    assert.match(notice, /settings cannot be changed.*until it is unlocked/);
    assert.ok(await browser(`[...${main}.querySelectorAll("code")].some(code => code.textContent === "factory open")`));
    if (fragment.startsWith('#/settings')) {
      assert.equal(await browser(`${main}.querySelectorAll("button.act").length`), 0);
      lockedStyles.set(fragment, await controlStyles());
    }
    console.log('ok AC1 locked', fragment, JSON.stringify(notice), 'factory open');
  }
  await cdp('Page.navigate', {url: origin + '/blank'});
  await until('location.pathname === "/blank"');
  await cdp('Page.navigate', {url: origin + '/#key=ab'});
  await until('location.hash === "#/home"');
  for (const [fragment, offControls] of lockedStyles) {
    const heading = lockedRoutes.find(([route]) => route === fragment)[1];
    await navigate(fragment, `Boolean(${on(labels[0], 'select')}) && ${title(heading)}`);
    const enabled = await controlStyles();
    assert.equal(enabled.length, offControls.length);
    for (const [index, off] of offControls.entries()) {
      const on = enabled[index];
      assert.equal(off.label, on.label);
      assert.equal(off.disabled, true);
      assert.equal(on.disabled, false);
      assert.equal(off.opacity, 1);
      assert.notEqual(off.fill, on.fill);
      assert.notEqual(off.border, on.border);
      assert.ok(contrast(off) >= 4.5, JSON.stringify(off));
    }
    console.log('ok AC2 AC3 all settings controls', fragment, 'count', enabled.length,
      'minimum contrast', Math.min(...offControls.map(contrast)).toFixed(2));
  }

  assert.deepEqual(await getOptions(labels[0]), ['its default', ...claude, custom, 'Other…']);
  assert.deepEqual(await getOptions(labels[1]), ['same', ...claude, 'Opus', 'Other…']);
  assert.equal(await browser(`${on(labels[1])}.value`), 'Opus');
  console.log('ok AC4 AC5 case-sensitive project entries', await getOptions(labels[1]));

  const primary = on(labels[0], 'select');
  await browser(`(window.held = ${primary}, held.focus())`);
  assert.equal(await browser(`document.activeElement === ${primary}`), true);
  await cdp('Input.dispatchKeyEvent', {type: 'keyDown', key: 'h', code: 'KeyH',
    text: 'h', unmodifiedText: 'h', windowsVirtualKeyCode: 72});
  await cdp('Input.dispatchKeyEvent', {type: 'keyUp', key: 'h', code: 'KeyH',
    windowsVirtualKeyCode: 72});
  assert.equal(await browser(`${primary}.value`), 'haiku');
  console.log('ok AC4 native keyboard selection', await browser(`${primary}.value`));

  await browser(`(window.held = ${primary}, held.focus())`);
  await click(primary);
  assert.equal(await browser(`${primary}.matches(':open')`), true);
  const readsAfterClick = boardReads;
  await delay(150);
  console.log('native popup after pointer release before changing fixture data',
    JSON.stringify({open: await browser(`${primary}.matches(':open')`), boardReads: boardReads - readsAfterClick}));
  board.machine = 'fixture changed';
  const beforeRefresh = boardReads;
  for (let attempt = 0; attempt < 80 && boardReads === beforeRefresh; attempt++) await delay(100);
  assert.ok(boardReads > beforeRefresh, 'periodic refresh requested the changed board');
  await delay(200);
  const popup = await browser(`({sameNode: ${primary} === window.held, open: ${primary}.matches(':open'),
    focused: document.activeElement === ${primary}})`);
  assert.equal(popup.sameNode, true);
  await key('Escape', 'Escape', 27);
  console.log('ok native list opened and was not redrawn by periodic refresh', JSON.stringify(popup));

  await pick('build harness', 'codex');
  for (const [index, label] of labels.entries()) {
    assert.deepEqual(await getOptions(label), [index === 0 ? 'its default' : 'same', ...codex, 'Other…']);
    assert.equal(await browser(`${on(label)}.value`), '');
  }
  console.log('ok AC4 AC9 complete Codex lists', JSON.stringify(codex));
  const widths = await browser(`(() => {
    const labels = ${JSON.stringify(labels)};
    const names = ${JSON.stringify([custom, ...codex])};
    return Object.fromEntries(labels.map(label => {
      const select = document.querySelector('select[aria-label="' + label + '"]');
      const style = getComputedStyle(select);
      const gauge = document.createElement('select');
      gauge.style.cssText = 'position:absolute;width:auto;max-width:none;font:' + style.font +
        ';padding:' + style.padding + ';border:' + style.border;
      document.body.append(gauge);
      const needed = Object.fromEntries(names.map(name => {
        gauge.replaceChildren(new Option(name));
        return [name, gauge.getBoundingClientRect().width];
      }));
      gauge.remove();
      return [label, {available: select.getBoundingClientRect().width, needed}];
    }));
  })()`);
  assert.equal(await browser('innerWidth'), 1280);
  for (const {available, needed} of Object.values(widths)) {
    assert.ok(Object.values(needed).every(width => width <= available), JSON.stringify(widths));
  }
  console.log('ok AC12 closed list widths at 1280px', JSON.stringify(widths));

  for (const label of labels) await pick(label, 'Other…');
  const customFields = labels.map(label => on(label + ', name', 'input'));
  await browser(`${customFields[0]}.focus()`);
  await cdp('Input.insertText', {text: '   '});
  await click(save);
  await until(`${main}.querySelector('[role=status]')?.textContent.includes('write a name or choose another entry')`);
  assert.deepEqual(posts, []);
  console.log('ok AC8 AC11 whitespace and empty names create no POST',
    await browser(`${main}.querySelector('[role=status]').textContent`));
  for (const [index, value] of [' gpt-6.2-sol ', ' gpt-6-luna '].entries()) {
    await browser(`(${customFields[index]}.focus(), ${customFields[index]}.select())`);
    await cdp('Input.insertText', {text: value});
  }
  await click(save);
  await until(`!${customFields[0]} && !${customFields[1]} && ${on(labels[1])}?.value === 'gpt-6-luna'`);
  assert.deepEqual(posts, [['/api/do/agents', {project: 'pond', roles: {build: {
    harness: 'codex', model: 'gpt-6.2-sol', effort: null, retry_model: 'gpt-6-luna',
    retry_effort: null, capacity: 2,
  }}}]]);
  console.log('ok AC7 AC13 one project Save from focused field', JSON.stringify(posts[0]));

  await navigate('#/add', `Boolean(document.getElementById('f-add-source'))`);
  await browser(`document.getElementById('f-add-source').focus()`);
  await cdp('Input.insertText', {text: '/fixture/pond'});
  await click(findButton('Look at it'));
  await until(`${main}.querySelectorAll('input:disabled').length === 3`);
  const styles = await browser(`(() => {
    const read = element => {
      const s = getComputedStyle(element);
      return {value: element.value, fill: s.webkitTextFillColor, background: s.backgroundColor,
        border: s.borderStyle, opacity: Number(s.opacity)};
    };
    return {on: read(document.getElementById('f-set-name')),
      off: [...${main}.querySelectorAll('input:disabled')].map(read)};
  })()`);
  assert.deepEqual(styles.off.map(style => style.value), ['make check', 'make lint', 'make test']);
  for (const style of styles.off) {
    assert.equal(style.opacity, 1);
    assert.notEqual(style.fill, styles.on.fill);
    assert.notEqual(style.border, styles.on.border);
    const ratio = contrast(style);
    assert.ok(ratio >= 4.5, JSON.stringify({style, ratio}));
    console.log('ok AC2 AC3 fixed check', JSON.stringify(style), 'contrast', ratio.toFixed(2));
  }
  console.log('Independent browser checks passed.');
} finally {
  socket?.close();
  const exited = once(chrome, 'exit');
  chrome.kill();
  await exited;
  server.closeAllConnections();
  server.close();
  await rm(profile, {recursive: true, force: true, maxRetries: 5, retryDelay: 100});
}
