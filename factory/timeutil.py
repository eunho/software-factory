"""UTC time helpers. Every timestamp the factory writes is ISO-8601 with `Z`."""
from __future__ import annotations

from datetime import datetime, timezone


def utc_now() -> datetime:
    """The current time, timezone-aware, in UTC."""
    return datetime.now(timezone.utc)


def iso(dt: datetime) -> str:
    """Format a datetime as `YYYY-MM-DDTHH:MM:SSZ` (naive values are taken as UTC)."""
    if dt.tzinfo is None:
        dt = dt.replace(tzinfo=timezone.utc)
    return dt.astimezone(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def utc_now_iso() -> str:
    """The current UTC time as an ISO-8601 string with `Z`."""
    return iso(utc_now())


def parse_time(value: object) -> datetime | None:
    """Parse an ISO-8601 timestamp into an aware UTC datetime; None when absent or invalid."""
    if not isinstance(value, str) or not value.strip():
        return None
    text = value.strip()
    if text.endswith("Z") or text.endswith("z"):
        text = text[:-1] + "+00:00"
    try:
        dt = datetime.fromisoformat(text)
    except ValueError:
        return None
    if dt.tzinfo is None:
        dt = dt.replace(tzinfo=timezone.utc)
    return dt.astimezone(timezone.utc)


def utc_day(value: datetime | str | None) -> str | None:
    """The UTC calendar day (`YYYY-MM-DD`) of a datetime or timestamp string."""
    dt = parse_time(value) if not isinstance(value, datetime) else value
    if dt is None:
        return None
    if dt.tzinfo is None:
        dt = dt.replace(tzinfo=timezone.utc)
    return dt.astimezone(timezone.utc).strftime("%Y-%m-%d")
