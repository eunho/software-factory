"""Issues, comments, labels and pull requests: GitHub through `gh`, or local JSON files.

Issue text is data: it is passed to `gh` on stdin as JSON, never interpolated
into a command line.
"""
from __future__ import annotations

import fcntl
import json
import logging
import os
import subprocess
import tempfile
import urllib.parse
from abc import ABC, abstractmethod
from contextlib import contextmanager
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Any, Iterable, Iterator

from factory import config as cfg
from factory.timeutil import utc_now_iso

log = logging.getLogger(__name__)

GH_TIMEOUT_S = 120


class TrackerError(RuntimeError):
    """A tracker call failed. `env` is True when the tracker itself is unreachable (an environment failure)."""

    def __init__(self, message: str, env: bool = False, not_found: bool = False):
        super().__init__(message)
        self.env = env
        self.not_found = not_found


@dataclass
class Comment:
    """One issue comment."""

    id: str
    author: str
    body: str
    created_at: str


@dataclass
class Issue:
    """One issue."""

    number: int
    title: str
    body: str
    author: str
    labels: list[str]
    state: str
    url: str | None
    created_at: str
    updated_at: str


@dataclass
class PullRequest:
    """The pull request for a ticket branch."""

    number: int
    url: str | None
    state: str
    merged: bool
    head: str


class Tracker(ABC):
    """The queue of issues a project's tickets come from."""

    kind: str = "abstract"
    prefix: str = "T"

    def ticket_ref(self, number: int) -> str:
        """The ticket reference, e.g. `GH-12`."""
        return f"{self.prefix}-{number}"

    def ticket_id(self, number: int) -> str:
        """The ticket id and branch name, e.g. `gh-12`."""
        return self.ticket_ref(number).lower()

    def issue_number(self, ticket_id: str) -> int | None:
        """The issue number of a ticket id of this tracker, or None."""
        head, _, tail = ticket_id.partition("-")
        if head.lower() == self.prefix.lower() and tail.isdigit():
            return int(tail)
        return None

    @abstractmethod
    def describe(self, number: int) -> str:
        """How the phase prompt names the issue, e.g. `GitHub issue #12 of owner/name`."""

    @abstractmethod
    def issue_url(self, number: int) -> str | None:
        """A link to the issue, if the tracker has one."""

    @abstractmethod
    def operator(self) -> str:
        """The login the factory acts as (its comments are this user's)."""

    @abstractmethod
    def list_issues(self, label: str | None = None, state: str = "open") -> list[Issue]:
        """Issues with `label` (any label when None) in `state` (`open`, `closed`, `all`)."""

    @abstractmethod
    def get_issue(self, number: int) -> Issue:
        """One issue."""

    @abstractmethod
    def comments(self, number: int) -> list[Comment]:
        """The issue's comments, oldest first."""

    @abstractmethod
    def add_labels(self, number: int, labels: Iterable[str]) -> None:
        """Add labels to the issue."""

    @abstractmethod
    def remove_labels(self, number: int, labels: Iterable[str]) -> None:
        """Remove labels from the issue (absent labels are ignored)."""

    @abstractmethod
    def comment(self, number: int, body: str) -> Comment:
        """Post a comment as the operator."""

    @abstractmethod
    def create_issue(self, title: str, body: str, labels: Iterable[str] = ()) -> Issue:
        """File a new issue."""

    @abstractmethod
    def find_pr(self, branch: str) -> PullRequest | None:
        """The most recent pull request whose head is `branch`, or None."""

    @abstractmethod
    def ensure_labels(self, labels: Iterable[str]) -> None:
        """Create any of `labels` that do not exist yet."""

    def base_ci_state(self, branch: str) -> str:
        """CI on the tip of `branch`: `green`, `red`, or `unknown` (pending, no checks, or the tracker cannot tell)."""
        return "unknown"


CI_STATES = ("green", "red", "unknown")
RED_CONCLUSIONS = frozenset({"failure", "timed_out", "startup_failure", "action_required"})
GREEN_CONCLUSIONS = frozenset({"success", "neutral", "skipped"})


def ci_state_from_check_runs(runs: list[dict[str, Any]]) -> str:
    """Red when any completed check failed; green when every check completed green; otherwise unknown."""
    runs = [r for r in runs if isinstance(r, dict)]
    if not runs:
        return "unknown"
    if any(r.get("status") == "completed" and r.get("conclusion") in RED_CONCLUSIONS for r in runs):
        return "red"
    if all(r.get("status") == "completed" and r.get("conclusion") in GREEN_CONCLUSIONS for r in runs):
        return "green"
    return "unknown"


