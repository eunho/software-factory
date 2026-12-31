"""Check that the merge preserves main and the test additions on T-20."""
import re
import subprocess

def git(*args):
    return subprocess.check_output(['git', *args], text=True)

def inventory(ref):
    found = set()
    for path in git('ls-tree','-r','--name-only',ref,'--','src','tests').splitlines():
        if path.endswith('.rs'):
            data = git('show',ref+':'+path)
            names = re.findall(r'#\[test\]\s*(?:#\[[^\n]+\]\s*)*fn\s+(\w+)', data)
            assert len(names)==len(re.findall(r'(?m)^\s*#\[test\]', data)), path
            found.update((path,name) for name in names)
    print(ref,len(found))
    return found

base = inventory('979e773')
ticket = inventory('c915176')
main = inventory('f47765e')
current = inventory('c78c717')
print('retired on main before merge',sorted(base-main))
assert not base-ticket
assert git('diff','--exit-code','f47765e','c78c717','--','src/agent.rs') == ''
expected = main | (ticket-base)
print('missing', sorted(expected-current), 'extra', sorted(current-expected))
assert current == expected
