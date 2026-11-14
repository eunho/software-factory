"""Build an agent command and its phase prompt, run the agent, and read cost and result from its output."""
from __future__ import annotations

import json
import logging
import re
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

from factory import launch as launch_mod

log = logging.getLogger(__name__)

OUTPUT_KINDS = ("claude-json", "codex-jsonl", "text")
RATE_LIMIT_RE = re.compile(r"rate[ _-]?limit|usage limit|overloaded|\b429\b|quota", re.IGNORECASE)
# Exit codes a shell or wrapper uses for "found but cannot execute" and "not found".
CANNOT_EXEC_CODES = (126, 127)
TAIL_CHARS = 4000

PROMPT_BODY = """\
Ticket {ref} is {issue}. Ticket id and branch: {ticket_id}.
You are in its worktree. Follow the skill and phase-contract.md in the
sdlc-guide skill exactly, including the claim and the final push of status.json.
You run unattended: never wait at a prompt. Anything only a human can decide
goes into status.json as a question with your recommendation, and the run ends
blocked. Never start other agents or terminals and never invoke
sdlc-orchestrate. Set run.agent and run.model from what you actually are.
The label for agent-ready tickets in this tracker is `{label}`: put it on every
ticket you create, together with any label the skill names. The factory keeps
this ticket's own state label in step with status.json, so setting it is optional.
"""


@dataclass
class ParsedOutput:
    """What the agent's stdout says about the run."""

    cost_usd: float = 0.0
    final_message: str = ""
    is_error: bool = False
    error_text: str = ""
    usage: dict[str, int] = field(default_factory=dict)


@dataclass
class RunResult:
    """The outcome of one agent process."""

    exit_code: int | None
    timed_out: bool
    cost_usd: float
    final_message: str
    duration_s: float
    provider_wait: bool
    env_failure: bool
    is_error: bool = False
    log_path: str | None = None
    error: str = ""

    @property
    def failed(self) -> bool:
        """The process did not start, timed out, exited non-zero, or reported an error."""
        return self.env_failure or self.timed_out or self.exit_code != 0 or self.is_error


# ---------------------------------------------------------------- command and prompt


def build_command(agent: dict[str, Any], model: str, effort: str, prompt: str) -> list[str]:
    """The agent's `cmd` with `{model}` and `{effort}` substituted and the prompt appended last."""
    cmd = agent.get("cmd")
    if not isinstance(cmd, list) or not cmd:
        raise ValueError("agent has no cmd list")
    argv = [str(part).replace("{model}", model).replace("{effort}", effort) for part in cmd]
    return [*argv, prompt]


def skill_invocation(agent: dict[str, Any], phase: str, ticket_ref: str, takeover: bool = False) -> str:
    """The prompt's first line, e.g. `/sdlc-build GH-12` or `$sdlc-build GH-12 takeover`."""
    prefix = str(agent.get("skill_prefix", "/"))
    line = f"{prefix}sdlc-{phase} {ticket_ref}"
    return f"{line} takeover" if takeover else line


def phase_prompt(
    agent: dict[str, Any],
    phase: str,
    *,
    ticket_ref: str,
    ticket_id: str,
    issue_description: str,
    queue_label: str,
    takeover: bool = False,
) -> str:
    """The full phase prompt: the skill invocation, a blank line, then the context block."""
    body = PROMPT_BODY.format(ref=ticket_ref, issue=issue_description, ticket_id=ticket_id, label=queue_label)
    return f"{skill_invocation(agent, phase, ticket_ref, takeover)}\n\n{body}"


# ---------------------------------------------------------------- output parsing


def _json_values(text: str) -> list[Any]:
    """Every JSON value found at the start of a line, in order (tolerates surrounding noise)."""
    values: list[Any] = []
    decoder = json.JSONDecoder()
    for line in text.splitlines():
        line = line.strip()
        if not line or line[0] not in "{[":
            continue
        try:
            value, _ = decoder.raw_decode(line)
        except json.JSONDecodeError:
            continue
        values.append(value)
    return values


def parse_claude_json(stdout: str) -> ParsedOutput:
    """`claude -p` with `--output-format json` (one object) or `stream-json` (one event per line, the last a result).

    Either way the result object carries `total_cost_usd`, `is_error` and `result`.
    """
    obj: Any = None
    try:
        obj = json.loads(stdout)
    except (json.JSONDecodeError, ValueError):
        obj = _json_values(stdout)
    if isinstance(obj, list):  # a stream of events: take the result event
        results = [v for v in obj if isinstance(v, dict) and v.get("type") == "result"]
        dicts = [v for v in obj if isinstance(v, dict)]
        obj = results[-1] if results else (dicts[-1] if dicts and "result" in dicts[-1] else None)
    if not isinstance(obj, dict):
        events = [v for v in _json_values(stdout) if isinstance(v, dict)]
        if events:
            # A stream cut off before its result: keep only error events, never the transcript, whose tool
            # output can contain "429" or "quota" and would be read as a provider wait.
            errors = [str(v.get("error") or v.get("message") or "") for v in events if v.get("type") == "error"]
            return ParsedOutput(error_text="\n".join(e for e in errors if e))
        return ParsedOutput(error_text=stdout[-TAIL_CHARS:])
    cost = obj.get("total_cost_usd", obj.get("cost_usd", 0)) or 0
    result = obj.get("result")
    subtype = str(obj.get("subtype") or "")
    return ParsedOutput(
        cost_usd=float(cost),
        final_message=result if isinstance(result, str) else "",
        is_error=bool(obj.get("is_error")) or subtype.startswith("error"),
    )


