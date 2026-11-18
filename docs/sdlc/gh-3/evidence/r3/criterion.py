"""Run one criterion on two real platforms and push that criterion's evidence only."""
import concurrent.futures,datetime,json,pathlib,subprocess,sys
base=pathlib.Path('docs/sdlc/gh-3')
out=base/'evidence/r3'
ac=sys.argv[1]
commands={
 'win32':['node',str(base/'evidence/verify-driver.mjs'),'.',ac,str(out)],
 'linux':['wsl.exe','-d','Ubuntu','--','bash','/mnt/d/code/software-factory.gh-3/docs/sdlc/gh-3/evidence/r3/linux.sh',ac]}
def run(item):
 platform,command=item
 r=subprocess.run(command,capture_output=True)
 record={'command':command,'exit':r.returncode,'stdout':r.stdout.decode('utf-8',errors='replace'),'stderr':r.stderr.decode('utf-8',errors='replace')}
 (out/f'{ac}-{platform}-console.json').write_text(json.dumps(record,indent=2)+'\n',encoding='utf-8')
 assert r.returncode==0,record
 lines=(out/f'{ac}-{platform}.jsonl').read_text(encoding='utf-8').splitlines()
 result=json.loads(lines[-1]);assert result['verdict']=='PASS' and not result['failures'],result
 return platform
with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
 for platform in pool.map(run,commands.items()): print(f'{ac} {platform}: PASS',flush=True)
surfaces={'ac3':'library + CLI','ac5':'library + Python','ac6':'multiprocess library','ac8':'library + Python','ac9':'notify subprocesses','ac13':'CLI + library','ac16':'docs + package'}
notes={
 'ac2':'all config errors; exact stderr except approved parser/shape details.',
 'ac3':'family split messages, ordering, warn logs; broken-split steps preserves Python behavior.',
 'ac4':'all ledger forms; malformed line, missing fields, half-even cost, float source and UTC sums.',
 'ac5':'public append/read interoperability; host fallbacks, absent project refused without writing.',
 'ac6':'4 Node x 50 whole records per platform; Linux 2 Node + 2 Python x 50 whole records.',
 'ac7':'CLI byte parity; real Node/Python emitters and follower within 2 s; native Windows text encoding.',
 'ac8':'all event kinds match Python; literal messages, rotation boundary and failure containment.',
 'ac9':'argv/string hooks, placeholders, stdin EOF, no shell, selection/reminder; missing/failed/timed-out child.',
 'ac10':'pause read by Python; Python breaker cleared by Node; corrupt/no/both state resume parity.',
 'ac11':'project add/list, config preservation and readback, tilde/noncheckout/symlink, invalid flags.',
 'ac12':'version from foreign cwd, Linux symlink, usage/errors, unported command, verbosity, EPIPE.',
 'ac13':'UTC day parsing under Asia/Seoul; invalid time ignored; every write timestamp format.',
 'ac16':'exact approved rule; docs/default JSON parity; package and lock contain no dependency.'}
note=f'`evidence/r3/{ac}-win32.jsonl`, `evidence/r3/{ac}-linux.jsonl`: {notes[ac]}'
if ac=='ac7': note+=' Also `evidence/r3/extra-win32.json` and `evidence/r3/follow-deadline-win32.json`.'
if ac=='ac11': note+=' Also `evidence/r3/extra-win32.json`.'
subprocess.run(['python',str(out/'progress.py'),ac,'VERIFIED',surfaces.get(ac,'CLI'),note],check=True)
files=[str(base/'verify.md'),str(base/'status.json')]+[str(out/f'{ac}-{p}{suffix}') for p in commands for suffix in ['.jsonl','-console.json']]
if ac=='ac2': files += [str(out/'criterion.py'),str(out/'push-guard.json')]
subprocess.run(['git','add',*files],check=True)
changed=subprocess.check_output(['git','diff','--cached','--name-only']).decode().splitlines()
assert all(f.startswith('docs/sdlc/gh-3/') for f in changed),changed
subprocess.run(['git','diff','--cached','--stat'],check=True)
subprocess.run(['git','diff','--cached','--check'],check=True)
subprocess.run(['git','commit','-m',f'chore(sdlc): verify gh-3 {ac.upper()}'],check=True)
subprocess.run(['git','push','origin','gh-3'],check=True)
print(f'{ac}: evidence and heartbeat pushed',flush=True)
