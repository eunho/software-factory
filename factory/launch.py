"""Start an agent process: directly, or inside a herdr-core (`hc`) terminal so a person can watch it.

Both ways run the same headless command and give back the same ProcessResult.
In `hc` mode the terminal runs `factory _exec <spec>`: a small wrapper that
runs the agent with the daemon's own environment, tees the raw output to the
log, prints a readable view to the terminal, and writes the result to a file.
The daemon reads that file, so nothing depends on scraping a screen.

When `hc` cannot start the terminal the step runs directly instead. When the
terminal starts and `hc` then goes away, the wrapper keeps running and the
daemon waits for its result.
"""
from __future__ import annotations

import hashlib
import json
import logging
import os
import re
import shutil
import signal
import sys
import threading
import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

from factory import proc
from factory.config import REPO_ROOT
from factory.render import LineRenderer

log = logging.getLogger(__name__)

MODES = ("auto", "hc", "direct")
HC_SLACK_S = 90.0  # how much longer than the step's own timeout the terminal may take
POLL_S = 0.5
NAME_MAX = 32

# pid files of wrappers running in hc terminals (for a clean shutdown).
_EXTERNAL: dict[str, Path] = {}
_EXTERNAL_LOCK = threading.Lock()


@dataclass
class Launch:
    """How to start one step: `mode` is `hc` or `direct`; `name` and `labels` identify the terminal."""

    mode: str = "direct"
    name: str = ""
    labels: dict[str, str] = field(default_factory=dict)
    hc: str = "hc"


def mode(config: dict[str, Any] | None) -> str:
    """`hc` or `direct`: `FACTORY_LAUNCHER`, else config `launcher` (`auto` picks hc when it is on PATH)."""
    wanted = str(os.environ.get("FACTORY_LAUNCHER") or (config or {}).get("launcher") or "auto").lower()
    if wanted not in MODES:
        log.warning("unknown launcher %r: using auto", wanted)
        wanted = "auto"
    if wanted == "direct":
        return "direct"
    if shutil.which("hc"):
        return "hc"
    if wanted == "hc":
        log.warning("launcher is hc but hc is not on PATH: running directly")
    return "direct"


def terminal_name(project: str, ticket_id: str, step: str, seq: str = "") -> str:
    """A terminal name hc accepts (a-z 0-9 - _, at most 32), unique per project, ticket, step and run."""
    tag = hashlib.sha1(project.encode()).hexdigest()[:3]
    raw = f"f{tag}-{ticket_id}-{step}" + (f"-{seq}" if seq else "")
    return re.sub(r"[^a-z0-9_-]", "-", raw.lower())[:NAME_MAX].strip("-")


def for_step(config: dict[str, Any] | None, project: str, ticket_id: str, step: str,
             log_path: str | Path | None = None) -> Launch:
    """The Launch for one run of a step (the log's sequence number makes the terminal name unique)."""
    seq = ""
    if log_path is not None:
        found = re.match(r"(\d+)-", Path(log_path).name)
        seq = found.group(1) if found else ""
    return Launch(mode=mode(config), name=terminal_name(project, ticket_id, step, seq),
                  labels={"factory": "1", "project": project, "ticket": ticket_id, "step": step})


# ---------------------------------------------------------------- the daemon's side


def run(argv: list[str], *, cwd: str | Path, timeout_s: float, log_path: str | Path,
        env: dict[str, str] | None = None, launch: Launch | None = None) -> proc.ProcessResult:
    """Run one agent command to completion, in an hc terminal when `launch` says so."""
    if launch is not None and launch.mode == "hc":
        result = _run_hc(argv, cwd, timeout_s, Path(log_path), env, launch)
        if result is not None:
            return result
        log.warning("hc did not start %s: running it directly", launch.name)
    return proc.run_process(argv, cwd=cwd, timeout_s=timeout_s, log_path=log_path, env=env)


