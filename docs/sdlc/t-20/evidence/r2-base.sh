set -eu
fixture=$(mktemp)
trap 'rm -f "$fixture"' EXIT
sed '/^    remote_attempts = {}/,$d' docs/sdlc/t-20/evidence/verify-question-api.py > "$fixture"
cat >> "$fixture" <<'PY'
    # Make the recorded default refer to a different base with its own directory.
    for name, directory in [('trunk', 'wrong'), ('stable', 'records')]:
        put(repo / 'docs/sdlc/config.json', {'base_branch': 'stable', 'artifact_dir': directory})
        run_git('add', '.')
        run_git('commit', '-m', name)
        run_git('update-ref', 'refs/remotes/origin/' + name, 'HEAD')
    run_git('symbolic-ref', 'refs/remotes/origin/HEAD', 'refs/remotes/origin/trunk')
    put(repo / 'docs/sdlc/config.json', {'artifact_dir': 'checkout'})
    status_file = repo / 'records/t-1/status.json'
    push_tracking_status({'ticket':'t-1', 'phase':'plan', 'status':'pass',
                          'next':'build', 'summary':'from stable directory'})
    assert read_both() == cards
    detail = factory('shop','api','/api/ticket?instance=shop&ticket=T-1')
    assert detail['status']['summary'] == 'from stable directory', detail['status']
    assert detail['files'] == ['status.json']
    assert not guard_log.exists()
    print('AC18 PASS: origin/HEAD -> trunk -> stable -> records. Read the expected status and file list, unchanged cards, zero fetch or ls-remote calls.')
PY
python3 "$fixture" target/debug/factory
