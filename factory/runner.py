"""Drive one ticket step by step, park it for a human, relay answers, and finish it.

`advance` mirrors examples/run-cycle.sh in the skills repo. `park`,
`relay_answers` and `finish` take a Tracker so the daemon can call them on
their own. Every function here is safe to call again: state is read from git
and the tracker each time, and tracker writes carry hidden markers.
"""
from __future__ import annotations

import json
import logging
import re
from dataclasses import dataclass, field
from datetime import timedelta
from pathlib import Path
from typing import Any, Callable

from factory import agents, answers, events, gitops, launch, ledger
from factory import config as cfg
from factory import gate as gate_mod
from factory import status as st
from factory.timeutil import iso, parse_time, utc_now
from factory.tracker import Tracker, TrackerError

log = logging.getLogger(__name__)

MAX_LOOPS = 60
FOLLOWUP_MARK = "<!-- factory:followup "
OWN_RUN_SLACK_S = 2
FACTORY_MARK = "<!-- factory:"
BLOCK_MARK_RE = re.compile(r"<!-- factory:(?:block|answered) (\S+) (\d+) -->")
STATE_LABELS = ("needs_info", "needs_you", "running")
PARK_REASONS = ("spec-approval", "question", "attempt-cap", "budget", "merge", "error")
OUTCOMES = ("done", "parked", "provider-wait", "env-failure", "held", "stepped")


# ---------------------------------------------------------------- data


@dataclass
class Ticket:
    """One ticket of one project, with its paths resolved."""

    project: str
    issue: int
    ticket_id: str
    ticket_ref: str
    repo: str
    checkout: Path
    worktree: Path
    base: str

    @property
    def dir_rel(self) -> str:
        """`docs/sdlc/<ticket-id>`."""
        return st.ticket_dir(self.ticket_id)

    @property
    def status_rel(self) -> str:
        """`docs/sdlc/<ticket-id>/status.json`."""
        return st.status_rel(self.ticket_id)


@dataclass
class StepReport:
    """One run or gate, as `factory run` prints it."""

    step: str
    result: str
    artifact: str | None = None
    cost_usd: float = 0.0
    agent: str | None = None
    model: str | None = None
    effort: str | None = None
    attempt: int | None = None
    takeover: bool = False
    duration_s: float = 0.0
    note: str = ""

    def line(self) -> str:
        """`<step> <result> - <artifact> ($cost, model)`."""
        step = f"{self.step} (takeover)" if self.takeover else self.step
        return f"{step} {self.result} - {self.artifact or '-'} (${self.cost_usd:.2f}, {self.model or '-'})"


@dataclass
class Outcome:
    """Why `advance` returned: `done`, `parked` (with `reason`), `provider-wait`, `env-failure`, `held`, `stepped`."""

    kind: str
    reason: str | None = None
    phase: str | None = None
    detail: str = ""
    retry_after_s: float | None = None
    steps: list[StepReport] = field(default_factory=list)

    @property
    def cost_usd(self) -> float:
        """What the runs of this `advance` cost."""
        return sum(step.cost_usd for step in self.steps)

    def line(self) -> str:
        """One human-readable line."""
        head = f"{self.kind} ({self.reason})" if self.reason else self.kind
        return f"{head}: {self.detail}" if self.detail else head


@dataclass
class RunContext:
    """Everything `advance` needs for one ticket.

    `on_step` sees every run and gate as it finishes; `on_start` is told the
    step (`gate` for the gate) and the resolved choice (None for the gate) just
    before each one starts. `max_steps` stops after that many agent runs (the
    gate after a build belongs to the build); `should_stop` is asked before
    each run. Either returns outcome `stepped`.
    """

    config: dict[str, Any]
    ticket: Ticket
    tracker: Tracker
    host: str = ""
    overrides: dict[str, Any] | None = None
    on_step: Callable[[StepReport], None] | None = None
    max_steps: int | None = None
    should_stop: Callable[[], bool] | None = None
    run_timeout_s: float | None = None
    gate_timeout_s: float | None = None
    env: dict[str, str] | None = None
    on_start: Callable[[str, cfg.StepChoice | None], None] | None = None


@dataclass
class RelayResult:
    """What `relay_answers` did."""

    relayed: list[str] = field(default_factory=list)
    committed: bool = False
    push: gitops.PushResult | None = None


def make_ticket(config: dict[str, Any], project: str, issue: int, tracker: Tracker,
                base: str | None = None) -> Ticket:
    """Resolve a project's issue to its ticket id, worktree and base branch."""
    entry = cfg.project_entry(config, project)
    checkout = cfg.project_path(config, project)
    if not (checkout / ".git").exists():
        raise cfg.ConfigError(f"project {project!r}: {checkout} is not a git checkout")
    ticket_id = tracker.ticket_id(issue)
    base = base or entry.get("base") or gitops.base_branch(checkout)
    return Ticket(project=project, issue=issue, ticket_id=ticket_id, ticket_ref=tracker.ticket_ref(issue),
                  repo=entry.get("repo") or project, checkout=checkout,
                  worktree=gitops.worktree_path(checkout, ticket_id), base=base)


