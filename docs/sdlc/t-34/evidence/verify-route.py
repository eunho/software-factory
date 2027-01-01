"""Use statuses.py's isolated CLI setup. Print counts only."""
from pathlib import Path
import json, sys, tempfile
helpers = Path(__file__).with_name('statuses.py').read_text()
exec(helpers.split('sys.exit(main())')[0])
with tempfile.TemporaryDirectory() as root:
    p = Place(Path(root),git(SOURCE,'rev-parse','origin/main'))
    oid = git(SOURCE,'rev-parse','ad514bb')
    p.at_commit('t-34',oid)
    file = 'docs/sdlc/t-34/status.json'
    real = json.loads(git(SOURCE,'show',oid+':'+file))
    record = real['proofs']
    assert len(record)==23 and record.keys()==real['outside'].keys()
    assert all(isinstance(v,list) and all(isinstance(n,str) for n in v) for v in real['outside'].values())
    assert all(isinstance(v['how'],str) for v in record.values())
    p.put('merges/t-34/outside.json',dict(list=real['outside'],commit=oid,at=NOW))
    p.put('verdicts/t-34/verify.json',dict(ticket='t-34',phase='verify',oid=oid,at=NOW,proofs=record))
    def lines():
        code,out,_=p.run(NEW,'api','/api/ticket?instance=demo&ticket=T-34')
        assert code==0
        return json.loads(out)['stand_ins']
    print('real record entries',len(record),'stand_ins',len(lines()))
    assert lines()==[]
    for obj in (record,dict(reversed(list(record.items())))):
        p.put('verdicts/t-34/verify.json',dict(ticket='t-34',phase='verify',oid=oid,at=NOW,proofs=obj))
        assert lines()==[]
    print('record orders checked',2)
    key,reason='ProbeCriterion92','ProbeReason67'
    fixture=dict(ticket='t-1',phase='ship',status='blocked',next='human',
        outside={key:['local test input']},proofs={key:dict(how='stand-in',why=reason)})
    p.as_file('t-1','docs/sdlc/t-1/status.json',json.dumps(fixture))
    code,out,_=p.run(NEW,'route','T-1')
    assert code==0
    result=json.loads(out)
    for field in ('route','reason','status','full JSON'):
        body=out if field=='full JSON' else json.dumps(result[field])
        print(field,'criterion occurrences',body.count(key),'reason occurrences',body.count(reason))
    print('status.proofs matches input',int(result.get('status',{}).get('proofs')==fixture['proofs']))
