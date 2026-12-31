set -eu
fixture=$(mktemp)
trap 'rm -f "$fixture"' EXIT
sed '/^    probes = /,$d' docs/sdlc/t-20/evidence/verify-question-api.py > "$fixture"
cat >> "$fixture" <<'PY'
    remote = root/'origin.git'
    run_git('init','--bare',str(remote))
    run_git('remote','set-url','origin',str(remote))
    def cli(*args):
        out = subprocess.run([binary,'--json',*args],env=dict(base_env,FACTORY_INSTANCE='shop',FACTORY_SEAT='control-lead@shop'),capture_output=True,text=True,timeout=90)
        if out.returncode:
            print('rejected', out.stderr.strip())
            return None
        return json.loads(out.stdout)
    def card():
        a=cli('api','/api/questions')['questions']
        b=cli('api','/api/ticket?instance=shop&ticket=T-1')['questions']
        assert a==b and len(a)==1
        c=a[0]
        print(c['id'],c['reason'],c['note'])
        return c
    status=dict(ticket='t-1',phase='define',status='blocked',next='human',questions=[])
    push_tracking_status(status)
    run_git('push','origin','main','t-1')
    print(cli('advance','T-1'))
    q=card()['id']
    def leave(text):
        return cli('queue','leave',q,'--note',text,'--recommend',text)
    assert leave('retry define')
    card()
    status.update(phase='build')
    push_tracking_status(status)
    run_git('push','origin','t-1')
    run_git('remote','set-url','origin',str(root/'missing.git'))
    print('Build blocked instead of Define. Both omit questions and summary. Origin unavailable.')
    before=card()
    print('offline leave accepted:',bool(leave('still retry define')))
    after=card()
    if os.getenv('SEND') and after['note']:
        payload=dict(project='shop',ticket='T-1',question=q,text='Go with the recommendation: '+after['note']['recommendation'])
        reply=subprocess.run([binary,'api','--do','answer'],input=json.dumps(payload),text=True,capture_output=True,env=dict(base_env,FACTORY_INSTANCE='shop'),timeout=90)
        print('page answer exit',reply.returncode,reply.stderr.strip())
        print('answer recorded',any(payload['text'] in x.read_text() for x in (ticket_file.parent/'t-1.answers').glob('*.md')))
    run_git('remote','set-url','origin',str(remote))
    print(cli('advance','T-1'))
    if not os.getenv('SEND'):
        assert card()['id']!=q
    if before['note'] or after['note']:
        sys.exit('AC8 FAIL: advice survived a change of step')
PY
python3 -u "$fixture" target/debug/factory