def block_marker(phase: str, n: int) -> str:
    """The hidden marker that makes a park comment idempotent."""
    return f"<!-- factory:block {phase} {n} -->"


def comment_marker(comment_id: str) -> str:
    """The marker that records a relayed comment in answers.md."""
    return f"<!-- factory:comment {comment_id} -->"


def set_state_label(tracker: Tracker, issue: int, labels: dict[str, str], state: str | None) -> None:
    """Give the issue exactly one state label: `needs_info`, `needs_you` or `running` (None or `done` clears them).

    It also drops `proposed`: the factory only works an issue someone queued, so
    a proposal it is working on is no longer only proposed, however it got here
    (triage, a hand-started ticket it adopted, or an older triage that kept it).
    It reads the issue's labels once and changes only what differs.
    """
    keep = labels.get(state or "") if state in STATE_LABELS else None
    have = set(tracker.get_issue(issue).labels)
    if keep and keep not in have:
        tracker.add_labels(issue, [keep])
    drop = [labels[k] for k in (*STATE_LABELS, "proposed") if labels.get(k) and labels[k] != keep and labels[k] in have]
    if drop:
        tracker.remove_labels(issue, drop)


def next_log_path(project: str, ticket_id: str, step: str) -> Path:
    """`$FACTORY_HOME/logs/<project>/<ticket-id>/<seq>-<step>.log` with the next free sequence number."""
    directory = cfg.ticket_log_dir(project, ticket_id)
    directory.mkdir(parents=True, exist_ok=True)
    seqs = [int(m.group(1)) for p in directory.iterdir() if (m := re.match(r"(\d+)-", p.name))]
    return directory / f"{max(seqs, default=0) + 1}-{step}.log"


def adopt(config: dict[str, Any], ticket: Ticket, tracker: Tracker, host: str) -> str:
    """Take over a ticket a person started by hand (a branch with status.json but no factory.json).

    Adding the queue label to such an issue hands it to the factory. This commits
    `factory.json` with `owner_host` set to this host and pushes; like the triage
    claim, the first machine to push wins. Returns `adopted`, `taken` (another
    machine's push won, or the file is already there) or `skipped` (nothing to adopt).
    """
    gitops.ensure_worktree(ticket.checkout, ticket.ticket_id, ticket.base)
    gitops.sync(ticket.worktree, ticket.ticket_id)
    path = ticket.worktree / ticket.dir_rel / "factory.json"
    if path.exists():
        return "taken"
    if st.read_status(ticket.worktree, ticket.ticket_id) is None:
        return "skipped"
    meta = {"ticket": ticket.ticket_id, "issue": ticket.issue, "project": ticket.project, "repo": ticket.repo,
            "owner_host": host, "risk": cfg.DEFAULT_RISK, "surfaces": [], "sensitive": [], "scope": "",
            "blocked_by": [], "adopted": True, "created_at": iso(utc_now())}
    path.write_text(json.dumps(meta, indent=2) + "\n", encoding="utf-8")
    before = gitops.head(ticket.worktree)
    gitops.commit_files(ticket.worktree, [f"{ticket.dir_rel}/factory.json"], f"chore(sdlc): adopt {ticket.ticket_id}")
    pushed = gitops.push(ticket.worktree, ticket.ticket_id)
    if not pushed.ok:
        gitops.reset_keep(ticket.worktree, before)
        path.unlink(missing_ok=True)
        if pushed.rejected:
            return "taken"
        raise gitops.GitError(["git", "push"], 1, pushed.message)
    _comment_once(tracker, ticket.issue, f"<!-- factory:adopt {ticket.ticket_id} -->",
                  f"The factory took over {ticket.ticket_ref} where it stands (on `{host}`), at risk "
                  f"**{cfg.DEFAULT_RISK}** since it was not triaged. Remove the `{config['labels']['queue']}` "
                  "label to take it back.")
    events.emit("info", ticket.project, ticket.ticket_id, config=config, ref=ticket.ticket_ref, issue=ticket.issue,
                detail="adopted a ticket started by hand")
    return "adopted"


# ---------------------------------------------------------------- advance


