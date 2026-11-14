"""The `factory` command.

Subcommands register themselves: a function decorated with `@command` gets the
top-level subparsers and adds one parser whose `func` handles it; one decorated
with `@project_command` adds a `factory project <name>` subcommand. A handler
takes the parsed args and returns an exit code. Library modules never print;
this module does.
"""
from __future__ import annotations

import argparse
import difflib
import json
import logging
import os
import re
import shutil
import signal
import subprocess
import sys
import threading
import time
import tomllib
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Callable

from factory import __version__, gitops, ledger
from factory import config as cfg
from factory.tracker import TrackerError

Subparsers = Any  # argparse._SubParsersAction, which is private
Registrar = Callable[[Subparsers], None]

COMMANDS: list[Registrar] = []
PROJECT_COMMANDS: list[Registrar] = []

PHASE_SKILLS = ("sdlc-guide", "sdlc-triage", "sdlc-define", "sdlc-plan", "sdlc-build", "sdlc-verify", "sdlc-review",
                "sdlc-ship", "sdlc-git", "sdlc-decide")
SKILL_DIRS = ("~/.claude/skills", "~/.agents/skills")
EXIT_CODES = {"done": 0, "stepped": 0, "parked": 2, "held": 3, "provider-wait": 4, "env-failure": 5}


def command(fn: Registrar) -> Registrar:
    """Register a top-level subcommand."""
    COMMANDS.append(fn)
    return fn


def project_command(fn: Registrar) -> Registrar:
    """Register a `factory project <name>` subcommand."""
    PROJECT_COMMANDS.append(fn)
    return fn


def table(headers: list[str], rows: list[list[Any]]) -> str:
    """Format rows as a left-aligned text table."""
    cells = [[str(h) for h in headers]] + [["" if v is None else str(v) for v in row] for row in rows]
    widths = [max(len(row[i]) for row in cells) for i in range(len(headers))]
    return "\n".join("  ".join(v.ljust(w) for v, w in zip(row, widths)).rstrip() for row in cells)


# ---------------------------------------------------------------- doctor


@dataclass
class Check:
    """One doctor finding: `status` is ok, warn or fail."""

    status: str
    name: str
    detail: str


def _probe(argv: list[str]) -> tuple[int, str]:
    """Run a short command; (exit code, combined output). 127 when it cannot start."""
    try:
        cp = subprocess.run(argv, capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=30)
    except (OSError, subprocess.TimeoutExpired) as exc:
        return 127, str(exc)
    return cp.returncode, (cp.stdout + cp.stderr).strip()


def doctor_checks(
    config: dict[str, Any] | None = None,
    *,
    which: Callable[[str], str | None] = shutil.which,
    probe: Callable[[list[str]], tuple[int, str]] = _probe,
    skill_dirs: tuple[str, ...] = SKILL_DIRS,
) -> list[Check]:
    """Everything `factory doctor` checks, without printing."""
    checks: list[Check] = []
    version = sys.version_info
    checks.append(Check("ok" if version >= (3, 11) else "fail", "python",
                        f"{version.major}.{version.minor}.{version.micro} (need 3.11+)"))

    if which("git"):
        checks.append(Check("ok", "git", probe(["git", "--version"])[1]))
    else:
        checks.append(Check("fail", "git", "not on PATH"))

    if config is None:
        try:
            config = cfg.load_config()
            checks.append(Check("ok", "config", f"loaded (FACTORY_HOME={cfg.factory_home()})"))
        except cfg.ConfigError as exc:
            checks.append(Check("fail", "config", str(exc)))
            return checks

    try:
        problems = cfg.family_problems(config)
    except cfg.ConfigError as exc:
        checks.append(Check("fail", "family split", str(exc)))
    else:
        if not problems:
            checks.append(Check("ok", "family split", "verify and review differ from build at every risk"))
        else:
            level = "fail" if config.get("family_split", "error") == "error" else "warn"
            checks.extend(Check(level, "family split", p) for p in problems)

    trackers = {(entry or {}).get("tracker", "github") for entry in (config.get("projects") or {}).values()}
    if which("gh"):
        code, out = probe(["gh", "auth", "status"])
        level = "ok" if code == 0 else ("fail" if "github" in trackers or not trackers else "warn")
        checks.append(Check(level, "gh auth", "logged in" if code == 0 else (out.splitlines() or ["not logged in"])[-1]))
    else:
        checks.append(Check("fail" if "github" in trackers or not trackers else "warn", "gh", "not on PATH"))

    used = {spec.get("agent") for spec in (config.get("steps") or {}).values()}
    for name, agent in sorted((config.get("agents") or {}).items()):
        binary = (agent.get("cmd") or ["?"])[0]
        path = which(binary)
        if path:
            checks.append(Check("ok", f"agent {name}", path))
        else:
            checks.append(Check("fail" if name in used else "warn", f"agent {name}", f"{binary} not on PATH"))

    for directory in skill_dirs:
        root = Path(directory).expanduser()
        missing = [s for s in PHASE_SKILLS if not (root / s / "SKILL.md").exists()]
        if missing:
            checks.append(Check("fail", f"skills {directory}", "missing " + ", ".join(missing)))
        else:
            checks.append(Check("ok", f"skills {directory}", f"{len(PHASE_SKILLS)} skills present"))

    wanted = str(os.environ.get("FACTORY_LAUNCHER") or config.get("launcher") or "auto")
    if wanted == "direct":
        checks.append(Check("ok", "launcher", "direct: agents run without a terminal (see them with factory logs)"))
    elif which("hc"):
        checks.append(Check("ok", "launcher", "hc: each step runs in a Herdr terminal you can attach to"))
    else:
        checks.append(Check("warn" if wanted == "hc" else "ok", "launcher",
                            "hc is not on PATH: agents run directly (see them with factory logs)"))

    guard = gitops.push_guard_source()
    checks.append(Check("ok" if guard else "warn", "push guard",
                        str(guard) if guard else "the sdlc-git pre-push hook was not found: nothing stops an agent "
                                                 "pushing to a base branch except branch protection"))

    notify = config.get("notify") or {}
    if notify.get("command"):
        binary = notify["command"] if isinstance(notify["command"], str) else str(notify["command"][0])
        found = which(binary)
        checks.append(Check("ok" if found else "fail", "notify", found or f"{binary} not on PATH"))
    else:
        checks.append(Check("ok", "notify", "no command set: you are told on the issue only"))

    for name in sorted(config.get("projects") or {}):
        try:
            path = cfg.project_path(config, name)
        except cfg.ConfigError as exc:
            checks.append(Check("fail", f"project {name}", str(exc)))
            continue
        ok = (path / ".git").exists()
        checks.append(Check("ok" if ok else "fail", f"project {name}", str(path) + ("" if ok else " is not a git checkout")))
    return checks


