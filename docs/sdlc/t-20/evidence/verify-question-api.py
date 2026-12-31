"""Drive the candidate's CLI against a disposable two-instance factory."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

binary = Path(sys.argv[1]).resolve()
git = shutil.which("git")


def put(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value) + "\n")


with TemporaryDirectory(prefix="t20-verify-") as temporary:
    root = Path(temporary)
    home = root / "factory"
    repo = root / "repo"
    repo.mkdir()
    (root / "user").mkdir()
    base_env = {
        "PATH": os.environ["PATH"],
        "HOME": str(root / "user"),
        "FACTORY_HOME": str(home),
        "FACTORY_TMUX": "0",
        "FACTORY_CLAUDE_SKILLS_DIR": str(root / "claude-skills"),
        "FACTORY_AGENTS_SKILLS_DIR": str(root / "agent-skills"),
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_CONFIG_GLOBAL": "/dev/null",
        "GIT_TERMINAL_PROMPT": "0",
    }

    def run_git(*args):
        subprocess.run(
            [git, "-C", str(repo), "-c", "user.name=Verifier",
             "-c", "user.email=verify@example.invalid", *args],
            env=base_env, check=True, capture_output=True, timeout=10,
        )

    run_git("init", "-b", "main")
    put(repo / "docs/sdlc/config.json",
        {"base_branch": "main", "artifact_dir": "docs/sdlc", "tracker": "local"})
    run_git("add", ".")
    run_git("commit", "-m", "base")
    run_git("remote", "add", "origin", str(root / "unavailable.git"))
    run_git("update-ref", "refs/remotes/origin/main", "HEAD")
    run_git("symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")
    run_git("checkout", "-b", "t-1")
    status_file = repo / "docs/sdlc/t-1/status.json"

    def push_tracking_status(value):
        put(status_file, value)
        run_git("add", ".")
        run_git("commit", "-m", "result")
        run_git("update-ref", "refs/remotes/origin/t-1", "HEAD")

    push_tracking_status({
        "ticket": "t-1", "phase": "define", "status": "blocked", "next": "human",
        "questions": [{"id": "scope", "question": "Prefer the smaller scope?",
                       "recommendation": "Use the smaller scope", "why_human": "Scope"}],
    })
    now = "2026-01-01T00:00:00Z"
    for instance in ("shop", "studio"):
        instance_dir = home / "instances" / instance
        seats = [
            {"address": f"{pod}-{role}@{instance}", "pod": pod, "member": role,
             "role": role, "runtime": "codex", "cwd": ".", "session": role,
             "startup_path": "unused.md", "status": "running"}
            for pod, role in (("control", "lead"), ("delivery", "build"))
        ]
        put(instance_dir / "instance.json",
            {"name": instance, "spec_name": "sdlc-factory",
             "spec_ref": "builtin:sdlc-factory", "cwd": str(repo), "host": "fixture",
             "created_at": now, "updated_at": now,
             "status": "running", "paused": True, "seats": seats})
        put(instance_dir / "queue.json", {"next_id": 1, "items": []})
    ticket_file = home / "instances/shop/tickets/t-1.json"
    ticket = {"id": "t-1", "title": "Proof fixture", "state": "in-progress",
              "repo": str(repo), "base_branch": "main", "created_at": now, "updated_at": now}
    put(ticket_file, ticket)

    probes = root / "bin"
    probes.mkdir()
    wrapper = probes / "git"
    wrapper.write_text(
        '#!/bin/sh\nfor arg do\n'
        '  case "$arg" in fetch|ls-remote) printf "%s\\n" "$arg" >> "$VERIFY_GIT_LOG"; exit 99;; esac\n'
        'done\nexec "$VERIFY_REAL_GIT" "$@"\n'
    )
    wrapper.chmod(0o700)
    guard_log = root / "remote-commands"
    env = {**base_env, "PATH": f"{probes}:{base_env['PATH']}",
           "VERIFY_REAL_GIT": git, "VERIFY_GIT_LOG": str(guard_log)}

    def factory(instance, *arguments, seat=None):
        scoped = {**env, "FACTORY_INSTANCE": instance}
        if seat is not None:
            scoped["FACTORY_SEAT"] = f"{seat}@{instance}"
        output = subprocess.run(
            [str(binary), *arguments],
            env=scoped, check=True, capture_output=True, text=True, timeout=15,
        )
        return json.loads(output.stdout)

    def file_question(instance, summary, ticket=None):
        args = ["--json", "queue", "create", "--destination", "human", "--summary", summary]
        if ticket:
            args += ["--ticket", ticket]
        return factory(instance, *args, seat="delivery-build")["id"]

    first = file_question("shop", "First ticket question", "T-1")
    second = file_question("shop", "Second ticket question", "T-1")
    third = file_question("studio", "Unattached studio question")
    factory("studio", "--json", "queue", "leave", third,
            "--note", "One recommendation for studio", "--recommend", "Continue",
            seat="control-lead")
    guard_log.unlink(missing_ok=True)

    def read_both():
        global_cards = factory("shop", "api", "/api/questions")["questions"]
        ticket_cards = factory("shop", "api", "/api/ticket?instance=shop&ticket=T-1")["questions"]
        keyed = {(card["instance"], card["id"]): card for card in global_cards}
        assert sorted(keyed) == sorted([("shop", first), ("shop", second), ("studio", third)])
        assert {card["id"]: card for card in ticket_cards} == {
            first: keyed["shop", first], second: keyed["shop", second]
        }
        return keyed

    cards = read_both()
    assert all(cards["shop", item]["questions"] == [] for item in (first, second))
    assert all(cards["shop", item]["reason"] ==
               "The delivery-build seat filed this question for you." for item in (first, second))
    assert cards["studio", third]["ticket"] is None
    assert cards["studio", third]["note"]["recommendation"] == "Continue"
    print("AC12 PASS: two seat-filed ticket questions did not inherit the pushed step questions.")
    print("AC18 PASS: three open questions across two instances; ticket cards equal their global cards.")
    assert not guard_log.exists(), "an API read attempted remote git for the pinned ticket"
    print("AC18 PASS for a pinned ticket: no remote git calls with an unavailable origin.")

    ticket.pop("base_branch")
    put(ticket_file, ticket)
    remote_attempts = {}
    for endpoint in ("/api/questions", "/api/ticket?instance=shop&ticket=T-1"):
        guard_log.unlink(missing_ok=True)
        payload = factory("shop", "api", endpoint)
        assert len(payload["questions"]) == (3 if endpoint == "/api/questions" else 2)
        remote_attempts[endpoint] = guard_log.read_text().splitlines() if guard_log.exists() else []
        verdict = "FAIL" if remote_attempts[endpoint] else "PASS"
        print(f"AC18 {verdict} for a legacy ticket: {endpoint} called {remote_attempts[endpoint]}.")

    status_file.write_text("{invalid JSON")
    run_git("add", ".")
    run_git("commit", "-m", "unreadable status")
    run_git("update-ref", "refs/remotes/origin/t-1", "HEAD")
    ticket["base_branch"] = "main"
    put(ticket_file, ticket)
    guard_log.unlink(missing_ok=True)
    assert read_both() == cards
    assert not guard_log.exists()
    print("Edge case PASS: an unreadable pushed status leaves the filed question cards intact.")
    sys.exit(int(any(remote_attempts.values())))
