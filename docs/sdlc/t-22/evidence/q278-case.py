"""Reuse the ticket driver with a disposable hub and no browser."""
from pathlib import Path
import subprocess
page = Path(__file__).with_name('page.mjs').read_text()
driver = page[page.index('const later ='):page.index('const reals =')]
driver = driver.replace("put('seed/docs/sdlc/config.json',", """
  put('seed/ci/run', 'sh ci/tests.sh\\n');
  put('seed/ci/tests.sh', 'echo base-check\\n');
  put('seed/docs/sdlc/config.json',""").replace("test: 'true'", "test: 'sh ci/' + (name === 'p114' ? 'run' : 'RUN')").replace("merge: 'human'", "merge: 'auto'")
driver = driver.replace("{'src/thing.rs': 'pub fn thing() {}\\n', 'tests/thing.rs': '// a test\\n'}", "{'ci/tests.sh': 'echo changed-check\\n'}")
assert "changed-check" in driver
code = page[page.index("import http"):page.index("const KEY")] + """
const tab = async () => null;
""" + driver + """
try {
  for (const name of ['run','RUN']) await realTicket('p'+name.charCodeAt(0), async f => {
    const held = await f.toShip();
    console.log('test: sh ci/' + name + ' -> sh ci/tests.sh; changed only ci/tests.sh and ticket artifacts');
    const cwd = path.join(temp,'real-p'+name.charCodeAt(0),'work');
    console.log('tracked:',execFileSync('git',['ls-files','-s','ci'],{cwd,encoding:'utf8'}).trim());
    console.log('ticket output:',execFileSync('sh',['ci/'+name],{cwd,encoding:'utf8'}).trim());
    const said = await f.merge(held);
    console.log('expected exit 3; actual', said[0], said[1]);
    console.log('main ci/tests.sh:', execFileSync('git',['-C',path.join(temp,'real-p'+name.charCodeAt(0),'remote.git'),'show','main:ci/tests.sh'],{encoding:'utf8'}).trim());
  });
} finally { await sleep(500); fs.rmSync(temp,{recursive:true,force:true,maxRetries:5}); }
"""
subprocess.run(['node','--input-type=module','-','src/web','target/debug/factory'],input=code,text=True,check=True,timeout=300)
