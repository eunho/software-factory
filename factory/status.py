"""Read `status.json` (the truth of a ticket) and decide what runs next.

The shapes are those of `phase-contract.md` in the sdlc-guide skill.
"""
from __future__ import annotations

import copy
import json
from dataclasses import dataclass
from datetime import datetime
from pathlib import Path
from typing import Any

from factory import gitops
from factory.timeutil import parse_time, utc_now

PHASES = ("define", "plan", "build", "verify", "review", "ship")
ARTIFACT_DIR = "docs/sdlc"
DEFAULT_STALE_MINUTES = 30
GATE_FINDING_ID = "gate"


class StatusError(ValueError):
    """`status.json` exists but is not a JSON object."""


@dataclass
class PhaseChoice:
    """What the router decided.

    `action` is `run` (start `phase`, with `takeover` when the last run was
    interrupted), `done`, `human` (waiting for an answer to the block of
    `phase`), `held` (a live run holds the ticket) or `invalid` (status names
    no routable phase).
    """

    action: str
    phase: str | None = None
    takeover: bool = False
    reason: str = ""


# ---------------------------------------------------------------- paths and reading


def ticket_dir(ticket_id: str) -> str:
    """`docs/sdlc/<ticket-id>` (relative to the repo root)."""
    return f"{ARTIFACT_DIR}/{ticket_id}"


def status_rel(ticket_id: str) -> str:
    """`docs/sdlc/<ticket-id>/status.json`."""
    return f"{ticket_dir(ticket_id)}/status.json"


def parse_status(text: str) -> dict[str, Any]:
    """Parse status.json text; StatusError when it is not a JSON object."""
    try:
        data = json.loads(text)
    except json.JSONDecodeError as exc:
        raise StatusError(f"status.json is not valid JSON: {exc}") from exc
    if not isinstance(data, dict):
        raise StatusError("status.json is not a JSON object")
    return data


def read_status(worktree: str | Path, ticket_id: str) -> dict[str, Any] | None:
    """The worktree's status.json, None when missing; StatusError when malformed."""
    path = Path(worktree) / status_rel(ticket_id)
    if not path.exists():
        return None
    return parse_status(path.read_text(encoding="utf-8"))


def read_status_from_origin(repo: str | Path, ticket_id: str) -> dict[str, Any] | None:
    """status.json from `origin/<ticket-id>` without a worktree; None when missing."""
    text = gitops.read_branch_file(repo, ticket_id, status_rel(ticket_id))
    return None if text is None else parse_status(text)


def write_status(worktree: str | Path, ticket_id: str, status: dict[str, Any]) -> Path:
    """Write status.json (2-space indent, trailing newline) and return its path."""
    path = Path(worktree) / status_rel(ticket_id)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(status, indent=2) + "\n", encoding="utf-8")
    return path


# ---------------------------------------------------------------- fields


def heartbeat_age_s(status: dict[str, Any] | None, now: datetime | None = None) -> float | None:
    """Seconds since `run.heartbeat_at` (or `run.started_at`); None when neither is set."""
    run = (status or {}).get("run") or {}
    beat = parse_time(run.get("heartbeat_at")) or parse_time(run.get("started_at"))
    if beat is None:
        return None
    return ((now or utc_now()) - beat).total_seconds()


def is_stale(status: dict[str, Any] | None, stale_minutes: float = DEFAULT_STALE_MINUTES,
             now: datetime | None = None) -> bool:
    """True when the heartbeat is older than `stale_minutes`, or missing."""
    age = heartbeat_age_s(status, now)
    return age is None or age >= stale_minutes * 60


def attempts(status: dict[str, Any] | None, phase: str) -> int:
    """`attempts[phase]`, 0 when absent."""
    try:
        return int(((status or {}).get("attempts") or {}).get(phase) or 0)
    except (TypeError, ValueError):
        return 0


def open_findings(status: dict[str, Any] | None) -> list[dict[str, Any]]:
    """Findings with `open` true."""
    return [f for f in (status or {}).get("findings") or [] if isinstance(f, dict) and f.get("open")]


def open_findings_count(status: dict[str, Any] | None) -> int:
    """How many findings are open."""
    return len(open_findings(status))


def questions(status: dict[str, Any] | None) -> list[dict[str, Any]]:
    """The status's questions (filled when blocked)."""
    return [q for q in (status or {}).get("questions") or [] if isinstance(q, dict)]


def with_gate_finding(status: dict[str, Any], command: str, evidence: str) -> dict[str, Any]:
    """A copy of status set to `fail`, `next: build`, with the gate finding replacing any earlier one."""
    updated = copy.deepcopy(status)
    updated["status"] = "fail"
    updated["next"] = "build"
    findings = [f for f in updated.get("findings") or [] if not (isinstance(f, dict) and f.get("id") == GATE_FINDING_ID)]
    findings.append({
        "id": GATE_FINDING_ID,
        "severity": "blocker",
        "title": f"Deterministic gate failed: {command}",
        "evidence": evidence,
        "open": True,
    })
    updated["findings"] = findings
    return updated


# ---------------------------------------------------------------- routing


def answered_since_block(worktree: str | Path, ticket_id: str) -> bool:
    """True when `answers.md` was committed after the last change to status.json on this branch."""
    answers = gitops.last_commit(worktree, f"{ticket_dir(ticket_id)}/answers.md")
    if not answers:
        return False
    status_commit = gitops.last_commit(worktree, status_rel(ticket_id))
    if not status_commit:
        return True
    return answers != status_commit and gitops.is_ancestor(worktree, status_commit, answers)


def next_phase(
    status: dict[str, Any] | None,
    *,
    answered: bool = False,
    stale_minutes: float = DEFAULT_STALE_MINUTES,
    run_exited: bool = False,
    now: datetime | None = None,
) -> PhaseChoice:
    """Step 2 of "The runner": pick the phase to run, or say why none runs.

    `answered` means a human answer is newer than the block; `run_exited` means
    the run that left `status: running` is known to have exited.
    """
    if status is None:
        return PhaseChoice("run", "define")
    phase = status.get("phase")
    if status.get("status") == "running":
        if phase not in PHASES:
            return PhaseChoice("invalid", reason=f"running status names unknown phase {phase!r}")
        if run_exited or is_stale(status, stale_minutes, now):
            return PhaseChoice("run", phase, takeover=True, reason="interrupted")
        run_id = (status.get("run") or {}).get("id", "?")
        return PhaseChoice("held", phase, reason=f"held by run {run_id}")
    nxt = status.get("next")
    if nxt == "done":
        return PhaseChoice("done", phase)
    if nxt == "human":
        if phase not in PHASES:
            return PhaseChoice("invalid", reason=f"blocked status names unknown phase {phase!r}")
        if answered:
            return PhaseChoice("run", phase, reason="answered")
        return PhaseChoice("human", phase, reason="waiting for an answer")
    if nxt in PHASES:
        return PhaseChoice("run", nxt)
    return PhaseChoice("invalid", phase, reason=f"status.json next is {nxt!r}")
