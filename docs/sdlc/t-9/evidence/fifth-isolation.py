"""Reuse the bare remote and instance setup from the earlier claim probe."""
from pathlib import Path
src = Path('docs/sdlc/t-9/evidence/recheck.py').read_text()
setup = src[:src.index("    if case in ('readonly','slow'):")]
exec(setup + """
    other=root/'other'
    run('git','clone','repo','other')
    git('remote','set-url','origin',str(root/'remote'),cwd=other)
    git('rm','--cached','file')
    git('commit','-m','untrack')
    (other/'.git/info/attributes').write_text('file filter=normalize\\n')
    git('config','filter.normalize.clean','tr A-Z a-z',cwd=other)
    (repo/'file').write_text('OLD')
    def snapshot():
        return [(git('rev-parse','HEAD',cwd=p),git('ls-files','-s',cwd=p),
                 git('status','--porcelain',cwd=p),(p/'file').read_bytes()) for p in [repo,other]]
    before=snapshot()
    print(case,'before',before)
    env['FACTORY_SEAT']=seat
    if case=='selector': env['GIT_DIR']=str(other/'.git')
    out=run(binary,'queue','claim','q-0001','--by',seat)
    env.pop('GIT_DIR',None)
    after=snapshot()
    print('exit 0 after',after)
    assert before==after and after[0][-1]==b'OLD'
    note=Path(out.split('packet: ')[-1].strip()).read_text().split('## Checkout')[-1]
    print('## Checkout'+note)
    target=git('rev-parse','HEAD',cwd=work)
    assert target in note and 'commits the remote base does not have' in note
    print('git show',target+':file',git('show',target+':file'))
    assert git('show',target+':file')=='new'
for case in ['control','selector']:
    with tempfile.TemporaryDirectory() as folder:
        probe(case,Path(folder))
""")
