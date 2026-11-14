"""Run a child process in its own process group, tee its output to a log, kill the group on timeout."""
from __future__ import annotations

import json
import logging
import os
import signal
import subprocess
import threading
import time
from dataclasses import dataclass
from pathlib import Path
from typing import IO, Callable

from factory.timeutil import utc_now_iso

log = logging.getLogger(__name__)

KILL_GRACE_S = 5.0
DRAIN_GRACE_S = 3.0

# Process groups started by run_process that are still running (for a clean shutdown).
_LIVE_GROUPS: set[int] = set()
_LIVE_LOCK = threading.Lock()


@dataclass
class ProcessResult:
    """What a finished (or unstartable) process left behind."""

    argv: list[str]
    exit_code: int | None
    stdout: str
    stderr: str
    timed_out: bool
    duration_s: float
    spawn_error: str = ""

    @property
    def ok(self) -> bool:
        """Started, finished in time, and exited 0."""
        return not self.spawn_error and not self.timed_out and self.exit_code == 0


def kill_group(pgid: int, grace_s: float = KILL_GRACE_S) -> None:
    """SIGTERM a process group, then SIGKILL whatever is left after `grace_s`."""
    try:
        os.killpg(pgid, signal.SIGTERM)
    except (ProcessLookupError, PermissionError):
        return
    deadline = time.monotonic() + grace_s
    while time.monotonic() < deadline:
        try:
            os.killpg(pgid, 0)
        except (ProcessLookupError, PermissionError):
            return
        time.sleep(0.05)
    try:
        os.killpg(pgid, signal.SIGKILL)
    except (ProcessLookupError, PermissionError):
        pass


def live_groups() -> list[int]:
    """Process group ids of children started by `run_process` that have not finished yet."""
    with _LIVE_LOCK:
        return sorted(_LIVE_GROUPS)


def terminate_all(grace_s: float = KILL_GRACE_S) -> int:
    """SIGTERM every live child process group, SIGKILL what is left after `grace_s`. Returns how many were signalled."""
    groups = live_groups()
    for pgid in groups:
        try:
            os.killpg(pgid, signal.SIGTERM)
        except (ProcessLookupError, PermissionError):
            pass
    deadline = time.monotonic() + grace_s
    while time.monotonic() < deadline and any(_group_alive(g) for g in groups):
        time.sleep(0.05)
    for pgid in groups:
        if _group_alive(pgid):
            try:
                os.killpg(pgid, signal.SIGKILL)
            except (ProcessLookupError, PermissionError):
                pass
    return len(groups)


def _group_alive(pgid: int) -> bool:
    try:
        os.killpg(pgid, 0)
    except (ProcessLookupError, PermissionError):
        return False
    return True


def _pump(stream: IO[bytes], sink: list[bytes], log_file: IO[bytes] | None, lock: threading.Lock,
          on_chunk: Callable[[bytes], None] | None = None) -> None:
    for chunk in iter(lambda: stream.read1(65536), b""):  # type: ignore[attr-defined]
        sink.append(chunk)
        if on_chunk is not None:
            try:
                on_chunk(chunk)
            except Exception:  # a viewer must never break the run
                on_chunk = None
        if log_file is not None:
            with lock:
                log_file.write(chunk)
                log_file.flush()


def run_process(
    argv: list[str],
    *,
    cwd: str | Path,
    timeout_s: float | None = None,
    log_path: str | Path | None = None,
    env: dict[str, str] | None = None,
    on_stdout: Callable[[bytes], None] | None = None,
) -> ProcessResult:
    """Run `argv` with stdin=/dev/null in a new process group; tee stdout and stderr to `log_path`.

    `on_stdout` sees each chunk of stdout as it arrives (for a live view).

    On timeout the whole group is killed. A process that cannot be started
    returns `spawn_error` instead of raising.
    """
    start = time.monotonic()
    log_file: IO[bytes] | None = None
    if log_path is not None:
        Path(log_path).parent.mkdir(parents=True, exist_ok=True)
        log_file = open(log_path, "ab")
        header = f"# started {utc_now_iso()} in {cwd}\n# argv {json.dumps(argv)}\n"
        log_file.write(header.encode())
        log_file.flush()
    try:
        try:
            proc = subprocess.Popen(
                argv,
                cwd=str(cwd),
                env=env,
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                start_new_session=True,
            )
        except OSError as exc:
            message = f"cannot start {argv[0] if argv else '?'}: {exc}"
            if log_file is not None:
                log_file.write(f"# {message}\n".encode())
            return ProcessResult(argv, None, "", "", False, time.monotonic() - start, spawn_error=message)

        with _LIVE_LOCK:
            _LIVE_GROUPS.add(proc.pid)
        try:
            return _wait(proc, argv, start, timeout_s, log_file, on_stdout)
        finally:
            with _LIVE_LOCK:
                _LIVE_GROUPS.discard(proc.pid)
    finally:
        if log_file is not None:
            log_file.close()


def _wait(proc: subprocess.Popen, argv: list[str], start: float, timeout_s: float | None,
          log_file: IO[bytes] | None, on_stdout: Callable[[bytes], None] | None = None) -> ProcessResult:
    """Pump a started process's output until it exits (or times out and is killed)."""
    lock = threading.Lock()
    out: list[bytes] = []
    err: list[bytes] = []
    threads = [
        threading.Thread(target=_pump, args=(proc.stdout, out, log_file, lock, on_stdout), daemon=True),
        threading.Thread(target=_pump, args=(proc.stderr, err, log_file, lock), daemon=True),
    ]
    for thread in threads:
        thread.start()

    timed_out = False
    try:
        proc.wait(timeout=timeout_s)
    except subprocess.TimeoutExpired:
        timed_out = True
        log.warning("timeout after %ss: killing process group %s", timeout_s, proc.pid)
        kill_group(proc.pid)
        proc.wait()

    # Leftover children holding the pipes open are killed too.
    for thread in threads:
        thread.join(DRAIN_GRACE_S)
    if any(thread.is_alive() for thread in threads):
        kill_group(proc.pid)
        for thread in threads:
            thread.join(DRAIN_GRACE_S)
    if not any(thread.is_alive() for thread in threads):
        for stream in (proc.stdout, proc.stderr):
            if stream is not None:
                stream.close()

    duration = time.monotonic() - start
    if log_file is not None:
        note = " (timed out, group killed)" if timed_out else ""
        log_file.write(f"\n# exit {proc.returncode} after {duration:.1f}s{note}\n".encode())
    return ProcessResult(
        argv,
        proc.returncode,
        b"".join(out).decode("utf-8", errors="replace"),
        b"".join(err).decode("utf-8", errors="replace"),
        timed_out,
        duration,
    )