@command
def _register_doctor(sub: Subparsers) -> None:
    p = sub.add_parser("doctor", help="check this machine can run the factory")
    p.set_defaults(func=cmd_doctor)


def cmd_doctor(args: argparse.Namespace) -> int:
    """Print every check; exit 1 when any failed."""
    checks = doctor_checks()
    for check in checks:
        print(f"{check.status:<5} {check.name}: {check.detail}")
    return 1 if any(c.status == "fail" for c in checks) else 0


# ---------------------------------------------------------------- steps


@command
def _register_steps(sub: Subparsers) -> None:
    p = sub.add_parser("steps", help="show the agent, model and effort each step resolves to")
    p.add_argument("--project", help="apply this project's overrides")
    p.add_argument("--risk", default="medium", help="low, medium or high (default medium)")
    p.add_argument("--attempt", type=int, default=1, help="attempt number, for escalation (default 1)")
    p.set_defaults(func=cmd_steps)


def cmd_steps(args: argparse.Namespace) -> int:
    """Print the resolved table for every step."""
    config = cfg.load_config()
    if args.project:
        cfg.project_entry(config, args.project)
    rows = []
    for step in cfg.STEPS:
        choice = cfg.resolve_step(config, args.project, step, args.risk, args.attempt)
        rows.append([step, choice.agent, choice.model, choice.effort, choice.family])
    print(f"risk {cfg.normalize_risk(args.risk)}, attempt {args.attempt}"
          + (f", project {args.project}" if args.project else ""))
    print(table(["step", "agent", "model", "effort", "family"], rows))
    return 0


# ---------------------------------------------------------------- project


@command
def _register_project(sub: Subparsers) -> None:
    p = sub.add_parser("project", help="manage projects in $FACTORY_HOME/config.json")
    psub = p.add_subparsers(dest="project_command", metavar="<subcommand>")
    for register in PROJECT_COMMANDS:
        register(psub)
    p.set_defaults(func=lambda args: (p.print_help(), 2)[1])


@project_command
def _register_project_add(sub: Subparsers) -> None:
    p = sub.add_parser("add", help="add or update a project")
    p.add_argument("name")
    p.add_argument("--repo", required=True, help="owner/name")
    p.add_argument("--path", required=True, help="the project's main checkout")
    p.add_argument("--tracker", choices=("github", "local"), default="github")
    p.set_defaults(func=cmd_project_add)


@project_command
def _register_project_list(sub: Subparsers) -> None:
    p = sub.add_parser("list", help="list projects")
    p.set_defaults(func=cmd_project_list)


