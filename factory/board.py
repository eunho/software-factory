"""Build the board JSON (DESIGN.md "Board JSON") from git, the tracker, the ledger and the daemon's state.

Reads are cached per project: branch tips for a few seconds (and each branch's
files for as long as its tip does not move), tracker listings for longer, a
merged pull request for good. Inside `factory serve` the board reuses the
daemon's own fetch and queue listing; on its own (`factory status`) it fetches
once and reads `state/daemon.json` for what a live daemon is doing.
"""
from __future__ import annotations

import json
import logging
import re
import shutil
import threading
import time
from dataclasses import dataclass
from datetime import datetime, timedelta
from pathlib import Path
from typing import Any, Callable

from factory import __version__, gitops, ledger
from factory import config as cfg
from factory import daemon as daemon_mod
from factory import gate as gate_mod
from factory import status as st
from factory.render import render_text
from factory.timeutil import iso, parse_time, utc_now
from factory.tracker import Issue, PullRequest, Tracker, TrackerError, make_tracker
from factory.triage import title_from_ticket_md

log = logging.getLogger(__name__)

COLUMNS = ["queue", "define", "plan", "build", "verify", "review", "ship", "needs_you", "done"]
STATUSES = ("queued", "triage", "needs-info", "rejected", "running", "pass", "fail", "blocked", "merged")
DONE_DAYS = 7  # merged and rejected tickets stay on the board this long
GIT_TTL_S = 5.0
TRACKER_TTL_S = 30.0
PR_TTL_S = 60.0
ISSUE_TTL_S = 600.0
AGENTS_TTL_S = 60.0
BOARD_TTL_S = 1.0
ARTIFACT_ORDER = ("ticket.md", "spec.md", "answers.md", "plan.md", "build.md", "verify.md", "review.md", "ship.md",
                  "decisions.tsv")
HIDDEN_FILES = ("status.json", "factory.json")
ARTIFACT_NAME_RE = re.compile(r"^(?:evidence/)?[A-Za-z0-9][A-Za-z0-9._-]{0,127}$")
RUN_KINDS = ("run", "triage", "answer")
# A pseudo-artifact: what the agent of the ticket's latest run on this machine is doing (see `Board.live_log`).
LIVE_LOG = "live.log"
LIVE_LOG_BYTES = 200_000
STEP_FIELDS = ledger.STEP_FIELDS
TRIAGE_WAITING = ("needs-info", "invalid", "error", "timeout")


def valid_artifact_name(name: Any) -> bool:
    """A plain file name, or `evidence/<file>`: letters, digits, `.`, `_`, `-`, starting with a letter or digit."""
    return isinstance(name, str) and bool(ARTIFACT_NAME_RE.fullmatch(name))


def order_artifacts(names: list[str]) -> list[str]:
    """The phase artifacts in cycle order, then other files, then evidence; status.json and factory.json left out."""
    shown = [n for n in names if n not in HIDDEN_FILES and valid_artifact_name(n)]
    known = [n for n in ARTIFACT_ORDER if n in shown]
    rest = sorted(n for n in shown if n not in ARTIFACT_ORDER and not n.startswith("evidence/"))
    evidence = sorted(n for n in shown if n.startswith("evidence/"))
    return known + rest + evidence


# ---------------------------------------------------------------- per-ticket rules (pure)


def waiting_labels(labels: dict[str, str]) -> set[str]:
    """The labels that mean an issue waits for a person: the operator's, or the reporter's."""
    return {labels[key] for key in ("needs_you", "needs_info") if labels.get(key)}


def human_reason(status: dict[str, Any], max_attempts: int) -> str:
    """Why a `next: human` status waits: `spec-approval`, `question` or `attempt-cap`."""
    phase = status.get("phase")
    if phase == "define":
        return "spec-approval"
    if not st.questions(status) and status.get("status") == "blocked" and st.attempts(status, str(phase)) >= max_attempts:
        return "attempt-cap"
    return "question"


