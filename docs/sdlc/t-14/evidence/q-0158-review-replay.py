"""Replay r1-r3 with the candidate and a binary built from 1ddbd95."""
from pathlib import Path
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory

probe = Path(__file__).with_name("router-probe.py")
m = runpy.run_path(str(probe))
Fixture = m["Fixture"]
TRIAGE, DEFINE, HUMAN = (m[name] for name in ("TRIAGE", "DEFINE", "HUMAN"))
candidate, base = (Path(arg).resolve() for arg in sys.argv[1:3])


def start(root, proposal):
    fixture = Fixture(root, proposal)
    if proposal:
        fixture.approve()
        assert fixture.expect(TRIAGE, "triage (")
    return fixture, fixture.claim(TRIAGE)


def reply(fixture):
    item = fixture.item(HUMAN)
    fixture.factory("answer", "T-1", "--question", item["id"], "fixture reply")


def packet(fixture, seat):
    return Path(fixture.item(seat)["body_file"]).read_text()


def late_answer(root, proposal, status, next_step, second_status):
    f, (item, run) = start(root, proposal)
    f.push(status, next_step)
    f.tick()  # The question exists before readiness is set.
    brief = f.item(HUMAN)["id"]
    f.ready(run)
    f.tick()
    f.complete(item, run)
    assert f.expect(HUMAN, "human:")
    assert f.item(HUMAN)["id"] == brief
    reply(f)
    assert f.expect(TRIAGE, "triage (")
    assert "001.md" in packet(f, TRIAGE)
    item, run = f.claim(TRIAGE)
    f.ready(run)
    f.push(*second_status, answers=1)
    f.complete(item, run)
    if second_status[1] == "human":
        assert f.expect(HUMAN, "human:")
        assert f.item(HUMAN)["id"] != brief
    else:
        assert f.expect(DEFINE, "define (")
        f.claim(DEFINE)


def refused(fixture, item):
    env = dict(fixture.env, FACTORY_SEAT=TRIAGE)
    args = [str(candidate), "queue", "claim", item, "--by", TRIAGE]
    result = subprocess.run(args, cwd=fixture.root, env=env, text=True,
                            capture_output=True, timeout=30)
    print("$", *args)
    print(result.stdout, result.stderr, "exit=" + str(result.returncode))
    assert result.returncode != 0


def stale_retry(root):
    globals_ = Fixture.factory.__globals__
    globals_["BINARY"] = base
    f, (item, run) = start(root, True)
    f.push("pass", "define")
    f.complete(item, run)
    assert f.expect(TRIAGE, "triage (")
    retry = f.item(TRIAGE)["id"]
    record = f.home / "instances/demo/tickets/t-1.json"
    assert '"void_status":' in record.read_text()
    print("Base retained the set-aside digest and queued", retry)
    globals_["BINARY"] = candidate
    assert f.route().startswith("define (")
    refused(f, retry)
    assert f.expect(DEFINE, "define (")
    define = f.item(DEFINE)["id"]
    for _ in range(3):
        assert f.expect(DEFINE, "define (")
        assert f.item(DEFINE)["id"] == define
    assert "Factory route:" not in packet(f, DEFINE)
    refused(f, retry)
    f.claim(DEFINE)


def unfinished(root, after_reply):
    f, (item, run) = start(root, True)
    if after_reply:
        f.push("blocked", "human")
        f.complete(item, run)
        assert f.expect(HUMAN, "human:")
        reply(f)
        assert f.expect(TRIAGE, "triage (")
        item, run = f.claim(TRIAGE)
    else:
        f.ready(run)
    f.push("running", "", answers=int(after_reply))
    f.tick()
    assert [entry["id"] for entry in f.open_items()] == [item]
    f.complete(item, run)
    assert f.expect(TRIAGE, "triage (")
    if after_reply:
        assert "001.md" in packet(f, TRIAGE)
    item, run = f.claim(TRIAGE)
    f.push("pass", "define", answers=int(after_reply))
    f.complete(item, run)
    assert f.expect(DEFINE, "define (")
    f.claim(DEFINE)


def check(label, callback, *args):
    print(f"\n=== {label} ===", flush=True)
    with TemporaryDirectory(prefix="t14-q0158-") as root:
        callback(Path(root), *args)
    print(f"PASS {label}", flush=True)


for proposal in (False, True):
    kind = "proposal" if proposal else "plain"
    for status, next_step in (("pass", "human"), ("blocked", "human"), ("blocked", "")):
        for second in (("pass", "define"), ("blocked", "human")):
            check(f"r1 {kind} {status}/{next_step} then {second}", late_answer,
                  proposal, status, next_step, second)
check("r2 upgrade from actual queued retry", stale_retry)
check("r3 unfinished after readiness", unfinished, False)
check("r3 unfinished after reply", unfinished, True)
