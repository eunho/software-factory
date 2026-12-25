from collections import Counter
from pathlib import Path
import re
def log(name):
    return Path(__file__).with_name(name+'.log').read_text()
base = Counter(re.findall(r'^(.+): test$', log('base'), re.M))
assert sum(base.values()) == 173
for name in ('ac1','ac2','ac6','default'):
    passed = Counter(re.findall(r'^test (\S+) \.\.\. ok$', log(name), re.M))
    print(name, 'passed', sum(passed.values()), 'missing', dict(base-passed), 'extra', dict(passed-base))
    assert passed == base + Counter({'clean_env::inherited_variables_reach_no_test_or_child':3})
