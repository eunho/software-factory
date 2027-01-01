"""Replay page.mjs with the field carry-forward required by the bundled contract."""
from pathlib import Path
import subprocess, tempfile
source = Path(__file__).with_name('page.mjs').read_text()
def patch(old,new):
    global source
    assert source.count(old)==1
    source=source.replace(old,new)
patch('const push = async', 'const carried = {}; const push = async')
patch("put('work/docs/sdlc/t-1/status.json', {ticket: 't-1', ...status});", """
      if (status.outside) carried.outside = status.outside;
      if (status.proofs) carried.proofs = {...carried.proofs, ...status.proofs};
      put('work/docs/sdlc/t-1/status.json', {ticket: 't-1', ...status, ...carried});""")
patch("await f.due('human@demo');", """
    await f.due('human@demo');
    const route = JSON.parse(await f.factory(null,'--json','route','T-1'));
    console.log('route label and reason',route.route,route.reason); if(!route.route.includes('outside dependencies not proven for real')) throw Error('wrong route');
    for(const [key, obj] of Object.entries({
      label:route.route, reason:route.reason, status:route.status, full:route,
      queue:await f.factory(null,'--json','queue','list'),
      board:await f.factory(null,'api','/api/board'),
      text:await f.factory(null,'route','T-1')
    })) {
      const value = typeof obj === 'string' ? obj : JSON.stringify(obj);
      console.log(key,'criterion count',value.split('"AC10"').length-1,'reason count',value.split('seen by review').length-1);
    }
    """)
patch("const first = await f.merge(held);", """
    const first = await f.merge(held);
    const before = await f.factory(f.seat('ship'),'--run',held.run,'--json','ship-check','T-1');
    const checked = JSON.parse(before);
    console.log('exit',first[0],'cases',checked.cases.map(c=>c.kind),'lines',checked.stand_ins.length);
    if(JSON.stringify(checked.stand_ins)!==JSON.stringify(LINES)) throw Error('lines differ');
    """)
with tempfile.TemporaryDirectory() as tmp:
    file=Path(tmp)/'flow.mjs'
    file.write_text(source)
    subprocess.run(['node',str(file),'src/web','target/debug/factory'],check=True)
