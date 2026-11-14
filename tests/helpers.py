"""Shared test scaffolding: an isolated FACTORY_HOME and git config, temp repos with bare remotes."""
from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from typing import Any
from unittest import mock

TESTS = Path(__file__).resolve().parent
ROOT = TESTS.parent
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from factory import config as cfg  # noqa: E402

STUB = TESTS / "stub_agent.py"
FIXTURES = TESTS / "fixtures"

REPO_CONFIG = {
    "base_branch": "main",
    "artifact_dir": "docs/sdlc",
    "tracker": "local",
    "commands": {"test": "test ! -e gate-fail.flag"},
    "gates": {"define": "human", "merge": "human"},
    "limits": {"max_attempts": 3, "stale_minutes": 30, "run_minutes": 5},
}


def run_git(cwd: str | Path, *args: str) -> str:
    """Run git in `cwd` and return stdout; raise on failure."""
    cp = subprocess.run(["git", *args], cwd=str(cwd), capture_output=True, text=True, stdin=subprocess.DEVNULL)
    if cp.returncode != 0:
        raise AssertionError(f"git {' '.join(args)} failed: {cp.stderr}")
    return cp.stdout


def write(path: Path, text: str) -> Path:
    """Write a file, creating parent directories."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    return path


def make_repo(tmp: Path, *, remote: bool = True, repo_config: dict[str, Any] | None = REPO_CONFIG,
              name: str = "app") -> tuple[Path, Path | None]:
    """A checkout `<tmp>/work/<name>` with an initial commit on main, and its bare remote when `remote`."""
    checkout = tmp / "work" / name
    checkout.mkdir(parents=True)
    run_git(checkout, "init", "-q", "-b", "main")
    write(checkout / "README.md", "# app\n")
    write(checkout / ".github" / "workflows" / "ci.yml", "name: ci\n")
    if repo_config is not None:
        write(checkout / "docs" / "sdlc" / "config.json", json.dumps(repo_config, indent=2) + "\n")
    run_git(checkout, "add", "-A")
    run_git(checkout, "commit", "-q", "-m", "initial")
    bare = None
    if remote:
        bare = tmp / "remote.git"
        run_git(tmp, "init", "-q", "--bare", "-b", "main", str(bare))
        run_git(checkout, "remote", "add", "origin", str(bare))
        run_git(checkout, "push", "-q", "-u", "origin", "main")
        run_git(checkout, "remote", "set-head", "origin", "main")
    return checkout, bare


def stub_agents(output: str = "text") -> dict[str, Any]:
    """Two stub agents of different families."""
    cmd = [sys.executable, str(STUB), "--model", "{model}", "--effort", "{effort}"]
    return {
        "stub-a": {"family": "fam-a", "cmd": cmd, "skill_prefix": "/", "output": output},
        "stub-b": {"family": "fam-b", "cmd": cmd, "skill_prefix": "/", "output": output},
    }


def stub_config(checkout: Path, *, output: str = "text", judge: str = "stub-b", builder: str = "stub-a",
                review: str | None = None, extra: dict[str, Any] | None = None) -> dict[str, Any]:
    """The shipped defaults with stub agents on every step and project `app` (local tracker) at `checkout`."""
    steps = {step: {"agent": builder, "model": "m-1", "effort": "medium"} for step in cfg.STEPS}
    steps["verify"] = {"agent": judge, "model": "m-2", "effort": "medium"}
    steps["review"] = {"agent": review or judge, "model": "m-2", "effort": "high"}
    override = {
        "agents": stub_agents(output),
        "steps": steps,
        "projects": {"app": {"repo": "owner/app", "path": str(checkout), "tracker": "local"}},
    }
    config = cfg.deep_merge(cfg.load_defaults(), override)
    # Tests written before the answer step keep the person in the loop; tests of it turn it on.
    config["autonomy"]["answers"] = "human"
    config["followups"] = "propose"
    if extra:
        config = cfg.deep_merge(config, extra)
    return config


class FactoryTestCase(unittest.TestCase):
    """A temp dir, FACTORY_HOME inside it, and a git config that ignores the user's own."""

    def setUp(self) -> None:
        super().setUp()
        self.tmp = Path(tempfile.mkdtemp(prefix="factory-test-")).resolve()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.home = self.tmp / "factory-home"
        gitconfig = write(self.tmp / "gitconfig", "[user]\n\tname = Test\n\temail = test@example.com\n"
                                                  "[commit]\n\tgpgsign = false\n[init]\n\tdefaultBranch = main\n")
        env = {
            "FACTORY_HOME": str(self.home),
            "FACTORY_HOST": "testhost",
            "GIT_CONFIG_GLOBAL": str(gitconfig),
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_TERMINAL_PROMPT": "0",
            "FACTORY_LAUNCHER": "direct",  # never open Herdr terminals from tests
            "FACTORY_PUSH_GUARD": "off",  # tests that want the guard name a file
        }
        patcher = mock.patch.dict(os.environ, env)
        patcher.start()
        self.addCleanup(patcher.stop)
        for key in ("STUB_SCENARIO", "STUB_OUTPUT"):
            os.environ.pop(key, None)
