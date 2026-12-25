from pathlib import Path
import tempfile,subprocess,os
base=Path(__file__).resolve().parent.parent
binary=Path('target/debug/factory').resolve()
with tempfile.TemporaryDirectory() as tmp:
    for args in [['api','/api/projects'],['api','--do','project'],['serve','--once'],['up','--no-daemon']]:
        r=subprocess.run([binary,*args],cwd=tmp,input=b'{}',capture_output=True,timeout=10,
                         env=dict(PATH=os.environ['PATH'],HOME=tmp,FACTORY_HOME='alias/records'))
        print(args,r.returncode,r.stdout,r.stderr)
        assert r.returncode==1 and not r.stdout and b'absolute path' in r.stderr
        assert not (Path(tmp)/'alias').exists()
for name in ['probe.py','q-0038/team.py','q-0040/manifest.py','q-0048/fresh.py']:
    print(name)
    code=(base/name).read_text()
    if name=='probe.py':
        code=code.replace(',FACTORY_HOME="../records"','').replace('AC13 relative','AC13 absolute')
    else:
        code=code.replace(",'../records'",",str(home)").replace("root,'records'","root,str(home)")
        code=code.replace("FACTORY_HOME='alias/records'","FACTORY_HOME=str(root/'alias/records')")
        code=code.replace("print('AC2 identical", "assert page==here==cli(real,env['FACTORY_HOME'])\n        print('AC2 identical")
    exec(compile(code,name,'exec'),{})
