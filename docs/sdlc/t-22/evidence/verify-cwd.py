"""Reuse the ticket driver with a disposable hub and no browser."""
from pathlib import Path
import subprocess
page = Path(__file__).with_name('page.mjs').read_text()
driver = page[page.index('const later ='):page.index('const reals =')]
driver = driver.replace("put('seed/docs/sdlc/config.json',", """
  put('seed/ci/' + (name==='run'?name:'scripts/run'), 'sh tests.sh\\n');
  put('seed/ci/tests.sh', 'echo base-check\\n');
  put('seed/docs/sdlc/config.json',""").replace("test: 'true'", "test: 'cd ci && sh ' + (name==='run'?name:'scripts/run')").replace("merge: 'human'", "merge: 'auto'")
driver = driver.replace("{'src/thing.rs': 'pub fn thing() {}\\n', 'tests/thing.rs': '// a test\\n'}", "{'ci/tests.sh': 'echo changed-check\\n'}")
assert "changed-check" in driver
code = page[page.index("import http"):page.index("const KEY")] + """
const tab = async () => null;
""" + driver + """
try {
  for (const name of ['run','scripts-run']) await realTicket(name, async f => {
    const held = await f.toShip();
    console.log('test: cd ci && sh ' + (name==='run'?name:'scripts/run') + ' -> sh tests.sh; changed only ci/tests.sh and ticket artifacts');
    const said = await f.merge(held);
    console.log('expected exit 3; actual', said[0], said[1]);
    console.log('main ci/tests.sh:', execFileSync('git',['-C',path.join(temp,'real-'+name,'remote.git'),'show','main:ci/tests.sh'],{encoding:'utf8'}).trim());
  });
} finally { await sleep(500); fs.rmSync(temp,{recursive:true,force:true,maxRetries:5}); }
"""
subprocess.run(['node','--input-type=module','-','src/web','target/debug/factory'],input=code,text=True,check=True,timeout=160)
