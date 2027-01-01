"""Reuse the ticket driver with a disposable hub and no browser."""
from pathlib import Path
import subprocess
page = Path(__file__).with_name('page.mjs').read_text()
driver = page[page.index('const later ='):page.index('const reals =')]
driver = driver.replace("put('seed/docs/sdlc/config.json',", """
  fs.symlinkSync('ci', at('seed/checks'));
  put('seed/ci/tests.sh', 'echo base-check\\n');
  put('seed/docs/sdlc/config.json',""").replace("test: 'true'", "test: 'sh ' + name + '/tests.sh'").replace("merge: 'human'", "merge: 'auto'")
driver = driver.replace("{'src/thing.rs': 'pub fn thing() {}\\n', 'tests/thing.rs': '// a test\\n'}", "{'ci/tests.sh': 'echo changed-check\\n'}")
assert "changed-check" in driver
code = page[page.index("import http"):page.index("const KEY")] + """
const tab = async () => null;
""" + driver + """
try {
  for (const name of ['ci','checks']) await realTicket(name, async f => {
    const held = await f.toShip();
    const cwd = path.join(temp,'real-'+name,'work');
    console.log('tracked:',execFileSync('git',['ls-files','-s','checks','ci'],{cwd,encoding:'utf8'}).trim());
    console.log('checks ->',fs.readlinkSync(path.join(cwd,'checks')));
    console.log('sh '+name+'/tests.sh on ticket:',execFileSync('sh',[name+'/tests.sh'],{cwd,encoding:'utf8'}).trim());
    const said = await f.merge(held);
    console.log('expected exit 3; actual', said[0], said[1]);
    console.log('main ci/tests.sh:', execFileSync('git',['-C',path.join(temp,'real-'+name,'remote.git'),'show','main:ci/tests.sh'],{encoding:'utf8'}).trim());
  });
} finally { await sleep(500); fs.rmSync(temp,{recursive:true,force:true,maxRetries:5}); }
"""
subprocess.run(['node','--input-type=module','-','src/web','target/debug/factory'],input=code,text=True,check=True,timeout=160)
