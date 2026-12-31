set -eu
e=docs/sdlc/t-20/evidence
{
  sed '/^    probes = /,$d' "$e/verify-question-api.py"
  sed -n '/^    remote = /,/^        return c$/p' "$e/r3-route.sh"
  cat <<'PY'
    status=json.loads(status_file.read_text())
    run_git('push','origin','main','t-1')
    q=cli('advance','T-1')['queue_item']
    assert cli('queue','leave',q,'--note','original','--recommend','lead choice')
    print('valid T-1',card()['questions'])
    status['ticket']='t-2'
    push_tracking_status(status)
    run_git('push','origin','t-1')
    print('only ticket changed, before routing', card()['questions'])
    print(cli('advance','T-1'))
    c=card()
    print(c['finding'], c['questions'])
PY
} | python3 -u - target/debug/factory
