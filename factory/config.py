"""Load and merge the factory configuration; resolve a step to agent, model and effort.

Merge order, later wins: `config/defaults.json` < `$FACTORY_HOME/config.json` <
the project's entry in `projects` (its `steps`, `risk_overrides`, `limits`,
`approvers`, `autonomy`) < per-run overrides. Objects merge key by key; lists and scalars
replace.
"""
from __future__ import annotations

import copy
import json
import logging
import os
import socket
import tempfile
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Any

log = logging.getLogger(__name__)

REPO_ROOT = Path(__file__).resolve().parent.parent
DEFAULTS_PATH = REPO_ROOT / "config" / "defaults.json"

STEPS = ("triage", "define", "plan", "build", "verify", "review", "ship", "retro", "answer")
RISKS = ("low", "medium", "high")
DEFAULT_RISK = "medium"
JUDGE_STEPS = ("verify", "review")
# Keys of a project entry that merge over the global config.
PROJECT_MERGE_KEYS = ("steps", "risk_overrides", "limits", "approvers", "autonomy")


class ConfigError(Exception):
    """The configuration is missing, malformed, or names something that does not exist."""


class FamilySplitError(ConfigError):
    """A judge step (verify, review) shares a model family with build."""

    def __init__(self, problems: list[str]):
        self.problems = problems
        super().__init__("author and judge share a family:\n  " + "\n  ".join(problems))


@dataclass(frozen=True)
class StepChoice:
    """The resolved agent, model, effort and family for one run of a step."""

    agent: str
    model: str
    effort: str
    family: str

    def as_dict(self) -> dict[str, str]:
        """The choice as a plain dict `{agent, model, effort, family}`."""
        return asdict(self)


# ---------------------------------------------------------------- paths


def factory_home() -> Path:
    """`$FACTORY_HOME`, default `~/.factory` (read at call time, never cached)."""
    return Path(os.environ.get("FACTORY_HOME") or "~/.factory").expanduser()


def user_config_path() -> Path:
    """`$FACTORY_HOME/config.json`."""
    return factory_home() / "config.json"


def state_dir() -> Path:
    """`$FACTORY_HOME/state`: caches that can be deleted and rebuilt."""
    return factory_home() / "state"


def logs_dir() -> Path:
    """`$FACTORY_HOME/logs`: one log file per run."""
    return factory_home() / "logs"


def ledger_dir() -> Path:
    """`$FACTORY_HOME/ledger`: one JSONL file per project."""
    return factory_home() / "ledger"


def events_path() -> Path:
    """`$FACTORY_HOME/events.jsonl`: one line per thing that happened, for `factory events` and the notify hook."""
    return factory_home() / "events.jsonl"


def ticket_log_dir(project: str, ticket_id: str) -> Path:
    """`$FACTORY_HOME/logs/<project>/<ticket-id>`."""
    return logs_dir() / project / ticket_id


def issues_dir(project: str) -> Path:
    """`$FACTORY_HOME/issues/<project>`: where a `tracker: "local"` project keeps its issues."""
    return factory_home() / "issues" / project


# ---------------------------------------------------------------- loading


def deep_merge(base: Any, override: Any) -> Any:
    """Merge `override` onto `base`: dicts merge key by key, anything else replaces. Returns a new value."""
    if isinstance(base, dict) and isinstance(override, dict):
        merged = {k: copy.deepcopy(v) for k, v in base.items()}
        for key, value in override.items():
            merged[key] = deep_merge(merged[key], value) if key in merged else copy.deepcopy(value)
        return merged
    return copy.deepcopy(override)


def read_json_file(path: Path) -> dict[str, Any]:
    """Read a JSON object from a file; ConfigError when it is not valid JSON or not an object."""
    try:
        data = json.loads(Path(path).read_text(encoding="utf-8"))
    except json.JSONDecodeError as exc:
        raise ConfigError(f"{path}: invalid JSON: {exc}") from exc
    if not isinstance(data, dict):
        raise ConfigError(f"{path}: expected a JSON object")
    return data


def load_defaults() -> dict[str, Any]:
    """The shipped defaults from `config/defaults.json`."""
    return read_json_file(DEFAULTS_PATH)


def load_user_config() -> dict[str, Any]:
    """`$FACTORY_HOME/config.json`, or `{}` when it does not exist."""
    path = user_config_path()
    if not path.exists():
        return {}
    return read_json_file(path)


def save_user_config(data: dict[str, Any]) -> Path:
    """Write `$FACTORY_HOME/config.json` atomically and return its path."""
    path = user_config_path()
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp = tempfile.mkstemp(prefix=".config.", dir=str(path.parent))
    with os.fdopen(fd, "w", encoding="utf-8") as fh:
        json.dump(data, fh, indent=2)
        fh.write("\n")
    os.replace(tmp, path)
    return path


def load_config(overrides: dict[str, Any] | None = None) -> dict[str, Any]:
    """Defaults merged with the user config and then `overrides` (no project applied)."""
    config = deep_merge(load_defaults(), load_user_config())
    if overrides:
        config = deep_merge(config, overrides)
    return config


