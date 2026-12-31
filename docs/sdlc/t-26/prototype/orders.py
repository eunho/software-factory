#!/usr/bin/env python3
"""Shows what a `factory` binary does when a session is gone, or cannot be
stopped, at the moment it is to be stopped (T-26).

    python3 -I docs/sdlc/t-26/prototype/orders.py target/debug/factory [order ...]

Each order has a throwaway home, its own hub, and its own tmux server. All run at
once, in about 20 seconds. The caller's own factory and tmux server are not used."""
import http.client
import json
import os
import re
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
TMUX = shutil.which("tmux")
DEMO = "home/instances/demo/"
RUN = DEMO + "runs/q-0001-r1.json"
SESSION = "factory-demo-run-q-0001-r1"
AGENT = """#!/bin/sh
%s
echo $$ > "$TMUX_TMPDIR/pid-$FACTORY_RUN"
echo "bypass permissions on"
%s
"""
NORMAL = ("", "exec sleep 300")
IGNORES_HANGUP = ("trap '' HUP", "while :; do sleep 0.2; done")


def clean(root):
    """The environment without what leads to the caller's own factory or tmux:
    TMUX would win over TMUX_TMPDIR. All orders share one copy of the skills."""
    drop = ("FACTORY_", "TMUX", "GIT_", "CLAUDE", "CODEX")
    env = {name: value for name, value in os.environ.items() if not name.startswith(drop)}
    env.update(HOME=root + "/user", FACTORY_HOME=root + "/home", SHELL="/bin/sh")
    for target in ("CLAUDE", "AGENTS"):
        env[f"FACTORY_{target}_SKILLS_DIR"] = f"{os.path.dirname(root)}/skills/{target}"
    for who in ("AUTHOR", "COMMITTER"):
        env[f"GIT_{who}_NAME"], env[f"GIT_{who}_EMAIL"] = "test", "test@example.invalid"
    return env


