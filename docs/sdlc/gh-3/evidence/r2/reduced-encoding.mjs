// Isolate the reduced-PATH gate regression without changing a product file.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {spawnSync} from 'node:child_process';
import {pathToFileURL} from 'node:url';
const root=path.resolve(process.argv[2]),out=path.resolve(process.argv[3]);
const home=fs.mkdtempSync(path.join(os.tmpdir(),'gh3-r2-path-'));
process.env.FACTORY_HOME=home;process.env.FACTORY_HOST='verifyhost';
const ev=await import(pathToFileURL(path.join(root,'src/events.js')).href);
const emitted=await ev.emit('info','app',null,{detail:'caf\u00e9'});
const records=[];
for(const reduced of [false,true]) {
  const env={...process.env};
  if(reduced) {
    for(const key of Object.keys(env)) if(key.toLowerCase()==='path')delete env[key];
    env.PATH='C:\\Program Files\\nodejs;C:\\Program Files\\Git\\mingw64\\bin;C:\\Program Files\\Git\\usr\\bin';
  }
  const command=[process.execPath,path.join(root,'bin/factory.js'),'events'];
  const r=spawnSync(command[0],command.slice(1),{env,cwd:root});
  const regCommand=['reg','query',String.raw`HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Nls\CodePage`,'/v','ACP'];
  const reg=spawnSync(regCommand[0],regCommand.slice(1),{env});
  records.push({reduced,command,path:reduced?env.PATH:"inherited PATH (registry command available)",exit:r.status,stdoutHex:r.stdout.toString('hex'),stderr:r.stderr.toString(),regCommand,regExit:reg.status,regError:reg.error?.message,regStdout:reg.stdout?.toString()});
}
const result={home,emitted,records,sameBytes:records[0].stdoutHex===records[1].stdoutHex};
fs.writeFileSync(path.join(out,'ac15-reduced-encoding-win32.json'),JSON.stringify(result,null,2)+'\n');
console.log(JSON.stringify(result));
