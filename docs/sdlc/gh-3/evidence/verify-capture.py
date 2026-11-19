"""Capture a command faithfully, with both streams and exit code, without shell rewriting."""
import json
import pathlib
import subprocess
import sys

destination = pathlib.Path(sys.argv[1])
command = sys.argv[2:]
result = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
destination.write_text(json.dumps({"command": command, "exit": result.returncode,
    "stdout": result.stdout.decode("utf-8", errors="replace"),
    "stderr": result.stderr.decode("utf-8", errors="replace")}, indent=2) + "\n", encoding="utf-8")
sys.stdout.buffer.write(result.stdout)
sys.stderr.buffer.write(result.stderr)
raise SystemExit(result.returncode)
