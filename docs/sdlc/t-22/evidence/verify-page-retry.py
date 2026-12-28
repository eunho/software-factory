"""Repeat the browser suite with merge diagnostics for the approved ticket."""
from pathlib import Path
import subprocess
page = Path(__file__).with_name('page.mjs').read_text()
page = page.replace('return [error.code, error.stdout]', "console.log(name, 'merge', error.code, error.stdout, error.stderr); return [error.code, error.stdout]")
subprocess.run(['node','--input-type=module','-','src/web','target/debug/factory'],input=page,text=True,check=True,timeout=360)
