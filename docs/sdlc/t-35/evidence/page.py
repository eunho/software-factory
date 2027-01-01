#!/usr/bin/env python3
"""Show error ends on the page, with made-up records, in headless Chrome.

Run by hand from the repository root:
  python3 docs/sdlc/t-35/evidence/page.py target/debug/factory <chrome> [folder for pictures]
It uses a factory home of its own, without tmux, and a project that is stopped,
so no agent ever starts.
"""
import json, os, pathlib, shutil, socket, subprocess, sys, tempfile, time, urllib.request
from datetime import datetime, timedelta, timezone

factory, chrome = os.path.abspath(sys.argv[1]), sys.argv[2]
pictures = pathlib.Path(sys.argv[3] if len(sys.argv) > 3 else tempfile.mkdtemp())
root = pathlib.Path(tempfile.mkdtemp(prefix="sf-page-"))
home, repo = root / "home", root / "repo"
env = {**os.environ, "HOME": str(root / "user"), "FACTORY_HOME": str(home), "FACTORY_TMUX": "0", "FACTORY_HOST": "a-computer",
       "FACTORY_INSTANCE": "demo", "FACTORY_CLAUDE_SKILLS_DIR": str(root / "s1"),
       "FACTORY_AGENTS_SKILLS_DIR": str(root / "s2"), "FACTORY_GH_BIN": str(root / "no-gh")}
for name in ("FACTORY_SEAT", "FACTORY_RUN", "FACTORY_RUN_SESSION"):
    env.pop(name, None)
run = lambda *args, **more: subprocess.run(args, check=True, env=env, capture_output=True, text=True, **more).stdout
now = datetime.now(timezone.utc).replace(microsecond=0)
at = lambda minutes: (now + timedelta(minutes=minutes)).isoformat().replace("+00:00", "Z")

repo.mkdir(parents=True)
(root / "user").mkdir()
(repo / "docs/sdlc").mkdir(parents=True)
(repo / "docs/sdlc/config.json").write_text('{"commands": {"test": "true"}}')
git = lambda *args: run("git", "-C", str(repo), "-c", "user.name=x", "-c", "user.email=x@example.invalid", *args)
git("init", "-q", "-b", "main"); git("add", "-A"); git("commit", "-qm", "seed")
instance = home / "instances/demo"
instance.mkdir(parents=True)
seat = lambda pod, role, runtime, other: {
    "address": f"{pod}-{role}@demo", "pod": pod, "member": role, "role": role, "runtime": runtime,
    "cwd": ".", "session": f"sf-page-{role}", "startup_path": "s.md", "status": "per-run",
    "run_template": {"runtime": runtime, "yolo": True, "capacity": 1,
                     **({"fallback": {"runtime": other}} if other else {})}}
state = {"name": "demo", "spec_name": "sdlc-factory", "spec_ref": "builtin:sdlc-factory", "cwd": str(repo),
         "host": "x", "created_at": at(-900), "updated_at": at(-900), "status": "running",
         "seats": [seat("intake", "triage", "claude-code", None), seat("delivery", "build", "claude-code", None),
                   seat("assurance", "review", "codex", "claude-code")]}
save = lambda path, value: (path.parent.mkdir(parents=True, exist_ok=True), path.write_text(json.dumps(value)))
save(instance / "instance.json", state)
titles = ["Export as a table", "Sort the list", "Keep the last filter", "Check the sign-in"]
for title in titles:
    run(factory, "add", title, "--repo", str(repo))

# Four runs that ended with an error, each of another kind.
cases = [("build", "delivery-build@demo", "claude-code", "overloaded", "server_error", 529),
         ("review", "assurance-review@demo", "codex", "signed-out", "unauthorized", None),
         ("build", "delivery-build@demo", "claude-code", "other", "invalid_request", 400),
         ("review", "assurance-review@demo", "codex", "refused", "cyber_policy", None)]
