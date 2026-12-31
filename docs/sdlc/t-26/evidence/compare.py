import subprocess, re
base, candidate = 'f42352a', '6b83808'
def functions(ref):
    text = subprocess.check_output(['git','show',ref+':tests/cycle.rs'],text=True)
    for name in ('a_person_runs_a_project_from_the_page','post','done','eventually'):
        match = re.search(r'^( *)fn '+name+r'\b.*?^\1}', text, re.M|re.S)
        assert match, name
        yield name,match.group()
old = dict(functions(base))
for name, body in functions(candidate):
    assert old[name] == body
    print(name, 'unchanged', len(body), 'characters')
