// Bounded probe of roundtrips touched by the fixes. Only public CLI and API calls.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {pathToFileURL} from 'node:url';
const root=path.resolve(process.argv[2]),out=path.resolve(process.argv[3]);
const home=fs.mkdtempSync(path.join(os.tmpdir(),'gh3-r2-extra-'));
process.env.FACTORY_HOME=home;process.env.FACTORY_HOST='verifyhost';
const entry=path.join(root,'bin/factory.js'),py=process.platform==='win32'?'python':'python3';
const log=[];
function run(impl,args) {
  const command=impl==='node'?[process.execPath,entry,...args]:[py,'-I',path.join(root,'docs/sdlc/gh-3/prototype/pyfactory.py'),root,...args];
  const r=spawnSync(command[0],command.slice(1),{env:process.env,cwd:root,timeout:20000});
  const value={impl,command,exit:r.status,stdout:r.stdout.toString(),stdoutHex:r.stdout.toString('hex'),stderr:r.stderr.toString()};
  log.push(value);return value;
}
for(const name of ['__proto__','constructor','toString']) {
  fs.writeFileSync(path.join(home,'config.json'),'{}');
  run('node',['project','add',name,'--repo','o/app','--path',root]);
  log.push({action:'read written config',name,config:JSON.parse(fs.readFileSync(path.join(home,'config.json'),'utf8'))});
  for(const args of [['project','list'],['steps','--project',name]]) {
    const n=run('node',args),p=run('python',args);
    log.push({action:'compare readback',name,args,sameExit:n.exit===p.exit,sameStdout:n.stdoutHex===p.stdoutHex});
  }
}
fs.rmSync(path.join(home,'config.json'));
const ev=await import(pathToFileURL(path.join(root,'src/events.js')).href);
for(const detail of ['caf\u00e9','\u20ac','\ud55c\uae00','\u4e2d\u6587']) {
  fs.rmSync(path.join(home,'events.jsonl'),{force:true});
  const emitted=await ev.emit('info','app',null,{detail});
  log.push({action:'emit public event with unicode',detail,emitted});
  const n=run('node',['events']),p=run('python',['events']);
  log.push({action:'compare Unicode',detail,sameExit:n.exit===p.exit,sameStdout:n.stdoutHex===p.stdoutHex});
}
const checks=log.filter(x=>x.action?.startsWith('compare'));
fs.writeFileSync(path.join(out,`extra-${process.platform}.json`),JSON.stringify({platform:process.platform,root,home,log,failures:checks.filter(x=>!x.sameExit||!x.sameStdout)},null,2)+'\n');
console.log(JSON.stringify({platform:process.platform,comparisons:checks.length,failures:checks.filter(x=>!x.sameExit||!x.sameStdout)}));
