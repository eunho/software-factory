// Independent VERIFY consumer. Product files are never changed by this driver.
// Usage: node verify-driver.mjs REPO AC OUTPUT_DIRECTORY
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { pathToFileURL } from 'node:url';
const [rootArg, ac, outputArg] = process.argv.slice(2);
const root = path.resolve(rootArg), output = path.resolve(outputArg);
fs.mkdirSync(output, { recursive: true });
const home = fs.mkdtempSync(path.join(os.tmpdir(), `gh3-verify-${ac}-`));
process.env.FACTORY_HOME = home; process.env.FACTORY_HOST = 'verifyhost';
const entry = path.join(root, 'bin/factory.js');
const py = process.platform === 'win32' ? 'python' : 'python3';
const pybase = ['-I', path.join(root, 'docs/sdlc/gh-3/prototype/pyfactory.py'), root];
const lines = [], failures = [];
const log = (x) => { lines.push(x); };
const mod = (name) => import(pathToFileURL(path.join(root, `src/${name}.js`)).href);
function run(cmd, args, opts = {}) {
  const r = spawnSync(cmd, args, { cwd: root, env: process.env, timeout: 20000, maxBuffer: 8e6, ...opts });
  log({ command: [cmd, ...args], cwd: opts.cwd || root, exit: r.status, signal: r.signal,
    stdout: r.stdout?.toString('utf8'), stderr: r.stderr?.toString('utf8'),
    stdoutHex: r.stdout?.toString('hex'), error: r.error?.message });
  return r;
}
const nd = (args, opts) => run(process.execPath, [entry, ...args], opts);
const python = (code, opts) => run(py, ['-I', '-c', `import sys; sys.path.insert(0, ${JSON.stringify(root)})\n${code}`], opts);
function config(value) { fs.writeFileSync(path.join(home, 'config.json'), typeof value === 'string' ? value : JSON.stringify(value)); log({ config: value }); }
function same(args, { stderr = false, opts = {} } = {}) {
  const p = run(py, [...pybase, ...args], opts), n = nd(args, opts);
  assert.equal(n.status, p.status, 'exit parity'); assert.deepEqual(n.stdout, p.stdout, 'stdout byte parity');
  if (stderr) assert.deepEqual(n.stderr, p.stderr, 'stderr byte parity');
  return n;
}
async function check(name, fn) {
  log({ check: name, action: 'begin' });
  try { await fn(); log({ check: name, verdict: 'PASS' }); }
  catch (e) { failures.push({ name, message: e.message }); log({ check: name, verdict: 'FAIL', error: e.stack }); }
}
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function waitUntil(test, timeout = 1950) { const start = Date.now(); while (!test()) { assert.ok(Date.now() - start < timeout, `deadline ${timeout}ms`); await sleep(10); } return Date.now() - start; }
function file(name, text) { const target = path.join(home, name); fs.mkdirSync(path.dirname(target), { recursive: true }); fs.writeFileSync(target, text); log({ seed: name, bytes: Buffer.byteLength(text), sample: text.slice(0, 1000) }); return target; }
const jsonlines = (p) => fs.readFileSync(p, 'utf8').trim().split('\n').filter(Boolean).map(JSON.parse);
log({ criterion: ac, platform: process.platform, node: process.version, repo: root, home, started: new Date().toISOString() });

