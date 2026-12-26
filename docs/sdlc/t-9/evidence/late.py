# Reuse the two-clone CLI fixture. A required filter stops the checkout
# before Git reaches zz. Model another writer creating an untracked file.
from pathlib import Path
source = Path('docs/sdlc/t-9/evidence/recheck.py').read_text()
source = source.replace("    def state():", r"""    (work/'y').write_text('filter')
    (work/'zz').write_text('notes from upstream')
    git('add','y','zz',cwd=work)
    git('commit','-m','two additions',cwd=work)
    git('push','origin','main',cwd=work)
    (repo/'.git/info/attributes').write_text('y filter=stop\n')
    git('config','filter.stop.required','true')
    git('config','filter.stop.clean','cat')
    content = 'notes' if case != 'control' else 'local'
    git('config','filter.stop.smudge',
        'test ! -e zz && printf '+content+' > zz && cp zz ../witness; exit 1')
    print('incoming zz:',git('show','HEAD:zz',cwd=work))
    def state():""").replace("    if 'packet: ' in out:", """    print('independent write to absent zz:',(root/'witness').read_text())
    print('zz after claim:',(repo/'zz').read_text() if (repo/'zz').exists() else 'MISSING')
    print('status:',git('status','--porcelain'))
    if 'packet: ' in out:""")
source = source.replace("    out=run(binary,", """    if case=='raw':
        git('fetch','origin')
        result=subprocess.run(['git','merge','--ff-only','--no-squash','--no-autostash',
            '--no-overwrite-ignore','--quiet','origin/main'],cwd=repo,env=env,
            capture_output=True,timeout=30)
        print('plain git merge exit',result.returncode,'witness',(root/'witness').read_text(),
              'zz',(repo/'zz').read_text(),'status',git('status','--porcelain'))
        return
    out=run(binary,""")
exec(source)
