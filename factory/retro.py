"""The retro step: once per troubled ticket, run the sdlc-retro skill to turn its trouble into checks.

It runs after a ticket finishes or parks at its attempt cap, and only when the
ticket's status shows a phase at `max_attempts` or the ledger shows a phase
that ended `blocked` other than define (the spec approval). The ledger's
`retro` run record is what makes it once. A retro failure is logged and never
blocks anything.
"""
from __future__ import annotations

import json
import logging
from typing import Any, Callable

from factory import agents, gitops, launch, ledger
from factory import config as cfg
from factory import gate as gate_mod
from factory import status as st
from factory.runner import Ticket, next_log_path
from factory.timeutil import iso, utc_now
from factory.tracker import Tracker

log = logging.getLogger(__name__)

MODES = ("auto", "off")

RETRO_BODY = """\
Ticket {ref} is {issue}. Ticket id and branch: {ticket_id}.
It needed help: {why}. Its artifacts (status.json and its history,
decisions.tsv, verify.md, review.md, answers.md) are on origin/{ticket_id} under
docs/sdlc/{ticket_id}/. Read them with git (git log, git show
origin/{ticket_id}:<path>) without checking the branch out.
You are in the project's main checkout. Change nothing here: no edits, commits,
branch switches or pushes.
{deliver}
You run unattended: never wait at a prompt. Never start other agents or
terminals and never invoke sdlc-orchestrate.
End with a short report: each mistake class, its evidence, and the level of fix chosen.
"""
DELIVER_ISSUES = ("Deliver each guardrail as its own new issue in this tracker, labeled `{label}`, so it goes\n"
                  "through the normal cycle and its spec approval.")
DELIVER_REPORT = "This tracker is local: list each guardrail in your final report instead of filing it."


def retro_mode(config: dict[str, Any]) -> str:
    """`retro` from the config: `auto` (default) or `off`."""
    mode = str(config.get("retro", "auto"))
    return mode if mode in MODES else "auto"


def reasons(status: dict[str, Any] | None, records: list[dict[str, Any]], project: str, ticket_id: str,
            max_attempts: int) -> list[str]:
    """Why this ticket deserves a retro (empty when it does not)."""
    found: list[str] = []
    capped = [p for p in st.PHASES if st.attempts(status, p) >= max_attempts]
    if capped:
        found.append(f"{', '.join(capped)} reached {max_attempts} attempts")
    blocked = sorted({str(r.get("step")) for r in ledger.filter_records(records, project=project, ticket=ticket_id,
                                                                       kind="run")
                      if r.get("result") == "blocked" and r.get("step") not in ("define", "retro")})
    if blocked:
        found.append(f"{', '.join(blocked)} ended blocked between the gates")
    return found


def already_ran(records: list[dict[str, Any]], project: str, ticket_id: str) -> bool:
    """True when the ledger has a retro run for this ticket."""
    return bool(ledger.filter_records(records, project=project, ticket=ticket_id, kind="run", step="retro"))


def retro_prompt(agent: dict[str, Any], ticket: Ticket, tracker: Tracker, why: str, proposed_label: str) -> str:
    """`/sdlc-retro <REF>`, a blank line, then the context block."""
    deliver = DELIVER_REPORT if tracker.kind == "local" else DELIVER_ISSUES.format(label=proposed_label)
    body = RETRO_BODY.format(ref=ticket.ticket_ref, issue=tracker.describe(ticket.issue), ticket_id=ticket.ticket_id,
                             why=why, deliver=deliver)
    first = f"{agent.get('skill_prefix', '/')}sdlc-retro {ticket.ticket_ref}"
    return f"{first}\n\n{body}"


def maybe_run(
    config: dict[str, Any],
    ticket: Ticket,
    tracker: Tracker,
    outcome_kind: str,
    outcome_reason: str | None,
    *,
    host: str,
    env: dict[str, str] | None = None,
    timeout_s: float | None = None,
    on_start: Callable[[str, cfg.StepChoice | None], None] | None = None,
) -> str | None:
    """Run the retro when it is due; returns its ledger result, or None when it did not run. Never raises."""
    try:
        eff = cfg.effective_config(config, ticket.project)
        if retro_mode(eff) == "off":
            return None
        if not (outcome_kind == "done" or (outcome_kind == "parked" and outcome_reason == "attempt-cap")):
            return None
        records = ledger.read_records(ticket.project)
        if already_ran(records, ticket.project, ticket.ticket_id):
            return None
        try:
            repo_config, _ = gate_mod.load_repo_config(ticket.checkout, ticket.base)
        except gate_mod.RepoConfigError:
            repo_config = {}
        limits = gate_mod.repo_limits(repo_config)
        status = st.read_status_from_origin(ticket.checkout, ticket.ticket_id)
        why = reasons(status, records, ticket.project, ticket.ticket_id, int(limits["max_attempts"]))
        if not why:
            return None
        return _run(eff, ticket, tracker, "; ".join(why), host=host, env=env,
                    timeout_s=timeout_s or float(limits["run_minutes"]) * 60, on_start=on_start)
    except Exception:  # a retro never blocks anything
        log.exception("retro of %s failed", ticket.ticket_id)
        return None


def _run(eff: dict[str, Any], ticket: Ticket, tracker: Tracker, why: str, *, host: str,
         env: dict[str, str] | None, timeout_s: float,
         on_start: Callable[[str, cfg.StepChoice | None], None] | None) -> str:
    risk = None
    try:
        text = gitops.read_branch_file(ticket.checkout, ticket.ticket_id, f"{ticket.dir_rel}/factory.json")
        risk = (json.loads(text) or {}).get("risk") if text else None
    except (ValueError, gitops.GitError):
        risk = None
    choice = cfg.resolve_step(eff, None, "retro", risk, 1)
    agent = eff["agents"][choice.agent]
    prompt = retro_prompt(agent, ticket, tracker, why, eff["labels"]["proposed"])
    log_path = next_log_path(ticket.project, ticket.ticket_id, "retro")
    if on_start:
        on_start("retro", choice)
    started = utc_now()
    result = agents.run_agent(agent, choice.model, choice.effort, prompt, cwd=ticket.checkout, log_path=log_path,
                              timeout_s=timeout_s, prices=eff.get("prices_usd_per_mtok"), env=env,
                              launch=launch.for_step(eff, ticket.project, ticket.ticket_id, "retro", log_path))
    if result.env_failure:
        label = "env-failure"
    elif result.provider_wait:
        label = "provider-wait"
    elif result.timed_out:
        label = "timeout"
    else:
        label = "fail" if result.failed else "pass"
    ledger.append({
        "at": iso(started), "host": host, "project": ticket.project, "ticket": ticket.ticket_id, "kind": "run",
        "step": "retro", "attempt": 1, "agent": choice.agent, "model": choice.model, "effort": choice.effort,
        "risk": cfg.normalize_risk(risk), "result": label, "next": None, "cost_usd": round(result.cost_usd, 6),
        "duration_s": round(result.duration_s, 1), "exit_code": result.exit_code, "log": str(log_path),
        "findings_open": 0, "note": why[:500],
    })
    if label != "pass":
        log.warning("retro of %s ended %s: %s", ticket.ticket_id, label, result.error)
    return label
