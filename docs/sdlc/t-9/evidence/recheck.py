from pathlib import Path
import os, json, subprocess, tempfile, time, sys

binary = Path('target/debug/factory').resolve()
seat = 'intake-triage@demo'
def probe(case, root):
    repo = root/'repo'
    home = root/'home'
    instance = home/'instances/demo'
    instance.mkdir(parents=True)
    env = dict(PATH=os.environ['PATH'], HOME=str(root), FACTORY_HOME=str(home),
               FACTORY_INSTANCE='demo', FACTORY_TMUX='0', GIT_CONFIG_NOSYSTEM='1')
    def run(*args, cwd=root):
        r = subprocess.run(args, cwd=cwd, env=env, capture_output=True, text=True,
                           stdin=subprocess.DEVNULL, timeout=65)
        if r.returncode:
            raise RuntimeError(r.stdout+r.stderr)
        return r.stdout.strip()
    def git(*args, cwd=repo):
        return run('git','-c','user.name=test','-c','user.email=t@example.invalid',*args,cwd=cwd)
    run('git','init','--bare','-b','main','remote')
    run('git','clone','remote','work')
    work=root/'work'
    def publish(value):
        (work/'file').write_text(value)
        git('add','file',cwd=work)
        git('commit','-m',value,cwd=work)
        git('push','origin','main',cwd=work)
    publish('old')
    run('git','clone','remote','repo')
    seats=[dict(address=seat,pod='intake',member='triage',role='triage',runtime='claude-code',
                cwd='.',session='demo',startup_path='startup.md',status='running')]
    (instance/'instance.json').write_text(json.dumps(dict(name='demo',spec_name='sdlc-factory',
        spec_ref='builtin:sdlc-factory',cwd=str(repo),host='test',created_at='2026-01-01T00:00:00Z',
        updated_at='2026-01-01T00:00:00Z',status='running',seats=seats)))
    if case=='merged':
        git('switch','-c','feature',cwd=work)
        (work/'file').write_text('new')
        git('commit','-am','feature',cwd=work)
        git('switch','main',cwd=work)
        git('merge','--no-ff','-m','merge','feature',cwd=work)
        git('push','origin','main',cwd=work)
    run(binary,'add','fixture','--repo',repo)
    if case=='dirty': (repo/'file').write_text('local')
    elif case=='ahead': git('commit','--allow-empty','-m','ahead')
    elif case!='merged': publish('new')
    if case in ('readonly','slow'):
        (work/'z').mkdir()
        (work/'z/late').write_text('incoming')
        git('add','z',cwd=work)
        git('commit','-m','late',cwd=work)
        git('push','origin','main',cwd=work)
        (repo/'z').mkdir()
        if case=='readonly': (repo/'z').chmod(0o555)
        else:
            (repo/'.git/info/attributes').write_text('z/late filter=slow\n')
            git('config','filter.slow.smudge','sleep 75; cat')
    if case=='lock': (repo/'.git/refs/heads/main.lock').touch()
    if case in ['CHERRY_PICK_HEAD','REVERT_HEAD']:
        (repo/'.git'/case).write_text(git('rev-parse','HEAD')+'\n')
    if case=='rebase-merge': (repo/'.git'/case).mkdir()
    if case=='unresolved':
        ticket=instance/'tickets/t-1.json'
        data=json.loads(ticket.read_text())
        data.pop('base_branch',None)
        ticket.write_text(json.dumps(data))
        git('remote','set-url','origin',str(root/'gone'))
    if case=='hang': git('config','remote.origin.uploadpack','sleep 75 #')
    if case=='ssh':
        script=root/'ssh'
        script.write_text('#!/bin/sh\nif ( : </dev/tty ) 2>/dev/null; then tty=yes; else tty=no; fi\necho "$@ tty=$tty terminal=$GIT_TERMINAL_PROMPT ask=$SSH_ASKPASS_REQUIRE" >> '+str(root/'args')+'\nexit 1\n')
        script.chmod(0o755)
        env.update(GIT_SSH_COMMAND=str(script)+' -i dummy',GIT_SSH_VARIANT='ssh')
        git('remote','set-url','origin','example.invalid:fixture')
    def state():
        return [git('rev-parse','HEAD'),git('branch','--show-current'),git('show',':file'),(repo/'file').read_text()]
    print(case,'before',state(),'target',git('rev-parse','HEAD',cwd=work),flush=True)
    env['FACTORY_SEAT']=seat
    start=time.monotonic()
    out=run(binary,'queue','claim','q-0001','--by',seat)
    print('claim exit 0',round(time.monotonic()-start,2),'seconds, after',state())
    if case in ('readonly','slow'):
        (repo/'z').chmod(0o755)
        print('late exists', (repo/'z/late').exists(), 'status',git('status','--porcelain'))
    if 'packet: ' in out:
        packet=Path(out.split('packet: ')[-1].strip()).read_text()
        print(packet[packet.index('## Checkout'):])
    else: print('no packet line')
    if case=='ssh': print((root/'args').read_text())
for case in sys.argv[1:]:
    with tempfile.TemporaryDirectory() as folder:
        probe(case,Path(folder))
