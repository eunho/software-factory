#!/usr/bin/env python3
"""A stand-in for claude or codex in tests: plays one phase per phase-contract.md.

    stub_agent.py [--model M --effort E] <prompt>

The prompt's first line is the skill invocation (`/sdlc-build LOCAL-1`, with an
optional ` takeover`). The stub claims (status `running`, attempts + 1, commit,
push), writes the phase artifact, writes the final status.json, commits and
pushes, like a real phase run.

Three steps are not phases: `/sdlc-triage LOCAL-1` plays triage (reads the issue file named in the prompt, answers with
a decision object), and `/sdlc-retro LOCAL-1` plays a retro (changes nothing,
prints a report). Both log the full prompt and argv.

Environment:
  STUB_SCENARIO  JSON file `{"<phase>": [action, ...]}`. The n-th run of a phase
                 takes the n-th action; past the end, the default applies. Run
                 counts go to `<scenario>.state`, one JSON line per run to `<scenario>.log`.
  STUB_OUTPUT    `text` (default) or `claude-json`.

An answer action (prompt `Answer for the operator on LOCAL-1.`) may set `rating`
(fields merged into every answer), `verdict` (the whole object), `raw`, `status`
crash | rate-limit, or `cost`.

A triage action may set `decision` (the object to answer with; default: accept,
risk low), `raw` (the exact final message), `status` crash | rate-limit, or
`cost`. A retro action may set `status` crash.

A phase action may set:
  status     pass | fail | blocked (final status), or
             interrupt (claim, then exit 1 leaving `running`),
             claim-rate-limit (claim, then fail with a rate-limit message),
             crash (exit 1 before claiming), rate-limit (fail before claiming),
             hang (claim, then sleep)
  next       routing override; default from the routing table
  cost       USD reported in claude-json output (default 0.1)
  write      {"path": "content"} files to write (relative to the worktree)
  delete     ["path"] files to delete
  questions, findings, followups   override the defaults
Defaults: define blocks with a question until answers.md exists, then passes;
every other phase passes; a passing build closes the open findings.
"""
from __future__ import annotations

import json
import os
import re
import socket
import subprocess
import sys
import time
import uuid
from datetime import datetime, timezone
from pathlib import Path

PASS_NEXT = {"define": "plan", "plan": "build", "build": "verify", "verify": "review", "review": "ship", "ship": "done"}
FAIL_NEXT = {"define": "human", "plan": "define", "build": "plan", "verify": "build", "review": "build", "ship": "build"}