def advance(ctx: RunContext) -> Outcome:
    """Drive one ticket until it is done, parked, waiting on the provider, failing its environment, or held."""
    t = ctx.ticket
    config = cfg.effective_config(ctx.config, t.project, ctx.overrides)
    host = ctx.host or cfg.host_name(config)
    steps: list[StepReport] = []

    def out(kind: str, **kw: Any) -> Outcome:
        return Outcome(kind, steps=steps, **kw)

    def parked(status: dict[str, Any] | None, reason: str, detail: str = "", phase: str | None = None,
               verdict: answers.Verdict | None = None) -> Outcome:
        outcome = park(t, ctx.tracker, config, status, reason, detail, phase, verdict=verdict)
        outcome.steps = steps
        return outcome

    def report(step: StepReport) -> None:
        steps.append(step)
        if ctx.on_step:
            ctx.on_step(step)

    # 1. Worktree, fetch, fast-forward.
    try:
        gitops.ensure_worktree(t.checkout, t.ticket_id, t.base)
        gitops.sync(t.worktree, t.ticket_id)
    except gitops.GitError as exc:
        if _is_env_git_error(exc):
            return out("env-failure", detail=str(exc))
        return parked(None, "error", str(exc))

    try:
        repo_config, _ = gate_mod.load_repo_config(t.worktree, t.base)
    except gate_mod.RepoConfigError as exc:
        log.warning("%s; using default limits", exc)
        repo_config = {}
    limits = gate_mod.repo_limits(repo_config)
    max_attempts = int(limits["max_attempts"])
    timeout_s = ctx.run_timeout_s or float(limits["run_minutes"]) * 60
    risk = _read_risk(t)

    retried: set[str] = set()
    exited = False
    relayed = False
    runs = 0

    for _ in range(MAX_LOOPS):
        try:
            status = st.read_status(t.worktree, t.ticket_id)
        except st.StatusError as exc:
            return parked(None, "error", str(exc))

        # Relay a human answer to the last block before routing on it.
        if status is not None and status.get("status") != "running" and not relayed:
            relayed = True
            try:
                relay = relay_answers(t, ctx.tracker, config)
            except TrackerError as exc:
                if exc.env:
                    return out("env-failure", detail=str(exc))
                log.warning("relaying answers on %s: %s", t.ticket_id, exc)
            except gitops.GitError as exc:
                if _is_env_git_error(exc):
                    return out("env-failure", detail=str(exc))
                return parked(status, "error", f"relaying answers: {exc}")
            else:
                if relay.push is not None and relay.push.rejected:
                    return out("held", detail="answers push rejected: another run pushed first")
                if relay.relayed:
                    continue

        records = ledger.read_records(t.project)

        # 6. The gate after a passing build (also one whose gate never ran, e.g. after a restart).
        if _gate_due(t, status, records):
            result = _run_gate(ctx, t, host, risk, config, report)
            if result.push is not None and result.push.rejected:
                return out("held", phase="build", detail="gate push rejected: another run pushed first")
            if result.push is not None and not result.push.ok:
                return out("env-failure", phase="build", detail=f"gate push failed: {result.push.message}")
            continue

        # 2. Pick the phase.
        answered = status is not None and st.answered_since_block(t.worktree, t.ticket_id)
        run_exited = exited or _own_run_ended(t, status, host, records)
        choice = st.next_phase(status, answered=answered, stale_minutes=float(limits["stale_minutes"]),
                               run_exited=run_exited)
        if choice.action == "held":
            return out("held", phase=choice.phase, detail=choice.reason)
        if choice.action == "done":
            outcome = finish(t, ctx.tracker, config, status)
            outcome.steps = steps
            return outcome
        if choice.action == "human":
            assert status is not None
            reason = _block_reason(status, max_attempts)
            verdict = None
            if reason in ("spec-approval", "question"):
                # The factory answers for the operator when its policy allows; otherwise the person is asked.
                verdict = answers.decide(
                    config, t, ctx.tracker, status, reason, risk, host=host, block=_block_number(t),
                    next_log=lambda: next_log_path(t.project, t.ticket_id, "answer"), env=ctx.env,
                    on_start=ctx.on_start)
                if verdict.ran:
                    report(StepReport(step="answer", result=verdict.kind, cost_usd=verdict.cost_usd,
                                      agent=verdict.choice.agent if verdict.choice else None,
                                      model=verdict.choice.model if verdict.choice else None,
                                      effort=verdict.choice.effort if verdict.choice else None,
                                      duration_s=verdict.duration_s, note=verdict.detail))
                if verdict.kind == "answered":
                    continue
                if verdict.kind == "env-failure":
                    return out("env-failure", phase=choice.phase, detail=verdict.detail)
                if verdict.kind == "provider-wait":
                    return out("provider-wait", phase=choice.phase, detail=verdict.detail,
                               retry_after_s=verdict.retry_after_s)
                if verdict.kind == "held":
                    return out("held", phase=choice.phase, detail=verdict.detail)
            return parked(status, reason, str(status.get("summary") or ""), verdict=verdict)
        if choice.action == "invalid" or choice.phase is None:
            return parked(status, "error", choice.reason)
        phase = choice.phase

        # 3. Attempt cap. A human answer newer than the status resets it, as the contract says.
        used = st.attempts(status, phase)
        is_blocked = (status or {}).get("status") == "blocked"
        if used >= max_attempts and not is_blocked and not answered:
            return parked(status, "attempt-cap", f"{phase} used {used} of {max_attempts} attempts", phase=phase)

        # 4. Ticket budget.
        spent = ledger.ticket_cost(records, t.project, t.ticket_id)
        budget = float(config.get("limits", {}).get("ticket_budget_usd") or 0)
        if budget and spent >= budget:
            return parked(status, "budget", f"ticket cost ${spent:.2f} reached the budget ${budget:.2f}",
                          phase=phase)

        if (ctx.max_steps is not None and runs >= ctx.max_steps) or (ctx.should_stop and ctx.should_stop()):
            return out("stepped", phase=phase, detail=f"next: {phase}{' takeover' if choice.takeover else ''}")

        # 5. Resolve, run, sync, read.
        attempt = 1 if answered else used + 1
        try:
            spec = cfg.resolve_step(config, None, phase, risk, attempt)
        except cfg.ConfigError as exc:
            return parked(status, "error", str(exc), phase=phase)
        if phase in cfg.JUDGE_STEPS:
            conflict = _judge_conflict(config, records, t, status, phase, spec)
            if conflict:
                return parked(status, "error", conflict, phase=phase)

        agent_spec = config["agents"][spec.agent]
        prompt = agents.phase_prompt(
            agent_spec, phase, ticket_ref=t.ticket_ref, ticket_id=t.ticket_id,
            issue_description=ctx.tracker.describe(t.issue), queue_label=config["labels"]["queue"],
            takeover=choice.takeover,
        )
        log_path = next_log_path(t.project, t.ticket_id, phase)
        before = gitops.last_commit(t.worktree, t.status_rel)
        if ctx.on_start:
            ctx.on_start(phase, spec)
        try:
            set_state_label(ctx.tracker, t.issue, config["labels"], "running")
        except TrackerError as exc:
            log.warning("labelling %s: %s", t.ticket_id, exc)
        events.emit("step-started", t.project, t.ticket_id, config=config, step=phase, ref=t.ticket_ref,
                    detail=f"{spec.agent} {spec.model} {spec.effort}, attempt {attempt}")
        started = utc_now()
        result = agents.run_agent(agent_spec, spec.model, spec.effort, prompt, cwd=t.worktree, log_path=log_path,
                                  timeout_s=timeout_s, prices=config.get("prices_usd_per_mtok"), env=ctx.env,
                                  launch=launch.for_step(config, t.project, t.ticket_id, phase, log_path))
        runs += 1

        sync_error: gitops.GitError | None = None
        new_status: dict[str, Any] | None = None
        if not result.env_failure:
            try:
                gitops.sync(t.worktree, t.ticket_id)
            except gitops.GitError as exc:
                sync_error = exc
            try:
                new_status = st.read_status(t.worktree, t.ticket_id)
            except st.StatusError:
                new_status = None
        updated = (new_status is not None and new_status.get("phase") == phase
                   and gitops.last_commit(t.worktree, t.status_rel) != before)
        completed = updated and (new_status or {}).get("status") != "running"
        label = _run_label(result, new_status, updated)
        _ledger_run(t, host, phase, attempt, spec, risk, label, new_status, result, started, log_path,
                    "takeover" if choice.takeover else "")
        report(StepReport(step=phase, result=label, artifact=(new_status or {}).get("artifact") if updated else None,
                          cost_usd=result.cost_usd, agent=spec.agent, model=spec.model, effort=spec.effort,
                          attempt=attempt, takeover=choice.takeover, duration_s=result.duration_s,
                          note=result.error))
        events.emit("step-finished", t.project, t.ticket_id, config=config, step=phase, ref=t.ticket_ref,
                    detail=f"{label}, ${result.cost_usd:.2f}")

        if result.env_failure:
            return out("env-failure", phase=phase, detail=result.error)
        if sync_error is not None:
            if _is_env_git_error(sync_error):
                return out("env-failure", phase=phase, detail=str(sync_error))
            return parked(new_status or status, "error", str(sync_error), phase=phase)
        if result.provider_wait and not completed:
            wait = float(config.get("limits", {}).get("provider_wait_seconds", 900))
            return out("provider-wait", phase=phase, detail=result.error, retry_after_s=wait)
        if not updated:
            reason = "left no status.json" if new_status is None else "did not update status.json"
            if phase in retried:
                return parked(new_status or status, "error", f"{phase} {reason} (after one retry)", phase=phase)
            retried.add(phase)
            exited = choice.takeover
            continue
        if not completed:
            exited = True  # interrupted: same phase again, as a takeover
            continue
        exited = False
        # 7. Follow `next` (the loop reads status.json again).

    return parked(None, "error", f"no outcome after {MAX_LOOPS} steps")


