"""The answer step: the factory stands in for the operator when a phase stops to ask.

A phase that ends `blocked` with `next: human` normally waits for a reply on
the issue. With `autonomy.answers: "auto"` the factory first looks at the
questions itself:

- a spec with no questions is approved by policy, with no agent run;
- otherwise an agent of another model family rates each question, and the
  factory accepts the recommendations unless one is important and not held with
  confidence, or is something only a person can do.

What it decides is written to `answers.md` as the factory's (never as the
operator's), commented on the issue, recorded in the ledger and announced as
an event. When any question goes to the person, they get all of them, each
with the factory's view. Tickets whose risk is in `autonomy.human_risks` are
never answered here.
"""
from __future__ import annotations

import json
import logging
import re
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Callable

from factory import agents, events, gitops, launch, ledger
from factory import config as cfg
from factory import status as st
from factory.timeutil import iso, utc_now, utc_now_iso
from factory.tracker import Tracker, TrackerError

log = logging.getLogger(__name__)

PROMPT_PATH = Path(__file__).resolve().parent / "prompts" / "answer.md"
ANSWER_TIMEOUT_S = 15 * 60
MAX_PARSE_CHARS = 50_000
CONFIDENCES = ("high", "medium", "low")
MODES = ("auto", "human")
KINDS = ("answered", "human", "off", "held", "provider-wait", "env-failure")


class AnswerError(ValueError):
    """The agent's final message holds no usable verdict."""


@dataclass
class Verdict:
    """What the answer step did. `kind` is one of KINDS; `views` maps a question id to the factory's view of it."""

    kind: str
    detail: str = ""
    views: dict[str, str] = field(default_factory=dict)
    cost_usd: float = 0.0
    duration_s: float = 0.0
    retry_after_s: float | None = None
    choice: cfg.StepChoice | None = None
    ran: bool = False


def settings(config: dict[str, Any]) -> dict[str, Any]:
    """`autonomy` with its defaults filled in."""
    raw = config.get("autonomy") or {}
    mode = str(raw.get("answers", "auto"))
    return {
        "answers": mode if mode in MODES else "human",
        "human_risks": [str(r) for r in raw.get("human_risks", ["high"]) or []],
        "max_answers_per_phase": int(raw.get("max_answers_per_phase", 3) or 0),
    }


def auto_marker(phase: str, block: int) -> str:
    """The marker of the factory's own answer, in answers.md and on the issue."""
    return f"<!-- factory:answered {phase} {block} -->"


# ---------------------------------------------------------------- reading the agent's verdict


def parse_verdict(text: str, question_ids: list[str]) -> list[dict[str, Any]]:
    """One rated entry per question id from the agent's final message; AnswerError names what is wrong."""
    text = (text or "")[-MAX_PARSE_CHARS:]
    decoder = json.JSONDecoder()
    found: dict[str, Any] | None = None
    for match in re.finditer(r"\{", text):
        try:
            obj, _ = decoder.raw_decode(text, match.start())
        except json.JSONDecodeError:
            continue
        if isinstance(obj, dict) and isinstance(obj.get("answers"), list):
            found = obj
            break
    if found is None:
        raise AnswerError("the final message holds no JSON object with an answers list")
    by_id: dict[str, dict[str, Any]] = {}
    for entry in found["answers"]:
        if not isinstance(entry, dict):
            raise AnswerError("every answer must be an object")
        confidence = str(entry.get("confidence") or "").strip().lower()
        if confidence not in CONFIDENCES:
            raise AnswerError("confidence must be high, medium or low")
        for name in ("important", "person_only"):
            if not isinstance(entry.get(name, False), bool):
                raise AnswerError(f"{name} must be true or false")
        by_id[str(entry.get("id"))] = {"id": str(entry.get("id")), "confidence": confidence,
                                       "important": bool(entry.get("important")),
                                       "person_only": bool(entry.get("person_only", False)),
                                       "why": " ".join(str(entry.get("why") or "").split())[:500]}
    missing = [qid for qid in question_ids if qid not in by_id]
    if missing:
        raise AnswerError(f"no answer for {', '.join(missing)}")
    return [by_id[qid] for qid in question_ids]


def needs_human(entry: dict[str, Any]) -> bool:
    """The rule, applied here rather than left to the agent: only a person can do it, or it is important
    and the recommendation is held with low confidence."""
    return entry["person_only"] or (entry["important"] and entry["confidence"] == "low")


def _view(entry: dict[str, Any]) -> str:
    rating = f"{'important' if entry['important'] else 'not important'}, confidence {entry['confidence']}"
    if entry["person_only"]:
        rating += ", only a person can do it"
    head = "needs you" if needs_human(entry) else "the factory would accept the recommendation"
    return f"{head} ({rating}). {entry['why']}".strip()


# ---------------------------------------------------------------- the step


def _asking_family(config: dict[str, Any], records: list[dict[str, Any]], project: str, ticket_id: str,
                   phase: str) -> str | None:
    last = ledger.last_record(ledger.filter_records(records, project=project, ticket=ticket_id, kind="run",
                                                    step=phase))
    return cfg.agent_family(config, (last or {}).get("agent"))