def cmd_project_add(args: argparse.Namespace) -> int:
    """Write the project entry into $FACTORY_HOME/config.json (keeping its other keys)."""
    data = cfg.load_user_config()
    projects = data.setdefault("projects", {})
    path = args.path if args.path.startswith("~") else str(Path(args.path).resolve())
    entry = dict(projects.get(args.name) or {})
    entry.update({"repo": args.repo, "path": path, "tracker": args.tracker})
    projects[args.name] = entry
    written = cfg.save_user_config(data)
    print(f"project {args.name}: {args.repo} at {path} ({args.tracker}) -> {written}")
    if not (Path(path).expanduser() / ".git").exists():
        print(f"warning: {path} is not a git checkout", file=sys.stderr)
    return 0


def cmd_project_list(args: argparse.Namespace) -> int:
    """Print the configured projects."""
    config = cfg.load_config()
    rows = []
    for name in sorted(config.get("projects") or {}):
        entry = cfg.project_entry(config, name)
        rows.append([name, entry.get("tracker", "github"), entry.get("repo", ""), entry.get("path", "")])
    if not rows:
        print("no projects (add one with: factory project add <name> --repo owner/name --path DIR)")
        return 0
    print(table(["project", "tracker", "repo", "path"], rows))
    return 0


# ---------------------------------------------------------------- run


@command
def _register_run(sub: Subparsers) -> None:
    p = sub.add_parser("run", help="drive one ticket in the foreground")
    p.add_argument("project")
    p.add_argument("issue", type=int, help="issue number")
    p.add_argument("--steps", type=int, default=None, help="stop after this many agent runs")
    p.set_defaults(func=cmd_run)


def cmd_run(args: argparse.Namespace) -> int:
    """Advance one ticket, printing one line per step and the outcome."""
    from factory.runner import RunContext, advance, make_ticket
    from factory.tracker import make_tracker

    config = cfg.load_config()
    cfg.check_family_split(config)
    tracker = make_tracker(config, args.project)
    ticket = make_ticket(config, args.project, args.issue, tracker)
    ctx = RunContext(config=config, ticket=ticket, tracker=tracker,
                     on_step=lambda step: print(step.line(), flush=True), max_steps=args.steps)
    outcome = advance(ctx)
    print(outcome.line())
    return EXIT_CODES.get(outcome.kind, 1)


# ---------------------------------------------------------------- ledger


@command
def _register_ledger(sub: Subparsers) -> None:
    p = sub.add_parser("ledger", help="show recorded runs and costs")
    p.add_argument("--project")
    p.add_argument("--ticket")
    p.add_argument("--json", action="store_true", help="print the raw records as JSON lines")
    p.set_defaults(func=cmd_ledger)


def cmd_ledger(args: argparse.Namespace) -> int:
    """Print ledger records, then cost per ticket and per project per UTC day."""
    records = ledger.filter_records(ledger.read_records(args.project), ticket=args.ticket)
    if args.json:
        for record in records:
            print(json.dumps(record))
        return 0
    if not records:
        print("no ledger records")
        return 0
    rows = [[r.get("at"), r.get("project"), r.get("ticket"), r.get("kind"), r.get("step"), r.get("attempt"),
             r.get("agent"), r.get("model"), r.get("effort"), r.get("result"),
             f"{float(r.get('cost_usd') or 0):.2f}", r.get("duration_s")] for r in records]
    print(table(["at", "project", "ticket", "kind", "step", "try", "agent", "model", "effort", "result",
                 "usd", "secs"], rows))
    print()
    per_ticket = sorted(ledger.cost_by_ticket(records).items())
    print(table(["project", "ticket", "usd"], [[p, t, f"{c:.2f}"] for (p, t), c in per_ticket]))
    print()
    per_day = sorted(ledger.cost_by_project_day(records).items())
    print(table(["project", "day", "usd"], [[p, d, f"{c:.2f}"] for (p, d), c in per_day]))
    return 0


# ---------------------------------------------------------------- serve


@command
def _register_serve(sub: Subparsers) -> None:
    p = sub.add_parser("serve", help="run the loops (and the hub) until stopped")
    p.add_argument("--no-hub", action="store_true", help="do not start the HTTP hub")
    p.add_argument("--once", action="store_true", help="run each loop once, wait for the work it started, exit")
    p.set_defaults(func=cmd_serve)