# ---------------------------------------------------------------- advance helpers


def _is_env_git_error(exc: gitops.GitError) -> bool:
    """Fetch failures and a missing git binary are environment failures."""
    return isinstance(exc, gitops.FetchError) or exc.returncode is None


def _read_risk(t: Ticket) -> str | None:
    path = t.worktree / t.dir_rel / "factory.json"
    try:
        return json.loads(path.read_text(encoding="utf-8")).get("risk")
    except (OSError, json.JSONDecodeError, AttributeError):
        return None


def _run_label(result: agents.RunResult, new_status: dict[str, Any] | None, updated: bool) -> str:
    if result.env_failure:
        return "env-failure"
    if updated and new_status and new_status.get("status") != "running":
        return str(new_status.get("status"))
    if result.timed_out:
        return "timeout"
    if result.provider_wait:
        return "provider-wait"
    if new_status is None:
        return "missing"
    if not updated:
        return "not-updated"
    return "interrupted"


def _ledger_run(t: Ticket, host: str, phase: str, attempt: int, spec: cfg.StepChoice, risk: str | None,
                label: str, new_status: dict[str, Any] | None, result: agents.RunResult, started: Any,
                log_path: Path, note: str) -> None:
    ledger.append({
        "at": iso(started), "host": host, "project": t.project, "ticket": t.ticket_id, "kind": "run",
        "step": phase, "attempt": attempt, "agent": spec.agent, "model": spec.model, "effort": spec.effort,
        "risk": cfg.normalize_risk(risk), "result": label, "next": (new_status or {}).get("next"),
        "cost_usd": round(result.cost_usd, 6), "duration_s": round(result.duration_s, 1),
        "exit_code": result.exit_code, "log": str(log_path), "findings_open": st.open_findings_count(new_status),
        "note": note,
    })


