"""Turn an agent's raw output (Claude stream-json, Codex JSONL, or plain text) into lines a person can read.

Used for the live view in a Herdr terminal, `factory logs`, and the board.
The raw log stays the record; this only decides what to show.
"""
from __future__ import annotations

import json
from typing import Any, Callable, Iterable

MAX_TEXT = 2000
MAX_ARG = 200


def _clip(text: Any, limit: int) -> str:
    text = " ".join(str(text or "").split())
    return text if len(text) <= limit else text[: limit - 3] + "..."


def _tool_summary(name: str, args: Any) -> str:
    if isinstance(args, dict):
        for key in ("command", "file_path", "path", "pattern", "query", "url", "description", "skill", "prompt"):
            if args.get(key):
                return f"-> {name}: {_clip(args[key], MAX_ARG)}"
        return f"-> {name}: {_clip(json.dumps(args), MAX_ARG)}" if args else f"-> {name}"
    return f"-> {name}: {_clip(args, MAX_ARG)}" if args else f"-> {name}"


def _claude(event: dict[str, Any]) -> list[str]:
    kind = event.get("type")
    if kind == "system":
        if event.get("subtype") == "init":
            return [f"[session started: {event.get('model', '?')}]"]
        return []
    if kind == "assistant":
        lines: list[str] = []
        for block in (event.get("message") or {}).get("content") or []:
            if not isinstance(block, dict):
                continue
            if block.get("type") == "text" and str(block.get("text") or "").strip():
                lines.append(str(block["text"]).strip()[:MAX_TEXT])
            elif block.get("type") == "tool_use":
                lines.append(_tool_summary(str(block.get("name") or "tool"), block.get("input")))
        return lines
    if kind == "result":
        cost = event.get("total_cost_usd")
        cost_text = f", ${float(cost):.2f}" if isinstance(cost, (int, float)) else ""
        state = "error" if event.get("is_error") else "done"
        return [f"[{state}: {event.get('num_turns', '?')} turns{cost_text}]"]
    return []


def _codex(event: dict[str, Any]) -> list[str]:
    kind = str(event.get("type") or "")
    if kind == "item.completed":
        item = event.get("item") or {}
        what = item.get("type")
        if what in ("agent_message", "assistant_message") and item.get("text"):
            return [str(item["text"]).strip()[:MAX_TEXT]]
        if what == "reasoning" and item.get("text"):
            return [f"({_clip(item['text'], 300)})"]
        if what == "command_execution":
            code = item.get("exit_code")
            tail = "" if code in (0, None) else f"  [exit {code}]"
            return [f"$ {_clip(item.get('command'), MAX_ARG)}{tail}"]
        if what == "file_change":
            paths = [str(c.get("path")) for c in item.get("changes") or [] if isinstance(c, dict)]
            return [f"-> edit: {_clip(', '.join(paths), MAX_ARG)}"] if paths else []
        if what in ("mcp_tool_call", "web_search"):
            return [f"-> {what}: {_clip(item.get('tool') or item.get('query'), MAX_ARG)}"]
        return []
    if kind == "turn.completed":
        usage = event.get("usage") or {}
        return [f"[turn done: {usage.get('input_tokens', 0)} in, {usage.get('output_tokens', 0)} out]"]
    if kind in ("turn.failed", "error"):
        message = (event.get("error") or {}).get("message") if isinstance(event.get("error"), dict) else None
        return [f"[error: {_clip(message or event.get('message') or event, 300)}]"]
    if kind == "thread.started":
        return ["[session started]"]
    return []


def render_line(line: str) -> list[str]:
    """What to show for one raw output line (possibly nothing). Text that is not an agent event passes through."""
    text = line.rstrip("\r\n")
    stripped = text.strip()
    if not stripped:
        return []
    if stripped[0] != "{":
        return [text]
    try:
        event = json.loads(stripped)
    except ValueError:
        return [text]
    if not isinstance(event, dict):
        return [text]
    kind = str(event.get("type") or "")
    if kind in ("system", "assistant", "user", "result", "stream_event", "rate_limit_event"):
        return _claude(event)
    if "." in kind or kind == "error":
        return _codex(event)
    return [_clip(stripped, MAX_ARG)]


def render_text(text: str) -> str:
    """A whole raw log, rendered."""
    out: list[str] = []
    for line in text.splitlines():
        out.extend(render_line(line))
    return "\n".join(out) + ("\n" if out else "")


class LineRenderer:
    """Feed it byte chunks; it calls `sink` with each rendered line as lines complete."""

    def __init__(self, sink: Callable[[str], None]):
        self.sink = sink
        self._rest = b""

    def feed(self, chunk: bytes) -> None:
        """Take the next chunk of raw output."""
        data = self._rest + chunk
        *lines, self._rest = data.split(b"\n")
        self._emit(lines)

    def close(self) -> None:
        """Flush an unterminated last line."""
        if self._rest:
            rest, self._rest = self._rest, b""
            self._emit([rest])

    def _emit(self, lines: Iterable[bytes]) -> None:
        for raw in lines:
            for shown in render_line(raw.decode("utf-8", errors="replace")):
                self.sink(shown)
