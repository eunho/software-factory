// Print each requested page after the real hub has populated it.
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import path from 'node:path';
import {spawn} from 'node:child_process';

const [chromePath, profile, origin] = process.argv.slice(2);
const chrome = spawn(chromePath, [
  '--headless=new', '--remote-debugging-port=0', '--no-first-run',
  '--user-data-dir=' + profile, 'about:blank',
], {stdio: 'ignore'});
const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
async function until(check) {
  for (const end = Date.now() + 10000; Date.now() < end; await sleep(100)) {
    const result = await check().catch(() => null);
    if (result) return result;
  }
  throw new Error('Timed out reading browser');
}

let socket;
try {
  const port = await until(async () => (
    await fs.readFile(path.join(profile, 'DevToolsActivePort'), 'utf8')
  ).split('\n')[0]);
  const page = await (await fetch(`http://127.0.0.1:${port}/json/version`)).json();
  socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, {once: true});
    socket.addEventListener('error', reject, {once: true});
  });
  const pending = new Map();
  let sequence = 0;
  socket.addEventListener('message', event => {
    const {id, result, error} = JSON.parse(event.data);
    if (pending.has(id)) {
      pending.get(id)(error ? Promise.reject(new Error(error.message)) : result);
      pending.delete(id);
    }
  });
  const cdp = (method, params, sessionId) => new Promise((resolve, reject) => {
    const id = ++sequence;
    const timeout = setTimeout(() => reject(new Error("CDP timed out: " + method)), 5000);
    pending.set(id, value => {
      clearTimeout(timeout);
      resolve(value);
    });
    socket.send(JSON.stringify({id, method, params, sessionId}));
  });
  const {targetId} = await cdp('Target.createTarget', {url: 'about:blank'});
  const {sessionId} = await cdp('Target.attachToTarget', {targetId, flatten: true});
  const send = (method, params) => cdp(method, params, sessionId);
  await send('Page.enable');
  await send('Runtime.enable');
  for (const [route, ready, selectors, expected] of [
    ['/#/agents', 'delivery-build',
      ['a.row .brand', 'a.row .dim'], ['claude-code', 'Starts when needed']],
    ['/#/agents/probe/delivery-build%40probe', 'gpt-probe',
      ['.title .brand', '.title .sub'], ['codex', 'codex · gpt-probe · low · fallback · probe']],
  ]) {
    console.log('Navigating to', route);
    await send('Page.navigate', {url: origin + route});
    const expression = `(() => {
      const main = document.querySelector('#main');
      if (!main?.textContent.includes(${JSON.stringify(ready)})) return null;
      const nodes = ${JSON.stringify(selectors)}.map(selector => main.querySelector(selector));
      if (!nodes.every(Boolean)) return null;
      return nodes.map(node => node.title || node.textContent.trim());
    })()`;
    const values = await until(async () => {
      const evaluated = await send('Runtime.evaluate', {expression, returnByValue: true});
      return evaluated.result.value;
    });
    console.log('Rendered fields:', JSON.stringify(values));
    assert.deepEqual(values, expected);
  }
} finally {
  socket?.close();
  chrome.kill();
  chrome.unref();
}