def derived_park_reason(status: dict[str, Any] | None, issue_labels: list[str] | None, labels: dict[str, str],
                        cost_usd: float, ticket_budget: float, max_attempts: int) -> str | None:
    """Without the daemon's memory: why a ticket most likely waits (status `next: human`, or a needs-you label)."""
    if status and status.get("next") == "human":
        return human_reason(status, max_attempts)
    if not issue_labels or not waiting_labels(labels) & set(issue_labels):
        return None
    status = status or {}
    if status.get("next") == "done":
        return "merge"
    phase = str(status.get("next") if status.get("next") in st.PHASES else status.get("phase") or "")
    if phase and st.attempts(status, phase) >= max_attempts:
        return "attempt-cap"
    if ticket_budget and cost_usd >= ticket_budget:
        return "budget"
    return "error"


def board_questions(status: dict[str, Any] | None) -> list[dict[str, Any]]:
    """status.json questions as `{id, question, recommendation, why_human}`."""
    return [{"id": q.get("id"), "question": q.get("question"), "recommendation": q.get("recommendation"),
             "why_human": q.get("why_human")} for q in st.questions(status)]


def triage_questions(questions: list[Any]) -> list[dict[str, Any]]:
    """Triage's question strings as board questions `t1`, `t2`, ..."""
    return [{"id": f"t{i}", "question": str(q), "recommendation": None, "why_human": None}
            for i, q in enumerate(questions or [], 1)]


def board_findings(status: dict[str, Any] | None) -> list[dict[str, Any]]:
    """Every finding in status.json as `{id, severity, title, open}`."""
    return [{"id": f.get("id"), "severity": f.get("severity"), "title": f.get("title"), "open": bool(f.get("open"))}
            for f in (status or {}).get("findings") or [] if isinstance(f, dict)]


def _run_entry(status: dict[str, Any] | None) -> dict[str, Any] | None:
    run = (status or {}).get("run")
    if not isinstance(run, dict):
        return None
    return {k: run.get(k) for k in ("agent", "model", "host", "started_at", "heartbeat_at")}


@dataclass
class LedgerView:
    """One ticket's numbers from the ledger."""

    cost_usd: float = 0.0
    elapsed_s: float = 0.0
    steps: list[dict[str, Any]] | None = None
    last_triage: dict[str, Any] | None = None


def ledger_views(records: list[dict[str, Any]]) -> dict[tuple[str, str], LedgerView]:
    """Cost, summed run durations, run history and the last triage record, per (project, ticket)."""
    views: dict[tuple[str, str], LedgerView] = {}
    for r in records:
        if not r.get("ticket"):
            continue
        view = views.setdefault((str(r.get("project")), str(r["ticket"])), LedgerView(steps=[]))
        try:
            view.cost_usd += float(r.get("cost_usd") or 0)
        except (TypeError, ValueError):
            pass
        if r.get("kind") in RUN_KINDS:
            try:
                view.elapsed_s += float(r.get("duration_s") or 0)
            except (TypeError, ValueError):
                pass
            assert view.steps is not None
            view.steps.append({k: r.get(k) for k in STEP_FIELDS})
        if r.get("kind") == "triage":
            view.last_triage = r
    return views