def _gate_due(t: Ticket, status: dict[str, Any] | None, records: list[dict[str, Any]]) -> bool:
    """A passing build whose head has no gate record yet."""
    if not status or status.get("phase") != "build" or status.get("status") != "pass":
        return False
    last = ledger.last_record(records, project=t.project, ticket=t.ticket_id, kind="gate")
    return not (last and last.get("head") == gitops.head(t.worktree))


def _run_gate(ctx: RunContext, t: Ticket, host: str, risk: str | None, config: dict[str, Any],
              report: Callable[[StepReport], None]) -> gate_mod.GateResult:
    log_path = next_log_path(t.project, t.ticket_id, "gate")
    if ctx.on_start:
        ctx.on_start("gate", None)
    started = utc_now()
    result = gate_mod.run_gate(t.worktree, t.ticket_id, t.base, list(config.get("protected_paths") or []),
                               timeout_s=ctx.gate_timeout_s, log_path=log_path)
    label = "pass" if result.passed else "fail"
    try:
        new_status = st.read_status(t.worktree, t.ticket_id)
    except st.StatusError:
        new_status = None
    ledger.append({
        "at": iso(started), "host": host, "project": t.project, "ticket": t.ticket_id, "kind": "gate",
        "step": "gate", "attempt": None, "agent": None, "model": None, "effort": None,
        "risk": cfg.normalize_risk(risk), "result": label, "next": (new_status or {}).get("next"),
        "cost_usd": 0.0, "duration_s": round(result.duration_s, 1), "exit_code": None, "log": str(log_path),
        "findings_open": st.open_findings_count(new_status), "note": result.message, "head": result.head,
    })
    report(StepReport(step="gate", result=label, artifact=result.evidence, duration_s=result.duration_s,
                      note=result.message))
    events.emit("step-finished", t.project, t.ticket_id, config=config, step="gate", ref=t.ticket_ref, detail=label)
    return result


def _own_run_ended(t: Ticket, status: dict[str, Any] | None, host: str, records: list[dict[str, Any]]) -> bool:
    """True when the `running` status was committed during a run of ours that has since ended (per the ledger)."""
    if not status or status.get("status") != "running":
        return False
    sha = gitops.last_commit(t.worktree, t.status_rel)
    if not sha:
        return False
    committed = gitops.commit_time(t.worktree, sha)
    slack = timedelta(seconds=OWN_RUN_SLACK_S)
    for record in ledger.filter_records(records, project=t.project, ticket=t.ticket_id, kind="run", host=host,
                                        step=status.get("phase")):
        start = parse_time(record.get("at"))
        if start is None:
            continue
        end = start + timedelta(seconds=float(record.get("duration_s") or 0))
        if start - slack <= committed <= end + slack:
            return True
    return False