def cmd_serve(args: argparse.Namespace) -> int:
    """Run the daemon in the foreground; SIGTERM or SIGINT stops it gracefully (a second one kills the agents)."""
    from factory import launch
    from factory.board import Board
    from factory.daemon import SHUTDOWN_GRACE_S, Daemon
    from factory.hub import Hub, HubError, PeerPoller

    config = cfg.load_config()
    cfg.check_family_split(config)
    root = logging.getLogger()
    if root.level > logging.INFO:
        root.setLevel(logging.INFO)
    daemon = Daemon()
    hub = None
    if not args.no_hub and not args.once:
        peers = PeerPoller(config.get("machines") or {})
        try:
            hub = Hub(config, Board(daemon=daemon, peers=peers.entries), peers=peers)
            hub.start()
        except (HubError, OSError) as exc:
            print(f"factory: hub: {exc}", file=sys.stderr)
            daemon.close()
            return 1
        print(f"board: {hub.url}", flush=True)

    signals = {"count": 0}

    def on_signal(signum: int, _frame: Any) -> None:
        signals["count"] += 1
        if signals["count"] == 1:
            logging.getLogger("factory").warning(
                "stopping: nothing new starts; running steps get %.0fs to finish (signal again to kill them)",
                SHUTDOWN_GRACE_S)
            daemon.request_stop()
        else:
            launch.terminate_all(grace_s=1.0)

    previous = {}
    if threading.current_thread() is threading.main_thread():
        for sig in (signal.SIGTERM, signal.SIGINT):
            previous[sig] = signal.signal(sig, on_signal)
    try:
        daemon.serve(once=args.once)
    finally:
        if hub is not None:
            hub.stop()
        for sig, handler in previous.items():
            signal.signal(sig, handler)
    return 0


# ---------------------------------------------------------------- status


@command
def _register_status(sub: Subparsers) -> None:
    p = sub.add_parser("status", help="what runs, what waits, and what needs you")
    p.add_argument("--json", action="store_true", help="print the board JSON")
    p.set_defaults(func=cmd_status)


def _factory_state(board: dict[str, Any], online: bool) -> str:
    f = board.get("factory") or {}
    cost, budget = float(f.get("day_cost_usd") or 0), f.get("day_budget_usd")
    if f.get("breaker"):
        state = f"breaker tripped: {f['breaker'].get('reason')} (factory resume clears it)"
    elif f.get("paused"):
        state = "paused (factory resume)"
    elif budget and cost >= float(budget):
        state = "draining: day budget spent"
    else:
        state = "running" if online else "no daemon running here (factory serve)"
    spend = f"today ${cost:.2f}" + (f" of ${float(budget):.2f}" if budget else "")
    return f"factory on {board.get('machine')}: {state}; {spend}"


def format_status(board: dict[str, Any]) -> str:
    """The compact text board `factory status` prints."""
    machines = board.get("machines") or []
    me = next((m for m in machines if m.get("self")), {})
    lines = [_factory_state(board, me.get("state") == "online")]
    tickets = board.get("tickets") or []
    counts = {c: sum(1 for t in tickets if t.get("column") == c) for c in board.get("columns") or []}
    lines.append("  ".join(f"{c} {n}" for c, n in counts.items()))
    for machine in machines:
        running = machine.get("running") or []
        slots = machine.get("slots") or {}
        who = "here" if machine.get("self") else f"on {machine.get('name')} ({machine.get('state')})"
        if not running and not machine.get("self"):
            continue
        lines += ["", f"running {who}: {slots.get('used', len(running))}/{slots.get('max', '?')}"]
        for r in running:
            lines.append(f"  {r.get('project')} {r.get('ticket')} {r.get('step') or '-'}  {r.get('agent') or '-'} "
                         f"{r.get('model') or '-'}  since {r.get('started_at') or '?'}")
    waiting = [t for t in tickets if t.get("column") == "needs_you" or t.get("status") == "needs-info"]
    lines += ["", f"needs you: {len(waiting)}"]
    for t in waiting:
        reason = t.get("parked_reason") or t.get("status")
        lines.append(f"  {t.get('project')} {t.get('id')} \"{t.get('title') or ''}\": {reason}")
        questions = t.get("questions") or []
        for q in questions:
            rec = f" (recommended: {q['recommendation']})" if q.get("recommendation") else ""
            lines.append(f"    {q.get('id')}: {q.get('question')}{rec}")
        if not questions and t.get("summary"):
            lines.append(f"    {t['summary']}")
        lines.append(f"    {t.get('issue_url') or 'local issue #' + str(t.get('issue'))}")
    return "\n".join(lines)


def cmd_status(args: argparse.Namespace) -> int:
    """Build the board (fetching only when no daemon is running here) and print it."""
    from factory import daemon as daemon_mod
    from factory.board import Board

    config = cfg.load_config()
    state = daemon_mod.read_state(cfg.host_name(config))
    board = Board(config, fetch=not (state and state.get("alive"))).build()
    print(json.dumps(board, indent=2) if args.json else format_status(board))
    return 0


# ---------------------------------------------------------------- add, approve


