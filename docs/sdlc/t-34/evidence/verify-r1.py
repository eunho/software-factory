"""Replay Review's first-pass outage without a concurrent dispatcher."""
from pathlib import Path
import subprocess, tempfile

page = Path(__file__).with_name('page.mjs').read_text()
def section(start, end):
    return page[page.index(start):page.index(end, page.index(start))]

source = (section("import http", "// ---- the browser") +
          section("const later =", "  const port = await new Promise") +
          """
  await factory(null,'skills','install');
  const tick = () => factory(null,'serve','--once','--port','0');
  const due = async destination => {
    for (let i=0; i<10; i++) {
      const item = await open(destination);
      if (item) return item;
      await tick();
    }
    throw Error('no item for '+destination);
  };
""" + section("    const open =", "    const due =") +
      section("    const push =", "    // `says`") +
      section("    const merge =", "    const finish =") +
      section("      await factory(null, 'add'", "      await phase('define'") + """
  const outside = {AC1:['test service']};
  const proofs = {AC1:{how:'real'}};
  await phase('define','plan',{outside,risk:'low'});
  await phase('plan','build',{outside});
  await phase('build','verify',{outside},{'src/thing.rs':'pub fn thing() {}'});
  await phase('verify','review',{outside,proofs});
  const weak = {AC1:{how:'stand-in',why:'review comparison'}};
  await phase('review','ship',{outside,proofs:weak});
  const file = at('home/instances/demo/verdicts/t-1/verify.json');
  const review = path.join(path.dirname(file),'review.json');
  const original = fs.readFileSync(file);
  if(name==='broken') fs.writeFileSync(file,'{');
  if(name==='missing') fs.renameSync(file,file+'.saved');
  const first = await json('advance','T-1');
  console.log(name, 'initial phase',first.phase,'review recorded',fs.existsSync(review));
  if (name!=='control' && (first.phase!=='verify'||fs.existsSync(review))) throw Error('pending');
  if(name==='broken') fs.writeFileSync(file,original);
  if(name==='missing') fs.renameSync(file+'.saved',file);
  await tick();
  const held=await claim('ship');
  await push({phase:'ship',status:'running',outside,proofs:weak});
  const linked=JSON.parse(fs.readFileSync(review)).after===JSON.parse(original).oid;
  const check=JSON.parse(await factory(seat('ship'),'--run',held.run,'--json','ship-check','T-1'));
  const text=await factory(seat('ship'),'--run',held.run,'ship-check','T-1');
  const base=()=>git('remote.git','rev-parse','refs/heads/main');
  const before=await base(), [code]=await merge(held), unchanged=before===await base();
  const lines=JSON.stringify(check.stand_ins)==='["AC1: review comparison"]' && text.includes('AC1: review comparison');
  console.log(name,{linked,lines,person:check.person,code,unchanged});
  if(!(linked && lines && check.person && code===3 && unchanged)) throw Error('recovery');
}
try {for(const name of ['control','broken','missing']) await realTicket(name);}
finally {fs.rmSync(temp,{recursive:true,force:true});}
""").replace("merge: 'human'", "merge: 'auto'")
with tempfile.TemporaryDirectory() as tmp:
    script = Path(tmp)/'replay.mjs'
    script.write_text(source)
    subprocess.run(['node',str(script)],check=True)
