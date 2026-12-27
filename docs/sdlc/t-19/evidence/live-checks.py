"""Independent macOS CLI checks. The opener records a file path and exits."""
import contextlib
import ipaddress
import json
import os
from pathlib import Path
import re
import shutil
import socket
import stat
import subprocess
import sys
import tempfile
import time
from urllib.parse import urlsplit

candidate, previous = (str(Path(p).resolve()) for p in sys.argv[1:3])


class Sandbox:
    def __init__(self, root):
        self.root = Path(root)
        self.home = self.root / "factory-home"
        self.home.mkdir()
        self.calls = self.root / "opened"
        self.door = self.home / "state/open.html"
        self.pid_file = self.home / "state/hub.pid"
        tools = self.root / "bin"
        tools.mkdir()
        opener = tools / "open"
        opener.write_text('#!/bin/sh\nprintf "%s\\n" "$1" > "$OPEN_RECORD"\n')
        opener.chmod(0o755)
        (tools / "xdg-open").symlink_to(opener)
        fake = tools / "fake-harness"
        fake.write_text("#!/bin/sh\necho 'bypass permissions on'\nexec sleep 120\n")
        fake.chmod(0o755)
        tmux = self.root / "tmux"
        tmux.mkdir()
        self.env = {
            "HOME": str(self.root),
            "FACTORY_HOME": str(self.home),
            "FACTORY_CLAUDE_SKILLS_DIR": str(self.root / "claude-skills"),
            "FACTORY_AGENTS_SKILLS_DIR": str(self.root / "agent-skills"),
            "FACTORY_CODEX_BIN": str(fake),
            "FACTORY_CLAUDE_BIN": str(fake),
            "FACTORY_TMUX": "1",
            "FACTORY_GH_BIN": "/usr/bin/false",
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_TERMINAL_PROMPT": "0",
            "OPEN_RECORD": str(self.calls),
            "TMUX_TMPDIR": str(tmux),
            "PATH": str(tools) + os.pathsep + os.defpath + os.pathsep + "/usr/sbin:/opt/homebrew/bin",
        }

    def config(self, **values):
        (self.home / "config.json").write_text(json.dumps({"daemon": values}))

    def command(self, *args, binary=candidate, code=0):
        result = subprocess.run(
            [binary, *args], cwd=self.root, env=self.env, capture_output=True,
            text=True, timeout=20, stdin=subprocess.DEVNULL,
        )
        assert result.returncode == code, (args, code, result.returncode, self.clean(result.stderr))
        return result

    def clean(self, text):
        return re.sub(r"[a-f0-9]{64}", "<redacted>", text.replace(str(self.root), "<sandbox>"))

    def daemon(self, verb="start", code=0):
        return json.loads(self.command("--json", "daemon", verb, code=code).stdout)

    def open(self, address, keyed=True):
        expected_url = "http://" + address + "/"
        for args in [("open",), ("open", "--print")]:
            self.door.unlink(missing_ok=True)
            self.calls.unlink(missing_ok=True)
            result = self.command(*args)
            match = re.search(r'location\.replace\("([^"]+)"\)', self.door.read_text())
            assert match is not None, "doorway did not contain a redirect"
            target = urlsplit(match[1])
            assert target.scheme == "http" and target.netloc == address and target.path == "/"
            ipaddress.ip_address(target.hostname)
            assert target.port > 0
            assert stat.S_IMODE(self.door.stat().st_mode) == 0o600
            if keyed:
                key = (self.home / "state/page.key").read_text()
                assert len(key) == 64 and target.fragment == "key=" + key, "fragment mismatch"
                assert key not in result.stdout + result.stderr, "key in command output"
            else:
                assert not target.fragment and "stay locked" in result.stderr
                assert "beyond this machine" in result.stderr
            if len(args) == 2:
                assert result.stdout == str(self.door) + "\n"
                assert not self.calls.exists()
            else:
                assert "dashboard: " + expected_url in result.stdout
                assert self.calls.read_text() == str(self.door) + "\n"
        print(f"  open and open --print exit 0, destination={expected_url}, key={keyed}, mode=0600")

    def refuses(self, reason):
        for args in [("open",), ("open", "--print")]:
            self.calls.unlink(missing_ok=True)
            self.door.unlink(missing_ok=True)
            start = time.monotonic()
            result = self.command(*args, code=1)
            elapsed = time.monotonic() - start
            assert not self.door.exists() and not self.calls.exists()
            assert reason in result.stderr and not result.stdout
            if reason == "restart":
                assert len(result.stderr.strip().splitlines()) == 1
                assert "factory daemon stop`, then `factory open" in result.stderr
                assert 5.5 <= elapsed <= 7.5, elapsed
            print(f"  {' '.join(args)} exit 1 ({elapsed:.2f}s), no opener or private file")
            print("  " + self.clean(result.stderr.strip()).replace("\n", "\n  "))

    @contextlib.contextmanager
    def serve(self, *args, binary=candidate):
        log = self.root / "foreground.log"
        with log.open("w") as out:
            proc = subprocess.Popen(
                [binary, "serve", *args], cwd=self.root, env=self.env,
                stdin=subprocess.DEVNULL, stdout=out, stderr=out,
            )
            try:
                for _ in range(400):
                    output = log.read_text()
                    match = re.search(r"^hub: http://([^\n]+)/$", output, re.M)
                    if match:
                        yield proc.pid, match[1]
                        return
                    assert proc.poll() is None, self.clean(output)
                    time.sleep(0.05)
                raise AssertionError("serve did not report a listening address: " + self.clean(output))
            finally:
                if proc.poll() is None:
                    proc.terminate()
                proc.wait(timeout=5)