def branch_ticket(
    *, project: str, ticket_id: str, issue: int, issue_url: str | None, title: str | None,
    status: dict[str, Any] | None, meta: dict[str, Any] | None, artifacts: list[str], updated_at: str | None,
    view: LedgerView, running: dict[str, Any] | None, parked_reason: str | None, pr: PullRequest | None,
    issue_labels: list[str] | None, labels: dict[str, str], max_attempts: int, stale_minutes: float,
    ticket_budget: float, now: datetime,
) -> dict[str, Any]:
    """The board entry of a ticket that has a branch (DESIGN.md "Board JSON" column rules)."""
    meta = meta or {}
    phase = status.get("phase") if status else None
    raw = status.get("status") if status else None
    nxt = status.get("next") if status else None
    # A retro runs beside a finished or parked ticket; it is not work on the ticket itself.
    ours = running is not None and running.get("step") != "retro"
    live = ours or (raw == "running" and not st.is_stale(status, stale_minutes, now))
    live_step = (running or {}).get("step") if ours else (phase if live else None)
    live_step = "build" if live_step == "gate" else live_step
    merged = bool(pr and pr.merged) or bool(issue_labels and labels["done"] in issue_labels)
    if live:
        parked_reason = None
    elif parked_reason is None:
        parked_reason = derived_park_reason(status, issue_labels, labels, view.cost_usd, ticket_budget, max_attempts)

    state = raw if isinstance(raw, str) and raw else "queued"
    if status is None:
        column = live_step if live_step in st.PHASES else ("needs_you" if parked_reason else "define")
        state = "queued"
    elif nxt == "done" and phase == "ship" and merged:
        column, state, parked_reason = "done", "merged", None
    elif nxt == "done" and phase == "define":
        column, parked_reason = "done", None
    elif live and live_step in st.PHASES:
        column = str(live_step)
    elif nxt == "done":
        column, parked_reason = "needs_you", parked_reason or "merge"
    elif nxt == "human":
        column, parked_reason = "needs_you", parked_reason or human_reason(status, max_attempts)
    elif parked_reason:
        column = "needs_you"
    elif raw == "running":
        column = phase if phase in st.PHASES else "define"
    elif nxt in st.PHASES:
        column = str(nxt)
    else:
        column = phase if phase in st.PHASES else "define"

    return {
        "id": ticket_id, "project": project, "issue": issue, "issue_url": issue_url,
        "pr_url": pr.url if pr else None, "title": title,
        "column": column, "phase": phase, "status": state, "next": nxt,
        "live": live, "parked_reason": parked_reason if column == "needs_you" else None,
        "risk": meta.get("risk"), "surfaces": list(meta.get("surfaces") or []),
        "sensitive": list(meta.get("sensitive") or []),
        "summary": (status or {}).get("summary"), "owner_host": meta.get("owner_host"),
        "attempts": dict((status or {}).get("attempts") or {}), "max_attempts": max_attempts,
        "run": _run_entry(status),
        "findings_open": st.open_findings_count(status), "findings": board_findings(status),
        "questions": board_questions(status),
        "cost_usd": round(view.cost_usd, 4), "elapsed_s": round(view.elapsed_s),
        "updated_at": updated_at, "steps": list(view.steps or []), "artifacts": artifacts,
    }


def queue_ticket(
    *, project: str, ticket_id: str, issue: Issue, issue_url: str | None, view: LedgerView,
    running: dict[str, Any] | None, host: str, labels: dict[str, str], max_attempts: int, now: datetime,
) -> dict[str, Any]:
    """The board entry of a queued issue with no ticket branch: `queued`, `triage` or `needs-info`."""
    state, summary, questions, run = "queued", None, [], None
    last = view.last_triage
    if running is not None:
        state = "triage"
        run = {"agent": running.get("agent"), "model": running.get("model"), "host": host,
               "started_at": running.get("started_at"), "heartbeat_at": iso(now)}
    elif waiting_labels(labels) & set(issue.labels) and last and last.get("result") in TRIAGE_WAITING:
        state = "needs-info"
        summary = last.get("note") or None
        questions = triage_questions(last.get("questions") or [])
    return {
        "id": ticket_id, "project": project, "issue": issue.number, "issue_url": issue_url, "pr_url": None,
        "title": issue.title, "column": "queue", "phase": None, "status": state, "next": None,
        "live": running is not None, "parked_reason": None, "risk": None, "surfaces": [], "sensitive": [],
        "summary": summary, "owner_host": None, "attempts": {}, "max_attempts": max_attempts, "run": run,
        "findings_open": 0, "findings": [], "questions": questions,
        "cost_usd": round(view.cost_usd, 4), "elapsed_s": round(view.elapsed_s),
        "updated_at": issue.updated_at or None, "steps": list(view.steps or []), "artifacts": [],
    }


def rejected_ticket(*, project: str, ticket_id: str, issue: int, issue_url: str | None, title: str | None,
                    view: LedgerView, max_attempts: int) -> dict[str, Any]:
    """The board entry of an issue triage rejected."""
    last = view.last_triage or {}
    return {
        "id": ticket_id, "project": project, "issue": issue, "issue_url": issue_url, "pr_url": None,
        "title": title, "column": "done", "phase": None, "status": "rejected", "next": None, "live": False,
        "parked_reason": None, "risk": None, "surfaces": [], "sensitive": [], "summary": last.get("note") or None,
        "owner_host": None, "attempts": {}, "max_attempts": max_attempts, "run": None, "findings_open": 0,
        "findings": [], "questions": [], "cost_usd": round(view.cost_usd, 4), "elapsed_s": round(view.elapsed_s),
        "updated_at": last.get("at"), "steps": list(view.steps or []), "artifacts": [],
    }


