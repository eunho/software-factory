"""Run live-checks.py with an offline skill installation copied into each sandbox."""
from pathlib import Path
import fcntl
import secrets
source = Path(__file__).with_name("live-checks.py").read_text()
helpers, checks = source.split('if "--dispatcher-only" not in sys.argv:')
exec(helpers)
with sandbox() as seed:
    subprocess.run([candidate, "skills", "install"], cwd=seed.root, env=seed.env,
                   stdout=subprocess.PIPE, check=True, timeout=180)
    print("Offline skill install complete")
    original = Sandbox.__init__
    def warm(self, root):
        original(self, root)
        for folder in ("factory-home/skills", "agent-skills", "claude-skills"):
            shutil.copytree(seed.root / folder, self.root / folder)
    Sandbox.__init__ = warm
    for host in ("::", "0.0.0.0"):
        with sandbox() as box:
            box.config(host=host, port=0, token=secrets.token_hex(32))
            started = box.daemon()
            address = started["address"]
            assert address.startswith(("[::]:" if host == "::" else "0.0.0.0:"))
            box.open(address, keyed=False)
    with sandbox() as box:
        with box.serve("--host", "127.0.0.1", "--port", "0") as (pid,address):
            port = int(address.split(":")[1])
            box.config(port=port)
            assert box.daemon()["address"] == address
            record = box.home / f"state/hubs/{pid}.json"
            handle = record.open()
        with handle, listener("127.0.0.1", port):
            fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
            status = box.daemon("status", code=1)
            assert status["reachable"] and status["address"] is None
            print("AC4 ended foreground hub, record locked, replacement reachable, address=null")
            box.refuses("in use")
        box.open(address)
        assert box.daemon("status")["pid"] != pid
        print("AC4 new daemon started after port released")
    exec("if True:" + checks)
