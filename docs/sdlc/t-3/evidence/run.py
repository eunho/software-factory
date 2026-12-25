import os, pathlib, subprocess, tempfile
out = pathlib.Path(__file__).parent
env = {k:v for k,v in os.environ.items() if not k.startswith('FACTORY_') and k!='GIT_CONFIG_GLOBAL'}
clean = env.copy()
def run(label, command):
    p = subprocess.run(command, shell=True, env=env, capture_output=True, text=True)
    data = f'$ {command}\nexit {p.returncode}\nstdout\n{p.stdout}\nstderr\n{p.stderr}'
    for raw, substitute in [(d,'$d'),(os.getcwd(),'$PWD'),(os.path.expanduser('~'),'$HOME')]:
        data = data.replace(raw, substitute)
    (out/(label+'.log')).write_text(data)
    print(label,p.returncode,*[l for l in data.splitlines() if 'test result:' in l],flush=True)
with tempfile.TemporaryDirectory() as d:
    root = pathlib.Path(d)
    (root/'attributes').write_text('**/t-[0-9]*/** filter=factory-private\n')
    (root/'global').write_text(f'[core]\n attributesFile = "{root}/attributes"\n[filter "factory-private"]\n required = true\n clean = cat\n')
    env.update(FACTORY_SEAT='absent@missing',FACTORY_RUN='q-9876-r9',FACTORY_INSTANCE='missing-instance',FACTORY_RUN_SESSION='missing-session',GIT_CONFIG_GLOBAL=d+'/global')
    run('ac1','cargo test --locked --no-fail-fast')
    for k in ['HOME','CLAUDE_SKILLS_DIR','AGENTS_SKILLS_DIR']:
        (root/k).mkdir()
        env['FACTORY_'+k]=d+'/'+k
    env.update(FACTORY_HOST='missing-host',FACTORY_YOLO='0',FACTORY_TMUX='0',FACTORY_SKILLS_AUTO='0',FACTORY_VERIFY_Q0019='unexpected')
    for k in ['CLAUDE','CODEX','GH']:
        env['FACTORY_'+k+'_BIN']=d+'/absent'
    run('ac2','cargo test --locked --no-fail-fast')
    run('ac3','find "$FACTORY_HOME" "$FACTORY_CLAUDE_SKILLS_DIR" "$FACTORY_AGENTS_SKILLS_DIR" -mindepth 1 -print')
    run('ac4','cargo test --locked -- --exact clean_env::inherited_variables_reach_no_test_or_child')
    run('ac5-lib','cargo test --locked --lib -- --exact agent::tests::yolo_is_default_for_claude_and_codex')
    run('ac5-cycle','cargo test --locked --test cycle -- --exact a_person_runs_a_project_from_the_page')
    env=clean
    run('ac6','cargo test --locked')
    run('ac7','cargo fmt --check')
    run('default','cargo test')
