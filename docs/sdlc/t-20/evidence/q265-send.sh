set -eu
for mode in online offline; do
{
  sed '/^    probes = /,$d' docs/sdlc/t-20/evidence/verify-question-api.py
  sed -n '/^    remote = /,/^        return c$/p' docs/sdlc/t-20/evidence/r3-route.sh
  sed -n '/^    status=json/,/^    print(.*only ticket changed/p' docs/sdlc/t-20/evidence/q265-ticket.sh
  cat <<'PY'
    offer=card()['questions'][0]['recommendation']
    if sys.argv[2]=='offline':
        run_git('remote','set-url','origin',str(root/'missing.git'))
    payload=dict(project='shop',ticket='T-1',question=q,text='Go with the recommendation: '+offer)
    reply=subprocess.run([binary,'api','--do','answer'],input=json.dumps(payload),text=True,capture_output=True,env=dict(base_env,FACTORY_INSTANCE='shop'),timeout=90)
    print(sys.argv[2], 'answer exit',reply.returncode,'recorded',any(payload['text'] in x.read_text() for x in (ticket_file.parent/'t-1.answers').glob('*.md')))
PY
} | python3 -u - target/debug/factory "$mode"
done