@contextlib.contextmanager
def sandbox():
    root = tempfile.mkdtemp(prefix="t19-", dir="/tmp")
    box = Sandbox(root)
    try:
        yield box
    finally:
        if box.pid_file.exists():
            box.command("daemon", "stop")
        subprocess.run(["tmux", "kill-server"], env=box.env, capture_output=True, timeout=5)
        for attempt in range(5):
            try:
                shutil.rmtree(root)
                break
            except FileNotFoundError:
                if not Path(root).exists():
                    break
            except OSError:
                if attempt == 4:
                    raise
            time.sleep(0.2)


def listener(host, port=0):
    addr = ipaddress.ip_address(host)
    sock = socket.socket(socket.AF_INET if addr.version == 4 else socket.AF_INET6)
    try:
        if addr.version == 6:
            sock.setsockopt(socket.IPPROTO_IPV6, socket.IPV6_V6ONLY, 1)
        sock.bind((host, port))
        sock.listen()
        return sock
    except BaseException:
        sock.close()
        raise


def sockets(pid):
    output = subprocess.check_output(
        ["lsof", "-nP", "-a", "-iTCP", "-sTCP:LISTEN", "-Fn", "-p", str(pid)], text=True
    )
    return [line[1:] for line in output.splitlines() if line.startswith("n")]


