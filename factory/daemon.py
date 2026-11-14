"""The always-on loops: reconcile, intake, dispatch and watchdog.

Each loop is a plain method that can be called again at any time; `tick()`
runs them once, `serve()` runs them forever. Ticket work runs on a thread
pool, one `runner.advance` (or one triage) per ticket at a time.

Everything the daemon remembers is a cache: what runs now, which tickets are
parked and why, provider-wait backoffs, which tickets are finished. It is kept
in memory and mirrored to `$FACTORY_HOME/state/daemon.json` for the board and
`factory status`; deleting it loses nothing, because the next reconcile asks
git and the tracker again. The control files `state/paused` and
`state/breaker.json` are the operator's switches.
"""
from __future__ import annotations

import json
import logging
import os
import tempfile
import threading
import time
from concurrent.futures import Future, ThreadPoolExecutor
from concurrent.futures import wait as wait_futures
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Any, Callable

from factory import __version__, events, gitops, launch, ledger, retro, runner, triage
from factory import config as cfg
from factory import status as st
from factory.timeutil import parse_time, utc_now, utc_now_iso
from factory.tracker import Issue, Tracker, TrackerError, make_tracker

log = logging.getLogger(__name__)

Key = tuple[str, str]  # (project, ticket id)

WATCHDOG_FACTOR = 5  # the watchdog runs every 5 x poll_seconds
IDLE_PERIODS = 3  # waiting work with nothing running for this many watchdog periods is an event
SHUTDOWN_GRACE_S = 120.0
POOL_WORKERS = 32  # threads are created lazily; slots, not the pool, limit concurrency


# ---------------------------------------------------------------- state files


def pause_path() -> Path:
    """`$FACTORY_HOME/state/paused`: while it exists, dispatch starts nothing new."""
    return cfg.state_dir() / "paused"


def breaker_path() -> Path:
    """`$FACTORY_HOME/state/breaker.json`: the breaker's reason; dispatch stops while it exists."""
    return cfg.state_dir() / "breaker.json"


def state_path() -> Path:
    """`$FACTORY_HOME/state/daemon.json`: what the daemon runs and remembers, for the board."""
    return cfg.state_dir() / "daemon.json"


def write_json(path: Path, data: Any) -> None:
    """Write JSON atomically."""
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp = tempfile.mkstemp(prefix=f".{path.name}.", dir=str(path.parent))
    with os.fdopen(fd, "w", encoding="utf-8") as fh:
        json.dump(data, fh, indent=2)
        fh.write("\n")
    os.replace(tmp, path)


def read_json(path: Path) -> Any:
    """A JSON file's content, or None when it is missing or unreadable."""
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None


def is_paused() -> bool:
    """True while `state/paused` exists."""
    return pause_path().exists()


def pause(host: str | None = None) -> None:
    """Write `state/paused`."""
    write_json(pause_path(), {"since": utc_now_iso(), "host": host or cfg.host_name()})


def read_breaker() -> dict[str, str] | None:
    """`{"reason", "since"}` when the breaker is tripped, else None."""
    if not breaker_path().exists():
        return None
    data = read_json(breaker_path())
    data = data if isinstance(data, dict) else {}
    return {"reason": str(data.get("reason") or "breaker tripped"), "since": str(data.get("since") or "")}


def trip_breaker(reason: str, failures: int, host: str) -> None:
    """Write `state/breaker.json`."""
    write_json(breaker_path(), {"reason": reason, "since": utc_now_iso(), "failures": failures, "host": host})


def resume() -> dict[str, Any]:
    """Remove the pause file and the breaker. Returns what was cleared."""
    cleared = {"paused": is_paused(), "breaker": read_breaker()}
    for path in (pause_path(), breaker_path()):
        try:
            path.unlink()
        except FileNotFoundError:
            pass
    return cleared


def pid_alive(pid: Any) -> bool:
    """True when a process with this pid exists."""
    try:
        os.kill(int(pid), 0)
    except PermissionError:
        return True
    except (OSError, TypeError, ValueError):
        return False
    return True