class World:
    def __init__(self, root, port, order, agent=NORMAL, others=False):
        self.root, self.port, self.key, self.hub, self.out = root, port, "", None, []
        for folder in ("t", "state", "user", "remote.git", "seed/docs/sdlc", DEMO):
            os.makedirs(f"{root}/{folder}")
        os.symlink(os.path.dirname(root) + "/skills/home/skills", root + "/home/skills")
        with open(root + "/t/agent", "w") as file:
            file.write(AGENT % agent)
        os.chmod(root + "/t/agent", 0o755)
        self.plain = dict(clean(root), TMUX_TMPDIR=root + "/t", FACTORY_GH_BIN=root + "/none")
        for harness in ("CLAUDE", "CODEX"):
            self.plain[f"FACTORY_{harness}_BIN"] = root + "/t/agent"
        self.forced = dict(self.plain, PATH=HERE + ":" + self.plain["PATH"], T26_TMUX=TMUX, T26_ORDER=order,
                           T26_SESSION=SESSION, T26_STATE=root + "/state", T26_RUN=f"{root}/{RUN}")
        self.write("seed/docs/sdlc/config.json", {"commands": {"test": "true"}})
        for folder, *args in (
            ("remote.git", "init", "-q", "--bare"),
            ("seed", "init", "-q"),
            ("seed", "add", "-A"),
            ("seed", "commit", "-qm", "seed"),
            ("seed", "push", "-q", "../remote.git", "HEAD:main"),
            (".", "clone", "-q", "remote.git", "repo"),
        ):
            subprocess.run(["git", "-c", "init.defaultBranch=main", *args], cwd=f"{root}/{folder}",
                           env=self.plain, check=True, capture_output=True)
        seats = [
            dict(address=f"{pod}-{name}@demo", pod=pod, member=name, role=name, runtime="claude-code", cwd=".",
                 session=f"factory-demo-{pod}-{name}", startup_path="startup.md", status="running")
            for pod, name in (("control", "lead"), ("intake", "triage"), ("delivery", "build"))
        ]
        seats[1]["run_template"] = {"runtime": "claude-code", "yolo": True, "capacity": 1}
        self.write(DEMO + "instance.json", dict(
            name="demo", spec_name="sdlc-factory", spec_ref="builtin:sdlc-factory", cwd=root + "/repo", host="test",
            created_at="2026-01-01T00:00:00Z", updated_at="2026-01-01T00:00:00Z", status="running", seats=seats))
        self.write("home/config.json", {"daemon": {"port": port, "poll_seconds": 1}})
        if others:
            self.tmux("new-session", "-d", "-s", "other", "sleep 300")

    def write(self, name, value):
        with open(f"{self.root}/{name}", "w") as file:
            json.dump(value, file)

    def read(self, name):
        try:
            with open(f"{self.root}/{name}") as file:
                return json.load(file)
        except (OSError, ValueError):
            return {}

    def say(self, text):
        self.out.append(re.sub(r"[\w/]*" + re.escape(self.root) + r"[\w/.-]*", "<socket>", text))

    def until(self, what, holds, limit=30):
        end = time.time() + limit
        while not holds():
            if time.time() > end:
                raise TimeoutError(what)
            time.sleep(0.02)

    def tmux(self, *args):
        return subprocess.run([TMUX, *args], env=self.plain, capture_output=True, text=True).stdout.split()

    def sessions(self):
        return self.tmux("list-sessions", "-F", "#S")

    def factory(self, *args, env=None):
        return subprocess.run([sys.argv[1], *args], env=env or self.forced, cwd=self.root,
                              capture_output=True, text=True)

    def post(self, action, **body):
        """The status and the error of an action, as the page asks for it."""
        ask = http.client.HTTPConnection("127.0.0.1", self.port, timeout=60)
        ask.request("POST", "/api/do/" + action, json.dumps(body),
                    {"Content-Type": "application/json", "X-Factory-Key": self.key})
        answer = ask.getresponse()
        return f"{answer.status} {json.loads(answer.read()).get('error', '')}".strip()

    def pid(self):
        return self.read("t/pid-q-0001-r1") or None

    def alive(self):
        pid = self.pid()
        try:
            return bool(pid) and os.kill(pid, 0) is None
        except OSError:
            return False

    def closed(self):
        return self.read(RUN).get("session_closed", False)

    def start(self):
        """A hub, and a ticket whose triage run its dispatcher starts."""
        self.hub = subprocess.Popen([sys.argv[1], "serve"], env=self.forced, cwd=self.root,
                                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.until("hub", lambda: socket.socket().connect_ex(("127.0.0.1", self.port)) == 0)
        self.post("project")  # Refused, and makes the page's key.
        with open(self.root + "/home/state/page.key") as file:
            self.key = file.read()
        self.post("add-ticket", project="demo", title="x", text="y")

    def work(self):
        self.start()
        self.until("agent at work", self.pid)

    def stop_hub(self):
        if self.hub:
            self.hub.kill()
            self.hub.wait()

    def close(self):
        self.stop_hub()
        left = self.pid() if self.alive() else None
        for name in self.sessions():
            self.tmux("kill-session", "-t", "=" + name)
        if left and self.alive():
            os.kill(left, signal.SIGKILL)


def cancel(world):
    """Cancel right after a round of the dispatcher, so that cancel is the first
    to look, and the next round, a second later, the first to stop."""
    world.work()
    tick = world.root + "/home/state/tick.json"
    rounds = lambda: os.stat(tick).st_mtime_ns if os.path.exists(tick) else 0
    seen = rounds()
    world.until("a round", lambda: rounds() != seen)
    answer = world.post("ticket", project="demo", ticket="T-1", to="cancel")
    at = time.time()
    world.say(f"cancel {answer}; agent alive: {world.alive()}; session there: {SESSION in world.sessions()}; "
              f"ticket: {world.read(DEMO + 'tickets/t-1.json').get('state')}")
    if world.alive():
        try:
            world.until("agent gone", lambda: not world.alive(), limit=8)
            world.say(f"agent gone {time.time() - at:.0f} s after the answer")
        except TimeoutError:
            world.say("agent still alive 8 s after the answer")


def cancel_while_starting(world):
    world.start()
    world.until("start held back", lambda: os.path.isdir(world.root + "/state/once"))
    answer = world.post("ticket", project="demo", ticket="T-1", to="cancel")
    world.until("agent at work", world.pid)
    time.sleep(3)  # Three rounds of the dispatcher.
    world.say(f"cancel {answer}; 3 s later agent alive: {world.alive()}; run closed: {world.closed()}")
    world.stop_hub()
    ended = world.factory("down", "demo", "--force", env=world.plain).returncode
    world.say(f"down: exit {ended}; agent alive: {world.alive()}")


def one_round(prepare):
    def flow(world):
        world.work()
        world.stop_hub()
        prepare(world)
        report = json.loads(world.factory("--json", "serve", "--once").stdout)
        world.say(f"errors: {report['errors']}; taken back: {report['taken_back']}; agent alive: {world.alive()}; "
                  f"run closed: {world.closed()}")
    return flow


def finished(world):
    world.factory("--instance", "demo", "queue", "complete", "q-0001", "--outcome", "done", env=world.plain)


def silent(world):
    long_ago = "2026-01-01T00:00:00Z"
    world.write(RUN, dict(world.read(RUN), started_at=long_ago, heartbeat_at=long_ago))


def down(world):
    world.work()
    world.stop_hub()
    for name in ("control-lead", "delivery-build"):
        world.tmux("new-session", "-d", "-s", "factory-demo-" + name, "sleep 300")
    for turn in ("down", "again"):
        ended = world.factory("down", "demo", "--force")
        world.say(f"{turn}: exit {ended.returncode} {ended.stderr.strip()}; "
                  f"instance: {world.read(DEMO + 'instance.json')['status']}; agents left: {len(world.sessions())}")
        if ended.returncode == 0:
            break


ORDERS = {
    "cancel, dispatcher first": (cancel, dict(order="late-kill")),
    "cancel, dispatcher first, other sessions left": (cancel, dict(order="late-kill", others=True)),
    "cancel, dispatcher first, agent ignores hangup": (cancel, dict(order="late-kill", agent=IGNORES_HANGUP)),
    "cancel, session ended by itself": (cancel, dict(order="gone-first")),
    "cancel, session ended, other words": (cancel, dict(order="odd-words")),
    "cancel, kill fails": (cancel, dict(order="kill-fails")),
    "cancel, kill fails, tmux cannot be asked": (cancel, dict(order="no-answer")),
    "cancel before the session starts": (cancel_while_starting, dict(order="late-start")),
    "dispatcher, session ended by itself": (one_round(finished), dict(order="gone-first")),
    "dispatcher, kill fails": (one_round(finished), dict(order="kill-fails")),
    "watchdog, session ended by itself": (one_round(silent), dict(order="gone-first")),
    "down, session ended by itself": (down, dict(order="gone-first")),
    "down, kill fails": (down, dict(order="kill-fails")),
}


def main():
    sys.argv[1] = os.path.abspath(sys.argv[1])
    names = sys.argv[2:] or list(ORDERS)
    root = tempfile.mkdtemp(prefix="t26-")
    os.makedirs(root + "/skills/user")
    subprocess.run([sys.argv[1], "skills", "install"], cwd=root, check=True, capture_output=True,
                   env=dict(clean(root + "/skills"), FACTORY_HOME=root + "/skills/home"))
    free = [socket.create_server(("127.0.0.1", 0)) for _ in names]
    ports = [one.getsockname()[1] for one in free]
    for one in free:
        one.close()
    said = {}

    def go(index, name):
        flow, options = ORDERS[name]
        world = World(f"{root}/{index}", ports[index], **options)
        try:
            flow(world)
        except Exception as error:
            world.say(f"no result: {error!r}")
        finally:
            world.close()
        said[name] = world.out

    threads = [threading.Thread(target=go, args=each) for each in enumerate(names)]
    for one in threads:
        one.start()
    for one in threads:
        one.join()
    shutil.rmtree(root, ignore_errors=True)
    for name in names:
        print("\n    ".join([name, *said.get(name, ["no result"])]))


main()
