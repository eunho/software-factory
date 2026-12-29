"""Permit a replacement listener to bind after the previous connection closes."""
from pathlib import Path
source = Path(__file__).with_name("recheck.py").read_text()
exec(source.replace("exec(helpers)", """exec(helpers.replace(
    "sock.bind((host, port))",
    "sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)\\n        sock.bind((host, port))"
))"""))