# ---------------------------------------------------------------- the builder


@dataclass
class BranchData:
    """What the board needs from one ticket branch tip."""

    status: dict[str, Any] | None
    meta: dict[str, Any] | None
    title: str | None
    artifacts: list[str]
    committed_at: str


@dataclass
class ProjectGit:
    """One project's ticket branches and base-branch limits, as of `at`."""

    at: float
    branches: dict[str, BranchData]
    max_attempts: int
    stale_minutes: float


def _parse(text: str | None) -> dict[str, Any] | None:
    if not text:
        return None
    try:
        data = json.loads(text)
    except ValueError:
        return None
    return data if isinstance(data, dict) else None


class Board:
    """Builds the board; safe to call from several hub threads (one build at a time)."""

    def __init__(self, config: dict[str, Any] | None = None, *, daemon: Any = None, host: str | None = None,
                 fetch: bool = False, peers: Callable[[], list[dict[str, Any]]] | None = None,
                 clock: Callable[[], float] = time.monotonic):
        self._config = config
        self.daemon = daemon
        self.host = host or (daemon.host if daemon is not None else cfg.host_name(self.config))
        self.fetch = fetch
        self.peers = peers
        self.clock = clock
        self._lock = threading.RLock()
        self._git: dict[str, ProjectGit] = {}
        self._branch_cache: dict[tuple[str, str], tuple[str, BranchData | None]] = {}
        self._limits_cache: dict[str, tuple[str | None, int, float]] = {}
        self._queue_cache: dict[str, tuple[float, list[Issue]]] = {}
        self._pr_cache: dict[tuple[str, str], tuple[float, PullRequest | None]] = {}
        self._issue_cache: dict[tuple[str, int], tuple[float, Issue | None]] = {}
        self._trackers: dict[str, Tracker] = {}
        self._records_key: tuple | None = None
        self._records: list[dict[str, Any]] = []
        self._agents: tuple[float, dict[str, bool]] | None = None
        self._board: tuple[float, dict[str, Any]] | None = None

    @property
    def config(self) -> dict[str, Any]:
        """The daemon's live config, else the one given, else the config on disk."""
        if self.daemon is not None:
            return self.daemon.config
        if self._config is None:
            self._config = cfg.load_config()
        return self._config

    # ------------------------------------------------------------ sources

    def _tracker(self, project: str) -> Tracker:
        if project not in self._trackers:
            self._trackers[project] = make_tracker(self.config, project)
        return self._trackers[project]

    def _daemon_state(self) -> dict[str, Any] | None:
        if self.daemon is not None:
            return None
        state = daemon_mod.read_state(self.host)
        return state if state and state.get("alive") else None

    def running_list(self) -> list[dict[str, Any]]:
        """What runs on this machine now."""
        if self.daemon is not None:
            return self.daemon.running_entries()
        state = self._daemon_state()
        return [{k: r.get(k) for k in ("project", "ticket", "step", "agent", "model", "started_at")}
                for r in (state or {}).get("running") or []]

    def _parked(self) -> dict[tuple[str, str], str]:
        if self.daemon is not None:
            return self.daemon.parked_reasons()
        state = self._daemon_state()
        return {(p["project"], p["ticket"]): p["reason"] for p in (state or {}).get("parked") or []
                if isinstance(p, dict) and p.get("project") and p.get("ticket") and p.get("reason")}

    def records(self) -> list[dict[str, Any]]:
        """Every ledger record, re-read only when a ledger file changed."""
        files = sorted(cfg.ledger_dir().glob("*.jsonl")) if cfg.ledger_dir().exists() else []
        key = tuple((str(p), p.stat().st_mtime_ns, p.stat().st_size) for p in files)
        if key != self._records_key:
            self._records = ledger.read_records()
            self._records_key = key
        return self._records

    def _agent_binaries(self) -> dict[str, bool]:
        now = self.clock()
        if self._agents is None or now - self._agents[0] > AGENTS_TTL_S:
            found = {name: bool(shutil.which(str((spec.get("cmd") or ["?"])[0])))
                     for name, spec in sorted((self.config.get("agents") or {}).items())}
            self._agents = (now, found)
        return self._agents[1]

    def project_git(self, project: str) -> ProjectGit:
        """The project's ticket branches (cached; branch files re-read only when the tip moves)."""
        cached = self._git.get(project)
        now = self.clock()
        if cached and now - cached.at < GIT_TTL_S:
            return cached
        checkout = cfg.project_path(self.config, project)
        if self.fetch:
            try:
                gitops.fetch(checkout)
            except gitops.GitError as exc:
                log.warning("board: fetch of %s failed: %s", project, exc)
        heads = gitops.branch_heads(checkout)
        prefix = f"{gitops.REMOTE}/" if gitops.has_remote(checkout) else ""
        stale = [b for b, h in heads.items() if self._branch_cache.get((project, b), ("",))[0] != h.sha]
        specs = [f"{prefix}{b}:{st.ticket_dir(b)}/{name}" for b in stale
                 for name in ("status.json", "factory.json", "ticket.md")]
        blobs = gitops.read_blobs(checkout, specs) if specs else {}
        for b in stale:
            base_spec = f"{prefix}{b}:{st.ticket_dir(b)}/"
            status_text = blobs.get(base_spec + "status.json")
            meta_text = blobs.get(base_spec + "factory.json")
            data = None
            if status_text is not None or meta_text is not None:
                status = _parse(status_text)
                files = gitops.list_files(checkout, f"{prefix}{b}", st.ticket_dir(b))
                data = BranchData(status=status, meta=_parse(meta_text),
                                  title=title_from_ticket_md(blobs.get(base_spec + "ticket.md")),
                                  artifacts=order_artifacts(files), committed_at=iso(heads[b].committed_at))
            self._branch_cache[(project, b)] = (heads[b].sha, data)
        for key in [k for k in self._branch_cache if k[0] == project and k[1] not in heads]:
            del self._branch_cache[key]
        branches = {b: data for (p, b), (_sha, data) in self._branch_cache.items() if p == project and data}
        max_attempts, stale_minutes = self._repo_limits(project, checkout, heads, prefix)
        result = ProjectGit(at=now, branches=branches, max_attempts=max_attempts, stale_minutes=stale_minutes)
        self._git[project] = result
        return result

    def _repo_limits(self, project: str, checkout: Path, heads: dict[str, gitops.BranchHead],
                     prefix: str) -> tuple[int, float]:
        entry = cfg.project_entry(self.config, project)
        base = entry.get("base") or gitops.base_branch(checkout)
        sha = heads[base].sha if base in heads else None
        cached = self._limits_cache.get(project)
        if cached and cached[0] == sha and sha is not None:
            return cached[1], cached[2]
        repo_config: dict[str, Any] = {}
        text = gitops.show_file(checkout, f"{prefix}{base}", gate_mod.REPO_CONFIG)
        if text:
            repo_config = _parse(text) or {}
        limits = gate_mod.repo_limits(repo_config)
        result = (sha, int(limits["max_attempts"]), float(limits["stale_minutes"]))
        self._limits_cache[project] = result
        return result[1], result[2]

    def queue_issues(self, project: str) -> list[Issue] | None:
        """Open issues with the queue label: the daemon's last listing when fresh, else a cached one. None when unknown."""
        if self.daemon is not None:
            snap = self.daemon.snapshot(project)
            if snap is not None:
                return snap.issues
        now = self.clock()
        cached = self._queue_cache.get(project)
        if cached and now - cached[0] < TRACKER_TTL_S:
            return cached[1]
        labels = cfg.effective_config(self.config, project)["labels"]
        try:
            issues = self._tracker(project).list_issues(labels["queue"], state="open")
        except TrackerError as exc:
            log.warning("board: listing %s issues failed: %s", project, exc)
            return cached[1] if cached else None
        self._queue_cache[project] = (now, issues)
        return issues

    def _pr(self, project: str, ticket_id: str) -> PullRequest | None:
        now = self.clock()
        cached = self._pr_cache.get((project, ticket_id))
        if cached and (cached[1] is not None and cached[1].merged or now - cached[0] < PR_TTL_S):
            return cached[1]
        try:
            pr = self._tracker(project).find_pr(ticket_id)
        except TrackerError as exc:
            log.warning("board: PR of %s failed: %s", ticket_id, exc)
            return cached[1] if cached else None
        self._pr_cache[(project, ticket_id)] = (now, pr)
        return pr

    def _issue(self, project: str, number: int) -> Issue | None:
        now = self.clock()
        cached = self._issue_cache.get((project, number))
        if cached and now - cached[0] < ISSUE_TTL_S:
            return cached[1]
        try:
            issue = self._tracker(project).get_issue(number)
        except TrackerError:
            issue = cached[1] if cached else None
        self._issue_cache[(project, number)] = (now, issue)
        return issue

    # ------------------------------------------------------------ building

    def machine_entry(self) -> dict[str, Any]:
        """This machine's entry of `machines` (what `/api/status` returns)."""
        running = self.running_list()
        state = None if self.daemon is not None else daemon_mod.read_state(self.host)
        online = self.daemon is not None or bool(state and state.get("alive"))
        last_seen = iso(utc_now()) if self.daemon is not None else (state or {}).get("updated_at")
        return {
            "name": self.host, "self": True, "state": "online" if online else "offline", "last_seen": last_seen,
            "version": __version__, "agents": self._agent_binaries(),
            "slots": {"used": len(running), "max": int((self.config.get("limits") or {}).get("max_tickets_total") or 0)},
            "running": running,
        }

    def build(self) -> dict[str, Any]:
        """The whole board."""
        with self._lock:
            now_mono = self.clock()
            if self._board and now_mono - self._board[0] < BOARD_TTL_S:
                return self._board[1]
            board = self._build()
            self._board = (now_mono, board)
            return board

    def _build(self) -> dict[str, Any]:
        config = self.config
        now = utc_now()
        records = self.records()
        views = ledger_views(records)
        machine = self.machine_entry()
        running = {(r.get("project"), r.get("ticket")): r for r in machine["running"]}
        parked = self._parked()
        limits = config.get("limits") or {}
        tickets: list[dict[str, Any]] = []
        projects: list[dict[str, Any]] = []
        for project in (config.get("projects") or {}):
            try:
                tickets.extend(self._project_tickets(project, views, running, parked, now))
            except (cfg.ConfigError, gitops.GitError, OSError) as exc:
                log.warning("board: project %s: %s", project, exc)
            try:
                entry = cfg.project_entry(config, project)
                projects.append({
                    "name": project, "repo": entry.get("repo"),
                    "running": sum(1 for (p, _t) in running if p == project),
                    "max_tickets": cfg.project_max_tickets(config, project),
                    "day_cost_usd": round(ledger.day_cost(records, project=project), 2),
                    "day_budget_usd": cfg.project_day_budget(config, project),
                })
            except cfg.ConfigError as exc:
                log.warning("board: project %s: %s", project, exc)
        machines = [machine] + list(self.peers() if self.peers else [])
        return {
            "generated_at": iso(now),
            "machine": self.host,
            "factory": {
                "paused": daemon_mod.is_paused(),
                "breaker": daemon_mod.read_breaker(),
                "day_cost_usd": round(ledger.day_cost(records), 2),
                "day_budget_usd": limits.get("day_budget_usd"),
                "queue_label": (config.get("labels") or {}).get("queue"),
            },
            "columns": list(COLUMNS),
            "projects": projects,
            "machines": machines,
            "tickets": tickets,
        }

    def _project_tickets(self, project: str, views: dict[tuple[str, str], LedgerView],
                         running: dict[tuple[Any, Any], dict[str, Any]], parked: dict[tuple[str, str], str],
                         now: datetime) -> list[dict[str, Any]]:
        eff = cfg.effective_config(self.config, project)
        labels = eff["labels"]
        tracker = self._tracker(project)
        git = self.project_git(project)
        queue = self.queue_issues(project)
        by_number = {i.number: i for i in queue or []}
        budget = float((eff.get("limits") or {}).get("ticket_budget_usd") or 0)
        cutoff = now - timedelta(days=DONE_DAYS)
        tickets: list[dict[str, Any]] = []
        for tid, data in sorted(git.branches.items()):
            number = tracker.issue_number(tid)
            if number is None:
                continue
            issue = by_number.get(number)
            status = data.status
            pr = None
            if status and (status.get("phase") == "ship" or status.get("next") == "done"):
                pr = self._pr(project, tid)
            entry = branch_ticket(
                project=project, ticket_id=tid, issue=number,
                issue_url=(issue.url if issue and issue.url else tracker.issue_url(number)),
                title=issue.title if issue else data.title, status=status, meta=data.meta,
                artifacts=data.artifacts + ([LIVE_LOG] if self.latest_log(project, tid) else []),
                updated_at=data.committed_at,
                view=views.get((project, tid), LedgerView(steps=[])), running=running.get((project, tid)),
                parked_reason=parked.get((project, tid)), pr=pr,
                issue_labels=issue.labels if issue else None, labels=labels, max_attempts=git.max_attempts,
                stale_minutes=git.stale_minutes, ticket_budget=budget, now=now,
            )
            if entry["column"] == "done" and (parse_time(entry["updated_at"]) or now) < cutoff:
                continue
            tickets.append(entry)
        for issue in queue or []:
            tid = tracker.ticket_id(issue.number)
            if tid in git.branches or labels["done"] in issue.labels:
                continue
            tickets.append(queue_ticket(
                project=project, ticket_id=tid, issue=issue, issue_url=issue.url or tracker.issue_url(issue.number),
                view=views.get((project, tid), LedgerView(steps=[])), running=running.get((project, tid)),
                host=self.host, labels=labels, max_attempts=git.max_attempts, now=now))
        if queue is not None:
            for (p, tid), view in views.items():
                last = view.last_triage
                if p != project or not last or last.get("result") != "reject" or tid in git.branches:
                    continue
                number = tracker.issue_number(tid)
                if number is None or number in by_number or (parse_time(last.get("at")) or now) < cutoff:
                    continue
                issue = self._issue(project, number)
                tickets.append(rejected_ticket(project=project, ticket_id=tid, issue=number,
                                               issue_url=tracker.issue_url(number),
                                               title=issue.title if issue else None, view=view,
                                               max_attempts=git.max_attempts))
        return tickets

    # ------------------------------------------------------------ artifacts

    def known_ticket(self, project: str, ticket_id: str) -> bool:
        """True when `ticket_id` is a ticket branch of a configured project."""
        if project not in (self.config.get("projects") or {}):
            return False
        with self._lock:
            try:
                return ticket_id in self.project_git(project).branches
            except (cfg.ConfigError, gitops.GitError, OSError) as exc:
                log.warning("board: project %s: %s", project, exc)
                return False

    def read_artifact(self, project: str, ticket_id: str, name: str) -> str | None:
        """`origin/<id>:docs/sdlc/<id>/<name>`, or None. Callers validate `name` and the ticket first."""
        if not valid_artifact_name(name) or not self.known_ticket(project, ticket_id):
            return None
        if name == LIVE_LOG:
            return self.live_log(project, ticket_id)
        checkout = cfg.project_path(self.config, project)
        return gitops.read_branch_file(checkout, ticket_id, f"{st.ticket_dir(ticket_id)}/{name}")

    @staticmethod
    def latest_log(project: str, ticket_id: str) -> Path | None:
        """The log of the ticket's latest run on this machine, or None."""
        directory = cfg.ticket_log_dir(project, ticket_id)
        found = []
        for path in directory.glob("*.log") if directory.exists() else []:
            head = path.name.split("-", 1)[0]
            if head.isdigit():
                found.append((int(head), path))
        return max(found)[1] if found else None

    def live_log(self, project: str, ticket_id: str) -> str | None:
        """The end of the latest run's log, rendered for reading (this machine's runs only)."""
        path = self.latest_log(project, ticket_id)
        if path is None:
            return None
        try:
            with path.open("rb") as fh:
                size = fh.seek(0, 2)
                fh.seek(max(0, size - LIVE_LOG_BYTES))
                raw = fh.read().decode("utf-8", errors="replace")
        except OSError:
            return None
        if size > LIVE_LOG_BYTES:
            raw = raw.split("\n", 1)[-1]  # drop the line the cut landed in
        return f"# {path.name} on {self.host}\n" + render_text(raw)
