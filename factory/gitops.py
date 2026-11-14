"""Thin git wrappers: fetch, worktrees, sync, commit, push, and reading files from origin.

Every call passes an argv list. A repo with no `origin` remote works: fetches
and pushes are skipped and local branches stand in for `origin/<branch>`.
"""
from __future__ import annotations

import logging
import os
import subprocess
import threading
import time
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path

log = logging.getLogger(__name__)

REMOTE = "origin"
GIT_TIMEOUT_S = 300
FETCH_TRIES = 3
# A push that lost to another push of the same branch.
REJECTED_PUSH = ("[rejected]", "non-fast-forward", "fetch first")
REMOTE_RACE = ("reference already exists", "cannot lock ref", "failed to update ref")
# Another git process holds a ref or index lock: worth one more try, not an outage.
LOCK_CONTENTION = ("cannot lock ref", ".lock': File exists", "Unable to create", "unable to lock")


class GitError(RuntimeError):
    """A git command failed."""

    def __init__(self, argv: list[str], returncode: int | None, stderr: str):
        self.argv = argv
        self.returncode = returncode
        self.stderr = stderr.strip()
        super().__init__(f"git {' '.join(argv[3:])} failed ({returncode}): {self.stderr}")


class FetchError(GitError):
    """The remote could not be reached (an environment failure)."""


class DivergedError(GitError):
    """The local branch and `origin/<branch>` have diverged; a fast-forward is impossible."""


@dataclass
class SyncResult:
    """The result of bringing a worktree level with its remote branch."""

    updated: bool
    remote_exists: bool
    ahead: int = 0


@dataclass
class PushResult:
    """The result of a push: `rejected` is a non-fast-forward rejection (someone else pushed first)."""

    ok: bool
    skipped: bool = False
    rejected: bool = False
    message: str = ""


@dataclass
class Change:
    """One changed file against the base: `status` is git's letter (A, M, D, R, C, T)."""

    status: str
    path: str
    old_path: str | None = None


def git(
    repo: str | Path, *args: str, check: bool = True, input: str | None = None, timeout: float = GIT_TIMEOUT_S
) -> subprocess.CompletedProcess[str]:
    """Run `git -C repo args...`; raise GitError on failure when `check`."""
    argv = ["git", "-C", str(repo), *args]
    env = {**os.environ, "GIT_TERMINAL_PROMPT": "0"}
    try:
        if input is None:
            cp = subprocess.run(argv, capture_output=True, text=True, stdin=subprocess.DEVNULL,
                                timeout=timeout, env=env)
        else:
            cp = subprocess.run(argv, capture_output=True, text=True, input=input, timeout=timeout, env=env)
    except FileNotFoundError as exc:
        raise GitError(argv, None, f"git not found: {exc}") from exc
    except subprocess.TimeoutExpired as exc:
        raise GitError(argv, None, f"timed out after {timeout}s") from exc
    if check and cp.returncode != 0:
        raise GitError(argv, cp.returncode, cp.stderr or cp.stdout)
    return cp


def _ok(repo: str | Path, *args: str) -> bool:
    return git(repo, *args, check=False).returncode == 0


# ---------------------------------------------------------------- one lock per repository

_LOCKS: dict[str, threading.RLock] = {}
_COMMON_DIRS: dict[str, str] = {}
_LOCKS_GUARD = threading.Lock()


def common_dir(repo: str | Path) -> str:
    """The repository's common git directory, shared by its main checkout and all its worktrees."""
    key = os.path.abspath(str(repo))
    with _LOCKS_GUARD:
        cached = _COMMON_DIRS.get(key)
    if cached:
        return cached
    cp = git(repo, "rev-parse", "--path-format=absolute", "--git-common-dir", check=False)
    found = os.path.realpath(cp.stdout.strip()) if cp.returncode == 0 and cp.stdout.strip() else os.path.realpath(key)
    with _LOCKS_GUARD:
        _COMMON_DIRS[key] = found
    return found


def repo_lock(repo: str | Path) -> threading.RLock:
    """A process-wide lock for one repository.

    Fetches, pushes and worktree changes take it, so tickets of one project
    that share a main checkout never race on its refs or worktree list.
    """
    key = common_dir(repo)
    with _LOCKS_GUARD:
        lock = _LOCKS.get(key)
        if lock is None:
            lock = _LOCKS[key] = threading.RLock()
        return lock


# ---------------------------------------------------------------- remote and branches


def has_remote(repo: str | Path) -> bool:
    """True when the repo has an `origin` remote."""
    return _ok(repo, "remote", "get-url", REMOTE)


