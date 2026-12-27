"""Drive a candidate factory binary with local Git repositories and fake seats."""
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

BINARY = Path(sys.argv[1]).resolve()
TRIAGE = "intake-triage@demo"
DEFINE = "delivery-define@demo"
HUMAN = "human@demo"
ARTIFACT = Path("docs/sdlc/t-1")
OPEN = {"queued", "claimed", "blocked"}


def check(*args, cwd, env, trace=True):
    result = subprocess.run(args, cwd=cwd, env=env, text=True, timeout=30,
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if trace or result.returncode:
        print("$", *args)
        print(result.stdout.strip())
        if result.stderr:
            print(result.stderr.strip())
        print(f"exit={result.returncode}")
    result.check_returncode()
    return result.stdout


class Fixture:
    def __init__(self, root, proposal):
        self.root = root
        self.home = root / "factory"
        self.env = {k: v for k, v in os.environ.items()
                    if not k.startswith(("FACTORY_", "GIT_", "TMUX"))}
        self.env.update(FACTORY_HOME=str(self.home), FACTORY_INSTANCE="demo",
                        FACTORY_TMUX="0", GIT_CONFIG_GLOBAL=os.devnull,
                        GIT_CONFIG_NOSYSTEM="1", GIT_TERMINAL_PROMPT="0",
                        FACTORY_CLAUDE_SKILLS_DIR=str(root / "claude-skills"),
                        FACTORY_AGENTS_SKILLS_DIR=str(root / "agents-skills"),
                        GIT_AUTHOR_NAME="fixture", GIT_AUTHOR_EMAIL="fixture@example.invalid",
                        GIT_COMMITTER_NAME="fixture", GIT_COMMITTER_EMAIL="fixture@example.invalid")
        self.repo = root / "repo"
        self.work = root / "work"
        self.git(root, "init", "--bare", "--initial-branch=main", "remote.git")
        self.git(root, "clone", "./remote.git", "repo")
        config = self.repo / "docs/sdlc/config.json"
        config.parent.mkdir(parents=True)
        config.write_text(json.dumps({"commands": {"test": "true"}}))
        self.git(self.repo, "add", ".")
        self.git(self.repo, "commit", "-m", "base")
        self.git(self.repo, "push", "origin", "main")
        self.git(root, "clone", "./remote.git", "work")
        self.git(self.work, "switch", "-c", "t-1")
        seats = []
        for pod, role in [("control", "lead"), ("intake", "triage"),
                          ("delivery", "define"), ("delivery", "build")]:
            seats.append(dict(address=f"{pod}-{role}@demo", pod=pod, member=role,
                              role=role, runtime="codex", cwd=".", session=f"test-{role}",
                              startup_path="startup.md", status="running"))
        instance = self.home / "instances/demo/instance.json"
        instance.parent.mkdir(parents=True)
        instance.write_text(json.dumps(dict(name="demo", spec_name="sdlc-factory",
                                            spec_ref="builtin:sdlc-factory", cwd=str(self.repo),
                                            host="fixture", status="running", seats=seats,
                                            created_at="2026-01-01T00:00:00Z",
                                            updated_at="2026-01-01T00:00:00Z")))
        self.factory("add", "Fixture", "--repo", str(self.repo),
                     seat="delivery-build@demo" if proposal else None)

    def git(self, cwd, *args):
        return check("git", *args, cwd=cwd, env=self.env, trace=False)

    def factory(self, *args, seat=None, trace=True):
        env = dict(self.env)
        if seat:
            env["FACTORY_SEAT"] = seat
        return json.loads(check(str(BINARY), "--json", *args, cwd=self.root,
                                env=env, trace=trace))

    def push(self, state, next_step, answers=0):
        status = self.work / ARTIFACT / "status.json"
        status.parent.mkdir(parents=True, exist_ok=True)
        value = dict(ticket="t-1", phase="triage", status=state, next=next_step,
                     answers_consumed=answers)
        print("Pushing", value)
        status.write_text(json.dumps(value) + "\n")
        self.git(self.work, "add", ".")
        self.git(self.work, "commit", "-m", "triage status")
        self.git(self.work, "push", "origin", "t-1")

    def approve(self):
        self.factory("ticket", "state", "T-1", "needs-triage")

    def route(self):
        return self.factory("route", "T-1")["route"]

    def open_items(self):
        items = self.factory("queue", "list", trace=False)
        items = [i for i in items if i["status"] in OPEN]
        print("Open queue items", [(i["id"], i["destination"], i["status"]) for i in items])
        return items

    def item(self, seat):
        return next(i for i in self.open_items() if i["destination"] == seat)

    def claim(self, seat):
        item = self.item(seat)
        reply = self.factory("queue", "claim", item["id"], "--by", seat, seat=seat)
        return item["id"], reply["run"]

    def ready(self, run):
        self.factory("ticket", "state", "T-1", "ready-for-agent", "--run", run, seat=TRIAGE)

    def complete(self, item, run):
        self.factory("queue", "complete", item, "--run", run, seat=TRIAGE)

    def tick(self):
        self.factory("serve", "--once")

    def expect(self, seat, route):
        self.tick()
        observed = ([i["destination"] for i in self.open_items()], self.route())
        print("Expected", [seat], route, "observed", observed)
        return observed[0] == [seat] and observed[1].startswith(route)


def inherited_ask(root):
    fixture = Fixture(root, proposal=True)
    fixture.push("blocked", "human")
    fixture.approve()
    if not fixture.expect(TRIAGE, "triage ("):
        return False
    item, run = fixture.claim(TRIAGE)
    fixture.ready(run)
    fixture.complete(item, run)
    if not fixture.expect(DEFINE, "define ("):
        return False
    packet = Path(fixture.item(DEFINE)["body_file"]).read_text()
    if not any(line.startswith("Factory route:") and "define is due" in line
               for line in packet.splitlines()):
        print("Missing define directive", packet)
        return False
    fixture.claim(DEFINE)
    return True


def answer_then_claim(root, proposal):
    fixture = Fixture(root, proposal)
    if proposal:
        fixture.approve()
        if not fixture.expect(TRIAGE, "triage ("):
            return False
    item, run = fixture.claim(TRIAGE)
    fixture.ready(run)
    fixture.push("blocked", "human")
    fixture.complete(item, run)
    if not fixture.expect(HUMAN, "human:"):
        return False
    fixture.factory("answer", "T-1", "fixture reply")
    if not fixture.expect(TRIAGE, "triage ("):
        return False
    packet = Path(fixture.item(TRIAGE)["body_file"]).read_text()
    print("Triage packet lists 001.md", "001.md" in packet)
    if "001.md" not in packet:
        return False
    item, run = fixture.claim(TRIAGE)
    fixture.ready(run)
    fixture.push("pass", "define", answers=1)
    fixture.complete(item, run)
    if not fixture.expect(DEFINE, "define ("):
        return False
    fixture.claim(DEFINE)
    return True


def main():
    cases = {
        "S1 inherited blocked status": inherited_ask,
        "AC7/AC9 answer and claim on plain ticket": lambda root: answer_then_claim(root, False),
        "AC7/AC9 answer and claim on proposal": lambda root: answer_then_claim(root, True),
    }
    results = {}
    for name, probe in cases.items():
        print(f"\n=== {name} ===", flush=True)
        with TemporaryDirectory(prefix="t14-router-") as directory:
            results[name] = probe(Path(directory))
    for name, passed in results.items():
        print(f"{'PASS' if passed else 'FAIL'} {name}")
    return 0 if all(results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