def check_addresses():
    hosts = {item[4][0] for item in socket.getaddrinfo("localhost", 0, type=socket.SOCK_STREAM)}
    assert {"127.0.0.1", "::1"} <= hosts, hosts
    print("AC1 localhost resolves to 127.0.0.1 and ::1")
    for other_ip, hub_ip in [("::1", "127.0.0.1"), ("127.0.0.1", "::1")]:
        with sandbox() as box, listener(other_ip) as other:
            port = other.getsockname()[1]
            box.config(host="localhost", port=port)
            started = box.daemon()
            host = f"[{hub_ip}]" if ":" in hub_ip else hub_ip
            address = f"{host}:{port}"
            observed = sockets(started["pid"])
            assert observed == [address] and started["address"] == address
            print(f"  occupied {other_ip}, lsof={observed}")
            box.open(address)

    print("AC2/AC9/AC12 port 0, default and IPv6 hosts, settings changed")
    for host in ["127.0.0.1", "::1"]:
        with sandbox() as box:
            box.config(port=0, **({} if host == "127.0.0.1" else {"host": host}))
            started = box.daemon()
            address = started["address"]
            assert sockets(started["pid"]) == [address] and address is not None
            assert started["port"] == 0 and started["host"] == host and started["reachable"]
            log = Path(started["log"]).read_text()
            assert f"hub: http://{address}/\n" in log
            box.open(address)
            with listener("127.0.0.1") as free:
                new_port = free.getsockname()[1]
            box.config(host="127.0.0.2", port=new_port)
            for shown in [box.daemon(), box.daemon("status")]:
                assert shown["host"] == "127.0.0.2" and shown["port"] == new_port
                assert shown["address"] == address and shown["reachable"]
                assert shown["url"] == f"http://{address}/"
            print(f"  start/status and serve log agree with lsof={address}; changed settings stay separate")
            box.open(address)

    print("AC3/AC8 busy port")
    with sandbox() as box, listener("127.0.0.1") as other:
        box.config(port=other.getsockname()[1])
        result = box.command("--json", "daemon", "start", code=1)
        error = json.loads(result.stdout)
        assert set(error) == {"error"} and "in use" in error["error"]
        assert "http://" not in error["error"] and not box.pid_file.exists()
        print("  daemon start exit 1, no URL or pid file")
        box.refuses("in use")

    print("AC5/AC9 earlier daemon binary")
    with sandbox() as box:
        with listener("::1") as free:
            port = free.getsockname()[1]
        box.config(host="::1", port=port)
        box.command("--json", "daemon", "start", binary=previous)
        pid = int(box.pid_file.read_text())
        assert sockets(pid) == [f"[::1]:{port}"]
        saved = box.daemon("status")
        assert saved["address"] is None and saved["running"] and saved["reachable"]
        assert saved["url"] == f"http://[::1]:{port}/"
        for name in ["start", "status"]:
            assert "from the settings" in box.command("daemon", name).stdout
        print("  running=true, address=null, reachable=true, fallback IPv6 URL bracketed, source explained")
        box.refuses("restart")
        box.command("daemon", "stop")
        box.open(f"[::1]:{port}")

    print("AC8 older foreground hub on configured port")
    with sandbox() as box:
        with listener("127.0.0.1") as free:
            port = free.getsockname()[1]
        box.config(port=port)
        with box.serve(binary=previous) as (pid, address):
            assert sockets(pid) == [address]
            result = box.command("daemon", "start", code=1)
            assert "in use" in result.stderr and not box.pid_file.exists()
            print("  daemon start exit 1 with bind error; no daemon pid file")


if "--dispatcher-only" not in sys.argv:
    check_addresses()

if "--addresses-only" in sys.argv:
    print("Live address checks passed")
    sys.exit(0)

print("AC10 foreground hub is the dispatcher")
with sandbox() as box:
    with box.serve("--host", "127.0.0.1", "--port", "0") as (pid, address):
        assert sockets(pid) == [address]
        box.config(host="localhost", port=int(address.rsplit(":", 1)[1]))
        status = box.daemon("status", code=1)
        assert status["address"] == address and status["pid"] is None and not status["running"]
        assert box.daemon()["address"] == address
        box.open(address)
        repo = box.root / "project"
        repo.mkdir()
        subprocess.run(["git", "init", "-q", str(repo)], check=True, env=box.env)
        result = box.command("--json", "up", "sdlc-factory", "--cwd", str(repo), "--name", "verification")
        up = json.loads(result.stdout)
        assert up["dispatcher"] == "running" and up["status"] == "running", sorted(up)
        assert not box.pid_file.exists()
        assert list((box.home / "state/hubs").glob("*.json")) == [box.home / f"state/hubs/{pid}.json"]
        print("  factory up exit 0, status=running, dispatcher=running; one hub record and no daemon PID")
        box.command("daemon", "stop")
        assert sockets(pid) == [address]

print("AC11 foreground hub on another port")
with sandbox() as box:
    box.config(port=0)
    status = box.daemon()
    with box.serve("--port", "0") as (pid, address):
        assert sockets(pid) == [address] and address != status["address"]
        box.config(port=int(address.rsplit(":", 1)[1]))
        assert box.daemon("status")["address"] == status["address"]
        box.open(status["address"])
        assert box.daemon("status")["pid"] == status["pid"]

print("Live CLI checks passed")
