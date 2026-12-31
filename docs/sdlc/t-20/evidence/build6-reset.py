"""Requests that the hub refuses, whole and with a late body. Counts lost answers.
usage: build6-reset.py <factory binary>"""
import collections, os, pathlib, socket, subprocess, sys, tempfile, time

root = pathlib.Path(tempfile.mkdtemp())
shell = root / "shell"
shell.write_text("#!/bin/sh\ncat >/dev/null\nexit 1\n")
shell.chmod(0o755)
with socket.socket() as free:
    free.bind(("127.0.0.1", 0))
    port = free.getsockname()[1]
env = {"HOME": str(root), "FACTORY_HOME": str(root / "home"), "SHELL": str(shell),
       "PATH": "/usr/bin:/bin:/usr/sbin:/sbin"}
hub = subprocess.Popen([os.path.abspath(sys.argv[1]), "serve", "--port", str(port)],
                       env=env, cwd=root, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
lost = 0
try:
    for _ in range(200):
        try:
            socket.create_connection(("127.0.0.1", port)).close()
            break
        except OSError:
            time.sleep(0.05)
    body = b'{"place": "#/needs"}'
    head = (b"POST /api/do/unlock HTTP/1.1\r\nHost: evil.example\r\n"
            b"Content-Length: %d\r\n\r\n" % len(body))
    for name, parts, pause in [("one piece", [head + body], 0), ("two writes", [head, body], 0),
                               ("late body", [head, body], 0.002)]:
        got = collections.Counter()
        for _ in range(500):
            with socket.create_connection(("127.0.0.1", port)) as client:
                client.settimeout(5)
                try:
                    for n, part in enumerate(parts):
                        if n:
                            time.sleep(pause)
                        client.sendall(part)
                    said = b""
                    while more := client.recv(4096):
                        said += more
                    got[said.split(b"\r\n")[0].decode() or "empty"] += 1
                except OSError as error:
                    got[type(error).__name__] += 1
        print(name, dict(got))
        lost += 500 - got["HTTP/1.1 403 Forbidden"]
finally:
    hub.kill()
    hub.wait()
print("lost answers:", lost)
sys.exit(lost > 0)
