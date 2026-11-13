"""The append-only ledger: one JSON line per run, gate, triage or event, per project.

`$FACTORY_HOME/ledger/<project>.jsonl`. Writers take an exclusive file lock, so
several processes can append at once. Summaries take an iterable of records
so one read can feed several of them.
"""
from __future__ import annotations

import fcntl
import json
import logging
from collections import defaultdict
from datetime import timedelta
from pathlib import Path
from typing import Any, Iterable, Iterator

from factory import config as cfg
from factory.timeutil import parse_time, utc_day, utc_now_iso

log = logging.getLogger(__name__)

KINDS = ("run", "gate", "triage", "event")
STEP_FIELDS = ("step", "agent", "model", "effort", "result", "cost_usd", "duration_s", "at", "host")


def ledger_file(project: str, directory: str | Path | None = None) -> Path:
    """`<ledger dir>/<project>.jsonl`."""
    return Path(directory or cfg.ledger_dir()) / f"{project}.jsonl"


def append(record: dict[str, Any], *, directory: str | Path | None = None) -> dict[str, Any]:
    """Append one record (it must name `project`); fills `at` and `host` when missing. Returns what was written."""
    if not record.get("project"):
        raise ValueError("a ledger record needs a project")
    full = {"at": None, "host": None, **record}
    full["at"] = full["at"] or utc_now_iso()
    full["host"] = full["host"] or cfg.host_name()
    path = ledger_file(full["project"], directory)
    path.parent.mkdir(parents=True, exist_ok=True)
    line = json.dumps(full, separators=(",", ":"), ensure_ascii=False) + "\n"
    with open(path, "a", encoding="utf-8") as fh:
        fcntl.flock(fh, fcntl.LOCK_EX)
        try:
            fh.write(line)
            fh.flush()
        finally:
            fcntl.flock(fh, fcntl.LOCK_UN)
    return full


def iter_records(project: str | None = None, *, directory: str | Path | None = None) -> Iterator[dict[str, Any]]:
    """Every record of one project, or of all projects when `project` is None. Bad lines are skipped."""
    base = Path(directory or cfg.ledger_dir())
    paths = [ledger_file(project, base)] if project else sorted(base.glob("*.jsonl"))
    for path in paths:
        if not path.exists():
            continue
        with open(path, encoding="utf-8") as fh:
            for number, line in enumerate(fh, 1):
                line = line.strip()
                if not line:
                    continue
                try:
                    record = json.loads(line)
                except json.JSONDecodeError:
                    log.warning("%s:%d: skipping malformed ledger line", path, number)
                    continue
                if isinstance(record, dict):
                    yield record


def read_records(project: str | None = None, *, directory: str | Path | None = None) -> list[dict[str, Any]]:
    """All records (see `iter_records`) as a list."""
    return list(iter_records(project, directory=directory))


def filter_records(records: Iterable[dict[str, Any]], *, project: str | None = None, ticket: str | None = None,
                   kind: str | None = None, step: str | None = None, host: str | None = None) -> list[dict[str, Any]]:
    """Records matching every given field."""
    wanted = {"project": project, "ticket": ticket, "kind": kind, "step": step, "host": host}
    return [r for r in records if all(v is None or r.get(k) == v for k, v in wanted.items())]


def _cost(record: dict[str, Any]) -> float:
    try:
        return float(record.get("cost_usd") or 0)
    except (TypeError, ValueError):
        return 0.0


# ---------------------------------------------------------------- summaries


def cost_by_ticket(records: Iterable[dict[str, Any]]) -> dict[tuple[str, str], float]:
    """Total cost per (project, ticket)."""
    totals: dict[tuple[str, str], float] = defaultdict(float)
    for r in records:
        if r.get("ticket"):
            totals[(r.get("project", ""), r["ticket"])] += _cost(r)
    return dict(totals)


def cost_by_project_day(records: Iterable[dict[str, Any]]) -> dict[tuple[str, str], float]:
    """Total cost per (project, UTC day `YYYY-MM-DD`)."""
    totals: dict[tuple[str, str], float] = defaultdict(float)
    for r in records:
        day = utc_day(r.get("at"))
        if day:
            totals[(r.get("project", ""), day)] += _cost(r)
    return dict(totals)


def cost_by_day(records: Iterable[dict[str, Any]]) -> dict[str, float]:
    """Total cost per UTC day across all projects."""
    totals: dict[str, float] = defaultdict(float)
    for r in records:
        day = utc_day(r.get("at"))
        if day:
            totals[day] += _cost(r)
    return dict(totals)


def ticket_cost(records: Iterable[dict[str, Any]], project: str, ticket: str) -> float:
    """Total cost of one ticket."""
    return sum(_cost(r) for r in records if r.get("project") == project and r.get("ticket") == ticket)


def day_cost(records: Iterable[dict[str, Any]], day: str | None = None, project: str | None = None) -> float:
    """Cost on one UTC day (default today), for one project or all."""
    day = day or utc_day(utc_now_iso())
    return sum(_cost(r) for r in records
               if utc_day(r.get("at")) == day and (project is None or r.get("project") == project))


def last_record(records: Iterable[dict[str, Any]], **match: Any) -> dict[str, Any] | None:
    """The last record matching every given field (`project`, `ticket`, `kind`, `step`, `host`)."""
    found = filter_records(records, **match)
    return found[-1] if found else None


def ticket_steps(records: Iterable[dict[str, Any]], project: str, ticket: str,
                 include_gates: bool = False) -> list[dict[str, Any]]:
    """The ticket's run history in the board's `steps` shape (gates too when asked)."""
    kinds = ("run", "gate") if include_gates else ("run",)
    return [{k: r.get(k) for k in STEP_FIELDS}
            for r in records
            if r.get("project") == project and r.get("ticket") == ticket and r.get("kind") in kinds]


def ticket_elapsed_s(records: Iterable[dict[str, Any]], project: str, ticket: str) -> float:
    """Wall time from the ticket's first recorded start to its last recorded end."""
    starts, ends = [], []
    for r in records:
        if r.get("project") != project or r.get("ticket") != ticket:
            continue
        at = parse_time(r.get("at"))
        if at is None:
            continue
        starts.append(at)
        ends.append(at + timedelta(seconds=float(r.get("duration_s") or 0)))
    if not starts:
        return 0.0
    return (max(ends) - min(starts)).total_seconds()