def price_tokens(model: str, usage: dict[str, int], prices: dict[str, Any]) -> float:
    """USD for token usage: cached input at `cached_input`, the rest of the input at `input`, output at `output`."""
    price = (prices or {}).get(model)
    if not price:
        if any(usage.values()):
            log.warning("no price for model %s: cost recorded as 0", model)
        return 0.0
    total_in = int(usage.get("input_tokens", 0))
    cached = min(int(usage.get("cached_input_tokens", 0)), total_in)
    output = int(usage.get("output_tokens", 0))
    in_rate = float(price.get("input", 0))
    cached_rate = float(price.get("cached_input", in_rate))
    out_rate = float(price.get("output", 0))
    return ((total_in - cached) * in_rate + cached * cached_rate + output * out_rate) / 1_000_000


def parse_codex_jsonl(stdout: str, model: str, prices: dict[str, Any]) -> ParsedOutput:
    """`codex exec --json`: sum `usage` of every `turn.completed`, price it, take the last agent message."""
    usage = {"input_tokens": 0, "cached_input_tokens": 0, "output_tokens": 0}
    final = ""
    errors: list[str] = []
    failed = False
    for event in _json_values(stdout):
        if not isinstance(event, dict):
            continue
        kind = event.get("type")
        if kind == "turn.completed":
            for key in usage:
                usage[key] += int((event.get("usage") or {}).get(key) or 0)
        elif kind == "item.completed":
            item = event.get("item") or {}
            if item.get("type") in ("agent_message", "assistant_message") and isinstance(item.get("text"), str):
                final = item["text"]
        elif kind == "turn.failed":
            failed = True
            errors.append(str((event.get("error") or {}).get("message") or event))
        elif kind == "error":
            errors.append(str(event.get("message") or event))
    return ParsedOutput(
        cost_usd=price_tokens(model, usage, prices),
        final_message=final,
        is_error=failed,
        error_text="\n".join(errors),
        usage=usage,
    )


def parse_output(kind: str, stdout: str, model: str, prices: dict[str, Any]) -> ParsedOutput:
    """Parse stdout per the agent's `output` kind (`claude-json`, `codex-jsonl`, `text`)."""
    if kind == "claude-json":
        return parse_claude_json(stdout)
    if kind == "codex-jsonl":
        return parse_codex_jsonl(stdout, model, prices)
    if kind != "text":
        log.warning("unknown output kind %r: reading it as text", kind)
    return ParsedOutput(final_message=stdout.strip()[-TAIL_CHARS:], error_text=stdout[-TAIL_CHARS:])


def is_rate_limited(text: str) -> bool:
    """True when text matches a rate-limit pattern (`rate limit`, `usage limit`, `overloaded`, `429`, `quota`)."""
    return bool(RATE_LIMIT_RE.search(text or ""))


# ---------------------------------------------------------------- running


def run_agent(
    agent: dict[str, Any],
    model: str,
    effort: str,
    prompt: str,
    *,
    cwd: str | Path,
    log_path: str | Path,
    timeout_s: float,
    prices: dict[str, Any] | None = None,
    env: dict[str, str] | None = None,
    launch: launch_mod.Launch | None = None,
) -> RunResult:
    """Run one agent process to completion (or timeout) and read its result.

    `launch` says whether it runs directly or in an hc terminal (default: directly).
    """
    argv = build_command(agent, model, effort, prompt)
    proc = launch_mod.run(argv, cwd=cwd, timeout_s=timeout_s, log_path=log_path, env=env, launch=launch)
    if proc.spawn_error:
        return RunResult(
            exit_code=None, timed_out=False, cost_usd=0.0, final_message="", duration_s=proc.duration_s,
            provider_wait=False, env_failure=True, log_path=str(log_path), error=proc.spawn_error,
        )
    parsed = parse_output(str(agent.get("output", "text")), proc.stdout, model, prices or {})
    failed = proc.timed_out or proc.exit_code != 0 or parsed.is_error
    env_failure = not proc.timed_out and proc.exit_code in CANNOT_EXEC_CODES
    searched = "\n".join((proc.stderr[-TAIL_CHARS:], parsed.final_message[-TAIL_CHARS:], parsed.error_text))
    provider_wait = failed and not proc.timed_out and not env_failure and is_rate_limited(searched)
    error = ""
    if proc.timed_out:
        error = f"timed out after {timeout_s:.0f}s"
    elif env_failure:
        error = f"cannot execute agent (exit {proc.exit_code})"
    elif failed:
        error = (parsed.error_text or proc.stderr or parsed.final_message).strip()[-500:]
    return RunResult(
        exit_code=proc.exit_code,
        timed_out=proc.timed_out,
        cost_usd=parsed.cost_usd,
        final_message=parsed.final_message,
        duration_s=proc.duration_s,
        provider_wait=provider_wait,
        env_failure=env_failure,
        is_error=parsed.is_error,
        log_path=str(log_path),
        error=error,
    )