if (ac === 'ac1') {
  const configs = [
    { projects: { P: { steps: { build: { effort: 'high' } }, risk_overrides: { high: { build: { model: 'claude-fable-5-2' } } } } } },
    { steps: { build: { model: 'base', effort: 'minimal' } }, risk_overrides: { low: { build: { model: 'override' } } }, escalation: { effort_ladder: ['minimal', 'medium', 'high'], model_ladder: { claude: ['base', 'override', 'top'] } }, projects: { P: { steps: { build: { effort: 'medium' } }, risk_overrides: { high: { build: { model: 'override' } } } } } },
    { steps: { build: { model: 'off-model', effort: 'off-effort' } }, projects: { P: {} } },
  ];
  for (let c = 0; c < configs.length; c++) {
    config(configs[c]);
    for (const project of [null, 'P']) for (const risk of ['low', 'medium', 'high', 'unknown']) for (const attempt of [1, 2, 3, 5])
      await check(`config ${c}, project ${project}, risk ${risk}, attempt ${attempt}`, () => same(['steps', ...(project ? ['--project', project] : []), '--risk', risk, '--attempt', String(attempt)]));
  }
}
if (ac === 'ac2') {
  for (const [name, cfg, args, mode] of [
    ['unknown empty', {}, ['steps', '--project', 'nope'], 'exact'],
    ['unknown sorted', { projects: { z: {}, a: {} } }, ['steps', '--project', 'nope'], 'exact'],
    ['unknown agent', { steps: { build: { agent: 'ghost' } } }, ['steps'], 'exact'],
    ['invalid JSON', '{', ['steps'], 'json'],
    ['nonobject', '[]', ['steps'], 'exact'],
    ['malformed project', { projects: { x: 5 } }, ['project', 'list'], 'shape'],
  ]) await check(name, () => {
    config(cfg); const p = run(py, [...pybase, ...args]), n = nd(args);
    assert.equal(n.status, 1); assert.equal(p.status, 1); assert.equal(n.stdout.length, 0); assert.equal(n.stderr.toString().trim().split(/\r?\n/).length, 1);
    if (mode === 'exact') assert.deepEqual(n.stderr, p.stderr);
    if (mode === 'json') assert.ok(n.stderr.toString().startsWith(`factory: ${path.join(home, 'config.json')}: invalid JSON: `));
    if (mode === 'shape') assert.match(n.stderr.toString(), /^factory: /);
  });
}
if (ac === 'ac3') {
  const cfg = await mod('config');
  for (const [name, overrides] of [['defaults', {}], ['review', { steps: { review: { agent: 'claude' } } }], ['project-risk', { projects: { z: { risk_overrides: { high: { verify: { agent: 'claude' } } } }, a: {} } }], ['both-judges', { steps: { verify: { agent: 'claude' }, review: { agent: 'claude' } } }]]) {
    config(overrides);
    await check(name, () => {
      const p = python("import json\nfrom factory import config as c\nx=c.load_config()\ntry:\n r=c.check_family_split(x); print(json.dumps({'problems':r,'message':None}))\nexcept c.FamilySplitError as e:\n print(json.dumps({'problems':c.family_problems(x),'message':str(e)}))");
      assert.equal(p.status, 0); const expected = JSON.parse(p.stdout.toString()); let actual, msg = null;
      try { actual = cfg.checkFamilySplit(cfg.loadConfig()); } catch (e) { actual = e.problems; msg = e.message; }
      log({ action: 'checkFamilySplit(loadConfig())', actual, msg, expected }); assert.deepEqual(actual, expected.problems); assert.equal(msg, expected.message);
      same(['steps']);
    });
  }
  await check('warn mode', () => { config({ steps: { review: { agent: 'claude' } }, family_split: 'warn' }); const got = cfg.checkFamilySplit(cfg.loadConfig()); log({ action: 'warn checkFamilySplit', got }); assert.equal(got.length, 3); });
}
if (ac === 'ac4' || ac === 'ac13') {
  await check('empty ledger', () => same(['ledger']));
  file('ledger/app.jsonl', '{"at":"2026-11-12T01:30:00+02:00","project":"app","ticket":"gh-1","cost_usd":0.125,"duration_s":120.0,"note":"caf\\u00e9"}\n{broken\n{"at":"2026-11-12 23:30:00","project":"app","ticket":"gh-1","cost_usd":0.375,"duration_s":60}\n{"at":"invalid","project":"app","ticket":"gh-2","cost_usd":0.0,"duration_s":0.0}\n{"project":"app"}\n');
  file('ledger/other.jsonl', '{"at":"2026-11-11T20:00:00Z","project":"other","ticket":"gh-1","cost_usd":1.0}\n');
  for (const args of [['ledger'], ['ledger', '--project', 'app'], ['ledger', '--ticket', 'gh-1'], ['ledger', '--json']]) await check(args.join(' '), () => same(args, { stderr: true }));
  await check('timezone-independent UTC days', () => { const n = same(['ledger'], { stderr: true, opts: { env: { ...process.env, TZ: 'Asia/Seoul' } } }); const text = n.stdout.toString(); assert.match(text, /2026-11-11/); assert.match(text, /2026-11-12/); });
  if (ac === 'ac13') await check('every written timestamp format', async () => {
    const ledger = await mod('ledger'), ev = await mod('events'), state = await mod('state');
    const r = ledger.append({ project: 'time' }), e = await ev.emit('info', 'time'); state.pause();
    const s = JSON.parse(fs.readFileSync(path.join(home, 'state/paused'), 'utf8'));
    for (const value of [r.at, e.at, s.since]) assert.match(value, /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/);
    const time = await mod('timeutil'); assert.equal(time.utcDay('2026-11-12T01:30:00+02:00'), '2026-11-11'); assert.equal(time.utcDay('2026-11-12 23:30:00'), '2026-11-12'); assert.equal(time.utcDay('invalid'), null);
    log({ action: 'append, emit, pause; read files and utcDay', r, e, s });
  });
}
if (ac === 'ac5') {
  const l = await mod('ledger');
  await check('Node write, Python read', () => {
    const r = l.append({ project: 'app', ticket: 'gh-5', note: 'caf\u00e9', cost_usd: 0.5 });
    const p = python("import types,json; sys.modules.setdefault('fcntl',types.ModuleType('fcntl'))\nfrom factory import ledger\nprint(json.dumps(ledger.read_records('app')[-1], ensure_ascii=True))");
    assert.equal(p.status, 0); assert.deepEqual(JSON.parse(p.stdout.toString()), r); log({ action: 'append', result: r, disk: fs.readFileSync(path.join(home, 'ledger/app.jsonl'), 'utf8') });
  });
  await check('host fallback order and refusal', () => {
    assert.equal(l.append({ project: 'app' }, { config: { host: 'configured' } }).host, 'verifyhost');
    delete process.env.FACTORY_HOST;
    const fromConfig = l.append({ project: 'app' }, { config: { host: 'configured' } }); const fromOS = l.append({ project: 'app' });
    assert.equal(fromConfig.host, 'configured'); assert.equal(fromOS.host, os.hostname().split('.')[0]);
    const before = fs.readFileSync(path.join(home, 'ledger/app.jsonl')); assert.throws(() => l.append({ note: 'missing project' })); assert.deepEqual(fs.readFileSync(path.join(home, 'ledger/app.jsonl')), before);
    process.env.FACTORY_HOST = 'verifyhost'; log({ action: 'host precedence, append without project', fromConfig, fromOS, unchangedBytes: before.length });
  });
  if (process.platform !== 'win32') await check('Python write, Node read', async () => { const p = python("from factory import ledger\nimport json\nr=ledger.append({'project':'back','note':'python', 'cost_usd':0.125}); print(json.dumps(r))"); assert.equal(p.status, 0); const got = l.readRecords('back'); const pj = await mod('pyjson'); log({ action: 'Python append -> Node readRecords', got }); assert.deepEqual(JSON.parse(pj.dumps(got)), JSON.parse('[' + p.stdout.toString() + ']')); });
}
if (ac === 'ac6') {
  const writer = path.join(root, 'tests/node/fixtures/ledger-writer.js');
  const wait = (child) => new Promise((resolve, reject) => { let out='',err=''; child.stdout?.on('data',x=>out+=x); child.stderr?.on('data',x=>err+=x); child.on('error',reject); child.on('exit',code=>{ log({child:child.spawnargs,exit:code,stdout:out,stderr:err}); resolve(code); }); });
  for (const mixed of [false, ...(process.platform === 'win32' ? [] : [true])]) await check(mixed ? '2 Node + 2 Python writers' : '4 Node writers', async () => {
    process.env.FACTORY_HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'gh3-writers-')); const dir = process.env.FACTORY_HOME;
    const children = Array.from({length: mixed ? 2 : 4}, (_,i) => spawn(process.execPath, [writer, String(i)], { cwd: root, env: process.env }));
    if (mixed) for (let i=0;i<2;i++) children.push(spawn(py, ['-I','-c', `import sys;sys.path.insert(0,${JSON.stringify(root)})\nfrom factory import ledger\nfor j in range(50): ledger.append({'project':'app','ticket':'py-${i}','kind':'event','note':'x'*3000})`], {cwd:root,env:process.env}));
    assert.deepEqual(await Promise.all(children.map(wait)), [0,0,0,0]);
    const raw = fs.readFileSync(path.join(dir,'ledger/app.jsonl'),'utf8'); const rows = raw.trim().split('\n'); assert.equal(rows.length,200); for (const row of rows) { assert.ok(row.length>2000); JSON.parse(row); }
    log({action:'concurrent public append calls',home:dir,records:rows.length,minLineBytes:Math.min(...rows.map(x=>Buffer.byteLength(x))),bytes:Buffer.byteLength(raw),sample:JSON.parse(rows[0])});
  });
}
if (ac === 'ac7') {
  const ev = await mod('events');
  await check('no file', () => {for(const args of [['events'],['events','--json'],['events','-n','0']]) same(args);});
  await ev.emit('done','app','gh-1',{ref:'GH-1',detail:'merged'});
  python("from factory import events\nevents.emit('info','app','gh-2',detail='from python')");
  for(const args of [['events'],['events','-n','1'],['events','-n','0'],['events','--json']]) await check(args.join(' '),()=>same(args));
  await check('non-ASCII native Windows reference', async () => { await ev.emit('info','app',null,{detail:'caf\u00e9'}); same(['events']); });
  await check('follow real emitters across rotation within 2 seconds', async () => {
    const child=spawn(process.execPath,[entry,'events','-n','1','--follow'],{cwd:root,env:process.env}); let out='',err=''; child.stdout.on('data',x=>out+=x);child.stderr.on('data',x=>err+=x);
    try {
      await waitUntil(()=>out.includes('caf')); await sleep(250);
      await ev.emit('info','app',null,{detail:'follow-node'}); const n=await waitUntil(()=>out.includes('follow-node'));
      const start=Date.now(); const p=python("from factory import events\nevents.emit('info','app',detail='follow-python')"); assert.equal(p.status,0);await waitUntil(()=>out.includes('follow-python')); const pms=Date.now()-start;
      fs.renameSync(path.join(home,'events.jsonl'),path.join(home,'events.jsonl.1')); await ev.emit('info','app',null,{detail:'follow-rotation'}); const rotated=await waitUntil(()=>out.includes('follow-rotation'));
      assert.ok(pms<2000);log({action:'spawn events --follow, Node emit, Python emit, rename, Node emit immediately',nodeMs:n,pythonMs:pms,rotationMs:rotated,stdout:out,stderr:err});
    } finally {child.kill();}
  });
}
if (ac === 'ac8') {
  const ev=await mod('events');
  for(const kind of ev.EVENTS) await check(kind,async()=>{
    const fields={ref:'GH-1',issue:1,url:'https://x/1',detail:'question, 2 questions',step:'build'};
    const r=await ev.emit(kind,'app','gh-1',fields);
    const p=python(`from factory import events\nimport json\nr=events.emit(${JSON.stringify(kind)},'app','gh-1',ref='GH-1',issue=1,url='https://x/1',detail='question, 2 questions',step='build'); print(json.dumps(r))`);
    assert.equal(p.status,0); const expected=JSON.parse(p.stdout.toString()); delete expected.at; const got={...r};delete got.at;assert.deepEqual(got,expected);log({action:'emit in both, compare records except at',got,expected});
  });
  await check('literal messages and rotation boundary',async()=>{
    assert.equal(ev.message({event:'needs-you',project:'app',ref:'GH-1',issue:1,detail:'question, 2 questions',url:'https://x/1'}),'factory: app GH-1 needs you (question, 2 questions). https://x/1 Answer on the issue, or run: factory approve app 1');
    assert.equal(ev.message({event:'needs-you',project:'app',ref:'GH-1'}),'factory: app GH-1 needs you.');assert.equal(ev.message({event:'failed',detail:'boom'}),'factory: the factory failed: boom');
    file('events.jsonl','x'.repeat(5_000_000)); await ev.emit('info','app',null,{detail:'limit'});assert.equal(fs.existsSync(path.join(home,'events.jsonl.1')),false);
    await ev.emit('info','app',null,{detail:'rotated'});assert.ok(fs.statSync(path.join(home,'events.jsonl.1')).size>5_000_000);assert.equal(jsonlines(path.join(home,'events.jsonl')).length,1);
    log({action:'size=5,000,000 emit then emit again',rotatedBytes:fs.statSync(path.join(home,'events.jsonl.1')).size,records:jsonlines(path.join(home,'events.jsonl'))});
  });
  await check('write failure never rejects',async()=>{process.env.FACTORY_HOME=fs.mkdtempSync(path.join(os.tmpdir(),'gh3-blocked-events-'));fs.mkdirSync(path.join(process.env.FACTORY_HOME,'events.jsonl'));const r=await ev.emit('failed',null,null,{detail:'boom'});assert.equal(r.message,'factory: the factory failed: boom');log({action:'emit to directory replacing stream',returned:r});});
}
if(ac==='ac9') {
  const ev=await mod('events'); const sink=path.join(home,'notify.jsonl');
  const helper=file('notify.mjs',`import fs from 'node:fs';let input='';for await(const c of process.stdin)input+=c;fs.appendFileSync(process.env.VERIFY_NOTIFY_SINK,JSON.stringify({argv:process.argv.slice(2),input})+'\\n');`);process.env.VERIFY_NOTIFY_SINK=sink;
  await check('argv, placeholders, selection, reminder alias, stdin EOF, no shell',async()=>{
    const cfg={notify:{command:[process.execPath,helper,'{message}','{event}','{project}','{ticket}','{url}','{ref}'],events:['needs-you']}};
    for(const event of ['done','needs-you','reminder'])await ev.emit(event,'app','gh-1',{ref:'GH-1',url:'https://x/1',detail:'$(touch injected); & | `echo bad`'},{config:cfg});
    const rows=jsonlines(sink);assert.equal(rows.length,2);assert.equal(rows[0].argv[1],'needs-you');assert.equal(rows[1].argv[1],'reminder');assert.equal(rows[0].input,'');assert.ok(rows[0].argv[0].includes('$(touch injected)'));assert.equal(fs.existsSync(path.join(root,'injected')),false);log({action:'emit done, needs-you, reminder with literal shell metacharacters',rows});
  });
  await check('string command gets single message arg',async()=>{
    if(process.platform==='win32') {const cfg={notify:{command:process.execPath,events:['info']}};const result=await ev.notify(cfg,{event:'info',message:'--version'});assert.equal(result,true);log({action:'notify command string node.exe, message --version',result});}
    else {const exe=file('string-notify','#!/bin/sh\nprintf "%s\\n" "$@" >> "$VERIFY_NOTIFY_SINK.string"\n');fs.chmodSync(exe,0o755);await ev.emit('info','app',null,{detail:'string'},{config:{notify:{command:exe,events:['info']}}});assert.equal(fs.readFileSync(sink+'.string','utf8'),'factory: app info: string\n');log({action:'string executable argv readback',text:fs.readFileSync(sink+'.string','utf8')});}
  });
  for(const [name,cmd]of [['missing',[path.join(home,'absent')]],['exit 3',[process.execPath,'-e','process.exit(3)']],['timeout',[process.execPath,'-e',`require('node:fs').writeFileSync(${JSON.stringify(path.join(home,'sleeper.pid'))},String(process.pid));setTimeout(()=>{},30000)`]]]) await check(name,async()=>{
    const before=ev.read().length,start=Date.now();await ev.emit('failed','app',null,{detail:name},{config:{notify:{command:cmd,events:['failed']}},notifyTimeoutMs:1000});assert.equal(ev.read().length,before+1);assert.ok(Date.now()-start<5000);
    if(name==='timeout'){const pid=Number(fs.readFileSync(path.join(home,'sleeper.pid'),'utf8'));await sleep(100);assert.throws(()=>process.kill(pid,0));log({action:'timeout process liveness probe',pid,alive:false});}log({action:'emit with failing notify',name,elapsedMs:Date.now()-start,record:ev.read().at(-1)});
  });
}
if(ac==='ac10') {
  await check('Node pause consumed by Python, resume parity',()=>{
    const n=nd(['pause']);assert.equal(n.status,0);const state=JSON.parse(fs.readFileSync(path.join(home,'state/paused'),'utf8'));assert.equal(state.host,'verifyhost');
    const p=python("import types;sys.modules.setdefault('fcntl',types.ModuleType('fcntl'))\nfrom factory import daemon\nprint(daemon.is_paused())");assert.equal(p.stdout.toString().trim(),'True');log({action:'Node pause; Python daemon.is_paused',state});const nr=nd(['resume']);file('state/paused',JSON.stringify(state));const pr=run(py,[...pybase,'resume']);assert.deepEqual(nr.stdout,pr.stdout);assert.equal(nr.status,pr.status);
  });
  await check('Python trip_breaker then Node resume',()=>{
    const p=python("import types;sys.modules.setdefault('fcntl',types.ModuleType('fcntl'))\nfrom factory import daemon\ndaemon.trip_breaker('python triggered reason',2,'pythonhost')\nprint(daemon.read_breaker())");assert.equal(p.status,0);
    const stored=JSON.parse(fs.readFileSync(path.join(home,'state/breaker.json'),'utf8'));assert.equal(stored.reason,'python triggered reason');const n=nd(['resume']);assert.equal(n.status,0);assert.match(n.stdout.toString(),/breaker cleared \(python triggered reason\)/);assert.equal(fs.existsSync(path.join(home,'state/breaker.json')),false);log({action:'Python trip_breaker, disk read, Node resume',stored,remaining:false});
  });
  for(const [name,data]of [['none',null],['breaker','{"reason":"environment failed","since":"2026-11-12T10:00:00Z"}'],['corrupt','{bad'],['both','{"reason":"both"}']]) await check(name,()=>{
    const restore=()=>{for(const f of ['state/paused','state/breaker.json'])fs.rmSync(path.join(home,f),{force:true});if(data)file('state/breaker.json',data);if(name==='both')file('state/paused','{}');};
    restore();const p=run(py,[...pybase,'resume']);restore();const n=nd(['resume']);assert.equal(n.status,p.status);assert.deepEqual(n.stdout,p.stdout);assert.equal(fs.existsSync(path.join(home,'state/paused')),false);assert.equal(fs.existsSync(path.join(home,'state/breaker.json')),false);log({action:'resume readback',paused:false,breaker:false});
  });
}
if(ac==='ac11') {
  const real=path.join(home,'checkout');fs.mkdirSync(real);run('git',['init',real]);
  for(const [name,dir,extra]of [['checkout',real,[]],['tilde','~/nowhere',['--tracker','local']],['not-checkout',path.join(home,'not-a-repo'),[]],...(process.platform==='win32'?[]:[['symlink',path.join(home,'link'),[]]])])await check(name,()=>{
    if(name==='symlink')fs.symlinkSync(real,dir,'dir');
    const initial={unrelated:{value:7},projects:{app:{keep:'yes',repo:'old',path:'old',tracker:'github'},other:{repo:'o/other',path:'~/other'}}};
    config(initial);const p=run(py,[...pybase,'project','add','app','--repo','o/app','--path',dir,...extra]);const expected=JSON.parse(fs.readFileSync(path.join(home,'config.json'),'utf8'));
    config(initial);const n=nd(['project','add','app','--repo','o/app','--path',dir,...extra]);assert.equal(n.status,0);assert.deepEqual(n.stdout,p.stdout);assert.deepEqual(n.stderr,p.stderr);const actual=JSON.parse(fs.readFileSync(path.join(home,'config.json'),'utf8'));assert.deepEqual(actual,expected);assert.equal(actual.projects.app.keep,'yes');log({action:'project add file readback',actual});same(['project','list']);
  });
  for(const args of [['project','add','app','--path',real],['project','add','app','--repo','o/app'],['project','add','app','--repo','o/app','--path',real,'--tracker','gitlab']])await check('invalid '+args.join(' '),()=>{fs.rmSync(path.join(home,'config.json'),{force:true});const n=nd(args);assert.equal(n.status,2);assert.equal(fs.existsSync(path.join(home,'config.json')),false);});
  await check('no projects',()=>{config({});same(['project','list']);});
}
if(ac==='ac12') {
  for(const cwd of [path.parse(root).root,os.tmpdir()])await check('version cwd '+cwd,()=>same(['--version'],{opts:{cwd}}));
  for(const args of [[],['project'],['steps','--attempt','x'],['run','app','1']])await check('shell '+args.join(' '),()=>{const r=nd(args);assert.equal(r.status,2);if(args[0]==='run')assert.match(r.stderr.toString(),/not in the Node factory yet, use bin\/factory/);if(args[0]==='project')assert.match(r.stdout.toString(),/add[\s\S]*list/);});
  for(const args of [['-v','steps'],['-vv','steps']])await check(args.join(' '),()=>same(args));
  if(process.platform!=='win32')await check('symlink entry',()=>{const link=path.join(home,'factory.js');fs.symlinkSync(entry,link);const r=run(process.execPath,[link,'--version'],{cwd:'/'});assert.equal(r.status,0);assert.equal(r.stdout.toString(),'factory 0.1.0\n');});
  await check('pipe head with pipefail',async()=>{
    const ev=await mod('events');for(let i=0;i<100;i++)await ev.emit('info','app',null,{detail:'x'.repeat(1000)});
    const shell=process.platform==='win32'?'C:/Program Files/Git/bin/bash.exe':'bash';const cmd=`set -o pipefail; '${process.execPath.replaceAll('\\','/')}' '${entry.replaceAll('\\','/')}' events -n 100 | head -1`;
    const r=run(shell,['-c',cmd]);assert.equal(r.status,0);assert.equal(r.stderr.length,0);
  });
}
if(ac==='ac16') {
  await check('rules docs defaults and dependency contract',()=>{
    const agents=fs.readFileSync(path.join(root,'AGENTS.md'),'utf8'), design=fs.readFileSync(path.join(root,'docs/DESIGN.md'),'utf8'),readme=fs.readFileSync(path.join(root,'README.md'),'utf8');
    const rule='Node 24+, ES modules, plain JavaScript with no build step. Runtime dependencies are `@anthropic-ai/claude-agent-sdk`, `zod`, `croner` and `marked`, each pinned to an exact version with `package-lock.json` committed. Adding a dependency needs an ADR. Tests use `node:test`, run offline, and spend nothing.';
    for(const text of [agents,design])assert.ok(text.replace(/\r?\n\s*/g,' ').includes(rule));assert.match(agents,/bash scripts\/test.sh/);assert.match(readme,/Node 24/);for(const command of ['steps','ledger','events','pause','resume','project'])assert.ok(readme.includes(command));
    const blocks=[...design.matchAll(/```json\r?\n([\s\S]*?)```/g)].map(m=>m[1]);const defaults=JSON.parse(fs.readFileSync(path.join(root,'config/defaults.json'),'utf8'));assert.ok(blocks.some(b=>{try{return JSON.stringify(JSON.parse(b))===JSON.stringify(defaults);}catch{return false;}}));
    const pkg=JSON.parse(fs.readFileSync(path.join(root,'package.json'),'utf8')),lock=JSON.parse(fs.readFileSync(path.join(root,'package-lock.json'),'utf8'));assert.equal(Object.keys(pkg.dependencies||{}).length,0);assert.equal(Object.keys(lock.packages).length,1);log({action:'read docs, compare exact rule and JSON defaults, inspect package and lock',pkg,lock});
  });
}

const target=path.join(output,`${ac}-${process.platform}.jsonl`);
lines.push({criterion:ac,verdict:failures.length?'FAIL':'PASS',failures,finished:new Date().toISOString()});fs.writeFileSync(target,lines.map(x=>JSON.stringify(x)).join('\n')+'\n');
console.log(JSON.stringify({criterion:ac,platform:process.platform,checks:lines.filter(x=>x.verdict==='PASS').length,failures,evidence:target}));
process.exitCode=failures.length?1:0;
