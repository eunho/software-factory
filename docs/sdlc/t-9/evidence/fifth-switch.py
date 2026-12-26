from pathlib import Path
import shutil
src = Path('docs/sdlc/t-9/evidence/recheck.py').read_text()
exec(src.replace('    start=time.monotonic()', '''    real=shutil.which('git')
    wrapper=root/'git'
    wrapper.write_text("""#!/bin/sh
case "$*" in
  *"merge-base --is-ancestor"*) "%s" -C "$HOME/repo" switch -qc other || exit 1 ;;
esac
exec "%s" "$@"
""" % (real, real))
    wrapper.chmod(0o755)
    env['PATH']=str(root)+os.pathsep+env['PATH']
    start=time.monotonic()''').replace("    if 'packet: ' in out:", """    print(git('branch','-v','--no-abbrev'))
    if 'packet: ' in out:"""))