def choose_agent(config: dict[str, Any], risk: str | None, asking_family: str | None) -> cfg.StepChoice:
    """The `answer` step's choice; when it shares a family with the phase that asked, the `triage` step's instead."""
    choice = cfg.resolve_step(config, None, "answer", risk, 1)
    if asking_family and choice.family == asking_family:
        try:
            other = cfg.resolve_step(config, None, "triage", risk, 1)
        except cfg.ConfigError:
            return choice
        if other.family != asking_family:
            return other
    return choice


def build_prompt(ticket: Any, phase: str, risk: str | None) -> str:
    """The answer prompt. It names files; no ticket or question text appears in it."""
    template = PROMPT_PATH.read_text(encoding="utf-8")
    for key, value in (("ticket_ref", ticket.ticket_ref), ("phase", phase), ("status_rel", ticket.status_rel),
                       ("dir_rel", ticket.dir_rel), ("risk", cfg.normalize_risk(risk))):
        template = template.replace("{" + key + "}", value)
    return template


def decide(
    config: dict[str, Any],
    ticket: Any,
    tracker: Tracker,
    status: dict[str, Any],
    reason: str,
    risk: str | None,
    *,
    host: str,
    block: int,
    next_log: Callable[[], Path],
    env: dict[str, str] | None = None,
    timeout_s: float | None = None,
    on_start: Callable[[str, cfg.StepChoice | None], None] | None = None,
) -> Verdict:
    """Answer the block of `status` for the operator, or say why a person must (see the module docstring)."""
    policy = settings(config)
    phase = str(status.get("phase") or "define")
    if policy["answers"] != "auto":
        return Verdict("off")
    level = cfg.normalize_risk(risk)
    if level in policy["human_risks"]:
        return Verdict("human", detail=f"This ticket is rated {level} risk, so the factory does not answer for you.")

    records = ledger.read_records(ticket.project)
    mine = ledger.filter_records(records, project=ticket.project, ticket=ticket.ticket_id, kind="answer")
    earlier = next((r for r in reversed(mine) if r.get("block") == block and r.get("phase") == phase), None)
    if earlier is not None and earlier.get("result") == "human":
        return Verdict("human", detail=str(earlier.get("note") or ""), views=dict(earlier.get("views") or {}))
    cap = policy["max_answers_per_phase"]
    given = sum(1 for r in mine if r.get("phase") == phase and r.get("result") == "answered")
    if cap and given >= cap:
        return Verdict("human", detail=f"The factory already answered {given} times in {phase}; it keeps asking.")

    questions = st.questions(status)
    ids = [str(q.get("id") or f"q{i}") for i, q in enumerate(questions, 1)]
    verdict = Verdict("answered")
    entries: list[dict[str, Any]] = []
    started = utc_now()
    if not questions:
        if not (reason == "spec-approval" and (ticket.worktree / ticket.dir_rel / "spec.md").exists()):
            return Verdict("human", detail="The phase stopped without a question the factory could answer.")
        verdict.detail = "spec approved by policy (no open questions)"
    else:
        try:
            choice = choose_agent(config, risk, _asking_family(config, records, ticket.project, ticket.ticket_id,
                                                               phase))
        except cfg.ConfigError as exc:
            return Verdict("human", detail=f"The answer step is not configured: {exc}")
        log_path = next_log()
        if on_start:
            on_start("answer", choice)
        events.emit("step-started", ticket.project, ticket.ticket_id, config=config, step="answer",
                    ref=ticket.ticket_ref, detail=f"{choice.agent} {choice.model}")
        result = agents.run_agent(
            config["agents"][choice.agent], choice.model, choice.effort, build_prompt(ticket, phase, risk),
            cwd=ticket.worktree, log_path=log_path, timeout_s=timeout_s or ANSWER_TIMEOUT_S,
            prices=config.get("prices_usd_per_mtok"), env=env,
            launch=launch.for_step(config, ticket.project, ticket.ticket_id, "answer", log_path))
        verdict = Verdict("answered", cost_usd=result.cost_usd, duration_s=result.duration_s, choice=choice,
                          ran=True)
        problem = ""
        if result.env_failure:
            verdict.kind, verdict.detail = "env-failure", result.error
        elif result.provider_wait:
            verdict.kind, verdict.detail = "provider-wait", result.error
            verdict.retry_after_s = float(config.get("limits", {}).get("provider_wait_seconds", 900))
        elif result.failed:
            problem = "The answer step failed" + (" (timed out)" if result.timed_out else "") + "."
        else:
            try:
                entries = parse_verdict(result.final_message, ids)
            except AnswerError as exc:
                problem = f"The answer step gave no usable verdict ({exc})."
        if verdict.kind in ("env-failure", "provider-wait"):
            _ledger(ticket, host, phase, block, verdict, risk, started, str(log_path), [])
            return verdict
        if problem:
            verdict.kind, verdict.detail = "human", problem
        elif any(needs_human(e) for e in entries):
            verdict.kind = "human"
            verdict.detail = "The factory looked at these questions and passes them to you."
        else:
            verdict.detail = f"accepted {len(entries)} recommendation{'s' if len(entries) != 1 else ''}"
        verdict.views = {e["id"]: _view(e) for e in entries}
        if verdict.kind == "human":
            _ledger(ticket, host, phase, block, verdict, risk, started, str(log_path), entries)
            return verdict

    # Everything is accepted: write it down as the factory's answer and tell the issue.
    try:
        pushed = _write_answer(ticket, phase, block, questions, entries, verdict)
    except gitops.GitError as exc:
        return Verdict("human", detail=f"The factory could not record its answer: {exc}", views=verdict.views,
                       cost_usd=verdict.cost_usd, choice=verdict.choice, ran=verdict.ran)
    if not pushed.ok:
        verdict.kind = "held" if pushed.rejected else "env-failure"
        verdict.detail = f"answer push {'rejected: another run pushed first' if pushed.rejected else 'failed'}"
        return verdict
    _ledger(ticket, host, phase, block, verdict, risk, started, "", entries)
    try:
        marker = auto_marker(phase, block)
        if not any(marker in c.body for c in tracker.comments(ticket.issue)):
            tracker.comment(ticket.issue, f"{marker}\n{_comment_body(ticket, phase, questions, entries, verdict)}")
        labels = config["labels"]
        tracker.add_labels(ticket.issue, [labels["running"]])
        tracker.remove_labels(ticket.issue, [labels["needs_you"]])
    except TrackerError as exc:
        log.warning("answered %s, but telling the issue failed: %s", ticket.ticket_id, exc)
    events.emit("answered", ticket.project, ticket.ticket_id, config=config, step=phase, ref=ticket.ticket_ref,
                issue=ticket.issue, url=tracker.issue_url(ticket.issue), detail=f"{phase}: {verdict.detail}")
    return verdict


