import re
import subprocess

def tests(ref):
    result = subprocess.check_output(
        ["git", "grep", "-h", "-E", r"^ *fn [A-Za-z0-9_]+\(\) *\{", ref, "--", "src", "tests"],
        text=True,
    )
    return set(re.findall(r"fn (\w+)\(", result))

merged = tests("c6a355d")
for parent in ("110243d^1", "110243d^2"):
    before = tests(parent)
    missing = before - merged
    print(parent, len(before), "distinct zero-argument function names, missing", sorted(missing))
    assert not missing