def _judge_conflict(config: dict[str, Any], records: list[dict[str, Any]], t: Ticket,
                    status: dict[str, Any] | None, phase: str, spec: cfg.StepChoice) -> str:
    """Why this judge may not run (same family as the agent that ran the last build), or ''."""
    build_agent = None
    for record in reversed(ledger.filter_records(records, project=t.project, ticket=t.ticket_id, kind="run",
                                                 step="build")):
        if record.get("result") not in ("env-failure", "provider-wait"):
            build_agent = record.get("agent")
            break
    if build_agent is None and status and status.get("phase") == "build":
        build_agent = (status.get("run") or {}).get("agent")
    family = cfg.agent_family(config, build_agent)
    if family and family == spec.family:
        return (f"{phase} would run on {spec.agent} (family {family}), the family of the agent that built "
                f"({build_agent}); author and judge must differ")
    return ""


def _block_reason(status: dict[str, Any], max_attempts: int) -> str:
    """Why a `next: human` status waits: the spec approval, a question, or the attempt cap."""
    phase = str(status.get("phase") or "")
    if (not st.questions(status) and status.get("status") == "blocked"
            and st.attempts(status, phase) >= max_attempts):
        return "attempt-cap"
    return "spec-approval" if phase == "define" else "question"


# ---------------------------------------------------------------- parking


def _block_number(t: Ticket) -> int:
    """The number of commits up to the last change of status.json (0 when unknown)."""
    try:
        sha = gitops.last_commit(t.worktree, t.status_rel)
        return gitops.rev_count(t.worktree, sha) if sha else 0
    except (gitops.GitError, OSError):
        return 0


def _park_body(t: Ticket, status: dict[str, Any] | None, reason: str, detail: str, phase: str,
               verdict: answers.Verdict | None = None) -> str:
    lines = [f"**The factory needs you** on {t.ticket_ref}: `{phase}` is parked ({reason})."]
    views = verdict.views if verdict else {}
    if verdict and verdict.detail:
        lines += ["", verdict.detail]
    summary = str((status or {}).get("summary") or "")
    if detail:
        lines += ["", detail]
    if summary and summary != detail:
        lines += ["", summary]
    qs = st.questions(status)
    if reason in ("spec-approval", "question") and qs:
        lines += ["", "**Questions**"]
        for q in qs:
            lines.append(f"- **{q.get('id', '?')}**: {q.get('question', '')}")
            if q.get("recommendation"):
                lines.append(f"  Recommended: {q['recommendation']}")
            if q.get("why_human"):
                lines.append(f"  Why a person: {q['why_human']}")
            if views.get(str(q.get("id"))):
                lines.append(f"  The factory's view: {views[str(q.get('id'))]}")
        lines += ["", "Reply `approved` to accept every recommendation, or answer by question id "
                      "(for example `q1: ...`)."]
    elif reason in ("spec-approval", "question"):
        lines += ["", "Reply `approved` to approve, or reply with what to change."]
    elif reason == "attempt-cap":
        findings = st.open_findings(status)
        if findings:
            lines += ["", "**Open findings**"]
            for f in findings:
                evidence = f" ({f['evidence']})" if f.get("evidence") else ""
                lines.append(f"- **{f.get('id', '?')}** ({f.get('severity', '?')}): {f.get('title', '')}{evidence}")
        lines += ["", "Reply with how to go on: continue, change the spec, or stop. A reply resets the attempts."]
    elif reason == "budget":
        lines += ["", "Raise `limits.ticket_budget_usd` for this project, then reply to continue."]
    elif reason == "merge":
        lines += ["", "Merge the pull request to finish the ticket."]
    elif reason == "error":
        lines += ["", "Fix the cause, then reply to retry."]
    else:
        lines += ["", "Reply on this issue to continue."]
    artifact = (status or {}).get("artifact")
    if artifact:
        lines += ["", f"Artifact: `{artifact}` on branch `{t.ticket_id}`."]
    return "\n".join(lines)


def park(ticket: Ticket, tracker: Tracker, config: dict[str, Any], status: dict[str, Any] | None, reason: str,
         detail: str = "", phase: str | None = None, verdict: answers.Verdict | None = None) -> Outcome:
    """Park a ticket: comment once per block (hidden marker), set the needs-you label, and announce it once."""
    phase = phase or str((status or {}).get("phase") or "define")
    marker = block_marker(phase, _block_number(ticket))
    note = ""
    try:
        if not any(marker in c.body for c in tracker.comments(ticket.issue)):
            tracker.comment(ticket.issue,
                            f"{marker}\n{_park_body(ticket, status, reason, detail, phase, verdict)}")
            count = len(st.questions(status)) if reason in ("spec-approval", "question") else 0
            what = f"{reason}, {count} question{'s' if count != 1 else ''}" if count else reason
            events.emit("needs-you", ticket.project, ticket.ticket_id, config=config, step=phase,
                        ref=ticket.ticket_ref, issue=ticket.issue, url=tracker.issue_url(ticket.issue),
                        detail=what)
        set_state_label(tracker, ticket.issue, config["labels"], "needs_you")
    except TrackerError as exc:
        log.warning("parking %s: %s", ticket.ticket_id, exc)
        note = f" (tracker: {exc})"
    return Outcome("parked", reason=reason, phase=phase, detail=detail + note)


