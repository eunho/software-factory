import json, os, shutil, socket, subprocess as sp, tempfile, time
from pathlib import Path
from urllib.request import build_opener, ProxyHandler
binary = Path('target/debug/factory').resolve()
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp).resolve()
    child = root/'child'
    child.mkdir()
    sibling = root/'sibling'
    sibling.mkdir()
    home = root/'records'
    team = home/'specs/factories/own'
    shutil.copytree('specs/factories/sdlc-factory', team)
    manifest = team/'factory.yaml'
    manifest.write_text(manifest.read_text().replace('name: sdlc-factory','name: own'))
    for directory in (child, sibling):
        (directory/'records').symlink_to(home, target_is_directory=True)
        assert (directory/'records').samefile(home)
    env = dict(PATH=os.environ['PATH'], HOME=str(root), FACTORY_HOME='records', FACTORY_SKILLS_AUTO='0')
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
                    page = show(res.read())
                break
            except OSError:
                if i==599: raise
                time.sleep(.05)
        here = cli(root,'records')
        below = cli(child,'records')
        other = cli(sibling,'records')
        print('AC13 identical environment and arguments, child == sibling',below==other)
        control = cli(child,str(home))
        print('absolute control matches hub and root',control==page==here)
        print('AC2 hub == child',page==below)
        print('AC13 root == child',here==below)
        for obj in [page,here,below,other,control]:
            for item in obj['teams']:
                if 'path' in item: item['path']=str(Path(item['path']).resolve())
        print('after resolving only teams[].path',page==here==below==other==control)
    finally:
        hub.terminate()
        hub.wait(timeout=5)
