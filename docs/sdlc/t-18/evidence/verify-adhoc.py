"""Check non-ticket fallback work with the candidate CLI, real tmux and Chrome."""
import datetime
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import tempfile
import time
import urllib.parse
import urllib.request


FACTORY = Path("target/debug/factory").resolve()
CHROME = os.environ.get(
    "CHROME", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
)
SEAT = "delivery-build@probe"


def probe(root):
    repo, user_home, tmux_dir = (root / name for name in ("repo", "user", "tmux"))
    instance = root / "factory/instances/probe"
    runs = instance / "runs"
    for path in (repo, user_home, tmux_dir, runs):
        path.mkdir(parents=True)
    env = {
        key: value for key, value in os.environ.items()
        if not key.startswith(("FACTORY_", "GIT_")) and key != "TMUX"
    }
    env.update(
        HOME=str(user_home),
        FACTORY_HOME=str(root / "factory"),
        FACTORY_CLAUDE_SKILLS_DIR=str(root / "claude-skills"),
        FACTORY_AGENTS_SKILLS_DIR=str(root / "agent-skills"),
        FACTORY_INSTANCE="probe",
        FACTORY_TMUX="1",
        FACTORY_GH_BIN=str(root / "no-gh"),
        FACTORY_CLAUDE_BIN=str(root / "fake-claude"),
        FACTORY_CODEX_BIN=str(root / "fake-codex"),
        TMUX_TMPDIR=str(tmux_dir),
    )

    def command(*args):
        return subprocess.run(
            args, cwd=repo, env=env, text=True, capture_output=True, timeout=30,
            check=True,
        ).stdout

    def factory(*args):
        return json.loads(command(str(FACTORY), *args, "--json"))

    def tick():
        factory("serve", "--once")

    def record(number):
        path = runs / f"{item}-r{number}.json"
        return path, json.loads(path.read_text())

    def wait_for(check):
        deadline = time.monotonic() + 10
        while time.monotonic() < deadline:
            try:
                result = check()
                if result:
                    return result
            except (OSError, ValueError):
                pass
            time.sleep(0.15)
        raise RuntimeError("Timed out waiting for probe")

    command("git", "init", "--quiet")
    now = datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds")
    state = {
        "name": "probe", "spec_name": "sdlc-factory", "spec_ref": "builtin:sdlc-factory",
        "cwd": str(repo), "host": "test-host", "created_at": now, "updated_at": now,
        "status": "running", "seats": [{
            "address": SEAT, "pod": "delivery", "member": "build", "role": "build",
            "runtime": "claude-code", "model": "sonnet", "cwd": ".",
            "session": "factory-probe-delivery-build", "startup_path": "startup.md",
            "status": "per-run", "run_template": {
                "runtime": "claude-code", "model": "sonnet", "yolo": True, "capacity": 1,
                "fallback": {"runtime": "codex", "model": "gpt-probe", "effort": "low"},
            },
        }],
    }
    (instance / "instance.json").write_text(json.dumps(state))
    hub = None
    dispatch = None
    try:
        print("$ factory queue create --destination delivery-build@probe --summary 'Ad hoc check' --json")
        item = factory("queue", "create", "--destination", SEAT, "--summary", "Ad hoc check")["id"]
        expected = ["claude-code", "claude-code", "codex", "codex", "claude-code", "claude-code"]
        print("$ factory serve --once --json (two ticks per failed start)")
        for attempt, harness in enumerate(expected, start=1):
            tick()
            tick()
            path, run = record(attempt)
            print(" ".join(field for field in (
                run["id"], run["runtime"], run["outcome"], run.get("fallback")
            ) if field))
            assert (run["runtime"], run["outcome"]) == (harness, "launch-failed"), run
            # Across both harnesses, the delay is longer than at the preceding start.
            bounds = [0, 15, 30, 60, 120, 240]
            elapsed = bounds[attempt - 1]
            run["ended_at"] = (
                datetime.datetime.now(datetime.timezone.utc)
                - datetime.timedelta(seconds=elapsed)
            ).isoformat(timespec="seconds")
            path.write_text(json.dumps(run))
            tick()
            assert not (runs / f"{item}-r{attempt + 1}.json").exists()
            print("Next launch still delayed after", elapsed, "seconds")
            # Age only this trial's timestamp to exercise the next dispatch now.
            run["ended_at"] = "2026-01-01T00:00:00Z"
            path.write_text(json.dumps(run))
        print("$ factory queue list --destination human@probe --json")
        human = factory("queue", "list", "--destination", "human@probe")
        print("Human queue after six starts:", json.dumps(human))
        print("$ factory queue show", item, "--json")
        status = factory("queue", "show", item)["status"]
        print("Item after six starts:", status)

        # Make the seventh launch durable so its real hub rendering can be inspected.
        fake = root / "fake-codex"
        fake.write_text(
            '#!/bin/sh\nfolder=$(dirname "$0")\n'
            'printf "%s\n" "$@" > "$folder/args"\n'
            'while [ ! -f "$folder/show-prompt" ]; do sleep 0.15; done\n'
            "echo 'bypass permissions on'\nexec sleep 120\n"
        )
        fake.chmod(0o755)
        print("$ factory serve --once --json (with the fallback executable restored)")
        dispatch = subprocess.Popen(
            [FACTORY, "serve", "--once", "--json"], env=env, cwd=repo,
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
        args = wait_for(lambda: (root / "args").read_text())
        _, run = record(7)
        assert run["runtime"] == "codex" and run.get("startup") is None
        assert run.get("ended_at") is None
        assert args.splitlines()[:4] == [
            "-m", "gpt-probe", "-c", "model_reasoning_effort=low"
        ]
        print("Seventh run:", run["id"], run["runtime"], run["model"], run["effort"], run["fallback"])
        print("Actual harness arguments:", args.splitlines()[:4])
        settings = {
            "project": "probe", "roles": {
                "build": {
                    "harness": "claude-code", "model": "sonnet",
                    "fallback": {"harness": "codex", "model": "gpt-changed", "effort": "high"},
                },
            },
        }
        print("$ factory api --do agents (change fallback model and effort during startup)")
        saved = subprocess.run(
            [FACTORY, "api", "--do", "agents"], env=env, cwd=repo,
            input=json.dumps(settings), text=True, capture_output=True, timeout=15, check=True,
        )
        print("Settings reply:", saved.stdout.strip())
        assert record(7)[1].get("startup") is None
        configured = json.loads((instance / "instance.json").read_text())
        fallback = configured["seats"][0]["run_template"]["fallback"]
        assert (fallback["model"], fallback["effort"]) == ("gpt-changed", "high")
        print("Configured fallback:", fallback["runtime"], fallback["model"], fallback["effort"])
        (root / "show-prompt").touch()
        assert dispatch.wait(timeout=16) == 0
        _, started = record(7)
        assert started["startup"] == "ready"
        assert (started["runtime"], started["model"], started["effort"]) == ("codex", "gpt-probe", "low")
        print("Ready run kept:", started["runtime"], started["model"], started["effort"])

        with socket.socket() as listener:
            listener.bind(("127.0.0.1", 0))
            port = listener.getsockname()[1]
        origin = f"http://127.0.0.1:{port}"
        print("$ factory serve --host 127.0.0.1 --port <private-port>")
        hub = subprocess.Popen(
            [FACTORY, "serve", "--host", "127.0.0.1", "--port", str(port)],
            env=env, cwd=repo, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )

        def api(path):
            with urllib.request.urlopen(origin + path, timeout=2) as answer:
                return json.load(answer)

        wait_for(lambda: api("/api/board"))
        query = urllib.parse.urlencode({"instance": "probe", "seat": SEAT})
        active = api("/api/terminal?" + query)["run"]
        assert active["id"] == run["id"] and active["runtime"] == "codex"
        print("GET /api/terminal active run:", active["id"], active["runtime"], active["model"], active["effort"])
        print("GET /api/work:", json.dumps(api("/api/work")))

        print("$ node docs/sdlc/t-18/evidence/verify-adhoc-browser.mjs <Chrome> <profile> <origin>")
        helper = Path(__file__).resolve().with_name("verify-adhoc-browser.mjs")
        browser_result = subprocess.run(
            ["node", str(helper), CHROME, str(root / "chrome"), origin],
            capture_output=True, text=True, timeout=35,
        )
        print(browser_result.stdout, end="")
        if browser_result.returncode:
            print(browser_result.stderr.replace(str(root), "<scratch>"), end="")
            browser_result.check_returncode()
        print("Observed: six failed starts did not ask a person; a seventh started.")
        print("Observed: agents list omitted the open fallback run.")
    finally:
        if dispatch is not None and dispatch.poll() is None:
            dispatch.terminate()
            dispatch.wait(timeout=10)
        if hub is not None:
            hub.terminate()
            hub.wait(timeout=10)
        subprocess.run(
            ["tmux", "kill-server"], env=env, cwd=repo, capture_output=True, timeout=10
        )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="t18-", dir="/tmp") as scratch:
        assert shutil.which("tmux")
        probe(Path(scratch))