@command
def _register_add(sub: Subparsers) -> None:
    p = sub.add_parser("add", help="file an idea as an issue with the queue label")
    p.add_argument("idea", help="the idea, used verbatim as the issue body")
    p.add_argument("--project", required=True)
    p.add_argument("--title", help="issue title (default: the idea's first line)")
    p.set_defaults(func=cmd_add)


def idea_title(idea: str, limit: int = 80) -> str:
    """The first non-empty line of an idea, shortened to `limit` characters."""
    first = next((line.strip() for line in idea.splitlines() if line.strip()), "Idea")
    return first if len(first) <= limit else first[: limit - 3].rstrip() + "..."


def cmd_add(args: argparse.Namespace) -> int:
    """Create the issue and print its URL."""
    from factory.tracker import make_tracker

    config = cfg.load_config()
    labels = cfg.effective_config(config, args.project)["labels"]
    tracker = make_tracker(config, args.project)
    if not args.idea.strip():
        print("factory: the idea is empty", file=sys.stderr)
        return 1
    issue = tracker.create_issue(args.title or idea_title(args.idea), args.idea, [labels["queue"]])
    print(issue.url or f"{tracker.ticket_ref(issue.number)}: {tracker.describe(issue.number)}")
    return 0


@command
def _register_approve(sub: Subparsers) -> None:
    p = sub.add_parser("approve", help="answer a parked ticket on its issue (default text: approved)")
    p.add_argument("project")
    p.add_argument("issue", type=int)
    p.add_argument("text", nargs="*", help="the answer, posted verbatim (default: approved)")
    p.set_defaults(func=cmd_approve)


def cmd_approve(args: argparse.Namespace) -> int:
    """Post the answer as an unmarked comment, so the factory relays it as the human's words."""
    from factory.runner import FACTORY_MARK
    from factory.tracker import make_tracker

    config = cfg.load_config()
    tracker = make_tracker(config, args.project)
    text = " ".join(args.text) if args.text else "approved"
    if FACTORY_MARK in text:
        print("factory: the answer contains a factory marker and would not be read as an answer", file=sys.stderr)
        return 1
    tracker.comment(args.issue, text)
    print(f"answered {tracker.ticket_ref(args.issue)} as {tracker.operator() or 'the operator'}: {text}")
    return 0


# ---------------------------------------------------------------- logs, events


def _ticket_logs(project: str, ticket_id: str, step: str | None = None) -> list[Path]:
    """A ticket's run logs, oldest first (optionally of one step)."""
    directory = cfg.ticket_log_dir(project, ticket_id)
    found = []
    for path in directory.glob("*.log") if directory.exists() else []:
        match = re.match(r"(\d+)-(.+)\.log$", path.name)
        if match and (step is None or match.group(2) == step):
            found.append((int(match.group(1)), path))
    return [path for _, path in sorted(found)]


@command
def _register_logs(sub: Subparsers) -> None:
    p = sub.add_parser("logs", help="show what an agent did in a step, live with --follow")
    p.add_argument("project")
    p.add_argument("issue", type=int)
    p.add_argument("--step", help="a step name (default: the latest run of any step)")
    p.add_argument("--follow", "-f", action="store_true", help="keep printing as the run goes on")
    p.add_argument("--raw", action="store_true", help="print the log as the agent wrote it")
    p.add_argument("--list", action="store_true", help="list the ticket's logs instead")
    p.set_defaults(func=cmd_logs)


def cmd_logs(args: argparse.Namespace) -> int:
    """Print the latest run log of a ticket, rendered for reading."""
    from factory.render import LineRenderer
    from factory.tracker import make_tracker

    config = cfg.load_config()
    ticket_id = make_tracker(config, args.project).ticket_id(args.issue)
    logs = _ticket_logs(args.project, ticket_id, args.step)
    if not logs:
        print(f"factory: no logs for {args.project} {ticket_id} on this machine", file=sys.stderr)
        return 1
    if args.list:
        for path in logs:
            print(path)
        return 0
    path = logs[-1]
    print(f"# {path}", flush=True)

    def out(text: str) -> None:
        sys.stdout.write(text)
        sys.stdout.flush()

    renderer = LineRenderer(lambda line: out(line + "\n"))
    fh = path.open("rb")
    try:
        while True:
            chunk = fh.read(65536)
            if chunk:
                out(chunk.decode("utf-8", errors="replace")) if args.raw else renderer.feed(chunk)
                continue
            if not args.follow:
                break
            newer = _ticket_logs(args.project, ticket_id, args.step)
            if newer and newer[-1] != path:  # the ticket's next run started: move on to it
                renderer.close()
                fh.close()
                path = newer[-1]
                fh = path.open("rb")
                print(f"# {path}", flush=True)
                continue
            time.sleep(0.5)
    finally:
        fh.close()
    renderer.close()
    return 0


