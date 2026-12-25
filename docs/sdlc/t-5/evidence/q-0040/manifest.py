import json, os, shutil, socket, subprocess as sp, tempfile, time
from pathlib import Path
from urllib.request import build_opener, ProxyHandler
binary = Path('target/debug/factory').resolve()
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    home = root/'records'
    sub = root/'sub'
    sub.mkdir()
    shutil.copytree('specs/factories/sdlc-factory',home/'specs/factories/own')
    env = dict(PATH=os.environ['PATH'], HOME=tmp, FACTORY_HOME='records',
               FACTORY_SKILLS_AUTO='0', TMUX_TMPDIR=tmp)
    def run(cwd, h, *args):
        r=sp.run([binary,*args],cwd=cwd,env={**env,'FACTORY_HOME':h},
                 capture_output=True,timeout=60)
        print(cwd.relative_to(root),h.replace(tmp,'<scratch>'),*args,'exit',r.returncode)
        if r.stderr: print(r.stderr.decode().replace(tmp,'<scratch>'))
        r.check_returncode()
        return r.stdout
    run(root,'records','up','own','--name','demo','--no-daemon')
    rec=home/'instances/demo/instance.json'
    print('recorded',json.loads(rec.read_text())['spec_ref'])
    def show(data):
        obj=json.loads(data)['projects']['demo']
        print('roles',len(obj.get('roles',[])),'error',str(obj.get('error')).replace(tmp,'<scratch>'))
        return obj
    def cli(cwd,h):
        return show(run(cwd,h,'api','/api/agents'))
    first=cli(root,'records')
    second=cli(sub,'../records')
    absolute=cli(root,str(home))
    print('AC13 equal',first==second)
    with socket.socket() as s:
        s.bind(('127.0.0.1',0))
        port=s.getsockname()[1]
    p=sp.Popen([binary,'serve','--host','127.0.0.1','--port',str(port)],cwd=root,
               env={**env,'FACTORY_HOME':str(home)},stdout=sp.DEVNULL,stderr=sp.DEVNULL)
    try:
        client=build_opener(ProxyHandler({}))
        for i in range(1200):
            assert p.poll() is None
            try:
                with client.open(f'http://127.0.0.1:{port}/api/agents',timeout=3) as res:
                    print('GET /api/agents',res.status)
                    page=show(res.read())
                break
            except OSError:
                if i==1199: raise
                time.sleep(.05)
        print('AC2 equal',page==absolute)
    finally:
        p.terminate()
        p.wait(timeout=5)
    print('Control changing only the stored manifest reference')
    state=json.loads(rec.read_text())
    state['spec_ref']=str(root/state['spec_ref'])
    rec.write_text(json.dumps(state))
    assert cli(root,'records')==cli(sub,'../records')==cli(root,str(home))==first==page
    assert len(first['roles'])==8
