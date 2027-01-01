'use strict';
// Everything shown comes from agents, tickets, or terminals. It only ever
// reaches the page as text nodes: nothing here builds HTML from a string.
const SVG = 'http://www.w3.org/2000/svg';
const $ = id => document.getElementById(id);
function h(tag, props, ...kids) {
  const [name, ...classes] = tag.split('.');
  const el = document.createElement(name || 'div');
  if (classes.length) el.className = classes.join(' ');
  for (const [key, value] of Object.entries(props || {})) {
    if (value == null || value === false) continue;
    if (key.startsWith('on')) el.addEventListener(key.slice(2), value);
    else el.setAttribute(key, value === true ? '' : value);
  }
  el.append(...kids.flat(9).filter(kid => kid != null && kid !== false));
  return el;
}
const ICONS = {
  home: 'M4 11l8-7 8 7v9h-5v-6H9v6H4z',
  needs: 'M4 5h16v11H9l-5 4zM12 8v3M12 13.200v.1',
  work: 'M4 5h4v14H4zM10 5h4v9h-4zM16 5h4v5h-4z',
  agents: 'M5 9h14v10H5zM12 9V5M9 13.500v1M15 13.500v1M2.500 13v3M21.500 13v3',
  projects: 'M3 6h6l2 3h10v10H3z',
  machines: 'M4 5h16v11H4zM2 19h20',
  mark: 'M4 20V10l5 3.500V10l5 3.500V5h6v15z',
};
function icon(name, cls) {
  const svg = document.createElementNS(SVG, 'svg');
  const path = document.createElementNS(SVG, 'path');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('aria-hidden', 'true');
  if (cls) svg.setAttribute('class', cls);
  for (const [key, value] of Object.entries({d: ICONS[name], fill: 'none', stroke: 'currentColor', 'stroke-width': 1.7, 'stroke-linejoin': 'round', 'stroke-linecap': 'round'})) path.setAttribute(key, value);
  svg.append(path);
  return svg;
}

// ---- data
const PHASES = ['triage', 'define', 'plan', 'build', 'verify', 'review', 'ship'];
const LANES = [['human', 'Needs you'], ...PHASES.map(p => [p, p[0].toUpperCase() + p.slice(1)]), ['done', 'Done']];
let data = null, seen = '', extra = {}, failing = false;
const stored = () => sessionStorage.getItem('factory-token');
async function get(path) {
  const token = stored();
  const res = await fetch(path, {cache: 'no-store', headers: token ? {Authorization: 'Bearer ' + token} : {}});
  if (res.status === 401) { const error = new Error('locked'); error.locked = true; throw error; }
  if (!res.ok) throw new Error((await res.json().catch(() => ({}))).error || 'HTTP ' + res.status);
  return (res.headers.get('content-type') || '').includes('json') ? res.json() : res.text();
}
const query = params => Object.entries(params).map(([k, v]) => k + '=' + encodeURIComponent(v)).join('&');