@command
def _register_events(sub: Subparsers) -> None:
    p = sub.add_parser("events", help="what happened, one line per event (--follow to keep watching)")
    p.add_argument("-n", type=int, default=20, help="how many past events to print first (default 20)")
    p.add_argument("--follow", "-f", action="store_true", help="keep printing new events")
    p.add_argument("--json", action="store_true", help="print each event as JSON")
    p.set_defaults(func=cmd_events)


def cmd_events(args: argparse.Namespace) -> int:
    """Print recent events, then follow the stream when asked. An agent session can watch this to keep you posted."""
    from factory import events

    def show(record: dict[str, Any]) -> None:
        if args.json:
            print(json.dumps(record, sort_keys=True), flush=True)
        else:
            print(f"{record.get('at', '')}  {record.get('message') or events.message(record)}", flush=True)

    for record in events.read(args.n) if args.n > 0 else []:
        show(record)
    if args.follow:
        for record in events.follow():
            show(record)
    return 0


@command
def _register_exec(sub: Subparsers) -> None:
    p = sub.add_parser("_exec")  # internal: what a Herdr terminal runs for one step
    p.add_argument("spec")
    p.set_defaults(func=lambda args: __import__("factory.launch", fromlist=["exec_main"]).exec_main(args.spec))


# ---------------------------------------------------------------- pause, resume


@command
def _register_pause(sub: Subparsers) -> None:
    p = sub.add_parser("pause", help="start nothing new (running steps finish)")
    p.set_defaults(func=cmd_pause)


@command
def _register_resume(sub: Subparsers) -> None:
    p = sub.add_parser("resume", help="lift the pause and clear the breaker")
    p.set_defaults(func=cmd_resume)


def cmd_pause(args: argparse.Namespace) -> int:
    """Write the pause file."""
    from factory import daemon as daemon_mod

    daemon_mod.pause()
    print(f"paused: dispatch starts nothing new ({daemon_mod.pause_path()})")
    return 0


def cmd_resume(args: argparse.Namespace) -> int:
    """Remove the pause file and the breaker."""
    from factory import daemon as daemon_mod

    cleared = daemon_mod.resume()
    done = []
    if cleared["paused"]:
        done.append("pause lifted")
    if cleared["breaker"]:
        done.append(f"breaker cleared ({cleared['breaker']['reason']})")
    print("; ".join(done) if done else "nothing to resume: not paused, breaker not tripped")
    return 0


# ---------------------------------------------------------------- project init

FACTORY_GATES = {"define": "human", "merge": "auto"}
DEFAULT_REPO_LIMITS = {"max_attempts": 3, "stale_minutes": 30, "run_minutes": 90}
CHECK_NAMES = {"typecheck": ("typecheck", "type-check", "check-types", "tsc"), "lint": ("lint",),
               "test": ("test",), "build": ("build",)}


def _package_json_commands(root: Path) -> dict[str, str]:
    path = root / "package.json"
    if not path.exists():
        return {}
    try:
        scripts = (json.loads(path.read_text(encoding="utf-8")) or {}).get("scripts") or {}
    except (ValueError, AttributeError):
        return {}
    if (root / "pnpm-lock.yaml").exists():
        manager, run, install = "pnpm", "pnpm", "pnpm install"
    elif (root / "yarn.lock").exists():
        manager, run, install = "yarn", "yarn", "yarn install"
    elif (root / "bun.lockb").exists() or (root / "bun.lock").exists():
        manager, run, install = "bun", "bun run", "bun install"
    else:
        manager, run = "npm", "npm run"
        install = "npm ci" if (root / "package-lock.json").exists() else "npm install"
    found = {"install": install}
    for key, names in CHECK_NAMES.items():
        for name in names:
            script = scripts.get(name)
            if not isinstance(script, str) or not script.strip():
                continue
            if name == "test" and "no test specified" in script:
                continue
            found[key] = "npm test" if (manager == "npm" and name == "test") else f"{run} {name}"
            break
    return found


def _makefile_commands(root: Path) -> dict[str, str]:
    for name in ("GNUmakefile", "makefile", "Makefile"):
        path = root / name
        if path.exists():
            text = path.read_text(encoding="utf-8", errors="replace")
            break
    else:
        return {}
    targets = set(re.findall(r"^([A-Za-z0-9][A-Za-z0-9_.-]*)\s*:(?!=)", text, re.MULTILINE))
    found = {}
    for key, names in CHECK_NAMES.items():
        hit = next((n for n in names if n in targets), None)
        if hit:
            found[key] = f"make {hit}"
    return found


