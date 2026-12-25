import json, os, socket, subprocess as sp, tempfile, time
from pathlib import Path
from urllib.request import urlopen

binary = Path("target/debug/factory").resolve()
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    plain, odd, home = [root / s for s in ("plain","odd","records")]
    for p in (plain, odd, home):
        p.mkdir()
    (odd/"sdlc-factory").write_text("not a spec")
    env = dict(PATH=os.environ["PATH"], HOME=tmp, FACTORY_HOME=str(home))
    def display(value):
        import re
        print(re.sub(r'"machine": "[^"]+"', '"machine": "<machine>"', value.replace(tmp,"<scratch>")))
    def api(*args, cwd=plain, data=b"", code=0, **extra):
        r = sp.run([binary,"api",*args], input=data, capture_output=True,
                   cwd=cwd, env={**env,**extra}, timeout=8)
        print(cwd.name, args, list(extra), len(data), r.returncode)
        display(r.stdout.decode().strip())
        assert r.returncode == code and not r.stderr, r.stderr
        return json.loads(r.stdout)
    assert api("/api/board")["instances"] == []
    for target in ("/","/app.js","/healthz","/api/do/ticket","api/board","/api/nope"):
        assert api(target,code=1)=={"error":"not found"}
    assert api("--do","nope",data=b"{}",code=1)=={"error":"not found"}
    print("offline files",list(home.iterdir()))
    assert not list(home.iterdir())
    rec = home/"instances/demo/instance.json"
    rec.parent.mkdir(parents=True)
    rec.write_text(json.dumps(dict(name="demo",spec_name="sdlc-factory",spec_ref="builtin:sdlc-factory",
        cwd=str(plain),host="fixture",created_at="2026-01-01T00:00:00Z",
        updated_at="2026-01-01T00:00:00Z",status="running",seats=[])))
    api("/api/board")
    pause=b'{"project":"demo","to":"pause"}'
    move=("--do","project")
    before=rec.read_bytes()
    for extra in [dict(FACTORY_RUN="example"),dict(FACTORY_SEAT="demo")]:
        assert "for a person" in api(*move,data=pause,code=1,**extra)["error"]
        assert api("/api/board",**extra)["instances"][0]["name"]=="demo"
    assert api(*move,data=pause.ljust(262145),code=1)=={"error":"too long"}
    assert rec.read_bytes()==before
    regular=api(*move,data=pause.ljust(262144))
    assert json.loads(rec.read_text())["paused"]
    api(*move,data=pause.replace(b"pause",b"resume"))
    assert not json.loads(rec.read_text()).get("paused")
    assert regular==api(*move,data=pause,FACTORY_INSTANCE="other",FACTORY_RUN_SESSION="probe")
    assert json.loads(rec.read_text())["paused"]
    assert not (home/"state/page.key").exists()
    target="/api/projects"
    for directory in [plain,odd]:
        rel=api(target,cwd=directory,FACTORY_HOME="../records")
        if directory == plain: first=rel
        else: print("AC13 relative equal",first==rel)
    assert api(target)==api(target,cwd=odd)
    with socket.socket() as s:
        s.bind(("127.0.0.1",0))
        port=s.getsockname()[1]
    proc=sp.Popen([binary,"serve","--host","127.0.0.1","--port",str(port)],cwd=odd,env=env,
                  stdout=sp.DEVNULL,stderr=sp.DEVNULL)
    try:
        for i in range(100):
            assert proc.poll() is None
            try:
                with urlopen(f"http://127.0.0.1:{port}"+target,timeout=2) as res:
                    page=json.load(res)
                break
            except OSError: time.sleep(.05)
        display("GET "+target+" "+json.dumps(page))
        print("AC2 absolute equal",page==api(target,cwd=odd))
    finally:
        proc.terminate()
        proc.wait(timeout=5)