// The key `factory open` or "Unlock" puts in the address, with the page to go
// to, kept out of the history.
const arrived = location.hash.match(/^#key=([0-9a-f]+)(?:&place=(\/[\w.%@/-]*))?$/);
if (arrived) { localStorage.setItem('factory-key', arrived[1]); history.replaceState(null, '', '#' + (arrived[2] || '/home')); }
const LOCKED = 'This browser is locked, and nothing was changed.';
let locked_ = !localStorage.getItem('factory-key');
async function post(name, body) {
  const res = await fetch('/api/do/' + name, {method: 'POST', headers: {'Content-Type': 'application/json', 'X-Factory-Key': localStorage.getItem('factory-key') || ''}, body: JSON.stringify(body)});
  const got = await res.json().catch(() => ({}));
  if (res.status === 403 && got.error === 'locked') { locked_ = true; localStorage.removeItem('factory-key'); }
  if (!res.ok) throw new Error(got.error === 'locked' ? LOCKED : got.error || 'HTTP ' + res.status);
  return got;
}

// ---- words
function ago(at) {
  const s = Math.max(0, (Date.now() - Date.parse(at)) / 1000);
  if (!at || isNaN(s)) return '';
  if (s < 60) return 'now';
  if (s < 3600) return Math.floor(s / 60) + ' min';
  if (s < 86400) return Math.floor(s / 3600) + ' h';
  return Math.floor(s / 86400) + ' d';
}
const when = at => h('span.when', {title: at ? new Date(at).toLocaleString() : ''}, ago(at));
function took(run) {
  const s = Math.max(0, Math.round((Date.parse(run.ended_at || new Date()) - Date.parse(run.started_at)) / 1000));
  return s < 60 ? s + ' s' : Math.floor(s / 60) + ' min ' + (s % 60) + ' s';
}
const TONE = {done: 'green', pass: 'green', working: 'green', queued: 'blue', checking: 'purple', waiting: 'dim', fail: 'red', failed: 'red', stalled: 'orange', 'usage-limit': 'orange', 'session-error': 'orange', 'launch-failed': 'red', blocked: 'yellow', proposed: 'purple', wontfix: 'dim', human: 'yellow', blocker: 'red', major: 'orange', minor: 'yellow'};
const outcomeWords = outcome => ({'usage-limit': 'usage limit', 'session-error': 'error'})[outcome] || outcome;
// The factory's own sentence. Its addresses are fixed ones.
const linked = text => String(text).split(/(https:\/\/\S+)/).map((part, i) => i % 2 ? h('a.blue', {href: part, target: '_blank', rel: 'noreferrer noopener'}, part) : part);
const pill = (text, tone) => h('span.pill.' + (tone || TONE[text] || 'dim'), null, text);
const ACTIVITY = {working: 'working', queued: 'queued', checking: 'running checks', waiting: 'waiting'};
const seatName = address => String(address || '').split('@')[0];
const ticketLink = w => '#/work/' + encodeURIComponent(w.instance) + '/' + w.ticket;
const agentLink = s => '#/agents/' + encodeURIComponent(s.instance) + '/' + encodeURIComponent(s.address);
const many = (n, one) => n + ' ' + one + (n === 1 ? '' : 's');
// Harnesses paused at a usage limit, and the tickets that wait for one.
const LIMITS = {'five-hour': '5-hour limit', weekly: 'weekly limit', spend: 'spend limit', credits: 'credits used up', unknown: 'usage limit of an unknown kind'};
const clock = at => new Date(at).toLocaleString(undefined, {weekday: 'short', day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit'});
const pauseEnd = p => p.known ? 'until ' + clock(p.until) : 'the reset time is not known, next try ' + clock(p.until);
const waitsFor = w => w.waits_for || [];
const waitWords = w => waitsFor(w).length ? 'Waits for ' + waitsFor(w).map(p => p.harness + ' (' + LIMITS[p.kind] + '), paused since ' + clock(p.since) + ', ' + pauseEnd(p)).join('; or for ') + '.' : '';
// Errors that ended an agent's session, and the tickets that wait after one.
const ERRORS = {refused: "refused by the provider's safety check", 'signed-out': 'signed out', model: 'model not available', overloaded: 'service overloaded or not reachable'};
const errorWords = e => (ERRORS[e.kind] || 'another error') + (e.code || e.status ? ' (' + [e.code, e.status && 'HTTP ' + e.status].filter(Boolean).join(', ') + ')' : '');
// Only an error that the work may have caused uses up a try.
const usesTry = e => !ERRORS[e.kind] && e.kind !== 'access';
const afterWords = w => w.waits_after ? 'Waits after an error of ' + w.waits_after.harness + ': ' + errorWords(w.waits_after) + '. The next run starts ' + clock(w.waits_after.until) + '.' : '';
const waiting = w => waitWords(w) || afterWords(w);
// What a run or a seat works with; a value left to the harness is not there.
const uses = on => [on.runtime, on.model, on.effort].filter(Boolean).join(' · ');
// A working seat shows its open run. Records from before say nothing of the harness.
const inUse = (seat, run = seat.job && seat.job.run) => run && run.runtime ? run : seat;
const brand = runtime => h('span.brand' + (runtime === 'codex' ? '.codex' : ''), {title: runtime}, runtime === 'codex' ? 'X' : 'C');

function seats() {
  return data.board.instances.flatMap(i => i.seats.map(s => {
    const job = data.work.find(w => w.run && w.run.seat === s.address && w.instance === i.name);
    const state = job ? 'working' : s.live ? 'ready' : ['per-run', 'on-demand'].includes(s.recorded_status) ? 'idle' : 'off';
    return {...s, instance: i.name, job, state};
  }));
}
const SEAT_WORDS = {working: 'Working', ready: 'Ready', idle: 'Starts when needed', off: 'Not running'};
const needs = () => data.board.attention.length + data.board.proposals.length;
const inst = name => data.board.instances.length > 1 ? ' · ' + name : '';

// ---- buttons and forms
// What a person typed, by field name: the page is drawn again under them.
const typed = new Map(), notes = new Map(), busy = new Set();
function field(tag, name, props, ...kids) {
  const el = h(tag, {name, id: 'f-' + name, 'data-draft': name, oninput: () => typed.set(name, el.value), onchange: () => typed.set(name, el.value), ...props}, ...kids);
  const kept = typed.get(name);
  el.value = kept != null ? kept : (props && props.value) || el.value;
  return el;
}
const value = name => (typed.get(name) != null ? typed.get(name) : ($('f-' + name) || {}).value || '').trim();
const labeled = (words, input, hint) => h('label.field', null, h('span', null, words), input, hint && h('small', null, hint));
const forget = prefix => { for (const key of [...typed.keys()]) if (key.startsWith(prefix)) typed.delete(key); };
// One action at a time per place; what went wrong stays beside its button.
// Those a locked page shows are switched off, except the one that unlocks it.
function button(words, place, run, tone, ask) {
  return h('button.act' + (tone ? '.' + tone : ''), {type: 'button', disabled: busy.has(place) || locked_ && place !== 'unlock', onclick: async () => {
    if (ask && !confirm(ask)) return;
    busy.add(place); notes.delete(place); render();
    try { const said = await run(); if (said) notes.set(place, [said, 'green']); }
    catch (error) { notes.set(place, [error.message, 'red']); }
    busy.delete(place); seen = ''; await refresh(); render();
  }}, words);
}
const drawn = new Set();
const actions = (place, ...kids) => drawn.add(place) && h('div.actions', null, kids, busy.has(place) && h('span.dim', null, 'Working…'), notes.has(place) && h('span.' + notes.get(place)[1], {role: 'status'}, notes.get(place)[0]));
// Opens this page unlocked, in the default browser of the hub's computer. What
// it said stays when this page is unlocked too, until the person moves on.
let noticed = false;
const openUnlocked = () => post('unlock', {place: location.hash}).then(got => got.opened === 'before'
  ? 'An unlocked page was opened a moment ago in the default browser of the computer the factory runs on. Go on there. If it is gone, try again in half a minute.'
  : 'An unlocked page was opened in the default browser of the computer the factory runs on. Go on there.');
function unlock() {
  if (!locked_ && !notes.has('unlock')) return null;
  noticed = true;
  if (!locked_) return h('div.card', null, actions('unlock'));
  return h('div.card.unlock', null, h('p', null, 'This browser is locked: nothing can be changed here until it is unlocked.'),
    actions('unlock', button('Unlock', 'unlock', openUnlocked, 'main')),
    h('p.sub', null, '"Unlock" opens this page, unlocked, in the default browser of the computer the factory runs on. For another browser, run this in a terminal there and open the file it prints in that browser:'), command('factory open --print'));
}

function command(text) {
  const button = h('button', {type: 'button', onclick: async () => {
    try { await navigator.clipboard.writeText(text); button.textContent = 'Copied'; }
    catch { button.textContent = 'Select it'; }
    setTimeout(() => { button.textContent = 'Copy'; }, 1500);
  }}, 'Copy');
  return h('div.cmd', null, h('code', {tabindex: 0}, text), button);
}
const titleOf = (instance, ref) => (data.work.find(w => w.instance === instance && w.ticket === String(ref || '').toUpperCase()) || {}).title;
const instanceOf = item => item.destination.split('@')[1];

// ---- markdown, the small part agents use
function inline(text) {
  const out = [];
  let rest = text;
  while (rest) {
    const m = rest.match(/`([^`]+)`|\*\*([^*]+)\*\*|\[([^\]]+)\]\(([^)\s]+)\)/);
    if (!m) { out.push(rest); break; }
    if (m.index) out.push(rest.slice(0, m.index));
    if (m[1]) out.push(h('code', null, m[1]));
    else if (m[2]) out.push(h('b', null, m[2]));
    else if (/^https:\/\//.test(m[4])) out.push(h('a.blue', {href: m[4], target: '_blank', rel: 'noreferrer noopener'}, m[3]));
    else out.push(m[3]);
    rest = rest.slice(m.index + m[0].length);
  }
  return out;
}
function markdown(text) {
  const box = h('div.md'), lines = text.replace(/<!--[\s\S]*?-->/g, '').split('\n');
  const block = /^(#{1,6} |```|\s*([-*]|\d+\.) |>|\|)/;
  for (let i = 0; i < lines.length;) {
    const line = lines[i], head = line.match(/^(#{1,6}) (.*)/);
    if (!line.trim()) i++;
    else if (head) { box.append(h('h' + Math.min(3, head[1].length), null, inline(head[2]))); i++; }
    else if (line.startsWith('```')) {
      const code = [];
      for (i++; i < lines.length && !lines[i].startsWith('```'); i++) code.push(lines[i]);
      i++; box.append(h('pre', {tabindex: 0}, code.join('\n')));
    } else if (/^\s*([-*]|\d+\.) /.test(line)) {
      const list = h(/^\s*\d/.test(line) ? 'ol' : 'ul');
      for (; i < lines.length && lines[i].trim() && !/^(#|```)/.test(lines[i]); i++) {
        const item = lines[i].match(/^\s*(?:[-*]|\d+\.) (.*)/);
        if (item) list.append(h('li', null, inline(item[1].replace(/^\[x\] /i, '✓ ').replace(/^\[ \] /, '☐ '))));
        else if (list.lastChild) list.lastChild.append(' ', ...inline(lines[i].trim()));
      }
      box.append(list);
    } else if (line.startsWith('>')) {
      const quote = [];
      for (; i < lines.length && lines[i].startsWith('>'); i++) quote.push(lines[i].replace(/^> ?/, ''));
      box.append(h('blockquote', null, markdown(quote.join('\n')).childNodes.length ? [...markdown(quote.join('\n')).childNodes] : ''));
    } else if (line.startsWith('|')) {
      const table = h('table');
      for (let first = true; i < lines.length && lines[i].startsWith('|'); i++) {
        if (/^[|\s:-]+$/.test(lines[i])) continue;
        const cells = lines[i].replace(/^\||\|\s*$/g, '').split('|');
        table.append(h('tr', null, cells.map(cell => h(first ? 'th' : 'td', null, inline(cell.trim())))));
        first = false;
      }
      box.append(table);
    } else {
      const words = [];
      do words.push(lines[i++]); while (i < lines.length && lines[i].trim() && !block.test(lines[i]));
      box.append(h('p', null, inline(words.join(' '))));
    }
  }
  return box;
}

// ---- terminal colours
const ANSI = ['dim', 'red', 'green', 'yellow', 'blue', 'purple', 'cyan', ''];
function screen(text) {
  const pre = h('pre');
  let color = '', bold = false, faint = false;
  for (const part of text.replace(/\s+$/, '').split(/(\x1b\[[0-9;:]*m)/)) {
    const sgr = part.match(/^\x1b\[([0-9;:]*)m$/);
    if (!sgr) {
      const clean = part.replace(/\x1b\][^\x07\x1b]*(\x07|\x1b\\)|\x1b[^m]/g, '');
      const cls = [color, bold && 'bold', faint && 'faint'].filter(Boolean);
      if (clean) pre.append(cls.length ? h('span.' + cls.join('.'), null, clean) : clean);
      continue;
    }
    const codes = sgr[1].split(/[;:]/).map(Number);
    for (let i = 0; i < codes.length; i++) {
      const c = codes[i];
      if (c === 0) { color = ''; bold = faint = false; }
      else if (c === 1) bold = true;
      else if (c === 2) faint = true;
      else if (c === 22) bold = faint = false;
      else if (c === 39) color = '';
      else if (c >= 30 && c <= 37) color = ANSI[c - 30];
      else if (c >= 90 && c <= 97) color = ANSI[c - 90];
      else if (c === 38 || c === 48) {
        let rgb = null;
        if (codes[i + 1] === 2) { rgb = codes.slice(i + 2, i + 5); i += 4; }
        else if (codes[i + 1] === 5) { const n = codes[i + 2]; rgb = n < 16 ? ANSI[n % 8] : n > 231 ? Array(3).fill(8 + (n - 232) * 10) : [n - 16].flatMap(v => [Math.floor(v / 36), Math.floor(v / 6) % 6, v % 6]).map(v => v * 51); i += 2; }
        if (c === 38 && rgb != null) color = typeof rgb === 'string' ? rgb : nearest(rgb);
      }
    }
  }
  return pre;
}
function nearest([r, g, b]) {
  const max = Math.max(r, g, b), min = Math.min(r, g, b);
  if (max - min < 40) return max < 170 ? 'dim' : '';
  const hue = (max === r ? (g - b) / (max - min) + 6 : max === g ? (b - r) / (max - min) + 2 : (r - g) / (max - min) + 4) % 6 * 60;
  return hue < 15 || hue > 335 ? 'red' : hue < 38 ? 'orange' : hue < 70 ? 'yellow' : hue < 165 ? 'green' : hue < 200 ? 'cyan' : hue < 245 ? 'blue' : 'purple';
}

// ---- pages
const heading = (title, sub, ...rest) => h('div.title', null, h('div.grow', null, h('h1', null, title), h('p.sub', null, sub)), rest);
const workRow = w => h('a.row', {href: ticketLink(w)}, h('span.ref', null, w.ticket), h('span.text' + (waiting(w) ? '.wrap' : ''), null, w.title, waiting(w) ? h('span.why', null, waiting(w)) : null), pill(w.column === 'human' ? 'needs you' : w.state === 'wontfix' ? 'declined' : w.column, TONE[w.column] || 'blue'), when(w.since));

// ---- merges
const CASES = {'every-merge': 'You are asked before every merge', 'human-risk': 'Its risk is kept for people', 'no-risk': 'It has no usable risk on record', 'stand-in': 'Not everything it rests on outside is on record as tried for real', 'protected-path': 'It changes a protected path', 'policy-file': 'It changes the settings the factory works by', tries: 'A step used up its tries', changed: 'The code is not what you approved', 'cannot-tell': 'Something cannot be told'};
const RULE = {ask: 'Ask me first', proven: 'Merge it when it is proven', file: 'As the project\'s file says'};
const fact = (words, ...rest) => h('div.row', null, h('span.dim.fact', null, words), h('span.text.wrap', null, rest));
const oid = text => h('code', {title: text}, String(text || '').slice(0, 12));
// Why a commit counts as proven, from the factory's own records.
function proofRows(p) {
  const judge = v => v ? ['passed', v.harness && ' by ' + (v.harness === 'codex' ? 'Codex' : v.harness === 'claude-code' ? 'Claude Code' : v.harness), v.run && [' · ', h('span.ref', null, v.run)], ' ', when(v.at)] : 'not on record';
  return p ? [fact('Checks', p.checks.length ? p.checks.join(', ') + ' passed ' : 'not on record', p.checked_at && when(p.checked_at)), fact('Verified', judge(p.verify)), fact('Reviewed', judge(p.review)),
    fact('Risk', p.risks.length ? p.risks.map(r => r.phase + ': ' + (typeof r.value === 'string' ? r.value : JSON.stringify(r.value))).join(', ') : 'none recorded'),
    fact('Minor findings', p.minor.length ? many(p.minor.length, 'open finding') : 'none open')] : null;
}
// What verify proved with a stand-in only: reasons an agent wrote, one a line.
const lineList = all => h('ul.cases', null, all.map(line => h('li', null, line)));
// The question whether to merge, from the same data as any other question.
function mergeCard(q) {
  const {instance, ticket: ref, merge: m} = q, place = 'answer-' + instance + '-' + q.id;
  return h('div.card.ask.merge', null,
    h('div.row', null, pill('ready to merge', 'yellow'), h('a.ref', {href: '#/work/' + encodeURIComponent(instance) + '/' + ref}, ref), h('span.text', null, titleOf(instance, ref) || ''), when(q.created_at)),
    h('p.why', null, linked(q.reason)),
    m.changed && h('p.orange', null, 'The code changed since you approved this ticket.'),
    h('h3', null, 'Why you are asked'), h('ul.cases', null, m.cases.map(c => c.kind === 'stand-in' ? h('li', null, CASES[c.kind] + ':', lineList(c.about || [])) : h('li', null, CASES[c.kind] || c.kind, c.about && c.about.length ? ': ' + c.about.join(', ') : ''))),
    q.questions.map(a => h('div', null, h('h3', null, a.question), said('Recommended by the ship step', advised(a), 'green'))),
    leadNote(q),
    fact('Commit', oid(m.commit)), m.pull_request && /^https:\/\//.test(m.pull_request) && fact('Pull request', h('a.blue', {href: m.pull_request, target: '_blank', rel: 'noreferrer noopener'}, m.pull_request)), proofRows(m.proof),
    actions(place, button('Merge it', place, () => post('approve-merge', {project: instance, ticket: ref, question: m.question, commit: m.commit}).then(() => ''), 'main')),
    h('p.sub', null, 'Or write to the agent that ships it. An answer in words does not approve the merge.'),
    reply(q, true));
}
// How a ticket was merged, as it was then.
function mergedCard(m) {
  if (!m) return null;
  const by = m.judged.approval, now = m.judged.now, on = at => new Date(at).toLocaleString();
  return h('div.card', null, h('h2', null, 'Merge'),
    h('p.big', null, m.mark === 'approved' ? 'Approved by ' + by.by + ', ' + on(by.at) : m.mark === 'alone' ? 'Merged without a person' : 'Merged outside the factory, no approval on record'),
    m.mark === 'approved' && !m.step && h('p.sub', null, 'It was then merged outside the factory, not by its merge step.'),
    m.mark === 'alone' && h('p.sub', null, now.by === 'person' ? 'Allowed by the choice "' + RULE.proven + '", made ' + on(now.at) + '.' : 'Allowed by the project\'s file.'),
    fact('Commit checked', oid(m.commit)), m.merged && fact('Merge commit', oid(m.merged)), proofRows(m.proof), m.proof.minor.map(f => fact('', f.id + ' ' + f.title)));
}
function mergingPart(i, m) {
  if (!m) return null;
  const place = 'merging-' + i.name, chosen = m.choice || 'file';
  const pick = to => { const el = button(RULE[to], place, async () => {
    const got = await post('merging', {project: i.name, to}), ended = got.waited_for || [];
    return 'Saved.' + (ended.length ? ' A merge of ' + ended.join(', ') + ' was under way and ended first.' : '');
  }, chosen === to ? 'chosen' : '', to === 'proven' ? 'Tickets of ' + i.name + ' that are proven are then merged without asking you, except in the cases listed there. Go on?' : null); el.setAttribute('aria-pressed', chosen === to); return el; };
  return h('div.issues', null, h('div.row', null, h('span.text.wrap', null, h('b', null, 'When a ticket is ready to merge: '), RULE[m.now], h('span.dim', null, m.by === 'person' ? ' · chosen by a person' : ' · the project\'s file says so')), m.at && when(m.at)),
    m.why && h('p.yellow', null, 'You are asked first: ' + m.why + '.'),
    h('p.sub', null, 'You are asked in any case when a ticket has a risk kept for people or none on record, rests on something outside that is not on record as tried for real, changes a protected path or the settings file, used up its tries, or when one of these cannot be told.'),
    locked_ ? null : actions(place, ['ask', 'proven', 'file'].map(pick), busy.has(place) && h('span.dim', null, 'A merge under way ends first.')));
}
let allMerged = false;
function mergedList(list) {
  if (!list || !list.length) return null;
  return h('div.card.alone', null, h('h2', null, 'Merged without a person'),
    (allMerged ? list : list.slice(0, 8)).map(m => h('a.row', {href: ticketLink(m)}, h('span.ref', null, m.ticket), h('span.text', null, m.title), m.mark === 'outside' && pill('outside the factory', 'orange'), when(m.at))),
    list.length > 8 && !allMerged && h('div.actions', null, h('button.act', {type: 'button', onclick: () => { allMerged = true; render(); }}, 'Show all ' + list.length)));
}

// Words of an agent or the factory's finding, under who said them, as written.
const said = (who, text, tone) => text && text.trim() && h('div.said', null, h('span.' + (tone || 'dim'), null, who), h('p', null, text));
const filed = (who, part) => part && [said(who, part.text), part.cut && h('p.sub', null, 'This text goes on. Only its first 8,000 characters are shown.')];
const advised = q => (q.recommendation || '').trim() ? q.recommendation : '';
const leadSays = q => q.note && q.note.recommendation || '';
const leadNote = q => q.note && [said('Note from the lead, ' + seatName(q.note.seat), q.note.text), said('Recommended by the lead, ' + seatName(q.note.seat), leadSays(q), 'green')];
// One open question, as `/api/questions` and `/api/ticket` give it.
function questionCard(q) {
  if (q.merge) return mergeCard(q);
  const ref = q.ticket || '', asks = q.questions, lead = leadSays(q), by = q.step ? ' by the ' + q.step + ' step' : '';
  const none = !lead && h('p.sub', null, q.looking ? 'No recommended answer yet.' : 'No recommended answer was given.');
  return h('div.card.ask', null,
    h('div.row', null, pill('question', 'yellow'), ref && (q.external ? h('span.ref', null, ref) : h('a.ref', {href: '#/work/' + encodeURIComponent(q.instance) + '/' + ref}, ref)), h('span.text', null, titleOf(q.instance, ref) || q.summary), when(q.created_at)),
    h('p.why', null, linked(q.reason)),
    said('What the factory found', q.finding),
    q.findings.map(f => h('div.row', null, pill(f.severity || 'note'), h('span.text.wrap', null, f.title || f.id))),
    said('Latest word', q.status_summary),
    asks.map(a => h('div', null, h('h3', null, a.question), said('Recommended' + by, advised(a), 'green'), said('Why you', a.why_human), asks.length > 1 && !advised(a) && none && none.cloneNode(true))),
    filed('What it says', q.body), filed('From its file', q.file),
    leadNote(q),
    lead && ref && asks.some(advised) && h('p.sub', null, 'The buttons use what the lead recommends.'),
    q.looking && h('p.sub', null, 'The lead is still looking at this. You can answer now all the same.'),
    asks.length > 1 || asks.some(advised) ? null : none,
    ref && !q.external ? reply(q) : command('factory --instance ' + q.instance + ' queue show ' + q.id));
}
// `merge`: beside "Merge it", which takes the place of the recommendation.
function reply(q, merge) {
  const {instance, ticket: ref, id, questions: asks} = q, lead = leadSays(q), name = 'answer-' + instance + '-' + id;
  const send = text => async () => { if (!text.trim()) throw new Error('Write an answer first.'); await post('answer', {project: instance, ticket: ref, question: id, text}); typed.delete(name); };
  // What the lead recommends answers everything that is asked here.
  const advice = merge ? '' : lead ? 'Go with the recommendation: ' + lead : asks.length && asks.every(advised) ? asks.map(q => (asks.length > 1 ? q.question + ' ' : '') + 'Go with the recommendation: ' + q.recommendation).join('\n') : '';
  // Into the field, to change and send. Line ends as a field has them.
  const text = (lead || asks.map(q => (asks.length > 1 ? q.question + '\n' : '') + q.recommendation).join('\n\n')).replace(/\r\n?/g, '\n');
  const edit = () => {
    const el = $('f-' + name);
    if (el.value !== text) {
      if (el.value.trim() && !confirm('Replace what you wrote with the recommendation?')) return;
      el.value = text; typed.set(name, text);
      el.setSelectionRange(0, 0); el.scrollTop = 0;
    }
    el.focus();
  };
  return h('div', null, field('textarea', name, {rows: 3, 'aria-label': 'Your answer', placeholder: 'Your answer', disabled: locked_}),
    actions(name, advice && button('Go with the recommendation', name, send(advice), 'main'), advice && h('button.act', {type: 'button', disabled: busy.has(name) || locked_, onclick: edit}, 'Edit the recommendation'),
      // As it was written, the ends included.
      button('Send my answer', name, () => send(typed.get(name) || '')(), advice || merge ? '' : 'main')));
}
const move = (instance, ticket, to) => () => post('ticket', {project: instance, ticket, to}).then(() => '');
function proposalCard(p) {
  const place = 'ticket-' + p.instance + p.ticket;
  return h('div.card', null,
    h('div.row', null, pill('proposed', 'purple'), h('a.ref', {href: ticketLink(p)}, p.ticket), h('span.text', null, titleOf(p.instance, p.ticket) || '')),
    h('p.sub', null, 'An agent suggested this' + (p.parent ? ' while working on ' + p.parent : '') + '. It starts only if you approve it.'),
    actions(place, button('Approve', place, move(p.instance, p.ticket, 'approve'), 'main'), button('Decline', place, move(p.instance, p.ticket, 'decline'))));
}
function ticketActions(w) {
  const place = 'ticket-' + w.instance + w.ticket;
  if (locked_ || w.state === 'done' || w.column === 'proposed') return null;
  return actions(place, w.state === 'wontfix' ? button('Reopen', place, move(w.instance, w.ticket, 'reopen')) : button('Cancel ticket', place, move(w.instance, w.ticket, 'cancel'), '', 'Cancel ' + w.ticket + '?' + (w.run ? ' The agent working on it is stopped.' : '') + ' Its branch is kept.'));
}
function pauseCards() {
  const pauses = data.board.pauses || [], first = pauses.reduce((a, b) => a && Date.parse(a.until) <= Date.parse(b.until) ? a : b, null);
  return [pauses.length > 1 && h('div.card.paused', {role: 'status'}, h('b', null, 'Nothing starts: both harnesses are paused at a usage limit. '), first.known ? 'Work goes on by itself from ' + clock(first.until) + '.' : 'The next try is ' + clock(first.until) + '.'),
    pauses.map(p => {
      const place = 'harness-' + p.harness;
      return h('div.card.paused', null, h('div.row', null, pill('paused', 'yellow'), h('span.text.wrap', null, h('b', null, p.harness), ' · ' + LIMITS[p.kind])),
        h('p.sub', null, 'Paused since ' + clock(p.since) + ', ' + pauseEnd(p) + '. Nothing new starts on it. Work goes on by itself afterwards, and no try is used up.'),
        locked_ ? null : actions(place, button('End the pause', place, () => post('harness', {harness: p.harness, to: 'resume'}).then(() => ''), '', 'Waiting work starts on ' + p.harness + ' again at once. If the limit still holds, the first run that reaches it pauses it again. End the pause?')));
    }), pauses.length ? unlock() : null];
}
const projectPill = i => pill(i.paused ? 'paused' : i.status, i.paused ? 'yellow' : i.status === 'running' ? 'green' : i.status === 'stopped' ? 'dim' : 'orange');
function controls(i) {
  if (locked_) return null;
  const place = 'project-' + i.name, to = (step, force) => () => post('project', {project: i.name, to: step, force: !!force}).then(() => '');
  const working = data.work.filter(w => w.instance === i.name && w.run).length;
  return actions(place, i.status === 'stopped' ? button('Start', place, to('start')) : [
    i.paused ? button('Resume', place, to('resume'), 'main') : button('Pause', place, to('pause')),
    button('Stop', place, to('stop', working), '', working ? many(working, 'agent') + ' working on ' + i.name + ' will be stopped. Their unfinished step starts over later. Stop now?' : null)],
    i.paused && h('span.dim', null, 'Agents finish what they are on. Nothing new starts.'));
}
// GitHub issues as a way in, for a repository on github.com.
function issuesPart(i, s) {
  if (!s || !(s.repository || s.on)) return null;
  const place = 'issues-' + i.name, turn = on => () => post('issues', {project: i.name, on}).then(() => on ? 'On. Labelled issues show up within a minute.' : 'Off.');
  return h('div.issues', null, h('div.row', null, h('span.text.wrap', null, h('b', null, 'GitHub issues '), s.on ? ['labelled ', h('code', null, s.label), ' become tickets.'] : 'do not start work here.'), s.on && s.at && h('span.when', null, 'looked ', when(s.at))),
    s.problems.map(p => h('p.yellow', null, p[0].toUpperCase() + p.slice(1) + '.')),
    locked_ ? null : actions(place, s.on ? button('Stop taking issues', place, turn(false)) : button('Take GitHub issues', place, turn(true), '', 'Open issues in ' + s.repository + ' that you label "' + s.label + '" will start work. The factory posts its progress on the issue as your GitHub account, visible to anyone who can see the repository, and closes the issue when the work is done. Turn on?')));
}
// The factory's own repository: what is merged there can replace the factory.
const STAGES = {building: 'Building the new version.', waiting: 'The new version is ready. Nothing new starts until the agents at work finish; then it switches.', switching: 'Switching to the new version.'};
function updatePart(i, u) {
  if (!u) return null;
  const place = 'update-' + i.name, to = (step, said) => () => post('update', {project: i.name, to: step}).then(() => said), busy = STAGES[u.stage];
  return h('div.issues', null, h('div.row', null, h('span.text.wrap', null, h('b', null, 'This is the factory itself. '), u.on ? 'It updates itself after each merge.' : 'Merged changes are not installed by themselves.'), h('span.when', null, u.current ? 'up to date' : 'merged: ' + u.head.slice(0, 8))),
    busy && h('p.sub', null, busy), u.stage === 'failed' && h('p.yellow', null, 'The last update failed, and the version before it stays: ' + u.error),
    locked_ ? null : actions(place, u.on ? button('Stop updating by itself', place, to('off', 'Off.')) : button('Update by itself', place, to('on', 'On.'), '', 'After each merge you approve here, the factory builds the new version, waits until no agent is working, and switches to it. If the new version does not start, the old one comes back. Turn on?'),
      busy || u.current ? null : button('Update now', place, to('now', 'Started.'))));
}
const PAGES = {
  home() {
    const all = seats(), busy = all.filter(s => s.job), open = data.work.filter(w => !['done', 'proposed'].includes(w.column));
    const done = data.work.filter(w => w.state === 'done').sort((a, b) => b.since.localeCompare(a.since));
    const stat = (n, words, href) => h('a', {href}, h('b', null, String(n)), h('span', null, words));
    return [heading('Home', new Date().toLocaleDateString(undefined, {weekday: 'long', day: 'numeric', month: 'long'})),
      h('div.card.stats', null, stat(busy.length, busy.length === 1 ? 'agent working' : 'agents working', '#/agents'), stat(open.length, open.length === 1 ? 'ticket in progress' : 'tickets in progress', '#/work'), stat(needs(), needs() === 1 ? 'thing needs you' : 'things need you', '#/needs'), stat(done.length, done.length === 1 ? 'ticket finished' : 'tickets finished', '#/work')),
      pauseCards(),
      needs() ? h('div.card.ask', null, h('h2', null, 'Needs you'),
        data.board.attention.map(a => h('a.row', {href: '#/needs'}, pill('question', 'yellow'), h('span.ref', null, String(a.ticket || a.id).toUpperCase()), h('span.text', null, titleOf(instanceOf(a), a.ticket) || a.summary), when(a.created_at))),
        data.board.proposals.map(p => h('a.row', {href: '#/needs'}, pill('proposed', 'purple'), h('span.ref', null, p.ticket), h('span.text', null, titleOf(p.instance, p.ticket) || '')))) : null,
      h('div.cols', null,
        h('div.card', null, h('h2', null, 'In progress'), open.length ? open.map(workRow) : h('p.empty', null, data.board.instances.length ? h('a.blue', {href: '#/new'}, 'Create a ticket') : h('a.blue', {href: '#/add'}, 'Add a repository'), ' to give the agents work.')),
        h('div.card', null, h('h2', null, 'Finished'), done.length ? done.slice(0, 8).map(workRow) : h('p.empty', null, 'Nothing finished yet.'))),
      mergedList((extra.merged || {}).merged),
      h('div.card', null, h('h2', null, 'Recent activity'), data.board.events.length ? [...data.board.events].sort((a, b) => b.at.localeCompare(a.at)).slice(0, 12).map(e => h('div.row', null, h('span.text', null, e.message), when(e.at))) : h('p.empty', null, 'Nothing has happened yet.'))];
  },
  needs() {
    const got = extra.questions;
    const questions = () => got && got.error ? h('div.card.wrong', {role: 'status'}, got.error) : got ? got.questions.map(questionCard) : data.board.attention.length ? h('p.empty', null, 'Loading…') : null;
    return [heading('Needs you', needs() ? many(needs(), 'thing') + ' waiting for you.' : 'Nothing is waiting for you.'),
      needs() ? unlock() : null, questions(), data.board.proposals.map(proposalCard)];
  },
  work([, project]) {
    const mine = data.work.filter(w => !project || w.instance === project), several = !project && data.board.instances.length > 1;
    const lanes = LANES.map(([key, name]) => {
      let tiles = mine.filter(w => w.column === key || key === 'human' && w.column === 'proposed');
      const total = tiles.length;
      if (key === 'done') tiles = tiles.sort((a, b) => b.since.localeCompare(a.since)).slice(0, 12);
      return h('section.lane' + (key === 'human' && total ? '.hot' : ''), null, h('h2', null, name, h('span.dim', null, total || '')),
        tiles.map(w => h('a.tile', {href: ticketLink(w)}, h('span.ref', null, w.ticket), several && h('span.dim.proj', null, w.instance), h('p', null, w.title),
          h('div.foot', null, key === 'done' ? pill(w.state === 'wontfix' ? 'declined' : 'done', w.state === 'wontfix' ? 'dim' : 'green') : [h('span.dot.' + (w.activity === 'working' ? 'working' : w.activity === 'waiting' ? 'idle' : 'ready')), h('span', null, w.column === 'human' ? 'answer' : w.column === 'proposed' ? 'approve?' : waitsFor(w).length ? 'usage limit' : w.waits_after ? 'after an error' : ACTIVITY[w.activity])], h('span', null, ago(w.since)), w.attempts > 1 && key !== 'done' && h('span.orange', null, 'try ' + w.attempts)))));
    });
    const p = project && data.board.instances.find(i => i.name === project);
    if (project && !p) return [heading('Project not found', project)];
    return [heading(project || 'Work', many(mine.filter(w => w.column !== 'done').length, 'open ticket') + ' · ' + many(mine.filter(w => w.column === 'done').length, 'closed ticket'), h('a.act.main', {href: '#/new' + (project ? '/' + encodeURIComponent(project) : '')}, 'New ticket')),
      p && controls(p), h('div.board', null, lanes)];
  },
  projects() {
    const info = extra.projects || {projects: []};
    return [heading('Projects', many(data.board.instances.length, 'repository').replace('repositorys', 'repositories'), h('a.act.main', {href: '#/add'}, 'Add a repository')),
      data.board.instances.length ? data.board.instances.map(i => {
        const more = info.projects.find(p => p.name === i.name) || {}, open = data.work.filter(w => w.instance === i.name && w.column !== 'done');
        return h('div.card', null, h('div.row', null, h('a.big', {href: '#/work/' + encodeURIComponent(i.name)}, i.name), projectPill(i), h('span.text', null, ''), h('span.when', null, many(open.length, 'open ticket') + ' · ' + many(open.filter(w => w.run).length, 'agent') + ' working')),
          h('p.sub', null, [more.repository || i.cwd, more.base && 'into ' + more.base, 'team ' + i.spec].filter(Boolean).join(' · ')),
          more.problem && h('p.yellow', null, 'No ticket can finish yet: ' + more.problem + '.'), controls(i), mergingPart(i, more.merging), issuesPart(i, more.issues), updatePart(i, more.update));
      }) : h('div.card', null, h('p.empty', null, 'No repository yet. Add one, then give it tickets.'))];
  },
  add() {
    if (locked_) return [heading('Add a repository', ''), unlock()];
    const found = notes.get('found'), teams = (extra.projects || {}).teams || [];
    const top = [h('p.crumb', null, h('a', {href: '#/projects'}, 'Projects'), ' › Add'), heading('Add a repository', 'The factory works on its tickets and opens pull requests there.'),
      h('div.card', null, labeled('Repository', field('input', 'add-source', {placeholder: 'owner/name, https://github.com/…, or /full/path', autocomplete: 'off', spellcheck: 'false'}), 'An address is copied to this computer first. A folder is used where it is.'),
        actions('look', button('Look at it', 'look', async () => { notes.delete('found'); forget('set-'); const got = await post('inspect', {source: value('add-source')}); notes.set('found', got); }, found ? '' : 'main')))];
    if (!found) return top;
    if (found.project) return [...top, h('div.card', null, h('p', null, 'This repository is already the project ', h('a.blue', {href: '#/work/' + found.project}, found.project), '.'))];
    const check = (name, words) => labeled(words, found.configured ? h('input', {value: found.commands[name] || '', disabled: true}) : field('input', 'set-' + name, {value: found.commands[name] || '', spellcheck: 'false', autocomplete: 'off'}));
    return [...top, h('div.card', null, h('h2', null, found.repository),
      h('p.sub', null, found.path + ' · work goes into ' + found.base),
      labeled('Project name', field('input', 'set-name', {value: found.name, autocomplete: 'off'}), 'Lowercase letters, digits, and dashes.'),
      teams.length > 1 && labeled('Team', field('select', 'set-team', {value: 'sdlc-factory'}, teams.map(t => h('option', {value: t.name}, t.name)))),
      h('p.label', null, 'Checks'), h('p.sub', null, found.configured ? 'Read from ' + found.base + '.' : 'Every ticket must pass these before it can merge. Fill in at least one.'),
      check('typecheck', 'Type check'), check('lint', 'Lint'), check('test', 'Tests'),
      !found.configured && labeled('When a ticket is ready to merge', field('select', 'set-merge', {value: found.merge}, h('option', {value: 'auto'}, 'Merge it'), h('option', {value: 'human'}, 'Ask me first'))),
      !found.configured && h('p.sub', null, 'Adding commits these settings to ' + found.base + ' as docs/sdlc/config.json and pushes it.'),
      actions('adding', button(found.configured ? 'Add project' : 'Commit settings and add project', 'adding', async () => {
        const got = await post('add-project', {path: found.path, name: value('set-name'), spec: value('set-team') || null, merge: found.configured ? null : value('set-merge'), commands: found.configured ? {} : {typecheck: value('set-typecheck'), lint: value('set-lint'), test: value('set-test')}});
        notes.delete('found'); forget('set-'); forget('add-'); location.hash = '#/work/' + got.project;
        if (got.errors.length) notes.set('project-' + got.project, [got.errors.join(' '), 'red']);
      }, 'main')))];
  },
  new([, project]) {
    if (locked_) return [heading('New ticket', ''), unlock()];
    const names = data.board.instances.filter(i => i.status !== 'stopped').map(i => i.name);
    if (!names.length) return [heading('New ticket', 'No project is running. '), h('a.act.main', {href: '#/add'}, 'Add a repository')];
    return [h('p.crumb', null, h('a', {href: '#/work'}, 'Work'), ' › New'), heading('New ticket', 'Agents take it from here to merged code, and ask you only when they must.'),
      h('div.card', null, names.length > 1 && labeled('Project', field('select', 'new-project', {value: names.includes(project) ? project : names[0]}, names.map(n => h('option', {value: n}, n)))),
        labeled('Title', field('input', 'new-title', {autocomplete: 'off', maxlength: 200})), labeled('What should be done?', field('textarea', 'new-text', {rows: 9}), 'Say what should be different when it is done. Markdown works.'),
        actions('new', button('Create ticket', 'new', async () => {
          const to = names.length > 1 ? value('new-project') : names[0];
          if (!value('new-title')) throw new Error('Give it a title.');
          const got = await post('add-ticket', {project: to, title: value('new-title'), text: value('new-text')});
          forget('new-'); location.hash = '#/work/' + to + '/' + got.ticket;
        }, 'main')))];
  },
  ticket([, instance, ref, tab = 'overview', ...name]) {
    const d = extra[instance + '/' + ref];
    if (!d) return [h('p.empty', null, 'Loading…')];
    if (d.error) return [heading(ref, d.error)];
    const w = d.work, base = '#/work/' + encodeURIComponent(instance) + '/' + ref, file = name.join('/');
    const steps = h('div.steps', null, PHASES.map(phase => {
      const runs = d.runs.filter(r => r.phase === phase), last = runs[runs.length - 1], now = w.column === phase;
      const asks = w.column === 'human' && d.status && d.status.phase === phase;
      // A step after the current one was sent back: it is not done.
      const at = PHASES.indexOf(w.column === 'human' ? (d.status || {}).phase : w.column), again = last && at >= 0 && PHASES.indexOf(phase) > at;
      const passed = last && last.outcome === 'done' && !now && !again;
      return h('div.step' + (asks ? '.ask' : now ? '.now' : passed ? '.done' : again ? '.again' : ''), null, h('b', null, phase[0].toUpperCase() + phase.slice(1)),
        asks ? 'needs you' : now ? waitsFor(w).length ? 'waits for a limit' : w.waits_after ? 'waits after an error' : ACTIVITY[w.activity] : again ? 'to repeat' : last ? (last.outcome === 'done' ? 'done' : outcomeWords(last.outcome) || 'running') : 'not yet', runs.length > 1 ? ' · ' + runs.length + ' runs' : '');
    }));
    const link = (key, words) => h('a', {href: base + '/' + key, 'aria-current': tab === key ? 'page' : null}, words);
    const files = d.files.filter(f => f !== 'status.json');
    let body;
    if (tab === 'files') {
      const text = file && extra[instance + '/' + ref + '/' + file];
      body = [unlock(), files.length ? h('div.files', null, h('div.list', null, files.map(f => h('a', {href: base + '/files/' + f, 'aria-current': f === file ? 'page' : null}, f))),
        h('div.card', null, !file ? h('p.empty', null, 'Choose a file.') : text == null ? h('p.empty', null, 'Loading…') : file.endsWith('.md') ? markdown(text) : h('pre', {tabindex: 0}, text)))
        : h('p.empty', null, 'The branch has no files yet.')];
    } else if (tab === 'runs') {
      body = h('div.card', null, d.runs.length ? [...d.runs].reverse().map(r => h('div.row', null, h('span.ref', null, r.id), h('span.text.wrap', null, (r.phase || 'work') + ' · ' + seatName(r.seat), h('span.dim', null, ' ' + uses(r)), r.fallback ? h('span.why', null, 'On the fallback: ' + r.fallback) : r.paused && h('span.why', null, 'On the main harness: ' + r.paused + ' was paused at a usage limit'), r.outcome === 'usage-limit' && h('span.why', null, 'Stopped by a usage limit. This is no try.'), r.outcome === 'session-error' && h('span.why', null, 'The session ended with an error: ' + errorWords(r.error || {}) + '. ' + (usesTry(r.error || {}) ? 'This used up a try.' : 'This is no try.'))), r.fallback && pill('fallback', 'orange'), pill(outcomeWords(r.outcome) || 'working', TONE[r.outcome]), h('span.when', null, took(r)), when(r.started_at))) : h('p.empty', null, 'No agent has worked on it yet.'));
    } else {
      const s = d.status || {}, findings = s.findings || [], gate = d.gates.slice().sort((a, b) => b.at.localeCompare(a.at))[0], v = d.verdicts;
      const proof = (words, ok, text, at) => h('div.row', null, h('span.' + (ok ? 'green' : ok === false ? 'red' : 'dim'), null, ok ? '✓' : ok === false ? '✗' : '–'), h('span.text', null, words, h('span.dim', null, ' ' + text)), at && when(at));
      body = [
        d.questions.length || w.column === 'proposed' ? unlock() : null,
        d.questions.map(questionCard),
        w.column === 'proposed' ? proposalCard({ticket: ref, instance, parent: w.parent}) : null,
        mergedCard(d.merged),
        d.stand_ins && d.stand_ins.length ? h('div.card.stand-ins', null, h('h2', null, 'Not tried for real'), h('p.sub', null, 'What the ticket rests on outside the repository was replaced in these proofs, or it is not on record how they were done.'), lineList(d.stand_ins)) : null,
        s.summary && h('div.card', null, h('h2', null, 'Latest word'), h('p', null, s.summary)),
        h('div.cols', null,
          h('div.card', null, h('h2', null, 'Proof'),
            proof('Checks', gate ? gate.passed : null, gate ? (gate.passed ? gate.checks.join(', ') + ' passed' : 'failed: ' + gate.failed_check) + ' on ' + gate.oid.slice(0, 8) : 'have not run', gate && gate.at),
            proof('Verified', v.verify ? true : null, v.verify ? 'on ' + v.verify.oid.slice(0, 8) : 'not yet', v.verify && v.verify.at),
            proof('Reviewed', v.review ? true : null, v.review ? 'on ' + v.review.oid.slice(0, 8) : 'not yet', v.review && v.review.at),
            proof('Proven', v.cleared ? true : null, v.cleared ? 'on ' + v.cleared.oid.slice(0, 8) : 'not yet', v.cleared && v.cleared.at)),
          h('div.card', null, h('h2', null, 'Findings'), findings.length ? findings.map(f => h('div.row', null, pill(f.severity || 'note'), h('span.text.wrap', null, f.title || f.id), h('span.when', null, f.open ? 'open' : 'fixed'))) : h('p.empty', null, 'No findings on record.'))),
        h('div.card', null, h('h2', null, 'Request'), markdown(d.text.replace(/^# .*\n/, '').replace(/^> ?/gm, ''))),
        h('div.card', null, h('h2', null, 'History'), [...d.history].reverse().map(e => h('div.row', null, h('span.text.wrap', null, h('b', null, e.state), h('span.dim', null, e.note ? ' ' + e.note : '')), h('span.when', null, seatName(e.actor)), when(e.at))))];
    }
    return [h('p.crumb', null, h('a', {href: '#/work'}, 'Work'), ' › ' + ref), heading(w.title, [ref, w.category, w.parent && 'part of ' + w.parent, w.repo.split('/').pop()].filter(Boolean).join(' · ') + inst(instance), w.issue && h('a.act', {href: w.issue.url, target: '_blank', rel: 'noopener noreferrer'}, 'Issue #' + w.issue.number), pill(w.column === 'human' ? 'needs you' : w.state)), steps,
      waitsFor(w).length ? h('div.card.paused', {role: 'status'}, waitWords(w), ' It then goes on by itself, and no try is used up.') : w.waits_after ? h('div.card.paused', {role: 'status'}, afterWords(w), usesTry(w.waits_after) ? '' : ' No try is used up.') : null,
      ticketActions(w),
      h('div.tabs', null, link('overview', 'Overview'), link('files', 'Files ' + (files.length || '')), link('runs', 'Runs ' + (d.runs.length || ''))), body];
  },
  agents() {
    return [heading('Agents', many(seats().filter(s => s.job).length, 'agent') + ' working', h('a.act', {href: '#/settings'}, 'Settings')), h('div.card', null, seats().map(s => h('a.row', {href: agentLink(s)}, h('span.dot.' + s.state), brand(inUse(s).runtime), h('span.text', null, seatName(s.address), h('span.dim', null, s.job ? ' ' + s.job.ticket + ' · ' + s.job.title : ' ' + SEAT_WORDS[s.state] + inst(s.instance))), s.queued ? pill(s.queued + ' queued', 'blue') : null, s.job ? h('span.when.uses', null, uses(inUse(s))) : null, s.job ? when(s.job.run.started_at) : null)))];
  },
  machines() {
    const got = extra.machines;
    if (!got || !got.machines) return [heading('Machines', got ? got.error : ''), got ? null : h('p.empty', null, 'Loading…')];
    const card = m => {
      const place = 'machine-' + (m.here ? '' : m.name), name = m.here ? '' : m.name;
      const [state, tone] = m.refused ? ['refused', 'red'] : {online: ['online', 'green'], offline: ['offline', 'red']}[m.state] || ['not checked yet', 'dim'];
      const tools = m.tools.map(t => {
        const signed = {yes: 'signed in', no: 'not signed in', unknown: 'sign-in unknown'}[t.signed_in];
        return h('div.tool', null, h('div.row', null, h('span.ref', null, t.name), h('span.text.wrap' + (t.fix ? '.yellow' : ''), null, t.installed ? ['installed', t.version, signed].filter(Boolean).join(' · ') : 'missing')), t.fix && command(t.fix));
      });
      return h('div.card.machine', null,
        h('div.row', null, h('span.big', null, m.name), m.here && pill('this computer', 'blue'), pill(state, tone), h('span.text.dim', null, m.destination || '')),
        h('p.sub', null, 'Last reached: ', m.reached_at ? when(m.reached_at) : 'never reached', ' · Last check: ', m.checked_at ? when(m.checked_at) : 'not checked yet'),
        m.problem && h('p.yellow', null, m.problem),
        m.fix && command(m.fix),
        m.old && h('p.orange', null, 'Old findings, from an earlier check:'),
        tools,
        !locked_ && actions(place, !m.refused && button('Check again', place, () => post('machine', {to: 'check', name}).then(() => '')),
          !m.here && button('Remove', place, () => post('machine', {to: 'remove', name}).then(() => ''), '', 'Remove ' + m.name + ' from the machines? Its stored check results are dropped.')));
    };
    const add = () => h('div.card', null, h('h2', null, 'Add a machine'),
      labeled('Name', field('input', 'machine-name', {autocomplete: 'off', spellcheck: 'false'}), 'Lowercase letters, digits, and dashes.'),
      labeled('Destination', field('input', 'machine-destination', {placeholder: 'host, user@host, or an ssh alias', autocomplete: 'off', spellcheck: 'false'}), 'What you would give ssh. It must sign in with a key, without asking anything.'),
      actions('add-machine', button('Add machine', 'add-machine', async () => {
        await post('machine', {to: 'add', name: value('machine-name'), destination: value('machine-destination')});
        forget('machine-');
      }, 'main')));
    return [heading('Machines', 'This computer and the ones you added, checked about once a minute.'),
      got.error && h('div.card.wrong', null, got.error),
      unlock(), got.machines.map(card), !locked_ && add()];
  },
  settings([, project]) {
    const s = extra.agents;
    if (!s) return [h('p.empty', null, 'Loading…')];
    if (s.error) return [heading('Agent settings', s.error)];
    const mine = project ? s.projects[project] : Object.values(s.projects).find(p => p.roles);
    if (!mine || mine.error) return [heading('Agent settings', mine ? mine.error : project ? 'Project not found.' : 'Add a repository first.')];
    const scope = 'team-' + (project || '') + '-', FIELDS = ['harness', 'model', 'effort', 'fallback', 'fallback_model', 'fallback_effort', 'retry_model', 'retry_effort', 'capacity'];
    const HARNESS = {'claude-code': 'Claude Code', codex: 'Codex'};
    // The saved value of a field: the fallback is one of its own in the setting.
    const was = (r, f) => { const own = r.setting.fallback || {}; return String({fallback: own.harness, fallback_model: own.model, fallback_effort: own.effort, capacity: r.setting.capacity || 1}[f] || (f.startsWith('fallback') ? '' : r.setting[f]) || ''); };
    // For every project, a role without a setting is up to each team.
    const shown = mine.roles.map(r => project ? r : {...r, setting: s.defaults[r.role] || r.setting, from: s.defaults[r.role] ? 'default' : typed.has(scope + r.role + '-harness') ? 'new' : 'team'});
    const now = (r, f) => { const kept = typed.get(scope + r.role + '-' + f); return String(kept != null ? kept : was(r, f)).trim(); };
    // "Other…" is a mark beside the model, which stays the name to save: empty until one is written.
    const MODELS = {model: 'model', fallback_model: 'fallback model'}, OTHER = '-other';
    const other = (r, f) => typed.has(scope + r.role + '-' + f + OTHER);
    const differs = r => r.from === 'new' || Object.keys(MODELS).some(f => other(r, f)) || FIELDS.some(f => now(r, f) !== was(r, f));
    // The second try gave way to the fallback: its old values go once a person sets one.
    const drops = r => now(r, 'fallback') && !was(r, 'fallback');
    const retry = (r, f) => drops(r) ? '' : now(r, f);
    const changed = () => shown.filter(differs), saveWords = () => changed().length ? 'Save ' + many(changed().length, 'change') : 'Save';
    // Typing marks the page in place: drawing it again would replace Save under the pointer, and the click would be lost.
    const lines = new Map(), mark = () => { for (const [r, line] of lines) line.classList.toggle('changed', differs(r)); if (saving) saving.textContent = saveWords(); };
    const entry = r => ({harness: now(r, 'harness'), model: now(r, 'model') || null, effort: now(r, 'effort') || null, ...(r.per_run ? {...(drops(r) ? {} : {retry_model: now(r, 'retry_model') || null, retry_effort: now(r, 'retry_effort') || null}), fallback: now(r, 'fallback') ? {harness: now(r, 'fallback'), model: now(r, 'fallback_model') || null, effort: now(r, 'fallback_effort') || null} : null, capacity: Number(now(r, 'capacity')) || 1} : {})});
    const save = (roles, prefix) => async () => { const got = await post('agents', {project: project || null, roles}); forget(prefix); return got.waiting.length ? 'Saved. ' + 'It counts when ' + got.waiting.map(seatName).join(', ') + ' next ' + (got.waiting.length > 1 ? 'start.' : 'starts.') : 'Saved. It counts from the next run.'; };
    const empty = (r, f) => { typed.set(scope + r.role + '-' + f, ''); typed.delete(scope + r.role + '-' + f + OTHER); };
    // What a chosen harness means for the fields that hang on it.
    const follow = {
      harness: r => {
        for (const f of ['model', 'retry_model']) empty(r, f);
        if (!now(r, 'fallback')) return;
        typed.set(scope + r.role + '-fallback', now(r, 'harness') === 'codex' ? 'claude-code' : 'codex');
        empty(r, 'fallback_model');
      },
      fallback: r => { for (const f of ['fallback_model', 'fallback_effort']) { empty(r, f); if (now(r, 'fallback') && now(r, 'fallback') === was(r, 'fallback')) typed.delete(scope + r.role + '-' + f); } },
    };
    const put = (r, f, words, tag, props, ...kids) => { const name = scope + r.role + '-' + f; const el = field(tag, name, {'aria-label': r.role + ' ' + words, value: was(r, f), disabled: locked_, ...props}, ...kids); if (tag === 'select') el.addEventListener('change', () => { if (follow[f]) follow[f](r); render(); }); else el.addEventListener('input', mark); return el; };
    // The harness's known models, a set or chosen one that is not among them, and "Other…" with a field for the name.
    const models = (r, f, on, first) => {
      const name = scope + r.role + '-' + f, label = r.role + ' ' + MODELS[f], open = other(r, f), harness = now(r, on);
      const chosen = open ? '' : now(r, f), set = harness === was(r, on) && was(r, f);
      const names = [...new Set(['', ...(s.models[harness] || []), set || '', chosen])];
      // Entries are told apart by their place: a model may be called anything.
      const list = field('select', name, {'aria-label': label, disabled: locked_ || !harness, oninput: null, onchange: () => {
        const at = list.selectedIndex;
        typed.set(name, names[at] || '');
        if (at === names.length) typed.set(name + OTHER, 'yes'); else typed.delete(name + OTHER);
        render();
      }}, names.map(n => h('option', {value: n}, n || first)), h('option', null, 'Other…'));
      list.selectedIndex = open ? names.length : names.indexOf(chosen);
      if (!open) return h('div', null, list);
      const input = field('input', name, {id: 'f-' + name + OTHER, 'aria-label': label + ', name', placeholder: 'model name', disabled: locked_, autocomplete: 'off', spellcheck: 'false'});
      input.addEventListener('input', mark);
      return h('div', null, list, input);
    };
    const efforts = first => [h('option', {value: ''}, first), s.efforts.map(e => h('option', {value: e}, e))];
    const rows = shown.map(r => {
      if (r.from === 'team' && !project) return h('div.role', null, h('div', {title: r.about}, h('b', null, r.role)), h('p.dim.span', null, 'Each project\'s team decides.'), h('div', null, !locked_ && h('button.act', {type: 'button', onclick: () => { for (const f of FIELDS) typed.set(scope + r.role + '-' + f, was(r, f)); render(); }}, 'Set')));
      const line = h('div.role' + (differs(r) ? '.changed' : ''), null, h('div', {title: r.about}, h('b', null, r.role), h('small', null, {project: 'set here', default: project ? 'as every project' : 'set here', team: 'from the team', new: 'not saved'}[r.from])),
        put(r, 'harness', 'harness', 'select', {}, Object.keys(HARNESS).map(name => h('option', {value: name}, HARNESS[name]))),
        models(r, 'model', 'harness', 'its default'), put(r, 'effort', 'effort', 'select', {}, efforts('its default')),
        r.per_run ? [put(r, 'fallback', 'fallback', 'select', {}, h('option', {value: ''}, 'none'), Object.keys(HARNESS).filter(name => name !== now(r, 'harness')).map(name => h('option', {value: name}, HARNESS[name]))),
          models(r, 'fallback_model', 'fallback', now(r, 'fallback') ? 'its default' : '–'), put(r, 'fallback_effort', 'fallback effort', 'select', {disabled: locked_ || !now(r, 'fallback')}, efforts(now(r, 'fallback') ? 'its default' : '–')), put(r, 'capacity', 'at once', 'input', {type: 'number', min: 1, max: s.max_at_once})] : [h('i'), h('i'), h('i'), h('i')],
        h('div', null, !locked_ && (r.from === (project ? 'project' : 'default') ? button('Reset', 'team', save({[r.role]: null}, scope + r.role + '-')) : r.from === 'new' ? h('button.act', {type: 'button', onclick: () => { forget(scope + r.role + '-'); render(); }}, 'Leave out') : null)),
        r.per_run && (was(r, 'retry_model') || was(r, 'retry_effort')) && h('p.dim.kept', null, retry(r, 'retry_model') || retry(r, 'retry_effort')
          ? 'A second try on ' + HARNESS[now(r, 'harness')] + ' uses ' + [retry(r, 'retry_model') && 'model ' + retry(r, 'retry_model'), retry(r, 'retry_effort') && 'effort ' + retry(r, 'retry_effort')].filter(Boolean).join(' and ') + '. This is an older setting; setting a fallback removes it.'
          : 'Saving removes the older setting for a second try.'));
      lines.set(r, line);
      return line;
    });
    // What changed is worked out at the click: typing does not draw the page again.
    const saving = locked_ ? null : button(saveWords(), 'team', () => { const roles = changed(); if (!roles.length) throw new Error('Nothing changed.');
      const unnamed = roles.flatMap(r => Object.keys(MODELS).filter(f => other(r, f) && !now(r, f)).map(f => r.role + ' ' + MODELS[f]));
      if (unnamed.length) throw new Error(unnamed.join(' and ') + ': write a name or choose another entry.');
      return save(Object.fromEntries(roles.map(r => [r.role, entry(r)])), scope)(); }, 'main');
    return [h('p.crumb', null, h('a', {href: '#/agents'}, 'Agents'), ' › Settings'), heading(project ? 'Agent settings for ' + project : 'Agent settings for every project', project ? 'What is set here counts for ' + project + ' only. The rest follows the settings for every project, then the team ' + mine.team + '.' : 'A project can still set its own.'),
      unlock(),
      h('div.card.roles', null, h('div.role.head', null, ['Role', 'Harness', 'Model', 'Effort', 'Fallback', 'Fallback model', 'Fallback effort', 'At once', ''].map(w => h('span', null, w))), rows),
      h('p.sub.rule', null, 'The agents that verify and review must use a different harness from the one that builds. The fallback takes over when the harness cannot run the work, and when it built the code that is to be verified or reviewed.'),
      saving && actions('team', saving)];
  },
  agent([, instance, address]) {
    const s = seats().find(seat => seat.instance === instance && seat.address === address);
    if (!s) return [heading('Agent not found', address)];
    const t = extra['terminal/' + address], on = inUse(s, t && t.run || undefined);
    // At several runs at once, the ticket is that of the run whose terminal is shown.
    const job = t && t.run ? data.work.find(w => w.instance === instance && w.run && w.run.id === t.run.id) : s.job;
    return [h('p.crumb', null, h('a', {href: '#/agents'}, 'Agents'), ' › ' + seatName(address)),
      h('div.title', null, brand(on.runtime), h('div.grow', null, h('h1', null, seatName(address)), h('p.sub', null, [uses(on), on.fallback && 'fallback', s.instance].filter(Boolean).join(' · ')),
        h('p.' + (s.job ? 'green' : 'dim'), null, SEAT_WORDS[s.state], job ? [' on ', h('a.ref', {href: ticketLink(job)}, job.ticket), ' ' + job.title] : ''))),
      t && t.live ? h('div.term', {tabindex: 0, 'data-keep': 'term'}, screen(t.text)) : h('div.card', null, h('p.empty', null, t ? (s.state === 'idle' ? 'This agent starts when there is work for it. It has no terminal now.' : 'Its terminal is not running.') : 'Loading…')),
      t && t.live && h('div', null, h('p.sub', null, 'Read-only. To take part, attach to it:'), command('tmux attach -t ' + t.session))];
  },
};

// ---- frame
const route = () => location.hash.replace(/^#\/?/, '').split('/').map(part => { try { return decodeURIComponent(part); } catch { return part; } });
function pageName(r) { return r[0] === 'work' && r[2] ? 'ticket' : r[0] === 'agents' && r[2] ? 'agent' : PAGES[r[0]] && !['ticket', 'agent'].includes(r[0]) ? r[0] : 'home'; }
let shown = '', drawnLocked;
// A dispatcher that stopped looks like quiet agents otherwise.
function down() {
  const d = data.board.dispatcher;
  if (!d) return null;
  if (Date.now() - Date.parse(d.last_tick) > 10 * 60000) return h('span.red', null, 'dispatcher stopped ' + ago(d.last_tick) + ' ago · ');
  return d.errors && d.errors.length ? h('span.orange', {title: d.errors.join('\n')}, many(d.errors.length, 'dispatcher error') + ' · ') : null;
}
function render() {
  if (!data) return;
  const r = route(), page = pageName(r), place = {ticket: 'work', new: 'work', agent: 'agents', settings: 'agents', add: 'projects'}[page] || page, count = needs();
  const running = data.board.instances.map(i => i.name + ' ' + (i.paused ? 'paused' : i.status)).join(' · ') || 'no project yet';
  $('top').replaceChildren(icon('mark', 'mark'), h('b', null, 'SDLC Software Factory'), h('span.sub', null, data.board.instances.length > 3 ? many(data.board.instances.length, 'project') : running), h('span.right', null, down(), data.board.machine));
  $('rail').replaceChildren(...[['home', 'Home'], ['needs', 'Needs you'], ['work', 'Work'], ['projects', 'Projects'], ['agents', 'Agents'], ['machines', 'Machines']].map(([key, words]) => h('a', {href: '#/' + key, 'aria-current': place === key ? 'page' : null}, icon(key), words, key === 'needs' && count ? h('span.badge', null, String(count)) : null)));
  const side = page === 'ticket' ? [h('h2', null, 'Tickets'), data.work.filter(w => w.instance === r[1]).map(w => h('a', {href: ticketLink(w), 'aria-current': w.ticket === r[2] && w.instance === r[1] ? 'page' : null, title: w.title}, h('span.ref', null, w.ticket), h('span.name', null, w.title)))]
    : page === 'work' && data.board.instances.length > 1 ? [h('h2', null, 'Projects'), h('a', {href: '#/work', 'aria-current': r[1] ? null : 'page'}, h('span.name', null, 'All projects')), data.board.instances.map(i => h('a', {href: '#/work/' + encodeURIComponent(i.name), 'aria-current': i.name === r[1] ? 'page' : null}, h('span.name', null, i.name), h('span.when', null, String(data.work.filter(w => w.instance === i.name && w.column !== 'done').length || ''))))]
    : page === 'settings' ? [h('h2', null, 'Settings for'), h('a', {href: '#/settings', 'aria-current': r[1] ? null : 'page'}, h('span.name', null, 'Every project')), data.board.instances.map(i => h('a', {href: '#/settings/' + encodeURIComponent(i.name), 'aria-current': i.name === r[1] ? 'page' : null}, h('span.name', null, i.name)))]
    : place === 'agents' ? data.board.instances.map(i => [h('h2', null, i.name), seats().filter(s => s.instance === i.name).map(s => h('a', {href: agentLink(s), 'aria-current': s.address === r[2] ? 'page' : null}, brand(inUse(s).runtime), h('span.name', null, seatName(s.address)), h('span.dot.' + s.state, {title: SEAT_WORDS[s.state]})))]) : [];
  document.body.classList.toggle('wide', !side.length);
  $('side').replaceChildren(...side.flat(9));
  const main = $('main'), here = location.hash, same = here === shown, top = main.scrollTop;
  const old = main.querySelector('.term'), stick = !old || old.scrollTop + old.clientHeight > old.scrollHeight - 40, at = old ? old.scrollTop : 0;
  // The field being typed in keeps its cursor.
  const on = document.activeElement, held = on && on.dataset && on.dataset.draft ? [on.id, on.selectionStart, on.selectionEnd, on.selectionDirection] : null;
  // Long answers: the selection in each field, where it was scrolled to, and the height it was dragged to.
  const areas = same ? [...main.querySelectorAll('textarea')].map(el => ({id: el.id, height: el.style.height, top: el.scrollTop, range: [el.selectionStart, el.selectionEnd, el.selectionDirection]})) : [];
  drawn.clear(); noticed = false;
  const body = PAGES[page](r).flat(9).filter(Boolean);
  // An action was refused, or a page was opened, where no notice is drawn.
  if (!noticed && (notes.has('unlock') || busy.has('unlock') || locked_ && [...notes.values()].some(note => note[0] === LOCKED))) {
    const title = body.findIndex(el => el.className === 'title');
    body.splice(title < 0 ? body.length : title + 1, 0, unlock() || '');
  }
  // What went wrong with something that is no longer on the page.
  const lost = [...notes].filter(([place, note]) => note[1] === 'red' && !drawn.has(place)).map(([, note]) => h('div.card.wrong', {role: 'status'}, note[0]));
  main.replaceChildren(...lost, ...body);
  for (const {id, height, range} of areas) if ($(id)) { $(id).style.height = height; $(id).setSelectionRange(...range); }
  main.scrollTop = same ? top : 0;
  const back = held && $(held[0]);
  if (back) { back.focus({preventScroll: true}); if (held[1] != null) try { back.setSelectionRange(held[1], held[2], held[3]); } catch { /* a select */ } }
  // After the cursor, which can scroll its field.
  for (const {id, top} of areas) if ($(id)) $(id).scrollTop = top;
  const term = main.querySelector('.term');
  if (term) term.scrollTop = same && !stick ? at : term.scrollHeight;
  document.title = (count ? '(' + count + ') ' : '') + main.querySelector('h1, p').textContent + ' · Software Factory';
  shown = here; drawnLocked = locked_;
}
async function details() {
  const r = route(), page = pageName(r), want = {}, ask = (key, path) => { want[key] = get(path).catch(error => { if (error.locked) throw error; return {error: error.message}; }); };
  if (page === 'ticket') {
    ask(r[1] + '/' + r[2], '/api/ticket?' + query({instance: r[1], ticket: r[2]}));
    if (r[3] === 'files' && r[4]) { const name = r.slice(4).join('/'); want[r[1] + '/' + r[2] + '/' + name] = get('/api/artifact?' + query({instance: r[1], ticket: r[2], name})).then(String, error => error.message); }
  } else if (page === 'agent') ask('terminal/' + r[2], '/api/terminal?' + query({instance: r[1], seat: r[2]}));
  else if (page === 'settings') ask('agents', '/api/agents');
  else if (page === 'home') ask('merged', '/api/merged');
  else if (page === 'machines') ask('machines', '/api/machines');
  else if (page === 'projects' || page === 'add') ask('projects', '/api/projects');
  else if (page === 'needs') ask('questions', '/api/questions');
  const got = {};
  for (const [key, value] of Object.entries(want)) got[key] = await value;
  return got;
}
function locked() {
  const input = h('input', {type: 'password', 'aria-label': 'Token', autocomplete: 'off'});
  const open = () => { sessionStorage.setItem('factory-token', input.value.trim()); seen = ''; refresh(); };
  document.body.classList.add('wide');
  $('main').replaceChildren(heading('This factory is locked', 'Enter the token the hub was started with.'), h('p.key', null, input, h('button', {type: 'button', onclick: open}, 'Open')));
  input.addEventListener('keydown', event => { if (event.key === 'Enter') open(); });
  input.focus();
}
// Text selected on the page, to copy. In a field, the drawing keeps it.
const reading = () => !(document.activeElement && document.activeElement.dataset.draft) && String(getSelection());
let turn = 0, wait;
async function refresh() {
  const mine = ++turn;
  clearTimeout(wait);
  let next = 3000;
  try {
    const [board, work] = await Promise.all([get('/api/board'), get('/api/work')]);
    if (mine !== turn) return;
    const first = !data;
    data = {board, work: work.work};
    if (first) render();
    const got = await details();
    if (mine !== turn) return;
    extra = got;
    // Drawn again only for news, or once a minute for the times: a selection
    // or a scroll is not lost to an identical page. Not while a button is held
    // down: the click would be lost with the button, as would the drag that
    // sizes a text field or selects in it. Locked or unlocked cannot wait for
    // selected text: the controls would stay wrong for as long as it is there.
    const news = JSON.stringify([{...board, generated_at: 0, dispatcher: 0}, work, got, location.hash, Math.floor(Date.now() / 60000), locked_]);
    if (news !== seen && !busy.size && !(document.activeElement && document.activeElement.tagName === 'SELECT') && !document.querySelector('button:active, textarea:active') && !(reading() && location.hash === shown && locked_ === drawnLocked)) { seen = news; render(); }
    failing = false;
  } catch (error) {
    if (mine !== turn) return;
    if (error.locked) { data = null; return locked(); }
    failing = true;
    if (!data) $('main').replaceChildren(heading('Cannot reach the factory', error.message));
  }
  const down = $('down');
  if (failing && !down) document.body.append(h('div', {id: 'down', role: 'status'}, 'Connection lost. Trying again…'));
  if (!failing && down) down.remove();
  if (pageName(route()) === 'agent') next = 1500;
  if (document.hidden) next = 15000;
  wait = setTimeout(refresh, next);
}
addEventListener('hashchange', () => { for (const [place, note] of [...notes]) if ((note[1] === 'red' || ['team', 'unlock'].includes(place)) && !place.startsWith('project-')) notes.delete(place); render(); refresh(); $('main').focus({preventScroll: true}); });
// Another page of this browser got the key, or lost it.
addEventListener('storage', event => {
  if (event.key !== 'factory-key' && event.key !== null) return;
  locked_ = !localStorage.getItem('factory-key');
  if (!locked_) for (const [place, note] of [...notes]) if (note[0] === LOCKED || place === 'unlock' && note[1] === 'red') notes.delete(place);
  refresh();
});
document.addEventListener('visibilitychange', () => { if (!document.hidden) refresh(); });
refresh();
