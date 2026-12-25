import json, os, shutil, socket, subprocess, tempfile, time
from pathlib import Path
from urllib.request import build_opener, ProxyHandler
binary=Path('target/debug/factory').resolve()
with tempfile.TemporaryDirectory() as tmp:
    root=Path(tmp)
    home=root/'records'
    a,b=root/'a',root/'b'
    b.mkdir()
    shutil.copytree('specs/agents/lead',a/'leader')
    spec=home/'specs/factories/sdlc-factory/factory.yaml'
    spec.parent.mkdir(parents=True)
    shutil.copy('specs/factories/sdlc-factory/CULTURE.md',spec.parent)
    spec.write_text(Path('specs/factories/sdlc-factory/factory.yaml').read_text().replace('builtin:agents/lead','path:leader'))
    rec=home/'instances/demo/instance.json'
    rec.parent.mkdir(parents=True)
    rec.write_text(json.dumps(dict(name='demo',spec_name='sdlc-factory',spec_ref=str(spec),cwd=str(a),host='fixture',created_at='2026-01-01T00:00:00Z',updated_at='2026-01-01T00:00:00Z',status='running',paused=True,seats=[])))
    env=dict(PATH=os.environ['PATH'], HOME=tmp, FACTORY_HOME=str(home))
    def show(key,obj):
        project=obj['projects']['demo']
        print(key, list(project),str(project.get('error')).replace(tmp,'<scratch>'),len(project.get('roles',[])))
        return project
    def cli(cwd,h):
        r=subprocess.run([binary,'api','/api/agents'],env={**env,'FACTORY_HOME':h},cwd=cwd,capture_output=True,check=True,timeout=10)
        return show(('api /api/agents',cwd.name,'absolute' if h==str(home) else h,r.returncode),json.loads(r.stdout))
    x=cli(a,'../records')
    y=cli(b,'../records')
    print('AC13 equal',x==y)
    with socket.socket() as s:
        s.bind(('127.0.0.1',0))
        port=s.getsockname()[1]
    p=subprocess.Popen([binary,'serve','--host','127.0.0.1','--port',str(port)],env=env,cwd=a,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    try:
        client=build_opener(ProxyHandler({}))
        for i in range(1200):
            assert p.poll() is None
            try:
                with client.open(f'http://127.0.0.1:{port}/api/agents',timeout=3) as res:
                    hub=show(('GET /api/agents','a','absolute',res.status),json.load(res))
                break
            except OSError as err:
                if i==1199: raise
                time.sleep(.05)
        print('AC2 equal',hub==cli(a,str(home)))
    finally:
        p.terminate()
        p.wait(timeout=5)

    spec.write_text(spec.read_text().replace('path:leader','path:'+str(a/'leader')))
    print('Control with absolute agent reference')
    assert cli(a,'../records')==cli(b,'../records')==cli(a,str(home))==x
