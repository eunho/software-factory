set -eu
e=docs/sdlc/t-20/evidence
for mode in replace send; do
  {
    sed '/^    probes = /,$d' "$e/verify-question-api.py"
    sed -n '/^    remote = /,/^        return c$/p' "$e/r3-route.sh"
    cat <<'PY'
    folder = ticket_file.parent.parent
    file = folder/'instance.json'
    project = json.loads(file.read_text())
    project['seats'].append(dict(project['seats'][1], member='define',
        role='define', address='delivery-define@shop', session='define'))
    put(file, project)
    put(folder/'queue.json', dict(next_id=2, items=[]))
    start = subprocess.check_output([git,'-C',repo,'rev-parse','HEAD'],
        env=base_env, text=True).strip()
    put(folder/'runs/q-0001-r1.json', dict(id='q-0001-r1', item='q-0001',
        ticket='t-1', phase='define', seat='delivery-define@shop', runtime='codex',
        started_at=now, heartbeat_at=now, ended_at=now, outcome='done', start_sha=start))
    status = dict(ticket='t-1', phase='define', status='pass', next='done',
        summary='Split into children.', split_into=['T-2'])
    push_tracking_status(status)
    run_git('push','origin','main','t-1')
    q = cli('advance','T-1')['queue_item']
    assert 'T-2' in card()['finding']
    def advise(text):
        return cli('queue','leave',q,'--note',text,'--recommend',text)
    assert advise('Use T-2')
    status['split_into'] = ['T-3']
    push_tracking_status(status)
    run_git('push','origin','t-1')
    detail = cli('api','/api/ticket?instance=shop&ticket=T-1')
    assert detail['status']['split_into'] == ['T-3']
    offer = card()['note']
    run_git('remote','set-url','origin',str(root/'missing.git'))
    assert cli('advance','T-1')['action'] == 'waiting'
    if sys.argv[2] == 'replace':
        def events():
            return (home/'events.jsonl').read_text().count('question-left')
        n = events()
        print('accepted', bool(advise('Still use T-2')), 'new events', events()-n)
        card()
    elif offer:
        body = dict(project='shop', ticket='T-1', question=q,
            text='Go with the recommendation: '+offer['recommendation'])
        subprocess.run([binary,'api','--do','answer'], input=json.dumps(body),
            env=base_env, text=True, timeout=90, capture_output=True, check=True)
        assert body['text'] in (ticket_file.parent/'t-1.answers/001.md').read_text()
    run_git('remote','set-url','origin',str(remote))
    print(cli('advance','T-1'))
    if sys.argv[2] == 'replace' or not offer:
        print(card()['finding'])
    else:
        print('sent to Define', '001.md' in (folder/'packets/t-1-define.md').read_text())
PY
  } | python3 -u - target/debug/factory "$mode"
done