def _pyproject_commands(root: Path) -> dict[str, str]:
    path = root / "pyproject.toml"
    if not path.exists():
        return {}
    try:
        data = tomllib.loads(path.read_text(encoding="utf-8"))
    except (tomllib.TOMLDecodeError, UnicodeDecodeError):
        return {}
    tool = data.get("tool") or {}
    found = {}
    if "mypy" in tool:
        found["typecheck"] = "mypy ."
    elif "pyright" in tool:
        found["typecheck"] = "pyright"
    if "ruff" in tool:
        found["lint"] = "ruff check ."
    if "pytest" in tool:
        found["test"] = "python3 -m pytest"
    return found


def detect_commands(root: Path) -> dict[str, str]:
    """Commands from obvious sources only: package.json scripts, then Makefile targets, then pyproject tools."""
    found: dict[str, str] = {}
    for source in (_package_json_commands, _makefile_commands, _pyproject_commands):
        for key, value in source(root).items():
            found.setdefault(key, value)
    order = ("install", "typecheck", "lint", "test", "build")
    return {key: found[key] for key in order if key in found}


def initial_repo_config(root: Path, base: str, tracker_kind: str) -> dict[str, Any]:
    """The docs/sdlc/config.json `project init` writes when the repo has none."""
    return {"base_branch": base, "artifact_dir": "docs/sdlc", "tracker": tracker_kind,
            "commands": detect_commands(root), "gates": dict(FACTORY_GATES), "limits": dict(DEFAULT_REPO_LIMITS)}


@project_command
def _register_project_init(sub: Subparsers) -> None:
    p = sub.add_parser("init", help="create the labels and, if missing, docs/sdlc/config.json")
    p.add_argument("name")
    p.set_defaults(func=cmd_project_init)


def cmd_project_init(args: argparse.Namespace) -> int:
    """Ensure labels; write docs/sdlc/config.json when absent, else compare its gates. Never commits."""
    from factory.gate import REPO_CONFIG
    from factory.tracker import make_tracker

    config = cfg.load_config()
    entry = cfg.project_entry(config, args.name)
    labels = cfg.effective_config(config, args.name)["labels"]
    tracker = make_tracker(config, args.name)
    tracker.ensure_labels(list(labels.values()))
    print(f"labels: {', '.join(labels.values())}")
    checkout = cfg.project_path(config, args.name)
    if not (checkout / ".git").exists():
        print(f"factory: {checkout} is not a git checkout", file=sys.stderr)
        return 1
    base = entry.get("base") or gitops.base_branch(checkout)
    path = checkout / REPO_CONFIG
    text = path.read_text(encoding="utf-8") if path.exists() else gitops.show_file(
        checkout, gitops.branch_ref(checkout, base), REPO_CONFIG)
    if text is None:
        data = initial_repo_config(checkout, base, str(entry.get("tracker", "github")))
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
        found = ", ".join(f"{k}: {v}" for k, v in data["commands"].items()) or "none found"
        missing = [k for k in ("typecheck", "lint", "test") if k not in data["commands"]]
        print(f"wrote {path}")
        print(f"commands: {found}")
        if missing:
            print(f"no command found for: {', '.join(missing)} (the gate skips what is not listed)")
        print(f"\nThe gate reads this file from origin/{base}, so land it there yourself:\n")
        print(f"  cd {checkout}")
        print(f"  git switch {base}")
        print(f"  git add {REPO_CONFIG}")
        print("  git commit -m 'chore(sdlc): add the factory config'")
        if gitops.has_remote(checkout):
            print(f"  SDLC_ALLOW_PUSH=1 git push origin {base}")
            print("\n(SDLC_ALLOW_PUSH=1 lets this one push past the push guard, which otherwise refuses a push\n"
                  "to the base branch from this clone.)")
        return 0
    try:
        current = json.loads(text)
    except ValueError as exc:
        print(f"factory: {REPO_CONFIG} is not valid JSON: {exc}", file=sys.stderr)
        return 1
    if not isinstance(current, dict):
        print(f"factory: {REPO_CONFIG} is not a JSON object", file=sys.stderr)
        return 1
    where = str(path) if path.exists() else f"origin/{base}:{REPO_CONFIG}"
    if current.get("gates") == FACTORY_GATES:
        print(f"{where} exists; its gates match the factory's ({json.dumps(FACTORY_GATES)})")
        return 0
    wanted = dict(current, gates=dict(FACTORY_GATES))
    diff = difflib.unified_diff(json.dumps(current, indent=2).splitlines(keepends=True),
                                json.dumps(wanted, indent=2).splitlines(keepends=True),
                                fromfile=f"a/{REPO_CONFIG}", tofile=f"b/{REPO_CONFIG}")
    print(f"{where} exists, but its gates are {json.dumps(current.get('gates'))}; "
          f"the factory expects {json.dumps(FACTORY_GATES)}. Apply this on {base} if you agree:\n")
    print("".join(diff), end="")
    return 1