def read_state(host: str | None = None) -> dict[str, Any] | None:
    """`state/daemon.json`, with `alive` set when its daemon still runs on this host; None when absent."""
    data = read_json(state_path())
    if not isinstance(data, dict):
        return None
    data["alive"] = data.get("host") == (host or cfg.host_name()) and pid_alive(data.get("pid"))
    return data


# ---------------------------------------------------------------- records


@dataclass
class Job:
    """One piece of due work: triage an issue, or advance a ticket."""

    project: str
    kind: str  # "triage" | "advance" | "adopt" (take over a ticket started by hand, then advance it)
    issue: int
    ticket_id: str
    step: str | None = None  # the step expected to run first, until the real one starts

    @property
    def key(self) -> Key:
        """(project, ticket id)."""
        return (self.project, self.ticket_id)


@dataclass
class RunningEntry:
    """What runs now on one ticket."""

    project: str
    ticket: str
    issue: int
    kind: str
    step: str | None
    agent: str | None
    model: str | None
    started_at: str

    def board(self) -> dict[str, Any]:
        """The board's `running` entry."""
        return {"project": self.project, "ticket": self.ticket, "step": self.step, "agent": self.agent,
                "model": self.model, "started_at": self.started_at}


@dataclass
class ParkedEntry:
    """Why a ticket waits for a person, and the branch head when it parked."""

    reason: str
    phase: str | None
    detail: str
    at: str
    head: str | None = None
    issue: int | None = None
    reminded: bool = False


@dataclass
class Snapshot:
    """What the last poll of a project saw (shared with the board)."""

    issues: list[Issue]
    at: float  # the daemon's clock
    taken_at: str


def expected_step(status: dict[str, Any] | None) -> str:
    """The step a ticket in this status is likely to run first."""
    if not status:
        return "define"
    nxt = status.get("next")
    if status.get("status") == "running" or nxt == "human":
        return str(status.get("phase") or "define")
    if nxt in st.PHASES:
        return str(nxt)
    if nxt == "done":
        return str(status.get("phase") or "ship")
    return str(status.get("phase") or "define")


def _env_error(exc: BaseException) -> bool:
    if isinstance(exc, TrackerError):
        return exc.env
    if isinstance(exc, gitops.GitError):
        return isinstance(exc, gitops.FetchError) or exc.returncode is None
    return False


# ---------------------------------------------------------------- the daemon