def relay_answers(ticket: Ticket, tracker: Tracker, config: dict[str, Any]) -> RelayResult:
    """Append operator/approver comments newer than the last block comment to answers.md; commit, push, unlabel.

    Comments that carry a factory marker are the factory's own and never answers.
    Each relayed comment is recorded by id, so a comment is relayed once.
    """
    comments = tracker.comments(ticket.issue)
    block_index = None
    for index, comment in enumerate(comments):
        if BLOCK_MARK_RE.search(comment.body):
            block_index = index
    if block_index is None:
        return RelayResult()
    allowed = {tracker.operator().lower(), *(str(a).lower() for a in config.get("approvers") or [])}
    candidates = [c for c in comments[block_index + 1:]
                  if c.author.lower() in allowed and FACTORY_MARK not in c.body]
    if not candidates:
        return RelayResult()

    gitops.sync(ticket.worktree, ticket.ticket_id)
    rel = f"{ticket.dir_rel}/answers.md"
    path = ticket.worktree / rel
    text = path.read_text(encoding="utf-8") if path.exists() else ""
    new = [c for c in candidates if comment_marker(c.id) not in text]
    if not new:
        return RelayResult()
    if not text:
        text = f"# Answers for {ticket.ticket_ref}\n"
    for c in new:
        text = text.rstrip("\n") + f"\n\n## @{c.author} at {c.created_at}\n{comment_marker(c.id)}\n\n{c.body.rstrip()}\n"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")
    before = gitops.head(ticket.worktree)
    committed = gitops.commit_files(ticket.worktree, [rel], f"chore(sdlc): answers {ticket.ticket_id}")
    pushed = gitops.push(ticket.worktree, ticket.ticket_id)
    if not pushed.ok:
        if committed:
            gitops.reset_keep(ticket.worktree, before)
        log.warning("answers for %s not pushed: %s", ticket.ticket_id, pushed.message)
        return RelayResult(push=pushed)
    set_state_label(tracker, ticket.issue, config["labels"], "running")
    return RelayResult(relayed=[c.id for c in new], committed=committed, push=pushed)


# ---------------------------------------------------------------- finishing

HEADING_RE = re.compile(r"^(#{1,6})\s+(.*?)\s*#*\s*$")
ITEM_RE = re.compile(r"^\s{0,3}(?:[-*+]|\d+[.)])\s+(.*\S)\s*$")
EMPTY_ITEM_RE = re.compile(r"^[(_*]*\s*(none|n/a|nothing)\b", re.IGNORECASE)


def parse_followups(text: str) -> list[str]:
    """The items of the `## Follow-ups` list in ship.md (empty when there is none)."""
    items: list[str] = []
    inside = False
    for line in (text or "").splitlines():
        heading = HEADING_RE.match(line)
        if heading:
            if inside:
                break
            title = heading.group(2).strip().rstrip(":")
            inside = re.fullmatch(r"follow[- ]?ups?", title, re.IGNORECASE) is not None
            continue
        if not inside:
            continue
        item = ITEM_RE.match(line)
        if item:
            items.append(re.sub(r"^\[[ xX]\]\s+", "", item.group(1)))
        elif line.strip() and items and line[:1] in (" ", "\t"):
            items[-1] += " " + line.strip()
    return [i for i in items if not EMPTY_ITEM_RE.match(i)]


def _followup_title(item: str) -> str:
    text = re.sub(r"[*_`]", "", item).strip()
    text = text.split("\n", 1)[0]
    return text if len(text) <= 80 else text[:77].rstrip() + "..."