def _answer_lines(questions: list[dict[str, Any]], entries: list[dict[str, Any]]) -> list[str]:
    by_id = {e["id"]: e for e in entries}
    lines = []
    for index, q in enumerate(questions, 1):
        qid = str(q.get("id") or f"q{index}")
        why = (by_id.get(qid) or {}).get("why") or ""
        lines.append(f"- {qid}: {q.get('recommendation') or 'as recommended'}" + (f" ({why})" if why else ""))
    return lines


def _write_answer(ticket: Any, phase: str, block: int, questions: list[dict[str, Any]],
                  entries: list[dict[str, Any]], verdict: Verdict) -> gitops.PushResult:
    gitops.sync(ticket.worktree, ticket.ticket_id)
    rel = f"{ticket.dir_rel}/answers.md"
    path = ticket.worktree / rel
    text = path.read_text(encoding="utf-8") if path.exists() else f"# Answers for {ticket.ticket_ref}\n"
    marker = auto_marker(phase, block)
    if marker not in text:
        who = f"{verdict.choice.agent} {verdict.choice.model}" if verdict.choice else "policy"
        body = ["approved", ""]
        body += _answer_lines(questions, entries) or ["No open questions: the spec is approved as written."]
        text = (text.rstrip("\n") + f"\n\n## The factory, for the operator ({who}) at {utc_now_iso()}\n{marker}\n\n"
                + "\n".join(body) + "\n")
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
    before = gitops.head(ticket.worktree)
    committed = gitops.commit_files(ticket.worktree, [rel], f"chore(sdlc): answers {ticket.ticket_id}")
    pushed = gitops.push(ticket.worktree, ticket.ticket_id)
    if not pushed.ok and committed:
        gitops.reset_keep(ticket.worktree, before)
    return pushed


def _comment_body(ticket: Any, phase: str, questions: list[dict[str, Any]], entries: list[dict[str, Any]],
                  verdict: Verdict) -> str:
    who = f" ({verdict.choice.agent} {verdict.choice.model})" if verdict.choice else ""
    lines = [f"**The factory answered for you** on {ticket.ticket_ref}, so `{phase}` goes on{who}.", ""]
    lines += _answer_lines(questions, entries) or ["The spec had no open questions and is approved as written."]
    lines += ["", "To overrule this, reply here: your comment is passed to the next run. "
                  f"The record is `{ticket.dir_rel}/answers.md` on branch `{ticket.ticket_id}`."]
    return "\n".join(lines)


def _ledger(ticket: Any, host: str, phase: str, block: int, verdict: Verdict, risk: str | None, started: Any,
            log_path: str, entries: list[dict[str, Any]]) -> None:
    choice = verdict.choice
    ledger.append({
        "at": iso(started), "host": host, "project": ticket.project, "ticket": ticket.ticket_id, "kind": "answer",
        "step": "answer", "phase": phase, "attempt": None, "agent": choice.agent if choice else None,
        "model": choice.model if choice else None, "effort": choice.effort if choice else None,
        "risk": cfg.normalize_risk(risk), "result": verdict.kind, "next": None,
        "cost_usd": round(verdict.cost_usd, 6), "duration_s": round(verdict.duration_s, 1), "exit_code": None,
        "log": log_path, "findings_open": 0, "note": verdict.detail[:500], "block": block,
        "views": verdict.views, "answers": entries,
    })