def fetch(repo: str | Path) -> bool:
    """`git fetch --prune origin`; False when there is no remote. Raises FetchError when it fails."""
    if not has_remote(repo):
        return False
    with repo_lock(repo):
        for attempt in range(1, FETCH_TRIES + 1):
            try:
                git(repo, "fetch", "--quiet", "--prune", REMOTE)
                return True
            except GitError as exc:
                if attempt < FETCH_TRIES and any(s in exc.stderr for s in LOCK_CONTENTION):
                    log.info("fetch in %s hit a lock held by another git process; retrying", repo)
                    time.sleep(0.5 * attempt)
                    continue
                raise FetchError(exc.argv, exc.returncode, exc.stderr) from exc
    return True


def local_branch_exists(repo: str | Path, branch: str) -> bool:
    """True when `refs/heads/<branch>` exists."""
    return _ok(repo, "show-ref", "--verify", "--quiet", f"refs/heads/{branch}")


def remote_branch_exists(repo: str | Path, branch: str) -> bool:
    """True when `refs/remotes/origin/<branch>` exists (as of the last fetch)."""
    return _ok(repo, "show-ref", "--verify", "--quiet", f"refs/remotes/{REMOTE}/{branch}")


def branch_ref(repo: str | Path, branch: str) -> str:
    """`origin/<branch>` when the repo has a remote, else the local `<branch>`."""
    return f"{REMOTE}/{branch}" if has_remote(repo) else branch


def base_branch(repo: str | Path) -> str:
    """The base branch: origin's HEAD, else `main` or `master` if present, else the current branch."""
    cp = git(repo, "symbolic-ref", "--quiet", "--short", f"refs/remotes/{REMOTE}/HEAD", check=False)
    if cp.returncode == 0 and cp.stdout.strip():
        return cp.stdout.strip().removeprefix(f"{REMOTE}/")
    for candidate in ("main", "master"):
        if remote_branch_exists(repo, candidate) or local_branch_exists(repo, candidate):
            return candidate
    current = git(repo, "rev-parse", "--abbrev-ref", "HEAD", check=False).stdout.strip()
    return current if current and current != "HEAD" else "main"


def list_ticket_branches(repo: str | Path, artifact_dir: str = "docs/sdlc") -> list[str]:
    """Remote branches `b` that hold `docs/sdlc/<b>/status.json` or `factory.json` (local branches without a remote)."""
    remote = has_remote(repo)
    prefix = f"refs/remotes/{REMOTE}/" if remote else "refs/heads/"
    refs = git(repo, "for-each-ref", "--format=%(refname)", prefix).stdout.split()
    branches = [ref[len(prefix):] for ref in refs if ref[len(prefix):] != "HEAD"]
    if not branches:
        return []
    queries: list[str] = []
    for branch in branches:
        ref = f"{REMOTE}/{branch}" if remote else branch
        queries.append(f"{ref}:{artifact_dir}/{branch}/status.json")
        queries.append(f"{ref}:{artifact_dir}/{branch}/factory.json")
    out = git(repo, "cat-file", "--batch-check", input="\n".join(queries) + "\n").stdout.splitlines()
    found: list[str] = []
    for index, branch in enumerate(branches):
        pair = out[2 * index: 2 * index + 2]
        if any(not line.endswith("missing") and " blob " in line for line in pair) and branch not in found:
            found.append(branch)
    return sorted(found)


def show_file(repo: str | Path, ref: str, path: str) -> str | None:
    """The content of `<ref>:<path>` without a worktree, or None when it does not exist."""
    cp = git(repo, "show", f"{ref}:{path}", check=False)
    return cp.stdout if cp.returncode == 0 else None


def read_branch_file(repo: str | Path, branch: str, path: str) -> str | None:
    """A file from `origin/<branch>` (the local branch when there is no remote), or None."""
    return show_file(repo, branch_ref(repo, branch), path)


# ---------------------------------------------------------------- worktrees


def worktree_path(checkout: str | Path, ticket_id: str) -> Path:
    """`<parent of checkout>/<checkout dir>.<ticket-id>`."""
    checkout = Path(checkout)
    return checkout.parent / f"{checkout.name}.{ticket_id}"


def _is_worktree(path: Path) -> bool:
    return path.is_dir() and _ok(path, "rev-parse", "--is-inside-work-tree")