def _write_private(path: Path, data: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(f".{path.name}.tmp")
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as fh:
        json.dump(data, fh)
    os.replace(tmp, path)


def _read_json(path: Path) -> Any:
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None


def _pid(path: Path) -> int | None:
    try:
        return int(path.read_text().strip())
    except (OSError, ValueError):
        return None


def _alive(pid: int) -> bool:
    try:
        os.kill(pid, 0)
    except PermissionError:
        return True
    except OSError:
        return False
    return True


def _unlink(*paths: Path) -> None:
    for path in paths:
        try:
            path.unlink()
        except OSError:
            pass


def _run_hc(argv: list[str], cwd: str | Path, timeout_s: float, log_path: Path, env: dict[str, str] | None,
            launch: Launch) -> proc.ProcessResult | None:
    """Run through `hc run`; None when the terminal never started (the caller then runs directly)."""
    spec_path = log_path.with_suffix(".spec.json")
    result_path = log_path.with_suffix(".result.json")
    pid_path = log_path.with_suffix(".pid")
    _unlink(result_path, pid_path)
    # The spec carries the prompt and the environment (which may hold tokens): private, and deleted on read.
    _write_private(spec_path, {
        "argv": argv, "cwd": str(cwd), "timeout_s": timeout_s, "log_path": str(log_path),
        "env": dict(os.environ if env is None else env), "result_path": str(result_path),
        "pid_path": str(pid_path), "title": " ".join(f"{k}={v}" for k, v in launch.labels.items() if k != "factory"),
    })
    command = [launch.hc, "run", "--no-parent", "--no-notify", "--rm", "--name", launch.name, "--cwd", str(cwd),
               "--timeout", str(int(timeout_s + HC_SLACK_S))]
    for key, value in launch.labels.items():
        command += ["--label", f"{key}={value}"]
    # bin/factory, not `python -m factory`: -m would put the worktree first on sys.path, and a project with
    # its own `factory` package would run instead.
    command += ["--", sys.executable, str(REPO_ROOT / "bin" / "factory"), "_exec", str(spec_path)]
    start = time.monotonic()
    with _EXTERNAL_LOCK:
        _EXTERNAL[launch.name] = pid_path
    try:
        client = proc.run_process(command, cwd=cwd, timeout_s=timeout_s + 2 * HC_SLACK_S)
        deadline = start + timeout_s + 2 * HC_SLACK_S
        while not result_path.exists():
            pid = _pid(pid_path)
            if pid is None:
                # The hc client has returned and the wrapper never wrote its pid: the terminal did not start.
                time.sleep(2 * POLL_S)
                if _pid(pid_path) is None and not result_path.exists():
                    log.warning("hc run %s: %s", launch.name,
                                (client.spawn_error or client.stderr or client.stdout).strip()[-300:])
                    return None
                continue
            elif not _alive(pid):
                time.sleep(POLL_S)  # the result is written just before the wrapper exits
                break
            elif time.monotonic() > deadline:
                log.warning("%s outlived its timeout: stopping it", launch.name)
                try:
                    os.kill(pid, signal.SIGTERM)
                except OSError:
                    pass
                deadline += proc.KILL_GRACE_S + 5
            time.sleep(POLL_S)
        data = _read_json(result_path)
    finally:
        with _EXTERNAL_LOCK:
            _EXTERNAL.pop(launch.name, None)
        _unlink(spec_path, pid_path)
    _unlink(result_path)
    duration = time.monotonic() - start
    if not isinstance(data, dict):
        return proc.ProcessResult(argv, -1, "", f"the terminal {launch.name} ended without a result", False, duration)
    return proc.ProcessResult(argv, data.get("exit_code"), str(data.get("stdout") or ""),
                              str(data.get("stderr") or ""), bool(data.get("timed_out")),
                              float(data.get("duration_s") or duration), str(data.get("spawn_error") or ""))


def terminate_all(grace_s: float = proc.KILL_GRACE_S) -> int:
    """Stop every running step: wrappers in hc terminals (they stop their agents) and direct process groups."""
    with _EXTERNAL_LOCK:
        pid_paths = list(_EXTERNAL.values())
    count = 0
    for path in pid_paths:
        pid = _pid(path)
        if pid is not None:
            try:
                os.kill(pid, signal.SIGTERM)
                count += 1
            except OSError:
                pass
    return count + proc.terminate_all(grace_s)


# ---------------------------------------------------------------- the terminal's side


def exec_main(spec_path: str) -> int:
    """`factory _exec <spec>`: run the agent described by the spec file, show it, and leave the result in a file."""
    path = Path(spec_path)
    spec = _read_json(path)
    _unlink(path)
    if not isinstance(spec, dict) or not isinstance(spec.get("argv"), list):
        print(f"factory _exec: no usable spec at {spec_path}", file=sys.stderr)
        return 2
    result_path, pid_path = Path(spec["result_path"]), Path(spec["pid_path"])
    pid_path.write_text(str(os.getpid()))

    def stop(_signum: int, _frame: Any) -> None:
        proc.terminate_all()

    for signum in (signal.SIGTERM, signal.SIGHUP, signal.SIGINT):
        signal.signal(signum, stop)

    def show(line: str) -> None:
        print(line, flush=True)

    show(f"factory: {spec.get('title') or 'step'}  (log: {spec['log_path']})")
    renderer = LineRenderer(show)
    result = proc.run_process(spec["argv"], cwd=spec["cwd"], timeout_s=spec.get("timeout_s"),
                              log_path=spec["log_path"], env=spec.get("env"), on_stdout=renderer.feed)
    try:
        renderer.close()
        if result.spawn_error:
            show(result.spawn_error)
        elif result.stderr.strip():
            show(result.stderr.strip()[-2000:])
        show(f"factory: exit {result.exit_code}{' (timed out)' if result.timed_out else ''}")
    except OSError:
        pass  # the terminal is gone; the result file still gets written
    _write_private(result_path, {
        "exit_code": result.exit_code, "stdout": result.stdout, "stderr": result.stderr,
        "timed_out": result.timed_out, "duration_s": result.duration_s, "spawn_error": result.spawn_error,
    })
    if result.spawn_error:
        return 127
    return result.exit_code if isinstance(result.exit_code, int) and 0 <= result.exit_code < 256 else 1
