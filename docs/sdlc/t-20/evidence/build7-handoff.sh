# The reproduction of r2 in the review of run q-0277-r1. MODE runs one case.
set -eu
e=docs/sdlc/t-20/evidence
for mode in ${MODE:-online replace send prior}; do
  {
    sed -e '/^    probes = /,$d' -e '/^    push_tracking_status({$/,/^    })$/d' "$e/verify-question-api.py"
    sed -n '/^    remote = /,/^        return c$/p' "$e/r3-route.sh"
    cat <<'PY'
    mode = sys.argv[2]
    base_env['FACTORY_SKILLS_AUTO'] = '0'
    folder = ticket_file.parent.parent
    file = folder/'instance.json'
    project = json.loads(file.read_text())
    seat = 'delivery-define@shop'
    project['seats'].append(dict(project['seats'][1], member='define',
        role='define', address=seat, session='define'))
    put(file, project)
    run_git('push','origin','main')
    def define(*args):
        return json.loads(subprocess.check_output([binary,'--json','queue',*args],
            env=dict(base_env,FACTORY_INSTANCE='shop',FACTORY_SEAT=seat), timeout=90))
    q = cli('advance','T-1')['queue_item']
    run = define('claim',q)['run']
    def push(state, nxt, **fields):
        push_tracking_status(dict(ticket='t-1',phase='define',status=state,
            next=nxt,run=dict(id=run),**fields))
        run_git('push','origin','t-1')
    def block():
        push('blocked','human',questions=[dict(id='q1',question='Which export format?',
            recommendation='Use CSV',why_human='Public contract')])
    if mode == 'prior': push('running','define')
    else: block()
    define('handoff',q,'--to','human','--note','Continue with this scope?','--run',run)
    assert card()['body']['text'] == 'Continue with this scope?'
    def leave():
        return cli('queue','leave',q,'--note','Scope','--recommend','Keep this scope.')
    if mode == 'prior':
        assert leave() and card()['note']
        block()
    detail = cli('api','/api/ticket?instance=shop&ticket=T-1')
    print(mode, detail['status']['questions'][0]['question'])
    if mode != 'online':
        run_git('remote','set-url','origin',str(root/'missing.git'))
        assert cli('advance','T-1')['action'] == 'waiting'
    if mode != 'prior':
        def events(): return (home/'events.jsonl').read_text().count('question-left')
        record = folder/'questions'/(q+'.json')
        n, data = events(), record.read_bytes()
        print('accepted',bool(leave()),'events',events()-n,'changed',data!=record.read_bytes())
    offer = card()['note']
    if offer and mode in ('send','prior'):
        body = dict(project='shop',ticket='T-1',question=q,
            text='Go with the recommendation: '+offer['recommendation'])
        subprocess.run([binary,'api','--do','answer'],input=json.dumps(body),
            env=base_env,text=True,timeout=90,check=True)
        print('saved',(ticket_file.parent/'t-1.answers/001.md').read_text().splitlines()[-1])
    run_git('remote','set-url','origin',str(remote))
    result = cli('advance','T-1')
    print(cli('queue','show',q)['outcome'],result)
    if result['action']=='human': print(card()['questions'])
    if result['phase']=='define':
        print('delivered','001.md' in (folder/'packets/t-1-define.md').read_text())
PY
  } | python3 -u - target/debug/factory "$mode"
done