# Files that agent tooling drops into a working tree (the Serena MCP server writes
# `.serena/`). The phase skills treat untracked files they did not create as someone
# else's work and end blocked, so the factory hides these from git locally.
TOOL_EXCLUDES = (".serena/",)


def ensure_local_excludes(checkout: str | Path, patterns: tuple[str, ...] = TOOL_EXCLUDES) -> None:
    """Add `patterns` to the repository's local `info/exclude` (shared by its worktrees, never committed)."""
    common = Path(git(checkout, "rev-parse", "--path-format=absolute", "--git-common-dir").stdout.strip())
    exclude = common / "info" / "exclude"
    existing = exclude.read_text().splitlines() if exclude.exists() else []
    missing = [p for p in patterns if p not in existing]
    if not missing:
        return
    exclude.parent.mkdir(parents=True, exist_ok=True)
    with exclude.open("a") as f:
        if existing and existing[-1].strip():
            f.write("\n")
        f.write("\n".join(missing) + "\n")


PUSH_GUARD_MARK = "sdlc-push-guard"
PUSH_GUARD_HOMES = (".agents", ".claude", ".codex")


def push_guard_source() -> Path | None:
    """The `pre-push` guard shipped with the sdlc-git skill, or None.

    `FACTORY_PUSH_GUARD` names another file, or `off` to install nothing.
    """
    override = os.environ.get("FACTORY_PUSH_GUARD")
    if override == "off":
        return None
    candidates = [Path(override).expanduser()] if override else [
        Path.home() / home / "skills" / "sdlc-git" / "hooks" / "pre-push" for home in PUSH_GUARD_HOMES]
    return next((path for path in candidates if path.is_file()), None)


def install_push_guard(checkout: str | Path) -> str:
    """Put the push guard in the repository's own hooks folder (shared by its worktrees).

    The guard refuses a push to the base branch, deleting a remote branch, and a
    forced update of a branch that is not checked out. An agent told not to do
    those can ignore the instruction; it cannot ignore the hook. Returns
    `installed`, `current`, `foreign` (the repo has its own pre-push hook, left
    alone), `inactive` (installed, but `core.hooksPath` routes hooks elsewhere)
    or `absent` (no guard to install).
    """
    source = push_guard_source()
    if source is None:
        return "absent"
    common = Path(git(checkout, "rev-parse", "--path-format=absolute", "--git-common-dir").stdout.strip())
    target = common / "hooks" / "pre-push"
    wanted = source.read_bytes()
    state = "current"
    if target.exists():
        have = target.read_bytes()
        if PUSH_GUARD_MARK.encode() not in have:
            return "foreign"
        if have != wanted:
            state = "installed"
    else:
        state = "installed"
    if state == "installed":
        target.parent.mkdir(parents=True, exist_ok=True)
        tmp = target.with_name(".pre-push.tmp")
        tmp.write_bytes(wanted)
        tmp.chmod(0o755)
        os.replace(tmp, target)
    if git(checkout, "config", "--get", "core.hooksPath", check=False).stdout.strip():
        return "inactive"
    return state


def ensure_worktree(checkout: str | Path, ticket_id: str, base: str) -> Path:
    """Create (or reuse) the ticket's worktree on branch `<ticket-id>`.

    An existing local or remote branch is checked out; a fresh ticket branches
    from `origin/<base>` (or local `<base>` without a remote).
    """
    path = worktree_path(checkout, ticket_id)
    ensure_local_excludes(checkout)
    try:
        install_push_guard(checkout)
    except (OSError, GitError) as exc:
        log.warning("push guard not installed in %s: %s", checkout, exc)
    if _is_worktree(path):
        return path
    with repo_lock(checkout):
        if _is_worktree(path):
            return path
        if path.exists():
            raise GitError(["git", "-C", str(checkout), "worktree", "add"], None,
                           f"{path} exists and is not a git worktree")
        git(checkout, "worktree", "prune")
        if has_remote(checkout):
            fetch(checkout)
        if local_branch_exists(checkout, ticket_id):
            git(checkout, "worktree", "add", "--quiet", str(path), ticket_id)
        elif remote_branch_exists(checkout, ticket_id):
            git(checkout, "worktree", "add", "--quiet", "--track", "-b", ticket_id, str(path),
                f"{REMOTE}/{ticket_id}")
        else:
            start = f"{REMOTE}/{base}" if remote_branch_exists(checkout, base) else base
            git(checkout, "worktree", "add", "--quiet", "--no-track", "-b", ticket_id, str(path), start)
    return path