# ---------------------------------------------------------------- GitHub


def _json_stream(text: str) -> list[Any]:
    """Every JSON value in `text` (gh --paginate prints one value per page)."""
    decoder = json.JSONDecoder()
    values: list[Any] = []
    index = 0
    text = text.strip()
    while index < len(text):
        while index < len(text) and text[index].isspace():
            index += 1
        if index >= len(text):
            break
        value, index = decoder.raw_decode(text, index)
        values.append(value)
    return values


class GitHubTracker(Tracker):
    """GitHub issues through the `gh` CLI's REST calls (`gh api`)."""

    kind = "github"
    prefix = "GH"

    def __init__(self, repo: str, gh: str = "gh"):
        self.repo = repo
        self.gh = gh
        self._operator: str | None = None

    def _api(self, method: str, path: str, *, params: dict[str, Any] | None = None,
             body: dict[str, Any] | None = None, paginate: bool = False) -> Any:
        argv = [self.gh, "api", "-X", method, path, "-H", "Accept: application/vnd.github+json"]
        for key, value in (params or {}).items():
            argv += ["-f", f"{key}={value}"]
        if paginate:
            argv.append("--paginate")
        stdin_text = None
        if body is not None:
            argv += ["--input", "-"]
            stdin_text = json.dumps(body)
        try:
            if stdin_text is None:
                cp = subprocess.run(argv, capture_output=True, text=True, stdin=subprocess.DEVNULL,
                                    timeout=GH_TIMEOUT_S)
            else:
                cp = subprocess.run(argv, capture_output=True, text=True, input=stdin_text, timeout=GH_TIMEOUT_S)
        except FileNotFoundError as exc:
            raise TrackerError(f"gh not found: {exc}", env=True) from exc
        except subprocess.TimeoutExpired as exc:
            raise TrackerError(f"gh api {path} timed out", env=True) from exc
        if cp.returncode != 0:
            err = (cp.stderr or cp.stdout).strip()
            not_found = "HTTP 404" in err or "Not Found" in err
            env = any(s in err.lower() for s in ("could not resolve", "connection", "auth login", "timeout",
                                                  "http 401", "bad credentials"))
            raise TrackerError(f"gh api {method} {path}: {err}", env=env, not_found=not_found)
        if not cp.stdout.strip():
            return None
        values = _json_stream(cp.stdout)
        if paginate:
            merged: list[Any] = []
            for value in values:
                merged.extend(value if isinstance(value, list) else [value])
            return merged
        return values[0] if values else None

    @staticmethod
    def _issue(data: dict[str, Any]) -> Issue:
        return Issue(
            number=int(data["number"]),
            title=data.get("title") or "",
            body=data.get("body") or "",
            author=(data.get("user") or {}).get("login", ""),
            labels=[lab["name"] if isinstance(lab, dict) else str(lab) for lab in data.get("labels") or []],
            state=data.get("state") or "open",
            url=data.get("html_url"),
            created_at=data.get("created_at") or "",
            updated_at=data.get("updated_at") or "",
        )

    def describe(self, number: int) -> str:
        return f"GitHub issue #{number} of {self.repo}"

    def issue_url(self, number: int) -> str | None:
        return f"https://github.com/{self.repo}/issues/{number}"

    def operator(self) -> str:
        if self._operator is None:
            data = self._api("GET", "user")
            self._operator = str((data or {}).get("login") or "")
        return self._operator

    def list_issues(self, label: str | None = None, state: str = "open") -> list[Issue]:
        params: dict[str, Any] = {"state": state, "per_page": 100}
        if label:
            params["labels"] = label
        data = self._api("GET", f"repos/{self.repo}/issues", params=params, paginate=True) or []
        return [self._issue(d) for d in data if isinstance(d, dict) and "pull_request" not in d]

    def get_issue(self, number: int) -> Issue:
        return self._issue(self._api("GET", f"repos/{self.repo}/issues/{number}"))

    def comments(self, number: int) -> list[Comment]:
        data = self._api("GET", f"repos/{self.repo}/issues/{number}/comments",
                         params={"per_page": 100}, paginate=True) or []
        return [
            Comment(id=str(d.get("id")), author=(d.get("user") or {}).get("login", ""),
                    body=d.get("body") or "", created_at=d.get("created_at") or "")
            for d in data if isinstance(d, dict)
        ]

    def add_labels(self, number: int, labels: Iterable[str]) -> None:
        names = [lab for lab in labels if lab]
        if names:
            self._api("POST", f"repos/{self.repo}/issues/{number}/labels", body={"labels": names})

    def remove_labels(self, number: int, labels: Iterable[str]) -> None:
        for label in labels:
            try:
                self._api("DELETE", f"repos/{self.repo}/issues/{number}/labels/{urllib.parse.quote(label, safe='')}")
            except TrackerError as exc:
                if not exc.not_found:
                    raise

    def comment(self, number: int, body: str) -> Comment:
        d = self._api("POST", f"repos/{self.repo}/issues/{number}/comments", body={"body": body}) or {}
        return Comment(id=str(d.get("id")), author=(d.get("user") or {}).get("login", ""),
                       body=d.get("body") or body, created_at=d.get("created_at") or utc_now_iso())

    def create_issue(self, title: str, body: str, labels: Iterable[str] = ()) -> Issue:
        data = self._api("POST", f"repos/{self.repo}/issues",
                         body={"title": title, "body": body, "labels": list(labels)})
        return self._issue(data)

    def find_pr(self, branch: str) -> PullRequest | None:
        owner = self.repo.split("/", 1)[0]
        data = self._api("GET", f"repos/{self.repo}/pulls",
                         params={"head": f"{owner}:{branch}", "state": "all", "per_page": 20}) or []
        prs = [d for d in data if isinstance(d, dict)]
        if not prs:
            return None
        d = max(prs, key=lambda p: p.get("created_at") or "")
        return PullRequest(number=int(d["number"]), url=d.get("html_url"), state=d.get("state") or "",
                           merged=bool(d.get("merged_at")), head=(d.get("head") or {}).get("ref", branch))

    def ensure_labels(self, labels: Iterable[str]) -> None:
        existing = {d.get("name") for d in self._api("GET", f"repos/{self.repo}/labels",
                                                     params={"per_page": 100}, paginate=True) or []}
        for label in labels:
            if label and label not in existing:
                self._api("POST", f"repos/{self.repo}/labels",
                          body={"name": label, "color": "ededed", "description": "software factory"})

    def base_ci_state(self, branch: str) -> str:
        path = f"repos/{self.repo}/commits/{urllib.parse.quote(branch, safe='/')}/check-runs"
        try:
            data = self._api("GET", path, params={"per_page": 100})
        except TrackerError as exc:
            log.warning("CI state of %s@%s unknown: %s", self.repo, branch, exc)
            return "unknown"
        return ci_state_from_check_runs((data or {}).get("check_runs") or [])


