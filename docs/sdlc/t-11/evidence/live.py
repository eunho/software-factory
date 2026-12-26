import os, socket, json, subprocess as sp, tempfile, urllib.request
from pathlib import Path
from time import monotonic as now, sleep
with tempfile.TemporaryDirectory(dir='/tmp') as d:
    root=Path(d)
    with socket.socket() as s:
        s.bind(('127.0.0.1',0))
        port=s.getsockname()[1]
    (root/'config.json').write_text(json.dumps({'daemon':{'port':port}}))
    shell=root/'shell'
    shell.write_text("""#!/bin/sh
[ "$2" = 'exec sh -s' ] || exec /bin/sh "$@"
if test -e "$HOME/pids"; then
  echo fallback > "$HOME/second"
  exit 1
fi
echo $$ > "$HOME/pids"
sh -c 'trap "" TERM HUP INT; echo $$ >> "$HOME/pids"; sleep 110 & echo $! >> "$HOME/pids"; wait' &
wait
""")
    shell.chmod(0o700)
    env=dict(HOME=d,FACTORY_HOME=d,PATH='/usr/bin:/bin',SHELL=str(shell))
    start=now()
    hub=sp.Popen([str(Path('target/debug/factory').resolve()),'serve','--host','127.0.0.1'],cwd=d,env=env,stdout=sp.DEVNULL)
    sibling=sp.Popen(['sleep','110'])
    def wait_for(test,limit):
        end=now()+limit
        while now()<end:
            assert hub.poll() is None and sibling.poll() is None
            if test(): return
            sleep(.025)
        print(list(root.iterdir()),stored().keys(),f.read_text() if f.exists() else 'absent'); raise TimeoutError()
    def stored():
        f=root/'machine-checks.json'
        return json.loads(f.read_text()).get('here') or {} if f.exists() else {}
    def api():
        with urllib.request.urlopen(f'http://127.0.0.1:{port}/api/machines',timeout=2) as r:
            return json.load(r)['machines'][0]
    def ps(ids):
        return sp.run(['ps','-o','pid,ppid,pgid,stat,comm','-p',','.join(map(str,ids))],capture_output=True,text=True).stdout.replace(d,'<temp>')
    group=None
    try:
        f=root/'pids'
        wait_for(lambda:f.exists() and len(f.read_text().split())==3,6)
        ids=list(map(int,f.read_text().split()))
        g=os.getpgid(ids[0])
        assert g!=os.getpgrp() and all(os.getpgid(i)==g for i in ids)
        group=g
        assert os.getpgid(hub.pid)==os.getpgid(sibling.pid)==os.getpgrp()
        rows=sp.check_output(['ps','-axo','pid=,pgid='],text=True)
        members=[int(p) for p,q in map(str.split,rows.splitlines()) if int(q)==g]
        assert g in members and set(ids)<=set(members)
        print('hub, sibling, login, child, grandchild',hub.pid,sibling.pid,*ids)
        print(ps([hub.pid,sibling.pid]+members))
        problem='the check did not finish within 25 s'
        wait_for(lambda:stored().get('problem')==problem,29)
        timeout=now()
        print('stored',stored()['problem'],'elapsed',timeout-start)
        wait_for(lambda:len(ps(members).splitlines())<=1,1)
        print('all gone after',now()-timeout,ps(members))
        assert now()-timeout<1 and api()['problem']==problem
        group=None
        print(ps([hub.pid,sibling.pid]))
        wait_for(lambda:(root/'second').exists(),65)
        gap=now()-timeout
        print('automatic next probe after',gap)
        assert 59<gap<63
        wait_for(lambda:stored().get('tools') and not stored().get('old'),10)
        item=api()
        print(item['state'],item['old'],[t['name'] for t in item['tools']])
        assert item['state']=='online' and not item['old'] and not item.get('problem')
        assert sibling.poll() is None
    finally:
        if group:
            try: os.killpg(group,9)
            except ProcessLookupError: pass
        for p in (hub,sibling):
            p.kill()
            p.wait()
