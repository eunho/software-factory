import json, os, shutil, socket, subprocess as sp, tempfile, time
from pathlib import Path
from urllib.request import build_opener, ProxyHandler
binary = Path('target/debug/factory').resolve()
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp).resolve()
    real = root/'storage'
    real.mkdir()
    (root/'alias').symlink_to(real, target_is_directory=True)
    home = real/'records'
    team = home/'specs/factories/own'
    manifest = team/'factory.yaml'
    assert not home.exists()
    print("home absent at launch", not home.exists())
    env = dict(PATH=os.environ['PATH'], HOME=str(root), FACTORY_HOME='alias/records')
    def show(data):
        obj = json.loads(data)
        print(data.decode().replace(str(root),'<scratch>'))
        path, = [x['path'] for x in obj['teams'] if x['source']=='user']
        assert manifest.samefile(path)
        print('same file True')
        return obj
    def cli(directory,h):
        result = sp.run([binary,'api','/api/projects'],cwd=directory,env={**env,'FACTORY_HOME':h},timeout=10,capture_output=True)
        print(directory.relative_to(root),'FACTORY_HOME='+h.replace(str(root),'<scratch>'),'factory api /api/projects',result.returncode,result.stderr)
        result.check_returncode()
        return show(result.stdout)
    with socket.socket() as s:
        s.bind(('127.0.0.1',0))
        port = s.getsockname()[1]
    hub = sp.Popen([binary,'serve','--host','127.0.0.1','--port',str(port)],cwd=root,env=env,stdout=sp.DEVNULL,stderr=sp.DEVNULL)
    try:
        client = build_opener(ProxyHandler({}))
        for i in range(600):
            assert hub.poll() is None
            try:
                with client.open(f'http://127.0.0.1:{port}/api/projects',timeout=4) as res:
                    print('GET /api/projects',res.status)
                    res.read()
                break
            except OSError:
                if i==599: raise
                time.sleep(.05)
        print("home created by hub",home.exists())
        shutil.copytree('specs/factories/sdlc-factory',team)
        manifest.write_text(manifest.read_text().replace('name: sdlc-factory','name: own'))
        assert (root/env['FACTORY_HOME']).samefile(home)
        with client.open(f'http://127.0.0.1:{port}/api/projects',timeout=4) as res:
            print('GET /api/projects',res.status)
            page = show(res.read())
        here = cli(root,env['FACTORY_HOME'])
        print('AC2 identical environment and cwd',page==here)
        for obj in [page,here]:
            for item in obj['teams']:
                if 'path' in item: item['path']=str(Path(item['path']).resolve())
        print('after resolving only teams[].path',page==here)
    finally:
        hub.terminate()
        hub.wait(timeout=5)
