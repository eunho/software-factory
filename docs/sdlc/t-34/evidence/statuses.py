"""Real status files, as agents wrote them, read by the factory before T-34 and by this one.

Usage, from the repository root:
  python3 docs/sdlc/t-34/evidence/statuses.py <factory built from the base> <factory built from this branch>

It takes every different `status.json` in the history that this repository has, and
runs `factory route` with both builds: with the ticket's branch of a throwaway
repository at the file's commit, and from a plain folder with the file as it is and
with `outside` and `proofs` added in a good and in a wrong form. Route and status as
read must be the same each time, but for those two fields: this build leaves them out of
the route, and its ticket API must have them unchanged. Then it lets this build take in this ticket's own
define pass and reads the list back. Homes and repositories are temporary; this repository is only read.
It prints counts, never the text of a file. Exit code 1 when something differs.
"""
import concurrent.futures, json, os, pathlib, queue, re, subprocess, sys, tempfile

OLD, NEW = (os.path.abspath(path) for path in sys.argv[1:3])
SOURCE = os.getcwd()
WORKERS = os.cpu_count() or 4
NOW = "2026-01-01T00:00:00Z"
FORMS = {
    "as it is": {},
    "good form": {"outside": {"AC1": ["a service"], "AC2": []},
                  "proofs": {"AC1": {"how": "stand-in", "why": "replaced"}, "AC2": {"how": "real"}}},
    "wrong form": {"outside": ["a service", 3], "proofs": {"AC1": "real", "AC2": [None]}},
}


def git(repo, *args, text=None, **env):
    done = subprocess.run(["git", "-C", str(repo), "-c", "user.name=x", "-c", "user.email=x@example.invalid", *args],
                          input=text, capture_output=True, text=True, env={**os.environ, **env})
    if done.returncode:
        raise RuntimeError(f"git {args[0]}: {done.stderr.strip()}")
    return done.stdout.strip()


class Place:
    """A repository that borrows this one's objects, and a home for each build: one
    that shares a home with another installs its skills again at every start."""

    def __init__(self, root, main):
        self.root, self.repo = root, root / "repo"
        self.repo.mkdir(parents=True)
        git(self.repo, "init", "-q", "-b", "main")
        objects = git(SOURCE, "rev-parse", "--path-format=absolute", "--git-path", "objects")
        (self.repo / ".git/objects/info/alternates").write_text(objects + "\n")
        git(self.repo, "update-ref", "refs/heads/main", main)
        for build in (OLD, NEW):
            (self.home(build) / "user").mkdir(parents=True)
        self.put("instance.json", {"name": "demo", "spec_name": "sdlc-factory", "spec_ref": "builtin:sdlc-factory",
                                   "cwd": str(self.repo), "host": "x", "created_at": NOW, "updated_at": NOW,
                                   "status": "running", "seats": [
                                       {"address": f"delivery-{role}@demo", "pod": "delivery", "member": role,
                                        "role": role, "runtime": "claude-code", "cwd": ".", "session": f"x-{role}",
                                        "startup_path": "startup.md", "status": "running"}
                                       for role in ("define", "plan", "build")]})
        for build in (OLD, NEW):
            self.run(build, "skills", "install")

    def home(self, build):
        return self.root / ("old" if build == OLD else "new")

    def put(self, name, value):
        for build in (OLD, NEW):
            path = self.home(build) / "instances/demo" / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(json.dumps(value))

    def run(self, build, *args):
        home = self.home(build)
        env = {"PATH": os.environ["PATH"], "HOME": str(home / "user"), "FACTORY_HOME": str(home),
               "FACTORY_TMUX": "0", "FACTORY_GH_BIN": "/nonexistent",
               "FACTORY_CLAUDE_SKILLS_DIR": str(home / "s1"), "FACTORY_AGENTS_SKILLS_DIR": str(home / "s2")}
        done = subprocess.run([build, "--instance", "demo", "--json", *args], capture_output=True, text=True,
                              env=env, cwd=self.root)
        return done.returncode, done.stdout, done.stderr

    def ticket(self, ticket, repo):
        self.put(f"tickets/{ticket}.json", {"id": ticket, "title": "x", "body": "", "repo": str(repo),
                                            "state": "in-progress", "created_at": NOW, "updated_at": NOW})

    def at_commit(self, ticket, commit):
        git(self.repo, "update-ref", f"refs/heads/{ticket}", commit)
        self.ticket(ticket, self.repo)

    def as_file(self, ticket, path, text):
        file = self.root / "plain" / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text)
        self.ticket(ticket, self.root / "plain")


def route(place, binary, ticket):
    code, out, err = place.run(binary, "route", ticket.upper())
    if code:
        return ("error", re.sub(r"[0-9a-f]{7,40}", "#", err))
    got = json.loads(out)
    status = got.get("status")
    added = {name: status.pop(name, None) for name in ("outside", "proofs")} if status else {}
    return (re.sub(r"[0-9a-f]{7,40}", "#", json.dumps(got, sort_keys=True)), added)


NONE = {"outside": None, "proofs": None}