queue_file = next(home.glob("instances/demo/queue*.json"))
queue = json.loads(queue_file.read_text())
for number, (phase, address, harness, kind, code, status) in enumerate(cases, 1):
    item = next(item for item in queue["items"] if item["ticket"] == f"t-{number}")
    asks = kind in ("signed-out", "refused")
    item.update(phase=phase, destination="human@demo" if asks else address, updated_at=at(0), retries=0)
    for turn in range(2 if kind == "refused" else 1):
        error = {"kind": kind, "code": code, **({"status": status} if status else {})}
        save(instance / f"runs/{item['id']}-r{turn + 1}.json", {
            "id": f"{item['id']}-r{turn + 1}", "item": item["id"], "ticket": f"t-{number}", "phase": phase,
            "seat": address, "runtime": harness, "per_run": True, "session_closed": True,
            "started_at": at(-9 + turn), "heartbeat_at": at(-9 + turn), "ended_at": at(0),
            "outcome": "session-error", "error": error})
    if asks:
        times = 2 if kind == "refused" else 1
        save(instance / f"questions/{item['id']}.json", {
            "item": item["id"], "asked_at": at(0), "why": {
                "kind": "session-errors", "step": phase, "builder": "claude-code",
                "limit": "refused" if times == 2 else "out",
                "harnesses": [{"harness": harness, "errors": [{"kind": kind, "code": code, "times": times}]}]}})
    ticket_file = next(path for path in home.glob(f"instances/demo/tickets/**/*.json") if path.stem == f"t-{number}" or path.parent.name == f"t-{number}")
    ticket = json.loads(ticket_file.read_text())
    ticket.update(state="ready-for-human" if asks else "in-progress", queued_phase=phase)
    ticket_file.write_text(json.dumps(ticket))
# The same for an issue that is no ticket of the factory.
elsewhere = {**next(item for item in queue["items"] if item["ticket"] == "t-2"), "id": "q-0099", "ticket": "gh-42"}
elsewhere.pop("dedup_key", None)
queue["items"].append(elsewhere)
save(instance / "questions/q-0099.json", {
    "item": "q-0099", "asked_at": at(0), "why": {"kind": "session-errors", "step": "", "limit": "out",
    "harnesses": [{"harness": "codex", "errors": [{"kind": "model", "code": "model_not_found", "times": 1}]}]}})
queue_file.write_text(json.dumps(queue))
save(instance / "instance.json", {**state, "status": "stopped"})

with socket.socket() as free:
    free.bind(("127.0.0.1", 0))
    port = free.getsockname()[1]
hub = subprocess.Popen([factory, "serve", "--port", str(port)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
try:
    for _ in range(100):
        try:
            urllib.request.urlopen(f"http://127.0.0.1:{port}/api/work", timeout=2).read(); break
        except OSError:
            time.sleep(0.1)
    pages = {
        "home": ("", ["Waits after an error of claude-code: service overloaded or not reachable (server_error, HTTP 529). The next run starts",
                      "Waits after an error of claude-code: another error (invalid_request, HTTP 400)."]),
        "ticket-overloaded": ("work/demo/T-1", ["No try is used up.", "waits after an error"]),
        "ticket-other": ("work/demo/T-3", ["another error (invalid_request, HTTP 400)"]),
        "runs-overloaded": ("work/demo/T-1/runs", ["service overloaded or not reachable (server_error, HTTP 529). This is no try."]),
        "runs-signed-out": ("work/demo/T-2/runs", ["signed out (unauthorized). This is no try."]),
        "runs-other": ("work/demo/T-3/runs", ["another error (invalid_request, HTTP 400). This used up a try."]),
        "question-signed-out": ("work/demo/T-2", ["Codex stopped the review of T-2 once because it is signed out (unauthorized).", "Sign in to Codex on this computer, then answer."]),
        "question-refused": ("work/demo/T-4", ["Codex refused the review of T-4 twice", 'href="https://help.openai.com/en/articles/20001326"']),
        "question-elsewhere": ("needs", ["Codex stopped the work of GH-42 once because its model is not available (model_not_found).",
                               "factory --instance demo queue show q-0099"]),
    }
    never = {"question-elsewhere": ["#/work/demo/GH-42", "f-answer-demo-q-0099"]}
    failed = 0
    def look(entry):
        name, (route, wanted) = entry
        profile = root / f"chrome-{name}"
        base = [chrome, "--headless=new", "--no-first-run", "--hide-scrollbars", f"--user-data-dir={profile}",
                "--window-size=1200,760", "--virtual-time-budget=4000"]
        url = f"http://127.0.0.1:{port}/#/{route}"
        pictures.mkdir(parents=True, exist_ok=True)
        text = subprocess.run([*base, f"--screenshot={pictures}/page-{name}.png", "--dump-dom", url],
                              capture_output=True, text=True, timeout=60).stdout
        missing = [part for part in wanted if part not in text]
        missing += [f"(not wanted) {part}" for part in never.get(name, []) if part in text]
        return name, missing
    from concurrent.futures import ThreadPoolExecutor
    with ThreadPoolExecutor(4) as pool:
        for name, missing in pool.map(look, pages.items()):
            failed += bool(missing)
            print("ok  " if not missing else "FAIL", name, *(f"missing: {part}" for part in missing))
    sys.exit(bool(failed))
finally:
    hub.terminate(); hub.wait()
    shutil.rmtree(root, ignore_errors=True)
