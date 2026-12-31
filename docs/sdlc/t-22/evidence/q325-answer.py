from pathlib import Path
import subprocess
page = Path(__file__).with_name('page.mjs').read_text()
driver = page[page.index('const later ='):page.index('const reals =')]
driver = driver.replace("merge: 'human'", "merge: 'auto'")
code = page[page.index("import http"):page.index("const KEY")] + """
const tab = async () => null;
""" + driver + r"""
try {
  await realTicket('answer', async f => {
    const held = await f.toShip();
    const root = path.join(temp,'real-answer');
    const base = () => execFileSync('git',['-C',path.join(root,'remote.git'),'rev-parse','main'],{encoding:'utf8'}).trim();
    const before = base();
    const tickets = path.join(root,'home/instances/demo/tickets');
    const dir = path.join(tickets,'t-1.answers');
    fs.mkdirSync(dir,{recursive:true});
    fs.writeFileSync(path.join(dir,'001.md'),'## Answer 1: operator at 2026-01-02T00:00:00Z\n\n<!-- factory:human-answer -->\n\nHold this change.\n');
    console.log('answer persisted before counter update, main',before);
    const result = await f.merge(held);
    console.log('merge',result,'main',base(),'changed',before!==base());
  });
} finally { await sleep(500); fs.rmSync(temp,{recursive:true,force:true,maxRetries:5}); }
"""
subprocess.run(['node','--input-type=module','-','src/web','target/debug/factory'],input=code,text=True,check=True,timeout=180)
