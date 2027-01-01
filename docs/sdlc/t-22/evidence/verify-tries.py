from pathlib import Path
import subprocess
page = Path(__file__).with_name('page.mjs').read_text()
driver = page[page.index('const later ='):page.index('const reals =')]
driver = driver.replace("gates: {merge: 'human'}", "limits: {max_attempts: 2}, gates: {merge: 'human'}")
code = page[page.index("import http"):page.index("const KEY")] + """
const tab = async () => null;
""" + driver + """
try {
  await realTicket('tries', async f => {
    const held = await f.toShip(), first = await f.merge(held);
    if (first[0] !== 3) throw Error('expected question');
    await f.push({phase:'ship',status:'blocked',next:'human'});
    await f.factory(f.seat('ship'),'queue','block',held.id,'--reason','waits','--run',held.run);
    const q = await f.due('human@demo');
    const root = path.join(temp,'real-tries','home');
    const reply = await fetch(f.base+'api/do/approve-merge',{method:'POST',headers:{'Content-Type':'application/json','X-Factory-Key':fs.readFileSync(path.join(root,'state/page.key'),'utf8').trim()},body:JSON.stringify({project:'demo',ticket:'T-1',question:q.id,commit:JSON.parse(first[1]).commit})});
    console.log('approval HTTP',reply.status);
    if(!reply.ok) throw Error('approval failed');
    const second = await f.claim('ship');
    await f.push({phase:'ship',status:'running',answers_consumed:1});
    const said = await f.merge(second);
    const mark = JSON.parse(fs.readFileSync(path.join(root,'instances/demo/merges/t-1/merged.json'),'utf8'));
    console.log('limit 2, ship runs',held.run,second.run,'merge exit',said[0],mark.mark,'cases',mark.judged.cases);
    if (mark.mark!=='approved' || mark.judged.cases.some(c=>c.kind==='tries')) throw Error('tries');
  });
} finally { await sleep(500); fs.rmSync(temp,{recursive:true,force:true,maxRetries:5}); }
"""
subprocess.run(['node','--input-type=module','-','src/web','target/debug/factory'],input=code,text=True,check=True,timeout=180)
