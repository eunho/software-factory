"""Check the documented S5 timestamp boundary on isolated real CLI fixtures."""
import json
import runpy
from pathlib import Path
from tempfile import TemporaryDirectory

probe = runpy.run_path("docs/sdlc/t-14/evidence/router-probe.py")
Fixture = probe["Fixture"]
TRIAGE = probe["TRIAGE"]


def check_send_back(root, *, wait_for_next_second):
    fixture = Fixture(root, proposal=True)
    fixture.approve()
    assert fixture.expect(TRIAGE, "triage (")
    item, run = fixture.claim(TRIAGE)
    fixture.ready(run)
    fixture.push("pass", "define")
    fixture.complete(item, run)
    run_file = fixture.home / "instances/demo/runs" / f"{run}.json"
    ended_at = json.loads(run_file.read_text())["ended_at"]
    if wait_for_next_second:
        # Only the clock boundary is controlled. The CLI writes every record.
        from datetime import datetime, timezone
        from time import sleep

        while datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ") <= ended_at:
            sleep(0.03)
    ticket = fixture.factory("ticket", "state", "T-1", "needs-triage")
    sent_at = ticket["history"][-1]["at"]
    fixture.tick()
    route = fixture.route()
    items = [entry["destination"] for entry in fixture.open_items()]
    print(f"ended={ended_at} sent={sent_at} route={route!r} items={items!r}")
    return sent_at == ended_at, route, items


def main():
    for _ in range(4):
        with TemporaryDirectory(prefix="t14-s5-") as folder:
            equal, route, items = check_send_back(Path(folder), wait_for_next_second=False)
        if equal:
            assert route.startswith("define (") and items == [probe["DEFINE"]]
            print("OBSERVED S5 limit: old define result wins in the same second")
            break
    else:
        raise AssertionError("Same-second probe did not hit the timestamp boundary")
    with TemporaryDirectory(prefix="t14-s5-") as folder:
        equal, route, items = check_send_back(Path(folder), wait_for_next_second=True)
    assert not equal and route.startswith("triage (") and items == [TRIAGE]
    print("PASS S5 control: later timestamp starts triage")


if __name__ == "__main__":
    main()
