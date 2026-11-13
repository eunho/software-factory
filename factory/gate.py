"""The deterministic gate: the checks a branch is judged by, read from the base branch.

Runs after every build that reported `pass`, in the ticket's worktree. On
failure it records the evidence and a `gate` finding in status.json, routes
the ticket to `build`, commits `chore(sdlc): gate failed <id>` and pushes.
"""
from __future__ import annotations

import fnmatch
import json
import logging
import os
import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

from factory import gitops
from factory import status as st
from factory.proc import run_process

log = logging.getLogger(__name__)

REPO_CONFIG = "docs/sdlc/config.json"
CHECKS = ("typecheck", "lint", "test")
DEFAULT_REPO_LIMITS = {"max_attempts": 3, "stale_minutes": 30, "run_minutes": 90}


class RepoConfigError(ValueError):
    """The repo's docs/sdlc/config.json is not a JSON object."""


@dataclass
class CheckResult:
    """One gate check."""

    name: str
    command: str
    passed: bool
    exit_code: int | None
    timed_out: bool
    duration_s: float


@dataclass
class GateResult:
    """The gate's verdict. `failed_check` is `protected`, `config`, `typecheck`, `lint` or `test`."""

    passed: bool
    head: str
    config_source: str
    checks: list[CheckResult] = field(default_factory=list)
    failed_check: str | None = None
    command: str | None = None
    evidence: str | None = None
    committed: bool = False
    push: gitops.PushResult | None = None
    duration_s: float = 0.0
    message: str = ""


def _parse_repo_config(text: str, where: str) -> dict[str, Any]:
    try:
        data = json.loads(text)
    except json.JSONDecodeError as exc:
        raise RepoConfigError(f"{where}: invalid JSON: {exc}") from exc
    if not isinstance(data, dict):
        raise RepoConfigError(f"{where}: not a JSON object")
    return data


def load_repo_config(worktree: str | Path, base: str) -> tuple[dict[str, Any], str]:
    """The repo's docs/sdlc/config.json from `origin/<base>`; the branch's copy only when the base has none.

    Returns `(config, source)` with source `base`, `branch` or `none`.
    Raises RepoConfigError when the file found is malformed.
    """
    text = gitops.show_file(worktree, gitops.branch_ref(worktree, base), REPO_CONFIG)
    if text is not None:
        return _parse_repo_config(text, f"{base}:{REPO_CONFIG}"), "base"
    branch_copy = Path(worktree) / REPO_CONFIG
    if branch_copy.exists():
        return _parse_repo_config(branch_copy.read_text(encoding="utf-8"), str(branch_copy)), "branch"
    return {}, "none"


def repo_limits(repo_config: dict[str, Any]) -> dict[str, float]:
    """`limits` of the repo config with defaults: max_attempts 3, stale_minutes 30, run_minutes 90."""
    limits = dict(DEFAULT_REPO_LIMITS)
    for key, value in (repo_config.get("limits") or {}).items():
        if key in limits and isinstance(value, (int, float)) and value > 0:
            limits[key] = value
    return limits


def protected_violations(changes: list[gitops.Change], patterns: list[str]) -> list[str]:
    """Existing files matching `patterns` that the branch modified, deleted or renamed away. Additions are fine."""
    hits: list[str] = []
    for change in changes:
        if change.status in ("M", "D", "T"):
            candidates = [change.path]
        elif change.status == "R":
            candidates = [change.old_path or ""]
        else:
            candidates = []
        for path in candidates:
            if any(fnmatch.fnmatch(path, pattern) for pattern in patterns) and path not in hits:
                hits.append(path)
    return hits


def run_gate(
    worktree: str | Path,
    ticket_id: str,
    base: str,
    protected_paths: list[str],
    *,
    timeout_s: float | None = None,
    log_path: str | Path | None = None,
    push: bool = True,
) -> GateResult:
    """Run the gate in the worktree; on failure record it on the branch and push (unless `push` is False)."""
    worktree = Path(worktree)
    started = time.monotonic()
    head = gitops.head(worktree)
    try:
        repo_config, source = load_repo_config(worktree, base)
    except RepoConfigError as exc:
        return _fail(worktree, ticket_id, GateResult(False, head, "invalid"), "config",
                     f"read {REPO_CONFIG}", str(exc), started, push)

    result = GateResult(passed=True, head=head, config_source=source)
    changes = gitops.changed_files(worktree, base)
    violations = protected_violations(changes, protected_paths)
    if violations:
        text = "The branch modifies or deletes protected paths:\n" + "\n".join(violations) + "\n"
        return _fail(worktree, ticket_id, result, "protected", "protected_paths: " + ", ".join(violations),
                     text, started, push)

    if timeout_s is None:
        timeout_s = float(repo_limits(repo_config)["run_minutes"]) * 60
    commands = repo_config.get("commands") or {}
    env = {**os.environ}
    for name in CHECKS:
        command = commands.get(name)
        if not command or not isinstance(command, str):
            continue
        proc = run_process(["bash", "-c", command], cwd=worktree, timeout_s=timeout_s, log_path=log_path, env=env)
        passed = proc.ok
        result.checks.append(CheckResult(name, command, passed, proc.exit_code, proc.timed_out, proc.duration_s))
        if not passed:
            output = f"$ {command}\n{proc.stdout}{proc.stderr}"
            if proc.spawn_error:
                output += f"\n{proc.spawn_error}\n"
            if proc.timed_out:
                output += f"\n(timed out after {timeout_s:.0f}s)\n"
            else:
                output += f"\n(exit {proc.exit_code})\n"
            return _fail(worktree, ticket_id, result, name, command, output, started, push)

    result.duration_s = time.monotonic() - started
    result.message = "pass" if result.checks else "pass (no checks configured)"
    return result


def _fail(worktree: Path, ticket_id: str, result: GateResult, name: str, command: str, output: str,
          started: float, push: bool) -> GateResult:
    """Record a gate failure on the branch: evidence log, status finding, commit, push."""
    evidence = f"{st.ticket_dir(ticket_id)}/evidence/gate-{name}.log"
    path = worktree / evidence
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(output, encoding="utf-8")
    try:
        current = st.read_status(worktree, ticket_id)
    except st.StatusError:
        current = None
    current = current or {"ticket": ticket_id, "phase": "build"}
    st.write_status(worktree, ticket_id, st.with_gate_finding(current, command, evidence))
    result.passed = False
    result.failed_check = name
    result.command = command
    result.evidence = evidence
    result.committed = gitops.commit_files(worktree, [st.status_rel(ticket_id), evidence],
                                           f"chore(sdlc): gate failed {ticket_id}")
    result.message = f"gate failed: {command}"
    if push:
        result.push = gitops.push(worktree, ticket_id)
        if result.push.rejected and result.committed:
            # Another run pushed first: drop our commit so the worktree can fast-forward again.
            gitops.reset_keep(worktree, result.head)
            result.committed = False
            result.message += " (push rejected; gate commit dropped)"
    result.duration_s = time.monotonic() - started
    return result
