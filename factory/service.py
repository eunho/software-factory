"""Generate the unit that keeps `factory serve` running: a launchd LaunchAgent (macOS) or a systemd user unit (Linux).

Nothing here loads the unit: `factory service --install` writes the file and
prints the exact command that loads it.
"""
from __future__ import annotations

import os
import plistlib
import sys
from dataclasses import dataclass
from pathlib import Path

from factory import config as cfg

LABEL = "com.software-factory.serve"
UNIT_NAME = "software-factory.service"
STOP_TIMEOUT_S = 180  # longer than the daemon's shutdown grace


@dataclass
class ServiceFile:
    """A unit file, where it goes, and how to load it."""

    kind: str  # "launchd" | "systemd"
    path: Path
    content: str
    load_command: str
    notes: str = ""


def _program(python: str | None = None) -> list[str]:
    return [python or sys.executable, str(cfg.REPO_ROOT / "bin" / "factory"), "serve"]


def _environment(home: Path) -> dict[str, str]:
    """FACTORY_HOME and the PATH this shell has, so the agents, git and gh resolve as they do here."""
    env = {"FACTORY_HOME": str(home), "PATH": os.environ.get("PATH", "/usr/local/bin:/usr/bin:/bin")}
    if os.environ.get("FACTORY_HOST"):
        env["FACTORY_HOST"] = os.environ["FACTORY_HOST"]
    return env


def log_paths(home: Path) -> tuple[Path, Path]:
    """`$FACTORY_HOME/logs/serve.out.log` and `serve.err.log`."""
    return home / "logs" / "serve.out.log", home / "logs" / "serve.err.log"


def launchd_plist(home: Path | None = None, python: str | None = None) -> str:
    """The LaunchAgent plist that runs `bin/factory serve` at login and restarts it if it crashes."""
    home = home or cfg.factory_home()
    out, err = log_paths(home)
    data = {
        "Label": LABEL,
        "ProgramArguments": _program(python),
        "EnvironmentVariables": _environment(home),
        "WorkingDirectory": str(home),
        "RunAtLoad": True,
        "KeepAlive": {"SuccessfulExit": False},
        "ThrottleInterval": 30,
        "ExitTimeOut": STOP_TIMEOUT_S,
        "StandardOutPath": str(out),
        "StandardErrorPath": str(err),
    }
    return plistlib.dumps(data, sort_keys=False).decode()


def _systemd_quote(value: str) -> str:
    return '"' + value.replace("\\", "\\\\").replace('"', '\\"') + '"'


def systemd_unit(home: Path | None = None, python: str | None = None) -> str:
    """The systemd user unit that runs `bin/factory serve` and restarts it on failure."""
    home = home or cfg.factory_home()
    out, err = log_paths(home)
    exec_start = " ".join(_systemd_quote(part) for part in _program(python))
    env = "\n".join(f"Environment={_systemd_quote(f'{k}={v}')}" for k, v in _environment(home).items())
    return (
        "[Unit]\n"
        "Description=Software factory (factory serve)\n"
        "After=network-online.target\n"
        "Wants=network-online.target\n"
        "\n"
        "[Service]\n"
        "Type=simple\n"
        f"ExecStart={exec_start}\n"
        f"{env}\n"
        f"WorkingDirectory={_systemd_quote(str(home))}\n"
        "Restart=on-failure\n"
        "RestartSec=30\n"
        "KillSignal=SIGTERM\n"
        "KillMode=mixed\n"
        f"TimeoutStopSec={STOP_TIMEOUT_S}\n"
        f"StandardOutput=append:{out}\n"
        f"StandardError=append:{err}\n"
        "\n"
        "[Install]\n"
        "WantedBy=default.target\n"
    )


def service_file(platform: str | None = None, *, home: Path | None = None, user_home: Path | None = None,
                 python: str | None = None, uid: int | None = None) -> ServiceFile:
    """The unit for this platform (`darwin` gets launchd, anything else systemd)."""
    platform = platform or sys.platform
    user_home = user_home or Path.home()
    home = home or cfg.factory_home()
    if platform == "darwin":
        path = user_home / "Library" / "LaunchAgents" / f"{LABEL}.plist"
        uid = os.getuid() if uid is None else uid
        return ServiceFile("launchd", path, launchd_plist(home, python),
                           f"launchctl bootstrap gui/{uid} {path}",
                           f"Stop it with: launchctl bootout gui/{uid}/{LABEL}")
    path = user_home / ".config" / "systemd" / "user" / UNIT_NAME
    return ServiceFile("systemd", path, systemd_unit(home, python),
                       f"systemctl --user daemon-reload && systemctl --user enable --now {UNIT_NAME}",
                       "To keep it running while you are logged out: loginctl enable-linger $USER")


def install(service: ServiceFile) -> Path:
    """Write the unit file (and the log directory). Does not load it."""
    service.path.parent.mkdir(parents=True, exist_ok=True)
    service.path.write_text(service.content, encoding="utf-8")
    for log_path in log_paths(cfg.factory_home()):
        log_path.parent.mkdir(parents=True, exist_ok=True)
    return service.path