def file_followups(ticket: Ticket, tracker: Tracker, config: dict[str, Any], items: list[str],
                   parent_body: str = "") -> list[int]:
    """File follow-ups as issues; idempotent.

    With `followups: "execute"` they get the queue label and run on their own.
    A follow-up of a follow-up is only proposed (`factory:proposed`), so a chain
    of them cannot keep the factory running without anyone having asked.
    """
    if not items:
        return []
    labels = config["labels"]
    chained = FOLLOWUP_MARK in (parent_body or "")
    target = labels["queue"] if config.get("followups") == "execute" and not chained else labels["proposed"]
    existing = []
    for label in dict.fromkeys((labels["queue"], labels["proposed"])):
        existing.extend(tracker.list_issues(label, state="all"))
    numbers: list[int] = []
    for index, item in enumerate(items, 1):
        marker = f"<!-- factory:followup {ticket.ticket_id} {index} -->"
        found = next((issue for issue in existing if marker in issue.body), None)
        if found is not None:
            numbers.append(found.number)
            continue
        body = (f"{item}\n\nFollow-up of #{ticket.issue} ({ticket.ticket_ref}), listed in "
                f"`{ticket.dir_rel}/ship.md`.\n\n{marker}")
        numbers.append(tracker.create_issue(_followup_title(item), body, [target]).number)
    return numbers


def _comment_once(tracker: Tracker, issue: int, marker: str, body: str) -> None:
    if not any(marker in c.body for c in tracker.comments(issue)):
        tracker.comment(issue, f"{marker}\n{body}")


def _read_artifact(ticket: Ticket, name: str) -> str:
    path = ticket.worktree / ticket.dir_rel / name
    if path.exists():
        return path.read_text(encoding="utf-8")
    try:
        return gitops.read_branch_file(ticket.checkout, ticket.ticket_id, f"{ticket.dir_rel}/{name}") or ""
    except gitops.GitError:
        return ""


def _cleanup(ticket: Ticket) -> bool:
    try:
        return gitops.remove_worktree(ticket.checkout, ticket.ticket_id)
    except gitops.GitError as exc:
        log.warning("cleanup of %s: %s", ticket.ticket_id, exc)
        return False


def finish(ticket: Ticket, tracker: Tracker, config: dict[str, Any], status: dict[str, Any] | None) -> Outcome:
    """Handle `next: done`: a split define is done; a ship is done once its PR is merged, else parked `merge`."""
    labels = config["labels"]
    phase = str((status or {}).get("phase") or "ship")
    done_marker = f"<!-- factory:done {ticket.ticket_id} -->"
    try:
        issue = tracker.get_issue(ticket.issue)
        if labels["done"] in issue.labels:
            cleaned = phase == "define" or _cleanup(ticket)
            return Outcome("done", phase=phase, detail="already done" + ("" if cleaned else "; worktree kept (dirty)"))
        if phase == "define":
            _comment_once(tracker, ticket.issue, done_marker,
                          f"{ticket.ticket_ref} was split into child tickets; see the spec on branch "
                          f"`{ticket.ticket_id}`. This issue stays open as their map, and the factory "
                          "drives each child on its own.")
            tracker.add_labels(ticket.issue, [labels["done"]])
            set_state_label(tracker, ticket.issue, labels, None)
            events.emit("done", ticket.project, ticket.ticket_id, config=config, ref=ticket.ticket_ref,
                        issue=ticket.issue, url=tracker.issue_url(ticket.issue), detail="split into child tickets")
            return Outcome("done", phase=phase, detail="split into child tickets")
        pr = tracker.find_pr(ticket.ticket_id)
        if pr is None or not pr.merged:
            what = f"pull request {pr.url or '#' + str(pr.number)}" if pr else f"no pull request for `{ticket.ticket_id}`"
            detail = f"{what} is not merged" if pr else what
            return park(ticket, tracker, config, status, "merge", detail, phase=phase)
        followups = file_followups(ticket, tracker, config, parse_followups(_read_artifact(ticket, "ship.md")),
                                   parent_body=issue.body)
        body = f"{ticket.ticket_ref} is merged ({pr.url or '#' + str(pr.number)})."
        if followups:
            body += " Follow-ups: " + ", ".join(f"#{n}" for n in followups) + "."
        _comment_once(tracker, ticket.issue, done_marker, body)
        tracker.add_labels(ticket.issue, [labels["done"]])
        set_state_label(tracker, ticket.issue, labels, None)
        events.emit("done", ticket.project, ticket.ticket_id, config=config, ref=ticket.ticket_ref,
                    issue=ticket.issue, url=tracker.issue_url(ticket.issue),
                    detail="merged" + (f", {len(followups)} follow-up{'s' if len(followups) != 1 else ''}"
                                       if followups else ""))
    except TrackerError as exc:
        if exc.env:
            return Outcome("env-failure", phase=phase, detail=str(exc))
        return Outcome("parked", reason="error", phase=phase, detail=f"finishing: {exc}")
    cleaned = _cleanup(ticket)
    detail = f"merged: {pr.url or '#' + str(pr.number)}"
    if followups:
        detail += "; follow-ups " + ", ".join(f"#{n}" for n in followups)
    if not cleaned:
        detail += "; worktree kept (dirty)"
    return Outcome("done", phase=phase, detail=detail)