def now() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def git(*args: str, check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(["git", *args], capture_output=True, text=True, check=check, stdin=subprocess.DEVNULL)


def has_remote() -> bool:
    return git("remote", "get-url", "origin", check=False).returncode == 0


def commit_and_push(branch: str, message: str) -> None:
    git("add", "-A")
    if git("diff", "--cached", "--quiet", check=False).returncode != 0:
        git("commit", "-q", "-m", message)
    if has_remote():
        git("push", "-q", "-u", "origin", f"{branch}:{branch}")


def answers_newer_than_status(tid: str) -> bool:
    answers = git("log", "-1", "--format=%H", "--", f"docs/sdlc/{tid}/answers.md", check=False).stdout.strip()
    if not answers:
        return False
    status = git("log", "-1", "--format=%H", "--", f"docs/sdlc/{tid}/status.json", check=False).stdout.strip()
    if not status:
        return True
    return answers != status and git("merge-base", "--is-ancestor", status, answers, check=False).returncode == 0


DEFAULT_DECISION = {"decision": "accept", "risk": "low", "surfaces": ["ui"], "sensitive": [],
                    "scope": "Add a CSV export of orders; leave other formats out.",
                    "why": "Clear request, one pull request of work.", "questions": []}


def emit(line: str, cost: float) -> None:
    if os.environ.get("STUB_OUTPUT") == "claude-json":
        print(json.dumps({"type": "result", "subtype": "success", "is_error": False, "result": line,
                          "total_cost_usd": cost}))
    else:
        print(line)


def next_action(phase: str, entry: dict) -> tuple[dict, int]:
    """The scenario action for this run of `phase`, its run index, and a log line."""
    scenario_path = os.environ.get("STUB_SCENARIO")
    if not scenario_path:
        return {}, 0
    path = Path(scenario_path)
    scenario = json.loads(path.read_text() or "{}") if path.exists() else {}
    state_path = Path(scenario_path + ".state")
    state = json.loads(state_path.read_text()) if state_path.exists() else {}
    count = state.get(phase, 0)
    state[phase] = count + 1
    state_path.write_text(json.dumps(state))
    with open(scenario_path + ".log", "a") as fh:
        fh.write(json.dumps({"phase": phase, **entry}) + "\n")
    actions = scenario.get(phase, [])
    return (actions[count] if count < len(actions) else {}), count


def triage(prompt: str, ref: str, options: list[str]) -> int:
    found = re.search(r"^(/\S+\.md)$", prompt, re.MULTILINE)
    issue_file = found.group(1) if found else None
    issue_text = Path(issue_file).read_text() if issue_file and Path(issue_file).exists() else None
    action, _ = next_action("triage", {"ref": ref, "options": options, "first_line": prompt.splitlines()[0],
                                       "prompt": prompt, "argv": sys.argv, "cwd": os.getcwd(),
                                       "issue_file": issue_file, "issue_text": issue_text})
    if action.get("status") == "crash":
        print("stub triage crashed", file=sys.stderr)
        return 1
    if action.get("status") == "rate-limit":
        print("API Error: rate limit exceeded, please retry later", file=sys.stderr)
        return 1
    text = action["raw"] if "raw" in action else json.dumps(action.get("decision") or DEFAULT_DECISION)
    emit(text, float(action.get("cost", 0.05)))
    return 0


def answer(prompt: str, ref: str, options: list[str]) -> int:
    """Play the answer step: rate every question in status.json (default: accept, not important, high confidence)."""
    status_path = Path.cwd() / "docs" / "sdlc" / ref.lower() / "status.json"
    questions = json.loads(status_path.read_text()).get("questions") or [] if status_path.exists() else []
    action, _ = next_action("answer", {"ref": ref, "options": options, "first_line": prompt.splitlines()[0],
                                       "prompt": prompt, "cwd": os.getcwd()})
    if action.get("status") == "crash":
        print("stub answer crashed", file=sys.stderr)
        return 1
    if action.get("status") == "rate-limit":
        print("API Error: rate limit exceeded, please retry later", file=sys.stderr)
        return 1
    rating = {"important": False, "confidence": "high", "person_only": False, "why": "Easy to change later.",
              **(action.get("rating") or {})}
    verdict = {"answers": [{"id": q.get("id"), **rating} for q in questions], "summary": "stub"}
    emit(action["raw"] if "raw" in action else json.dumps(action.get("verdict") or verdict),
         float(action.get("cost", 0.02)))
    return 0


def main() -> int:
    prompt = sys.argv[-1]
    options = sys.argv[1:-1]
    model = options[options.index("--model") + 1] if "--model" in options else "stub-model"
    first = prompt.splitlines()[0]
    triage_match = re.match(r"^[/$]sdlc-triage (\S+)$", first)
    if triage_match:
        return triage(prompt, triage_match.group(1), options)
    answer_match = re.match(r"^Answer for the operator on (\S+)\.$", first)
    if answer_match:
        return answer(prompt, answer_match.group(1), options)
    match = re.match(r"^[/$]sdlc-(\w+) (\S+)( takeover)?$", first)
    if not match:
        print(f"stub: cannot read invocation {first!r}", file=sys.stderr)
        return 2
    phase, ref, takeover = match.group(1), match.group(2), bool(match.group(3))
    tid = ref.lower()
    entry = {"ref": ref, "takeover": takeover, "options": options, "first_line": first}
    if phase == "retro":
        action, _ = next_action("retro", {**entry, "prompt": prompt, "argv": sys.argv, "cwd": os.getcwd()})
        if action.get("status") == "crash":
            print("stub retro crashed", file=sys.stderr)
            return 1
        emit(f"retro {ref}: no new checks (stub)", float(action.get("cost", 0.1)))
        return 0
    action, count = next_action(phase, entry)

    root = Path.cwd()
    tdir = root / "docs" / "sdlc" / tid
    answers = tdir / "answers.md"
    kind = action.get("status") or ("blocked" if phase == "define" and not answers.exists() else "pass")

    if kind == "crash":
        print("stub crashed before claiming", file=sys.stderr)
        return 1
    if kind == "rate-limit":
        print("API Error: rate limit exceeded, please retry later", file=sys.stderr)
        return 1

    # Claim.
    status_path = tdir / "status.json"
    status = json.loads(status_path.read_text()) if status_path.exists() else {
        "ticket": tid, "attempts": {}, "findings": [], "questions": []}
    attempts = status.setdefault("attempts", {})
    if answers_newer_than_status(tid):
        attempts[phase] = 0
    attempts[phase] = int(attempts.get(phase, 0)) + 1
    status.update({
        "ticket": tid, "phase": phase, "status": "running",
        "run": {"id": f"{phase}-{uuid.uuid4().hex[:6]}", "agent": "stub", "model": model,
                "host": socket.gethostname(), "started_at": now(), "heartbeat_at": now()},
    })
    tdir.mkdir(parents=True, exist_ok=True)
    status_path.write_text(json.dumps(status, indent=2) + "\n")
    commit_and_push(tid, f"chore(sdlc): start {phase} {tid}")

    if kind == "interrupt":
        print("stub interrupted after claiming", file=sys.stderr)
        return 1
    if kind == "claim-rate-limit":
        print("Error: usage limit reached", file=sys.stderr)
        return 1
    if kind == "hang":
        time.sleep(600)
        return 1

    # Work.
    for rel, content in (action.get("write") or {}).items():
        target = root / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(content)
    for rel in action.get("delete") or []:
        (root / rel).unlink(missing_ok=True)
    if phase == "build" and not action.get("write") and not action.get("delete"):
        feature = root / "src" / "feature.txt"
        feature.parent.mkdir(parents=True, exist_ok=True)
        feature.write_text(f"built, run {count + 1}\n")

    artifact_rel = f"docs/sdlc/{tid}/{phase}.md"
    text = f"# {phase} {tid}\n\nRun {count + 1}{' (takeover)' if takeover else ''}.\n"
    if phase == "ship":
        followups = action.get("followups", ["Add pagination to the export", "Document the **CSV** format"])
        text += "\n## Follow-ups\n\n" + "".join(f"- {item}\n" for item in followups)
        text += "\n## Left for a human\n\n- Merge the pull request\n"
    (root / artifact_rel).write_text(text)

    # Final status.
    if kind == "blocked":
        nxt = "human"
    elif kind == "fail":
        nxt = FAIL_NEXT[phase]
    else:
        nxt = PASS_NEXT[phase]
    nxt = action.get("next", nxt)
    findings = status.get("findings") or []
    if kind == "fail":
        findings = [f for f in findings if f.get("id") != f"{phase[0]}1"]
        findings += action.get("findings") or [
            {"id": f"{phase[0]}1", "severity": "blocker", "title": f"{phase} found a problem", "open": True}]
    elif kind == "pass" and phase == "build":
        for finding in findings:
            finding["open"] = False
    questions = action["questions"] if "questions" in action else [
        {"id": "q1", "question": "Export CSV or JSON?", "recommendation": "CSV", "why_human": "product choice"}]
    status.update({
        "status": kind, "next": nxt, "summary": f"{phase} {kind} (stub run {count + 1})",
        "artifact": artifact_rel, "findings": findings,
        "questions": questions if kind == "blocked" else [],
    })
    status["run"]["heartbeat_at"] = now()
    status_path.write_text(json.dumps(status, indent=2) + "\n")
    commit_and_push(tid, f"chore(sdlc): {phase} {tid}")

    emit(f"{phase} {kind} - {artifact_rel}", float(action.get("cost", 0.1)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