def project_entry(config: dict[str, Any], name: str) -> dict[str, Any]:
    """A copy of the project's entry with `~` in `path` expanded; ConfigError when unknown."""
    projects = config.get("projects") or {}
    if name not in projects:
        raise ConfigError(f"unknown project {name!r} (known: {', '.join(sorted(projects)) or 'none'})")
    entry = copy.deepcopy(projects[name])
    if entry.get("path"):
        entry["path"] = str(Path(entry["path"]).expanduser())
    return entry


def project_path(config: dict[str, Any], name: str) -> Path:
    """The project's main checkout, with `~` expanded."""
    entry = project_entry(config, name)
    if not entry.get("path"):
        raise ConfigError(f"project {name!r} has no path")
    return Path(entry["path"])


def effective_config(
    config: dict[str, Any], project: str | None = None, overrides: dict[str, Any] | None = None
) -> dict[str, Any]:
    """The config one project sees: the project's mergeable keys over the global ones, then `overrides`."""
    merged = copy.deepcopy(config)
    if project:
        entry = project_entry(config, project)
        for key in PROJECT_MERGE_KEYS:
            if key in entry:
                merged[key] = deep_merge(merged.get(key, {}), entry[key])
    if overrides:
        merged = deep_merge(merged, overrides)
    return merged


def project_max_tickets(config: dict[str, Any], name: str) -> int:
    """The project's `max_tickets`, default `limits.max_tickets_per_project`."""
    entry = project_entry(config, name)
    return int(entry.get("max_tickets", config.get("limits", {}).get("max_tickets_per_project", 2)))


def project_day_budget(config: dict[str, Any], name: str) -> float:
    """The project's `day_budget_usd`, default the global `limits.day_budget_usd`."""
    entry = project_entry(config, name)
    return float(entry.get("day_budget_usd", config.get("limits", {}).get("day_budget_usd", 100)))


def host_name(config: dict[str, Any] | None = None) -> str:
    """This machine's name: `FACTORY_HOST`, else config `host`, else the short host name."""
    env = os.environ.get("FACTORY_HOST")
    if env:
        return env
    if config and config.get("host"):
        return str(config["host"])
    return socket.gethostname().split(".")[0]


# ---------------------------------------------------------------- resolving a step


def normalize_risk(risk: str | None) -> str:
    """`low`, `medium` or `high`; anything unknown or missing is `medium`."""
    return risk if risk in RISKS else DEFAULT_RISK


def _ladder_up(value: str, ladder: list[str]) -> str:
    """One place up the ladder; unchanged at the top or when not on the ladder."""
    if value in ladder:
        index = ladder.index(value)
        if index + 1 < len(ladder):
            return ladder[index + 1]
    return value


def resolve_step(
    config: dict[str, Any], project: str | None, step: str, risk: str | None, attempt: int = 1
) -> StepChoice:
    """Resolve `step` to agent, model, effort and family per DESIGN.md "Resolving a step"."""
    eff = effective_config(config, project)
    steps = eff.get("steps") or {}
    if step not in steps:
        raise ConfigError(f"no configuration for step {step!r}")
    spec: dict[str, Any] = dict(steps[step])
    override = ((eff.get("risk_overrides") or {}).get(normalize_risk(risk)) or {}).get(step) or {}
    spec.update(override)

    agent = spec.get("agent")
    agents = eff.get("agents") or {}
    if agent not in agents:
        raise ConfigError(f"step {step!r} names unknown agent {agent!r}")
    model = str(spec.get("model", ""))
    effort = str(spec.get("effort", ""))

    escalation = eff.get("escalation") or {}
    if attempt >= 2:
        effort = _ladder_up(effort, list(escalation.get("effort_ladder") or []))
    if attempt >= 3:
        model = _ladder_up(model, list((escalation.get("model_ladder") or {}).get(agent) or []))
    family = str(agents[agent].get("family") or agent)
    return StepChoice(agent=agent, model=model, effort=effort, family=family)


def agent_family(config: dict[str, Any], agent: str | None) -> str | None:
    """The family of a configured agent, or None when the agent is unknown."""
    if not agent:
        return None
    spec = (config.get("agents") or {}).get(agent)
    if not spec:
        return None
    return str(spec.get("family") or agent)


def family_problems(config: dict[str, Any]) -> list[str]:
    """Every (scope, risk) where verify or review shares a family with build."""
    problems: list[str] = []
    scopes: list[str | None] = [None, *sorted((config.get("projects") or {}).keys())]
    for project in scopes:
        eff = effective_config(config, project)
        risks = sorted(set(RISKS) | set((eff.get("risk_overrides") or {}).keys()))
        scope = f"project {project}" if project else "global"
        for risk in risks:
            build = resolve_step(config, project, "build", risk, 1)
            for judge in JUDGE_STEPS:
                choice = resolve_step(config, project, judge, risk, 1)
                if choice.family == build.family:
                    problems.append(
                        f"{scope}, risk {risk}: {judge} ({choice.agent}) and build ({build.agent}) "
                        f"are both family {build.family}"
                    )
    return problems


def check_family_split(config: dict[str, Any]) -> list[str]:
    """Check author/judge families; raise FamilySplitError under `family_split: "error"`, else log and return the problems."""
    problems = family_problems(config)
    if problems and config.get("family_split", "error") == "error":
        raise FamilySplitError(problems)
    for problem in problems:
        log.warning("family split: %s", problem)
    return problems
