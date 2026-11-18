// Re-prove v2 with the arrival time, rather than only observing after 2.1 seconds.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {spawn} from 'node:child_process';
import {pathToFileURL} from 'node:url';
const root=path.resolve(process.argv[2]),out=path.resolve(process.argv[3]);
const home=fs.mkdtempSync(path.join(os.tmpdir(),'gh3-r2-follow-'));
process.env.FACTORY_HOME=home;process.env.FACTORY_HOST='verifyhost';
const ev=await import(pathToFileURL(path.join(root,'src/events.js')).href);
await ev.emit('info','app',null,{detail:'before-rotation'});
const command=[process.execPath,path.join(root,'bin/factory.js'),'events','-n','1','--follow'];
const child=spawn(command[0],command.slice(1),{env:process.env,cwd:root});
let stdout='',stderr='',started,arrivalMs;
child.stdout.on('data',b=>{stdout+=b;if(started && arrivalMs===undefined && stdout.includes('after-rotation'))arrivalMs=Date.now()-started;});
child.stderr.on('data',b=>stderr+=b);
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const wait=async test=>{const deadline=Date.now()+1950;while(!test()&&Date.now()<deadline)await sleep(10);return test();};
let result;
try {
  const ready=await wait(()=>stdout.includes('before-rotation'));
  await sleep(250);
  const file=path.join(home,'events.jsonl'),oldBytes=fs.statSync(file).size;
  fs.renameSync(file,file+'.1');started=Date.now();
  await ev.emit('info','app',null,{detail:'after-rotation-'+'x'.repeat(500)});
  const observed=await wait(()=>arrivalMs!==undefined);
  result={platform:process.platform,command,home,action:'follow, rotate, immediately emit a larger record',ready,oldBytes,newBytes:fs.statSync(file).size,observed,arrivalMs,stdout,stderr,pass:ready&&observed&&arrivalMs<2000};
} finally {child.kill();}
fs.writeFileSync(path.join(out,`follow-deadline-${process.platform}.json`),JSON.stringify(result,null,2)+'\n');
console.log(JSON.stringify({platform:process.platform,pass:result.pass,arrivalMs:result.arrivalMs}));
process.exitCode=result.pass?0:1;
