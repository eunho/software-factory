"""Reuse the ticket driver with a disposable hub and no browser."""
from pathlib import Path
import subprocess
page = Path(__file__).with_name('page.mjs').read_text()
driver = page[page.index('const later ='):page.index('const reals =')]
driver = driver.replace("put('seed/docs/sdlc/config.json',", """
  put('seed/ci/run', 'sh ci/tests.sh\\n');
  put('seed/ci/tests.sh', 'echo base-check\\n');
  put('seed/docs/sdlc/config.json',""").replace("test: 'true'", "test: 'sh ci/run'").replace("gates: {merge: 'human'}", "gates: {merge: 'auto'}, check_files: ['ci/tests.sh'], protected_paths: name === 'p82' ? ['ci/'] : []")
driver = driver.replace("{'src/thing.rs': 'pub fn thing() {}\\n', 'tests/thing.rs': '// a test\\n'}", "{'ci/tests.sh': 'echo changed-check\\n'}")
driver = driver.replace("await phase('verify', 'review');", "if (name === 'p82') return await due('human@demo'); await phase('verify', 'review');")
assert "changed-check" in driver and "protected_paths" in driver
code = page[page.index("import http"):page.index("const KEY")] + """
const tab = async () => null;
""" + driver + """
try {
  for (const name of ['regular','Restricted']) await realTicket('p'+name.charCodeAt(0), async f => {
    const held = await f.toShip();
    console.log(name + ' sh ci/run -> sh ci/tests.sh; changed only ci/tests.sh and ticket artifacts');
    const cwd = path.join(temp,'real-p'+name.charCodeAt(0),'work');
    console.log('tracked:',execFileSync('git',['ls-files','-s','ci'],{cwd,encoding:'utf8'}).trim());
    console.log('ticket output:',execFileSync('sh',['ci/run'],{cwd,encoding:'utf8'}).trim());
    if(name==='Restricted') {
      console.log('human queue',held.destination,held.summary);
    } else {
    const said = await f.merge(held);
    console.log('expected', 0,'actual', said[0], said[1]);
    }
    console.log('main ci/tests.sh:', execFileSync('git',['-C',path.join(temp,'real-p'+name.charCodeAt(0),'remote.git'),'show','main:ci/tests.sh'],{encoding:'utf8'}).trim());
  });
} finally { await sleep(500); fs.rmSync(temp,{recursive:true,force:true,maxRetries:5}); }
"""
subprocess.run(['node','--input-type=module','-','src/web','target/debug/factory'],input=code,text=True,check=True,timeout=300)