# ---------------------------------------------------------------- local files


class LocalTracker(Tracker):
    """Issues as JSON files in a directory: `<n>.json`, plus `labels.json` and `prs.json` (branch -> PR).

    Used by offline tests and by `tracker: "local"` projects.
    """

    kind = "local"
    prefix = "LOCAL"

    def __init__(self, directory: str | Path, operator: str = "operator", name: str = "local"):
        self.directory = Path(directory)
        self._operator = operator
        self.name = name

    @contextmanager
    def _locked(self) -> Iterator[None]:
        self.directory.mkdir(parents=True, exist_ok=True)
        with open(self.directory / ".lock", "w") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            try:
                yield
            finally:
                fcntl.flock(lock, fcntl.LOCK_UN)

    def _read(self, name: str, default: Any) -> Any:
        path = self.directory / name
        if not path.exists():
            return default
        return json.loads(path.read_text(encoding="utf-8"))

    def _write(self, name: str, data: Any) -> None:
        self.directory.mkdir(parents=True, exist_ok=True)
        fd, tmp = tempfile.mkstemp(prefix=f".{name}.", dir=str(self.directory))
        with os.fdopen(fd, "w", encoding="utf-8") as fh:
            json.dump(data, fh, indent=2)
            fh.write("\n")
        os.replace(tmp, self.directory / name)

    def _load_issue(self, number: int) -> dict[str, Any]:
        data = self._read(f"{number}.json", None)
        if data is None:
            raise TrackerError(f"no local issue #{number} in {self.directory}", not_found=True)
        return data

    @staticmethod
    def _issue(data: dict[str, Any]) -> Issue:
        return Issue(
            number=int(data["number"]), title=data.get("title", ""), body=data.get("body", ""),
            author=data.get("author", ""), labels=list(data.get("labels", [])), state=data.get("state", "open"),
            url=None, created_at=data.get("created_at", ""), updated_at=data.get("updated_at", ""),
        )

    def _numbers(self) -> list[int]:
        if not self.directory.exists():
            return []
        return sorted(int(p.stem) for p in self.directory.glob("*.json") if p.stem.isdigit())

    def describe(self, number: int) -> str:
        return f"issue #{number} of {self.name} in the factory's local tracker"

    def issue_url(self, number: int) -> str | None:
        return None

    def operator(self) -> str:
        return self._operator

    def list_issues(self, label: str | None = None, state: str = "open") -> list[Issue]:
        issues = [self._issue(self._load_issue(n)) for n in self._numbers()]
        return [i for i in issues if (label is None or label in i.labels) and (state == "all" or i.state == state)]

    def get_issue(self, number: int) -> Issue:
        return self._issue(self._load_issue(number))

    def comments(self, number: int) -> list[Comment]:
        return [Comment(**c) for c in self._load_issue(number).get("comments", [])]

    def _update(self, number: int, change) -> dict[str, Any]:
        with self._locked():
            data = self._load_issue(number)
            change(data)
            data["updated_at"] = utc_now_iso()
            self._write(f"{number}.json", data)
            return data

    def add_labels(self, number: int, labels: Iterable[str]) -> None:
        names = list(labels)
        self._update(number, lambda d: d.__setitem__(
            "labels", d.get("labels", []) + [n for n in names if n not in d.get("labels", [])]))

    def remove_labels(self, number: int, labels: Iterable[str]) -> None:
        names = set(labels)
        self._update(number, lambda d: d.__setitem__("labels", [n for n in d.get("labels", []) if n not in names]))

    def add_comment(self, number: int, author: str, body: str, created_at: str | None = None) -> Comment:
        """Add a comment by any author (for tests and for answering a local issue by hand)."""
        holder: list[Comment] = []

        def change(d: dict[str, Any]) -> None:
            comments = d.setdefault("comments", [])
            comment = Comment(id=f"{number}-{len(comments) + 1}", author=author, body=body,
                              created_at=created_at or utc_now_iso())
            comments.append(asdict(comment))
            holder.append(comment)

        self._update(number, change)
        return holder[0]

    def comment(self, number: int, body: str) -> Comment:
        return self.add_comment(number, self._operator, body)

    def create_issue(self, title: str, body: str, labels: Iterable[str] = (), author: str | None = None) -> Issue:
        with self._locked():
            number = (max(self._numbers()) if self._numbers() else 0) + 1
            now = utc_now_iso()
            data = {"number": number, "title": title, "body": body, "author": author or self._operator,
                    "labels": list(labels), "state": "open", "created_at": now, "updated_at": now, "comments": []}
            self._write(f"{number}.json", data)
        return self._issue(data)

    def set_state(self, number: int, state: str) -> None:
        """Open or close a local issue."""
        self._update(number, lambda d: d.__setitem__("state", state))

    def set_pr(self, branch: str, *, merged: bool, number: int = 1, url: str | None = None,
               state: str | None = None) -> PullRequest:
        """Record the pull request of a branch in `prs.json`."""
        pr = PullRequest(number=number, url=url, state=state or ("closed" if merged else "open"),
                         merged=merged, head=branch)
        with self._locked():
            prs = self._read("prs.json", {})
            prs[branch] = asdict(pr)
            self._write("prs.json", prs)
        return pr

    def find_pr(self, branch: str) -> PullRequest | None:
        data = self._read("prs.json", {}).get(branch)
        return PullRequest(**data) if data else None

    def ensure_labels(self, labels: Iterable[str]) -> None:
        with self._locked():
            known = self._read("labels.json", [])
            for label in labels:
                if label and label not in known:
                    known.append(label)
            self._write("labels.json", known)

    def labels(self) -> list[str]:
        """Labels created with `ensure_labels`."""
        return list(self._read("labels.json", []))

    def set_base_ci(self, branch: str, state: str) -> None:
        """Record the CI state of a branch in `ci.json` (`green`, `red` or `unknown`)."""
        if state not in CI_STATES:
            raise ValueError(f"CI state must be one of {', '.join(CI_STATES)}")
        with self._locked():
            states = self._read("ci.json", {})
            states[branch] = state
            self._write("ci.json", states)

    def base_ci_state(self, branch: str) -> str:
        state = self._read("ci.json", {}).get(branch, "unknown")
        return state if state in CI_STATES else "unknown"


def make_tracker(config: dict[str, Any], project: str) -> Tracker:
    """The project's tracker: GitHub (`repo` via gh) or local (`$FACTORY_HOME/issues/<project>`)."""
    entry = cfg.project_entry(config, project)
    kind = entry.get("tracker", "github")
    if kind == "github":
        if not entry.get("repo"):
            raise cfg.ConfigError(f"project {project!r} has no repo")
        return GitHubTracker(entry["repo"])
    if kind == "local":
        return LocalTracker(cfg.issues_dir(project), operator=str(entry.get("operator", "operator")), name=project)
    raise cfg.ConfigError(f"project {project!r}: unknown tracker {kind!r}")
