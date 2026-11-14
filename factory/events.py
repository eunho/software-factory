"""The event stream: one JSON line per thing that happened, and the notify hook that pings a person.

`emit` appends to `$FACTORY_HOME/events.jsonl` (what `factory events` prints)
and, for the events named in `notify.events`, runs `notify.command`. The
message a ping carries is built here from the factory's own words: the ticket
reference, the reason, counts and the issue link. Issue text never goes in.
Nothing in this module raises: a trail or a ping must never stop a ticket.
"""
from __future__ import annotations

import json
import logging
import os
import subprocess
import time
from pathlib import Path
from typing import Any, Iterator

from factory import config as cfg
from factory.timeutil import utc_now_iso

log = logging.getLogger(__name__)

EVENTS = ("step-started", "step-finished", "triage", "answered", "needs-you", "reminder", "done", "failed",
          "info")
# What the notify hook is asked about; a `reminder` is sent whenever `needs-you` is.
NOTIFY_ALIASES = {"reminder": "needs-you"}
NOTIFY_TIMEOUT_S = 20
MAX_BYTES = 5_000_000  # the file is rotated once to `events.jsonl.1` past this size


def _rotate(path: Path) -> None:
    try:
        if path.stat().st_size > MAX_BYTES:
            os.replace(path, path.with_name(path.name + ".1"))
    except OSError:
        pass


def message(record: dict[str, Any]) -> str:
    """The one-line text of an event, as a person (or their agent) should read it."""
    who = " ".join(str(x) for x in (record.get("project"), record.get("ref") or record.get("ticket")) if x)
    event = record.get("event")
    detail = str(record.get("detail") or "")
    url = f" {record['url']}" if record.get("url") else ""
    if event == "needs-you" or event == "reminder":
        head = "still needs you" if event == "reminder" else "needs you"
        how = ""
        if record.get("project") and record.get("issue"):
            how = f" Answer on the issue, or run: factory approve {record['project']} {record['issue']}"
        return f"factory: {who} {head} ({detail}).{url}{how}".replace(" ()", "")
    if event == "done":
        return f"factory: {who} is done ({detail}).{url}".replace(" ()", "")
    if event == "failed":
        return f"factory: {who or 'the factory'} failed: {detail}{url}"
    if event == "answered":
        return f"factory: answered for you on {who}: {detail}{url}"
    step = f" {record['step']}" if record.get("step") else ""
    return f"factory: {who}{step} {event}{': ' + detail if detail else ''}"


def emit(event: str, project: str | None = None, ticket: str | None = None, *,
         config: dict[str, Any] | None = None, **fields: Any) -> dict[str, Any]:
    """Record one event and run the notify hook when it asks for this kind. Never raises."""
    record: dict[str, Any] = {"at": utc_now_iso(), "event": event, "project": project, "ticket": ticket}
    record.update({k: v for k, v in fields.items() if v is not None})
    try:
        record.setdefault("host", cfg.host_name(config))
        record["message"] = message(record)
        path = cfg.events_path()
        path.parent.mkdir(parents=True, exist_ok=True)
        _rotate(path)
        with path.open("a", encoding="utf-8") as fh:
            fh.write(json.dumps(record, sort_keys=True) + "\n")
    except Exception:
        log.exception("recording event %s", event)
    try:
        notify(config, record)
    except Exception:
        log.exception("notifying about %s", event)
    return record


def notify(config: dict[str, Any] | None, record: dict[str, Any]) -> bool:
    """Run `notify.command` for this event when configured to; True when it ran and exited 0."""
    settings = (config or {}).get("notify") or {}
    command = settings.get("command")
    wanted = NOTIFY_ALIASES.get(str(record.get("event")), str(record.get("event")))
    if not command or wanted not in (settings.get("events") or []):
        return False
    if isinstance(command, str):
        command = [command, "{message}"]
    values = {key: str(record.get(key) or "") for key in ("message", "event", "project", "ticket", "url", "ref")}
    argv = [str(part) for part in command]
    for key, value in values.items():
        argv = [part.replace("{" + key + "}", value) for part in argv]
    try:
        cp = subprocess.run(argv, stdin=subprocess.DEVNULL, capture_output=True, text=True,
                            timeout=NOTIFY_TIMEOUT_S)
    except (OSError, subprocess.SubprocessError) as exc:
        log.warning("notify command failed: %s", exc)
        return False
    if cp.returncode != 0:
        log.warning("notify command exited %s: %s", cp.returncode, (cp.stderr or cp.stdout).strip()[-300:])
        return False
    return True


def read(limit: int | None = None) -> list[dict[str, Any]]:
    """The recorded events, oldest first (the last `limit` when given)."""
    records: list[dict[str, Any]] = []
    try:
        lines = cfg.events_path().read_text(encoding="utf-8").splitlines()
    except OSError:
        return records
    for line in lines[-limit:] if limit else lines:
        try:
            value = json.loads(line)
        except ValueError:
            continue
        if isinstance(value, dict):
            records.append(value)
    return records


def follow(poll_s: float = 1.0) -> Iterator[dict[str, Any]]:
    """Yield events as they are appended, forever (starts at the end of the file)."""
    path = cfg.events_path()
    position = path.stat().st_size if path.exists() else 0
    while True:
        try:
            size = path.stat().st_size
        except OSError:
            size = 0
        if size < position:  # rotated
            position = 0
        if size > position:
            with path.open("r", encoding="utf-8") as fh:
                fh.seek(position)
                chunk = fh.read()
                position = fh.tell()
            for line in chunk.splitlines():
                try:
                    value = json.loads(line)
                except ValueError:
                    continue
                if isinstance(value, dict):
                    yield value
        else:
            time.sleep(poll_s)
