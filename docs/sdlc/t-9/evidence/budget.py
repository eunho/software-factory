# Delay both local origin checks before a stalled fetch. Only wrap the
# checkout update (identified by its hook override) in the disposable clone.
from pathlib import Path
src = Path('docs/sdlc/t-9/evidence/recheck.py').read_text()
marker = '    start=time.monotonic()'
assert src.count(marker)==1
exec(src.replace(marker, r'''    import shutil
    real = shutil.which('git', path=env['PATH'])
    assert real
    wrapper = root/'git'
    wrapper.write_text("""#!/bin/sh
case "$*" in
  *core.hooksPath=/dev/null*"remote get-url origin")
    echo delayed >> "$HOME/calls"
    sleep 17 ;;
esac
exec "%s" "$@"
""" % real)
    wrapper.chmod(0o755)
    env['PATH']=str(root)+os.pathsep+env['PATH']
    start=time.monotonic()''').replace("    if 'packet: ' in out:", """    print('delays:', (root/'calls').read_text().splitlines())
    if 'packet: ' in out:"""))