def same(place, ticket):
    """Route and status are the same from both builds. This one leaves the two fields out
    of its route, and its ticket API has them as the base build read them."""
    old, new = route(place, OLD, ticket), route(place, NEW, ticket)
    if old[0] == "error" or new[0] == "error":
        return old, False
    code, out, _ = place.run(NEW, "api", f"/api/ticket?instance=demo&ticket={ticket.upper()}")
    status = (json.loads(out).get("status") or {}) if code == 0 else {}
    kept = {name: status.get(name) for name in NONE}
    return old, old[0] == new[0] and new[1] in ({}, NONE) and kept == {**NONE, **old[1]}


def compare(free, item):
    ticket, path, commit, text = item
    try:
        readable = isinstance(json.loads(text), dict)
    except ValueError:
        readable = False
    place, said, plain = free.get(), {}, None
    try:
        place.at_commit(ticket, commit)
        said["on its branch"] = same(place, ticket)[1]
        for form, fields in FORMS.items():
            if fields and not readable:
                continue
            place.as_file(ticket, path, json.dumps({**json.loads(text), **fields}) if fields else text)
            old, alike = same(place, ticket)
            plain = plain or old
            # With the fields, all but the fields is as without them.
            said[form] = alike and old[0] == plain[0]
    finally:
        free.put(place)
    has = [name for name in ("outside", "proofs") if readable and name in json.loads(text)]
    return ticket, said, has


def main():
    commits = git(SOURCE, "log", "--all", "--format=%H", "--", "docs/sdlc/*/status.json").split()
    listed = git(SOURCE, "log", "--all", "-m", "--format=commit %H", "--name-only", "--diff-filter=d", "--",
                 "docs/sdlc/*/status.json")
    seen, items, commit = set(), [], None
    wanted = []
    for line in listed.splitlines():
        if line.startswith("commit "):
            commit = line.split()[1]
        elif line:
            wanted.append((commit, line))
    blobs = git(SOURCE, "cat-file", "--batch-check=%(objectname)",
                text="".join(f"{commit}:{path}\n" for commit, path in wanted)).splitlines()
    for (commit, path), blob in zip(wanted, blobs):
        if (path, blob) not in seen:
            seen.add((path, blob))
            items.append((path.split("/")[2], path, commit, git(SOURCE, "cat-file", "blob", blob)))
    print(f"{len(commits)} commits, {len(items)} different status files of {len({item[0] for item in items})} tickets")

    failed = 0
    with tempfile.TemporaryDirectory(prefix="statuses-") as temp:
        main_head = git(SOURCE, "rev-parse", "origin/main")
        free = queue.Queue()
        for number in range(WORKERS):
            free.put(Place(pathlib.Path(temp) / str(number), main_head))
        with concurrent.futures.ThreadPoolExecutor(WORKERS) as pool:
            results = list(pool.map(lambda item: compare(free, item), items))
        for form in ["on its branch", *FORMS]:
            told = [said[form] for _, said, _ in results if form in said]
            failed += told.count(False)
            print(f"{form}: {told.count(True)} of {len(told)} the same from both builds")
        for name in ("outside", "proofs"):
            print(f"{name}: in {sum(name in has for _, _, has in results)} files already")

        own = [item for item in items if item[0] == "t-34"]
        lists = [item for item in own if (lambda s: (s["phase"], s["status"]) == ("define", "pass"))(json.loads(item[3]))]
        place, kept = free.get(), None
        place.at_commit("t-34", lists[0][2])
        place.put("runs/q-0001-r1.json", {"id": "q-0001-r1", "item": "q-0001", "seat": "delivery-define@demo",
                                          "ticket": "t-34", "phase": "define", "started_at": NOW,
                                          "heartbeat_at": NOW, "ended_at": NOW, "outcome": "completed"})
        place.run(NEW, "advance", "T-34")
        try:
            kept = json.loads((place.home(NEW) / "instances/demo/merges/t-34/outside.json").read_text())["list"]
        except OSError:
            pass
        wrote = json.loads(lists[0][3])["outside"]
        good = kept == wrote
        # A verify pass that says nothing: the factory then names every criterion of a
        # list it can read, and says so of one it cannot.
        place.put("verdicts/t-34/verify.json", {"ticket": "t-34", "phase": "verify", "oid": lists[0][2], "at": NOW})
        shown = json.loads(place.run(NEW, "api", "/api/ticket?instance=demo&ticket=T-34")[1])["stand_ins"]
        good = good and len(shown) == 1 and all(name in re.split(r"[ ,:]+", shown[0]) for name in wrote)
        failed += not good
        print(f"this ticket's own list: {len(wrote)} criteria, kept and read: {'yes' if good else 'NO'}")
        records = [json.loads(item[3])["proofs"] for item in own if "proofs" in json.loads(item[3])]
        words = sorted({str(entry.get("how")) if isinstance(entry, dict) else "?" for record in records
                        for entry in (record.values() if isinstance(record, dict) else [None])})
        print(f"this ticket's own records: {len(records)}, with the words {words}")
    print(f"{failed} failed" if failed else "all passed")
    return bool(failed)


sys.exit(main())