def sync(worktree: str | Path, branch: str) -> SyncResult:
    """Fetch and fast-forward the worktree to `origin/<branch>`. Raises DivergedError when that is impossible."""
    if not has_remote(worktree):
        return SyncResult(updated=False, remote_exists=False)
    fetch(worktree)
    remote_ref = f"{REMOTE}/{branch}"
    if not remote_branch_exists(worktree, branch):
        return SyncResult(updated=False, remote_exists=False)
    before = head(worktree)
    cp = git(worktree, "merge", "--ff-only", "--quiet", remote_ref, check=False)
    if cp.returncode != 0:
        if not is_ancestor(worktree, "HEAD", remote_ref) and not is_ancestor(worktree, remote_ref, "HEAD"):
            raise DivergedError(cp.args, cp.returncode, f"local {branch} has diverged from {remote_ref}")
        raise GitError(cp.args, cp.returncode, cp.stderr or cp.stdout)
    ahead = int(git(worktree, "rev-list", "--count", f"{remote_ref}..HEAD").stdout.strip() or 0)
    if ahead:
        log.warning("%s is %d commit(s) ahead of %s (unpushed)", branch, ahead, remote_ref)
    return SyncResult(updated=head(worktree) != before, remote_exists=True, ahead=ahead)


def remove_worktree(checkout: str | Path, ticket_id: str, delete_branch: bool = True) -> bool:
    """Remove the ticket's worktree (never forced) and delete its merged local branch (`-d`).

    Returns False, leaving everything in place, when the worktree is dirty.
    """
    path = worktree_path(checkout, ticket_id)
    with repo_lock(checkout):
        if path.exists():
            cp = git(checkout, "worktree", "remove", str(path), check=False)
            if cp.returncode != 0:
                log.warning("worktree %s not removed: %s", path, cp.stderr.strip())
                return False
        git(checkout, "worktree", "prune")
        if delete_branch and local_branch_exists(checkout, ticket_id):
            cp = git(checkout, "branch", "-d", ticket_id, check=False)
            if cp.returncode != 0:
                log.warning("branch %s not deleted: %s", ticket_id, cp.stderr.strip())
    return True


def discard_worktree(checkout: str | Path, ticket_id: str) -> None:
    """Throw away a worktree and local branch this machine made but never pushed (a lost triage race).

    Unlike `remove_worktree` this forces both: the work is the factory's own
    scratch, and the remote branch, if any, is someone else's and untouched.
    """
    path = worktree_path(checkout, ticket_id)
    with repo_lock(checkout):
        if path.exists():
            git(checkout, "worktree", "remove", "--force", str(path), check=False)
        git(checkout, "worktree", "prune")
        if local_branch_exists(checkout, ticket_id):
            git(checkout, "branch", "-D", ticket_id, check=False)


# ---------------------------------------------------------------- commits


def head(repo: str | Path, ref: str = "HEAD") -> str:
    """The commit sha `ref` points at."""
    return git(repo, "rev-parse", "--verify", ref).stdout.strip()


def last_commit(repo: str | Path, path: str, ref: str = "HEAD") -> str | None:
    """The last commit on `ref` that touched `path`, or None."""
    cp = git(repo, "log", "-1", "--format=%H", ref, "--", path, check=False)
    sha = cp.stdout.strip()
    return sha or None


def commit_time(repo: str | Path, sha: str) -> datetime:
    """The committer time of a commit, in UTC."""
    stamp = git(repo, "show", "-s", "--format=%ct", sha).stdout.strip()
    return datetime.fromtimestamp(int(stamp), tz=timezone.utc)


def is_ancestor(repo: str | Path, ancestor: str, descendant: str) -> bool:
    """True when `ancestor` is an ancestor of (or equal to) `descendant`."""
    return _ok(repo, "merge-base", "--is-ancestor", ancestor, descendant)


def rev_count(repo: str | Path, ref: str = "HEAD") -> int:
    """The number of commits reachable from `ref`."""
    return int(git(repo, "rev-list", "--count", ref).stdout.strip() or 0)


def commit_files(worktree: str | Path, paths: list[str], message: str) -> bool:
    """Stage and commit exactly `paths` (relative to the worktree). False when nothing changed."""
    if not paths:
        return False
    git(worktree, "add", "-A", "--", *paths)
    if _ok(worktree, "diff", "--cached", "--quiet", "--", *paths):
        return False
    git(worktree, "commit", "--quiet", "-m", message, "--", *paths)
    return True


def reset_keep(worktree: str | Path, sha: str) -> None:
    """Drop local commits after `sha` (`git reset --keep`), keeping uncommitted changes. Used after a rejected push."""
    git(worktree, "reset", "--quiet", "--keep", sha)


