// Small bounded exploration through public surfaces; no product changes.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {spawn,spawnSync} from 'node:child_process';
import {pathToFileURL} from 'node:url';
const root=path.resolve(process.argv[2]),out=path.resolve(process.argv[3]);
const home=fs.mkdtempSync(path.join(os.tmpdir(),'gh3-boundary-'));
process.env.FACTORY_HOME=home;process.env.FACTORY_HOST='verifyhost';
const entry=path.join(root,'bin/factory.js'), logs=[];
for(const name of ['__proto__','constructor','toString']) {
  fs.writeFileSync(path.join(home,'config.json'),'{}');
  const args=[entry,'project','add',name,'--repo','o/app','--path',root];
  const r=spawnSync(process.execPath,args,{env:process.env});
  const cfg=JSON.parse(fs.readFileSync(path.join(home,'config.json'),'utf8'));
  fs.writeFileSync(path.join(home,'config.json'),'{}');
  const py=process.platform==='win32'?'python':'python3';
  const pyargs=['-I',path.join(root,'docs/sdlc/gh-3/prototype/pyfactory.py'),root,...args.slice(1)];
  const pr=spawnSync(py,pyargs,{env:process.env});const pcfg=JSON.parse(fs.readFileSync(path.join(home,'config.json'),'utf8'));
  logs.push({action:'project add special name',command:[process.execPath,...args],exit:r.status,stdout:r.stdout.toString(),stderr:r.stderr.toString(),expectedProject:name,ownKey:Object.hasOwn(cfg.projects??{},name),config:cfg,python:{command:[py,...pyargs],exit:pr.status,stdout:pr.stdout.toString(),stderr:pr.stderr.toString(),ownKey:Object.hasOwn(pcfg.projects??{},name),config:pcfg}});
}
const ev=await import(pathToFileURL(path.join(root,'src/events.js')).href);
await ev.emit('info','app',null,{detail:'before-rotation'});
const child=spawn(process.execPath,[entry,'events','-n','1','--follow'],{env:process.env,cwd:root});let stdout='',stderr='';child.stdout.on('data',b=>stdout+=b);child.stderr.on('data',b=>stderr+=b);
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
try {
  const limit=Date.now()+2000;while(!stdout.includes('before-rotation')&&Date.now()<limit)await sleep(10);
  await sleep(250);const file=path.join(home,'events.jsonl');const oldBytes=fs.statSync(file).size;
  fs.renameSync(file,file+'.1');const start=Date.now();await ev.emit('info','app',null,{detail:'after-rotation-'+'x'.repeat(500)});
  await sleep(2100);logs.push({action:'events --follow then rotate and immediately emit a larger record',command:[process.execPath,entry,'events','-n','1','--follow'],oldBytes,newBytes:fs.statSync(file).size,elapsedMs:Date.now()-start,sawNewEvent:stdout.includes('after-rotation'),stdout,stderr});
}finally{child.kill();}
fs.writeFileSync(path.join(out,`boundaries-${process.platform}.json`),JSON.stringify(logs,null,2)+'\n');console.log(JSON.stringify(logs.map(({action,ownKey,sawNewEvent})=>({action,ownKey,sawNewEvent}))));