# ---------------------------------------------------------------- service


@command
def _register_service(sub: Subparsers) -> None:
    p = sub.add_parser("service", help="print (or --install) a launchd / systemd unit that runs factory serve")
    p.add_argument("--install", action="store_true", help="write the unit file and print how to load it")
    p.set_defaults(func=cmd_service)


def cmd_service(args: argparse.Namespace) -> int:
    """Print the unit, or write it and print the command that loads it."""
    from factory import service

    unit = service.service_file()
    if not args.install:
        print(unit.content, end="")
        print(f"\n# factory service --install writes this to {unit.path}", file=sys.stderr)
        return 0
    service.install(unit)
    print(f"wrote {unit.path}")
    print("load it with:")
    print(f"  {unit.load_command}")
    if unit.notes:
        print(unit.notes)
    return 0


# ---------------------------------------------------------------- takeover


@command
def _register_takeover(sub: Subparsers) -> None:
    p = sub.add_parser("takeover", help="make this machine the owner of a ticket (pushes factory.json)")
    p.add_argument("project")
    p.add_argument("issue", type=int)
    p.set_defaults(func=cmd_takeover)


def cmd_takeover(args: argparse.Namespace) -> int:
    """Push a commit that sets `owner_host` in factory.json to this host (a normal fast-forward push)."""
    from factory import status as st
    from factory.runner import make_ticket
    from factory.tracker import make_tracker

    config = cfg.load_config()
    host = cfg.host_name(config)
    tracker = make_tracker(config, args.project)
    ticket = make_ticket(config, args.project, args.issue, tracker)
    gitops.fetch(ticket.checkout)
    rel = f"{ticket.dir_rel}/factory.json"
    if gitops.read_branch_file(ticket.checkout, ticket.ticket_id, rel) is None:
        print(f"factory: {ticket.ticket_id} has no factory.json on its branch (not triaged by the factory?)",
              file=sys.stderr)
        return 1
    gitops.ensure_worktree(ticket.checkout, ticket.ticket_id, ticket.base)
    gitops.sync(ticket.worktree, ticket.ticket_id)
    path = ticket.worktree / rel
    meta = json.loads(path.read_text(encoding="utf-8"))
    previous = meta.get("owner_host")
    if previous == host:
        print(f"{ticket.ticket_ref} is already owned by {host}")
        return 0
    meta["owner_host"] = host
    path.write_text(json.dumps(meta, indent=2) + "\n", encoding="utf-8")
    before = gitops.head(ticket.worktree)
    gitops.commit_files(ticket.worktree, [rel], f"chore(sdlc): takeover {ticket.ticket_id}")
    pushed = gitops.push(ticket.worktree, ticket.ticket_id)
    if not pushed.ok:
        gitops.reset_keep(ticket.worktree, before)
        print(f"factory: push failed ({pushed.message}); nothing changed, try again", file=sys.stderr)
        return 3 if pushed.rejected else 1
    print(f"{ticket.ticket_ref}: owner_host {previous} -> {host}")
    status = st.read_status(ticket.worktree, ticket.ticket_id)
    if status and status.get("status") == "running" and not st.is_stale(status):
        run = status.get("run") or {}
        print(f"note: {run.get('host', 'another host')} may still be running {status.get('phase')}; "
              "this machine waits until that run ends or its heartbeat goes stale")
    return 0


# ---------------------------------------------------------------- main


def build_parser() -> argparse.ArgumentParser:
    """The argument parser with every registered subcommand."""
    parser = argparse.ArgumentParser(prog="factory", description="Turn labeled issues into merged pull requests.")
    parser.add_argument("--version", action="version", version=f"factory {__version__}")
    parser.add_argument("-v", "--verbose", action="count", default=0, help="more logging (-vv for debug)")
    sub = parser.add_subparsers(dest="command", metavar="<command>")
    for register in COMMANDS:
        register(sub)
    return parser


def main(argv: list[str] | None = None) -> int:
    """Run the factory command; returns the exit code."""
    parser = build_parser()
    args = parser.parse_args(argv)
    level = logging.WARNING - 10 * min(args.verbose, 2)
    logging.basicConfig(level=level, format="%(levelname)s %(name)s: %(message)s")
    func = getattr(args, "func", None)
    if func is None:
        parser.print_help()
        return 2
    try:
        return int(func(args) or 0)
    except (cfg.ConfigError, TrackerError, gitops.GitError) as exc:
        print(f"factory: {exc}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        return 130
    except BrokenPipeError:
        os._exit(0)