class Daemon:
    """The factory's loops for one machine.

    `config=None` loads the config from disk and reloads it at every poll.
    `clock` is a monotonic clock in seconds (tests pass a fake one).
    """

    def __init__(self, config: dict[str, Any] | None = None, *, host: str | None = None,
                 env: dict[str, str] | None = None, run_timeout_s: float | None = None,
                 triage_timeout_s: float | None = None, clock: Callable[[], float] = time.monotonic,
                 max_workers: int = POOL_WORKERS):
        self._reload = config is None
        self.config = config if config is not None else cfg.load_config()
        self.host = host or cfg.host_name(self.config)
        self.env = env
        self.run_timeout_s = run_timeout_s
        self.triage_timeout_s = triage_timeout_s
        self.clock = clock
        self.started_at = utc_now_iso()
        self._lock = threading.RLock()
        self._state_lock = threading.Lock()
        self.running: dict[Key, RunningEntry] = {}
        self.futures: dict[Key, Future] = {}
        self.due_advance: dict[str, list[Job]] = {}
        self.due_triage: dict[str, list[Job]] = {}
        self.parked: dict[Key, ParkedEntry] = {}
        self.wait_until: dict[Key, float] = {}
        self.finished: set[Key] = set()
        self.ci_red: set[str] = set()
        self.snapshots: dict[str, Snapshot] = {}
        self.job_failures = 0
        self.loop_failures = 0
        self._breaker_seen = read_breaker() is not None
        self._rr = 0
        self._idle_since: float | None = None
        self._idle_reported = False
        self._last_watchdog: float | None = None
        self._trackers: dict[str, tuple[str, Tracker]] = {}
        self.stopping = threading.Event()
        self.wake = threading.Event()
        self.pool = ThreadPoolExecutor(max_workers=max_workers, thread_name_prefix="factory-job")

    # ------------------------------------------------------------ config

    def limits(self) -> dict[str, Any]:
        """The global `limits`."""
        return self.config.get("limits") or {}

    def projects(self) -> list[str]:
        """Configured project names, in config order."""
        return list((self.config.get("projects") or {}).keys())

    def poll_seconds(self) -> float:
        """`poll_seconds`."""
        return float(self.config.get("poll_seconds") or 60)

    def watchdog_period(self) -> float:
        """5 x `poll_seconds`."""
        return WATCHDOG_FACTOR * self.poll_seconds()

    def tracker(self, project: str) -> Tracker:
        """The project's tracker (cached while its config entry is unchanged)."""
        entry = json.dumps(cfg.project_entry(self.config, project), sort_keys=True)
        cached = self._trackers.get(project)
        if cached and cached[0] == entry:
            return cached[1]
        tracker = make_tracker(self.config, project)
        self._trackers[project] = (entry, tracker)
        return tracker

    def _maybe_reload(self) -> None:
        if not self._reload:
            return
        try:
            config = cfg.load_config()
            cfg.check_family_split(config)
        except cfg.ConfigError as exc:
            log.error("config not reloaded (keeping the last good one): %s", exc)
            return
        self.config = config

    # ------------------------------------------------------------ poll: reconcile + intake

    def poll(self) -> None:
        """Reconcile, then intake, every project: one issue listing and one fetch per project."""
        self._maybe_reload()

        def both(project: str) -> None:
            issues = self._list_queue(project)
            branches = self._reconcile_project(project, issues)
            self._intake_project(project, issues, branches)

        self._each_project(both)

    def reconcile(self) -> None:
        """For each ticket branch this host owns: relay new answers, find what is due."""
        self._each_project(lambda p: self._reconcile_project(p, self._list_queue(p)))

    def intake(self) -> None:
        """Find queued issues with no ticket branch that are due for triage (fresh, or replied to)."""
        def one(project: str) -> None:
            checkout = cfg.project_path(self.config, project)
            self._intake_project(project, self._list_queue(project), gitops.list_ticket_branches(checkout))

        self._each_project(one)

    def _each_project(self, fn: Callable[[str], None]) -> None:
        env_error = ""
        for project in self.projects():
            try:
                fn(project)
            except (TrackerError, gitops.GitError, cfg.ConfigError, OSError, st.StatusError) as exc:
                log.warning("project %s: %s", project, exc)
                if _env_error(exc):
                    env_error = f"{project}: {exc}"
        if env_error:
            self.loop_failures += 1
            self._check_breaker(env_error)
        else:
            self.loop_failures = 0
        self.save_state()

    def _list_queue(self, project: str) -> list[Issue]:
        labels = cfg.effective_config(self.config, project)["labels"]
        issues = self.tracker(project).list_issues(labels["queue"], state="open")
        self.snapshots[project] = Snapshot(issues=issues, at=self.clock(), taken_at=utc_now_iso())
        return issues

    def _reconcile_project(self, project: str, issues: list[Issue]) -> list[str]:
        eff = cfg.effective_config(self.config, project)
        labels = eff["labels"]
        checkout = cfg.project_path(self.config, project)
        tracker = self.tracker(project)
        gitops.fetch(checkout)
        branches = gitops.list_ticket_branches(checkout)
        open_queue = {issue.number for issue in issues}
        jobs: list[Job] = []
        for tid in branches:
            number = tracker.issue_number(tid)
            if number is None:
                continue
            try:
                job = self._reconcile_ticket(project, eff, labels, tracker, checkout, tid, number, open_queue)
            except (TrackerError, gitops.GitError, cfg.ConfigError, OSError) as exc:
                if _env_error(exc):
                    raise
                log.warning("%s %s: %s", project, tid, exc)
                continue
            if job is not None:
                jobs.append(job)
        with self._lock:
            self.due_advance[project] = jobs
        return branches

    def _reconcile_ticket(self, project: str, eff: dict[str, Any], labels: dict[str, str], tracker: Tracker,
                          checkout: Path, tid: str, number: int, open_queue: set[int]) -> Job | None:
        """The advance job for one ticket branch, or None when it is not ours or not due."""
        key = (project, tid)
        with self._lock:
            if key in self.running:
                return None
        meta = _json_or_none(gitops.read_branch_file(checkout, tid, f"{st.ticket_dir(tid)}/factory.json"))
        if meta is None and number in open_queue and labels["done"] not in tracker.get_issue(number).labels:
            # Started by hand, then given the queue label: hand it to the factory.
            try:
                status = st.read_status_from_origin(checkout, tid)
            except st.StatusError:
                status = None
            if status is not None:
                return Job(project, "adopt", number, tid, step=expected_step(status))
        if (meta or {}).get("owner_host") != self.host:
            with self._lock:
                self.parked.pop(key, None)
                self.finished.discard(key)
            return None
        with self._lock:
            if key in self.finished or self.wait_until.get(key, 0) > self.clock():
                return None
            parked = self.parked.get(key)
        try:
            status = st.read_status_from_origin(checkout, tid)
        except st.StatusError:
            status = None
        finishing = bool(status) and status.get("next") == "done"
        if finishing and parked is None:
            if labels["done"] in tracker.get_issue(number).labels:
                with self._lock:
                    self.finished.add(key)
                return None
        elif not finishing and number not in open_queue:
            return None  # closed, or the queue label was removed: leave it alone
        if parked is not None and not self._unparked(project, eff, tracker, checkout, key, number, parked):
            return None
        if status is None and self._blocked(tracker, meta):
            return None  # define waits until the tickets it builds on are closed
        return Job(project, "advance", number, tid, step=expected_step(status))

    @staticmethod
    def _blocked(tracker: Tracker, meta: dict[str, Any] | None) -> bool:
        """True while an issue in factory.json's `blocked_by` is still open."""
        for number in (meta or {}).get("blocked_by") or []:
            try:
                if tracker.get_issue(int(number)).state == "open":
                    return True
            except TrackerError as exc:
                if exc.env:
                    raise
            except (TypeError, ValueError):
                continue
        return False

    def _unparked(self, project: str, eff: dict[str, Any], tracker: Tracker, checkout: Path, key: Key,
                  number: int, parked: ParkedEntry) -> bool:
        """True (and forgotten) when a parked ticket has something new: a push, an answer, a merged PR."""
        tid = key[1]
        head = _branch_head(checkout, tid)
        changed = bool(parked.head and head and head != parked.head)
        if not changed:
            ticket = runner.make_ticket(self.config, project, number, tracker)
            if not ticket.worktree.exists():
                changed = True
            else:
                relay = runner.relay_answers(ticket, tracker, eff)
                changed = bool(relay.relayed) or bool(relay.push and relay.push.rejected)
        if not changed and parked.reason == "merge":
            pr = tracker.find_pr(tid)
            changed = bool(pr and pr.merged)
        if changed:
            with self._lock:
                self.parked.pop(key, None)
        return changed

    def _intake_project(self, project: str, issues: list[Issue], branches: list[str]) -> None:
        eff = cfg.effective_config(self.config, project)
        labels = eff["labels"]
        tracker = self.tracker(project)
        approvers = [str(a) for a in eff.get("approvers") or []]
        taken = set(branches)
        now = self.clock()
        jobs: list[Job] = []
        for issue in issues:
            tid = tracker.ticket_id(issue.number)
            key = (project, tid)
            if tid in taken or labels["done"] in issue.labels:
                continue
            with self._lock:
                if key in self.running or self.wait_until.get(key, 0) > now:
                    continue
            if {labels.get("needs_you"), labels.get("needs_info")} & set(issue.labels):
                comments = tracker.comments(issue.number)
                if triage.awaiting_reply(issue, comments, tracker.operator(), approvers):
                    continue
            jobs.append(Job(project, "triage", issue.number, tid, step="triage"))
        with self._lock:
            self.due_triage[project] = jobs

    # ------------------------------------------------------------ dispatch

    def due_jobs(self, project: str) -> list[Job]:
        """Due work of one project: tickets in progress first, then triage."""
        with self._lock:
            return list(self.due_advance.get(project, [])) + list(self.due_triage.get(project, []))

    def blocked_reason(self, records: list[dict[str, Any]] | None = None) -> str | None:
        """Why dispatch starts nothing at all now (`paused`, the breaker, the day budget), or None."""
        if is_paused():
            return "paused"
        breaker = read_breaker()
        if breaker:
            self._breaker_seen = True
            return f"breaker: {breaker['reason']}"
        if self._breaker_seen:  # `factory resume` cleared it: start counting afresh
            self._breaker_seen = False
            self.job_failures = self.loop_failures = 0
        budget = float(self.limits().get("day_budget_usd") or 0)
        if budget:
            spent = ledger.day_cost(ledger.read_records() if records is None else records)
            if spent >= budget:
                return f"day budget: ${spent:.2f} of ${budget:.2f} spent"
        return None

    def project_blocked_reason(self, project: str, records: list[dict[str, Any]]) -> str | None:
        """Why this project starts nothing new now (base CI red, its day budget, its slots), or None."""
        if project in self.ci_red:
            return "base CI is red"
        budget = cfg.project_day_budget(self.config, project)
        if budget and ledger.day_cost(records, project=project) >= budget:
            return "project day budget spent"
        with self._lock:
            used = sum(1 for key in self.running if key[0] == project)
        if used >= cfg.project_max_tickets(self.config, project):
            return "project slots full"
        return None

    def dispatch(self) -> list[Job]:
        """Start due work while slots are free; projects take turns. Returns the jobs started."""
        if self.stopping.is_set():
            return []
        records = ledger.read_records()
        if self.blocked_reason(records):
            return []
        projects = self.projects()
        if not projects:
            return []
        total = int(self.limits().get("max_tickets_total") or 1)
        started: list[Job] = []
        with self._lock:
            start = self._rr % len(projects)
            order = [projects[(start + i) % len(projects)] for i in range(len(projects))]
            queues = {p: self.due_jobs(p) for p in order}
            last_served = None
            while len(self.running) < total:
                progressed = False
                for project in order:
                    if len(self.running) >= total:
                        break
                    if self.project_blocked_reason(project, records):
                        continue
                    job = self._next_job(queues[project])
                    if job is None:
                        continue
                    self._start(job)
                    started.append(job)
                    progressed = True
                    last_served = project
                if not progressed:
                    break
            if last_served is not None:
                self._rr = projects.index(last_served) + 1
        return started

    def _next_job(self, queue: list[Job]) -> Job | None:
        now = self.clock()
        while queue:
            job = queue.pop(0)
            if job.key not in self.running and self.wait_until.get(job.key, 0) <= now:
                return job
        return None

    def _start(self, job: Job) -> None:
        agent = model = None
        if job.kind == "triage":
            try:
                choice = cfg.resolve_step(self.config, job.project, "triage", None, 1)
                agent, model = choice.agent, choice.model
            except cfg.ConfigError:
                pass
        self.running[job.key] = RunningEntry(job.project, job.ticket_id, job.issue, job.kind, job.step, agent, model,
                                             utc_now_iso())
        for due in (self.due_advance, self.due_triage):
            due[job.project] = [j for j in due.get(job.project, []) if j.key != job.key]
        self.futures[job.key] = self.pool.submit(self._run_job, job)
        log.info("start %s %s (%s)", job.project, job.ticket_id, job.kind)
        self.save_state()

    def _run_job(self, job: Job) -> None:
        try:
            result = self.execute(job)
            self.record(job, result)
            if job.kind in ("advance", "adopt"):
                self.after_advance(job, result)
        except Exception:
            log.exception("%s %s: %s failed", job.project, job.ticket_id, job.kind)
        finally:
            with self._lock:
                self.running.pop(job.key, None)
                self.futures.pop(job.key, None)
            self.save_state()
            self.wake.set()

    def _starter(self, key: Key) -> Callable[[str, cfg.StepChoice | None], None]:
        def on_start(step: str, choice: cfg.StepChoice | None) -> None:
            with self._lock:
                entry = self.running.get(key)
                if entry is not None:
                    entry.step = step
                    entry.agent = choice.agent if choice else None
                    entry.model = choice.model if choice else None
                    entry.started_at = utc_now_iso()
            self.save_state()

        return on_start

    def execute(self, job: Job) -> runner.Outcome | triage.TriageOutcome:
        """Do one job on a worker thread: a triage, or one `runner.advance`."""
        tracker = self.tracker(job.project)
        if job.kind == "triage":
            return triage.triage_issue(self.config, job.project, job.issue, tracker, host=self.host, env=self.env,
                                       timeout_s=self.triage_timeout_s, on_start=self._starter(job.key))
        ticket = runner.make_ticket(self.config, job.project, job.issue, tracker)
        if job.kind == "adopt":
            taken = runner.adopt(cfg.effective_config(self.config, job.project), ticket, tracker, self.host)
            if taken != "adopted":
                return runner.Outcome("held", detail=f"not adopted: {taken}")
        ctx = runner.RunContext(config=self.config, ticket=ticket, tracker=tracker, host=self.host,
                                should_stop=self.stopping.is_set, run_timeout_s=self.run_timeout_s, env=self.env,
                                on_start=self._starter(job.key))
        return runner.advance(ctx)

    def record(self, job: Job, result: runner.Outcome | triage.TriageOutcome) -> None:
        """Remember what a job's outcome means for dispatch: parked, backoff, finished, breaker."""
        key = job.key
        kind = result.kind
        line = result.line() if isinstance(result, runner.Outcome) else f"{kind}: {result.detail}".rstrip(": ")
        log.info("%s %s %s: %s", job.project, job.ticket_id, job.kind, line)
        head = None
        if job.kind in ("advance", "adopt") and kind == "parked":
            try:
                head = _branch_head(cfg.project_path(self.config, job.project), job.ticket_id)
            except cfg.ConfigError:
                head = None
        with self._lock:
            if kind == "env-failure":
                self.job_failures += 1
            else:
                self.job_failures = 0
            if kind == "provider-wait" or (job.kind == "triage" and kind == "error"):
                # A triage that failed for another reason is not retried at every poll either.
                wait = result.retry_after_s or float(self.limits().get("provider_wait_seconds") or 900)
                self.wait_until[key] = self.clock() + wait
            else:
                self.wait_until.pop(key, None)
            if job.kind in ("advance", "adopt"):
                if kind == "parked":
                    known = self.parked.get(key)
                    self.parked[key] = ParkedEntry(str(result.reason or "error"), result.phase, result.detail,
                                                   known.at if known and known.head == head else utc_now_iso(),
                                                   head, job.issue, bool(known and known.reminded))
                else:
                    self.parked.pop(key, None)
                if kind == "done":
                    self.finished.add(key)
        if kind in ("env-failure", "error") or (kind == "parked" and getattr(result, "reason", None) == "error"
                                                 and job.kind in ("advance", "adopt")):
            # A park for `error` already told the issue; this tells whoever follows the events.
            events.emit("failed", job.project, job.ticket_id, config=self.config, step=job.step,
                        issue=job.issue, detail=f"{kind}: {result.detail}"[:300])
        if kind == "env-failure":
            self._check_breaker(f"{job.project} {job.ticket_id}: {result.detail}")

    def after_advance(self, job: Job, result: runner.Outcome | triage.TriageOutcome) -> None:
        """Run the retro once when the ticket's trouble calls for it (never raises)."""
        if not isinstance(result, runner.Outcome):
            return
        if not (result.kind == "done" or (result.kind == "parked" and result.reason == "attempt-cap")):
            return
        try:
            tracker = self.tracker(job.project)
            ticket = runner.make_ticket(self.config, job.project, job.issue, tracker)
        except (cfg.ConfigError, gitops.GitError, TrackerError) as exc:
            log.warning("retro of %s skipped: %s", job.ticket_id, exc)
            return
        retro.maybe_run(self.config, ticket, tracker, result.kind, result.reason, host=self.host, env=self.env,
                        timeout_s=self.run_timeout_s, on_start=self._starter(job.key))

    def _check_breaker(self, detail: str) -> None:
        limit = int(self.limits().get("breaker_env_failures") or 2)
        count = max(self.job_failures, self.loop_failures)
        if count >= limit and read_breaker() is None:
            reason = f"{count} environment failures in a row; last: {detail}"[:500]
            trip_breaker(reason, count, self.host)
            self._breaker_seen = True
            log.error("breaker tripped: %s (factory resume clears it)", reason)
            events.emit("failed", None, None, config=self.config,
                        detail=f"the breaker tripped ({reason}); run `factory resume` once the cause is fixed")

    # ------------------------------------------------------------ watchdog

    def watchdog(self) -> None:
        """Check each project's base-branch CI (pause it while red) and note work that waits while nothing runs."""
        self._last_watchdog = self.clock()
        for project in self.projects():
            try:
                entry = cfg.project_entry(self.config, project)
                base = entry.get("base") or gitops.base_branch(cfg.project_path(self.config, project))
                state = self.tracker(project).base_ci_state(base)
            except (cfg.ConfigError, gitops.GitError, TrackerError, OSError) as exc:
                log.warning("CI check of %s: %s", project, exc)
                continue
            if state == "red" and project not in self.ci_red:
                self.ci_red.add(project)
                self._event(project, "ci-red", f"base branch {base} CI is red: dispatch paused for {project}")
            elif state == "green" and project in self.ci_red:
                self.ci_red.discard(project)
                self._event(project, "ci-green", f"base branch {base} CI is green again: dispatch resumed")

        self._remind()
        waiting = [p for p in self.projects() if self.due_jobs(p)]
        with self._lock:
            busy = bool(self.running)
        now = self.clock()
        if waiting and not busy:
            if self._idle_since is None:
                self._idle_since = now
            elif not self._idle_reported and now - self._idle_since > IDLE_PERIODS * self.watchdog_period():
                records = ledger.read_records()
                why = self.blocked_reason(records)
                for project in waiting:
                    reason = why or self.project_blocked_reason(project, records) or "no reason found"
                    self._event(project, "idle",
                                f"work waited {now - self._idle_since:.0f}s while nothing ran ({reason})")
                self._idle_reported = True
        else:
            self._idle_since = None
            self._idle_reported = False
        self.save_state()

    def _remind(self) -> None:
        """Ping once more about a ticket that has waited for a person longer than `notify.remind_hours`."""
        hours = float((self.config.get("notify") or {}).get("remind_hours") or 0)
        if hours <= 0:
            return
        now = utc_now()
        with self._lock:
            due = [(key, entry) for key, entry in self.parked.items()
                   if not entry.reminded and (at := parse_time(entry.at)) is not None
                   and (now - at).total_seconds() >= hours * 3600]
            for _key, entry in due:
                entry.reminded = True
        for (project, tid), entry in due:
            url = None
            try:
                url = self.tracker(project).issue_url(entry.issue) if entry.issue else None
            except (cfg.ConfigError, TrackerError):
                pass
            events.emit("reminder", project, tid, config=self.config, step=entry.phase, issue=entry.issue, url=url,
                        detail=f"{entry.reason}, waiting since {entry.at}")

    def _event(self, project: str, result: str, note: str) -> None:
        log.warning("%s: %s", project, note)
        events.emit("failed" if result == "ci-red" else "info", project, None, config=self.config, detail=note)
        ledger.append({"host": self.host, "project": project, "ticket": None, "kind": "event", "step": None,
                       "result": result, "cost_usd": 0.0, "duration_s": 0.0, "note": note})

    # ------------------------------------------------------------ running

    def tick(self, wait: bool = False) -> list[Job]:
        """Run every loop once: poll (reconcile, intake), the watchdog when due, dispatch. `wait` joins the jobs."""
        self.poll()
        if self._last_watchdog is None or self.clock() - self._last_watchdog >= self.watchdog_period():
            self.watchdog()
        started = self.dispatch()
        if wait:
            self.wait_idle()
        return started

    def wait_idle(self, timeout: float | None = None) -> bool:
        """Wait until no job runs (True), or until `timeout` passes (False)."""
        deadline = None if timeout is None else time.monotonic() + timeout
        while True:
            with self._lock:
                futures = list(self.futures.values())
            if not futures:
                return True
            remaining = None if deadline is None else deadline - time.monotonic()
            if remaining is not None and remaining <= 0:
                return False
            wait_futures(futures, timeout=remaining)

    def serve(self, once: bool = False) -> None:
        """Run the loops until `request_stop()` (or once, waiting for the work it started)."""
        self.save_state()
        if once:
            try:
                self.tick(wait=True)
            finally:
                self.close()
            return
        next_poll = self.clock()
        try:
            while not self.stopping.is_set():
                self.wake.clear()
                now = self.clock()
                if now >= next_poll:
                    self.poll()
                    next_poll = now + self.poll_seconds()
                if self._last_watchdog is None or self.clock() - self._last_watchdog >= self.watchdog_period():
                    self.watchdog()
                self.dispatch()
                self.wake.wait(timeout=max(0.2, next_poll - self.clock()))
        finally:
            self.shutdown()

    def request_stop(self) -> None:
        """Stop dispatching and leave `serve` (safe from a signal handler)."""
        self.stopping.set()
        self.wake.set()

    def shutdown(self, grace_s: float = SHUTDOWN_GRACE_S) -> None:
        """Let running steps finish for up to `grace_s`, then terminate their process groups."""
        self.stopping.set()
        self.wake.set()
        if not self.wait_idle(timeout=grace_s):
            count = launch.terminate_all()
            log.warning("terminated %d agent process group(s) after %.0fs", count, grace_s)
            self.wait_idle(timeout=30)
        self.close()

    def close(self) -> None:
        """Release the pool and write the final state."""
        self.pool.shutdown(wait=False, cancel_futures=True)
        self.save_state()

    # ------------------------------------------------------------ state for the board

    def running_entries(self) -> list[dict[str, Any]]:
        """The board's `running` list for this machine."""
        with self._lock:
            return [entry.board() for entry in self.running.values()]

    def parked_reasons(self) -> dict[Key, str]:
        """(project, ticket) -> parked reason."""
        with self._lock:
            return {key: entry.reason for key, entry in self.parked.items()}

    def snapshot(self, project: str, max_age_s: float | None = None) -> Snapshot | None:
        """The last poll's queue listing for a project, when it is no older than `max_age_s`."""
        snap = self.snapshots.get(project)
        if snap is None:
            return None
        limit = 2 * self.poll_seconds() if max_age_s is None else max_age_s
        return snap if self.clock() - snap.at <= limit else None

    def state(self) -> dict[str, Any]:
        """What `state/daemon.json` holds."""
        with self._lock:
            return {
                "host": self.host, "pid": os.getpid(), "version": __version__, "started_at": self.started_at,
                "updated_at": utc_now_iso(), "stopping": self.stopping.is_set(),
                "slots": {"used": len(self.running), "max": int(self.limits().get("max_tickets_total") or 0)},
                "running": [entry.board() | {"issue": entry.issue, "kind": entry.kind}
                            for entry in self.running.values()],
                "parked": [{"project": p, "ticket": t, **asdict(e)} for (p, t), e in self.parked.items()],
                "provider_wait": [{"project": p, "ticket": t, "in_s": round(until - self.clock())}
                                  for (p, t), until in self.wait_until.items() if until > self.clock()],
                "ci_red": sorted(self.ci_red),
            }

    def save_state(self) -> None:
        """Mirror the in-memory state to `state/daemon.json` (best effort)."""
        try:
            data = self.state()
            with self._state_lock:
                write_json(state_path(), data)
        except OSError as exc:
            log.warning("cannot write %s: %s", state_path(), exc)


def _json_or_none(text: str | None) -> dict[str, Any] | None:
    if not text:
        return None
    try:
        data = json.loads(text)
    except ValueError:
        return None
    return data if isinstance(data, dict) else None


def _branch_head(checkout: Path, ticket_id: str) -> str | None:
    try:
        return gitops.head(checkout, gitops.branch_ref(checkout, ticket_id))
    except gitops.GitError:
        return None