def push(worktree: str | Path, branch: str) -> PushResult:
    """Push `branch` to origin (never forced). Skipped without a remote; `rejected` when not a fast-forward."""
    if not has_remote(worktree):
        return PushResult(ok=True, skipped=True)
    with repo_lock(worktree):
        cp = git(worktree, "push", "--quiet", "-u", REMOTE, f"{branch}:{branch}", check=False)
    if cp.returncode == 0:
        return PushResult(ok=True)
    text = (cp.stderr or cp.stdout).strip()
    rejected = any(s in text for s in REJECTED_PUSH)
    if "[remote rejected]" in text and any(s in text for s in REMOTE_RACE):
        rejected = True  # two pushes of the same ref met at the remote; the other one won
    return PushResult(ok=False, rejected=rejected, message=text)


def changed_files(worktree: str | Path, base: str) -> list[Change]:
    """Files the branch changed since it left the base (`<base>...HEAD`), with status letters."""
    ref = f"{REMOTE}/{base}" if remote_branch_exists(worktree, base) else base
    out = git(worktree, "diff", "--name-status", "-z", "-M", f"{ref}...HEAD").stdout
    parts = out.split("\0")
    changes: list[Change] = []
    i = 0
    while i < len(parts) and parts[i]:
        letter = parts[i][0]
        if letter in ("R", "C"):
            changes.append(Change(letter, parts[i + 2], parts[i + 1]))
            i += 3
        else:
            changes.append(Change(letter, parts[i + 1]))
            i += 2
    return changes


# ---------------------------------------------------------------- batch reads (for the board)


@dataclass
class BranchHead:
    """A branch tip: its commit and committer time."""

    sha: str
    committed_at: datetime


def branch_heads(repo: str | Path) -> dict[str, BranchHead]:
    """Every `origin/*` branch (local branches when there is no remote) with its tip, from one `for-each-ref`."""
    prefix = f"refs/remotes/{REMOTE}/" if has_remote(repo) else "refs/heads/"
    out = git(repo, "for-each-ref", "--format=%(refname)%00%(objectname)%00%(committerdate:unix)", prefix).stdout
    heads: dict[str, BranchHead] = {}
    for line in out.splitlines():
        parts = line.split("\0")
        if len(parts) != 3:
            continue
        name = parts[0][len(prefix):]
        if name == "HEAD" or not parts[2].strip().isdigit():
            continue
        heads[name] = BranchHead(parts[1], datetime.fromtimestamp(int(parts[2]), tz=timezone.utc))
    return heads


def read_blobs(repo: str | Path, specs: list[str]) -> dict[str, str | None]:
    """The contents of several `<ref>:<path>` blobs from one `git cat-file --batch`; None for each missing one."""
    if not specs:
        return {}
    argv = ["git", "-C", str(repo), "cat-file", "--batch"]
    data = ("\n".join(specs) + "\n").encode()
    try:
        cp = subprocess.run(argv, input=data, capture_output=True, timeout=GIT_TIMEOUT_S,
                            env={**os.environ, "GIT_TERMINAL_PROMPT": "0"})
    except (FileNotFoundError, subprocess.TimeoutExpired) as exc:
        raise GitError(argv, None, str(exc)) from exc
    if cp.returncode != 0:
        raise GitError(argv, cp.returncode, cp.stderr.decode(errors="replace"))
    out, pos = cp.stdout, 0
    found: dict[str, str | None] = {}
    for spec in specs:
        newline = out.find(b"\n", pos)
        if newline < 0:
            found[spec] = None
            continue
        header = out[pos:newline].decode(errors="replace").split()
        pos = newline + 1
        if len(header) != 3 or not header[2].isdigit():  # "<spec> missing" or "ambiguous"
            found[spec] = None
            continue
        size = int(header[2])
        body = out[pos:pos + size]
        pos += size + 1
        found[spec] = body.decode("utf-8", errors="replace") if header[1] == "blob" else None
    return found


def list_files(repo: str | Path, ref: str, directory: str) -> list[str]:
    """Paths under `directory` at `ref`, relative to it (empty when the ref or directory does not exist)."""
    prefix = directory.rstrip("/") + "/"
    cp = git(repo, "ls-tree", "-r", "--name-only", ref, "--", prefix, check=False)
    if cp.returncode != 0:
        return []
    return [line[len(prefix):] for line in cp.stdout.splitlines() if line.startswith(prefix)]
