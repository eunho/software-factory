import json
import os
from datetime import timedelta

from helpers import ROOT, FactoryTestCase, make_repo, stub_agents

from factory import board as board_mod
from factory import config as cfg
from factory import daemon as daemon_mod
from factory import ledger
from factory.board import Board, LedgerView, branch_ticket, queue_ticket
from factory.daemon import Daemon
from factory.timeutil import iso, utc_now
from factory.tracker import Issue, PullRequest, make_tracker

FIXTURE = json.loads((ROOT / "factory" / "web" / "fixture.json").read_text())
LABELS = cfg.load_defaults()["labels"]
NOW = utc_now()


def status(phase, state, nxt, **kw):
    beat = iso(NOW - timedelta(minutes=kw.pop("minutes_ago", 1)))
    return {"ticket": "gh-1", "phase": phase, "status": state, "next": nxt, "summary": f"{phase} {state}",
            "attempts": kw.pop("attempts", {phase: 1}), "findings": kw.pop("findings", []),
            "questions": kw.pop("questions", []),
            "run": {"id": "r", "agent": "claude", "model": "m", "host": "mbp", "started_at": beat,
                    "heartbeat_at": beat}, **kw}


def entry(st=None, *, running=None, parked=None, pr=None, labels=None, cost=0.0):
    return branch_ticket(project="app", ticket_id="gh-1", issue=1, issue_url="u", title="T", status=st,
                         meta={"owner_host": "mbp", "risk": "low", "surfaces": ["ui"], "sensitive": []},
                         artifacts=["ticket.md"], updated_at=iso(NOW), view=LedgerView(cost_usd=cost, steps=[]),
                         running=running, parked_reason=parked, pr=pr, issue_labels=labels, labels=LABELS,
                         max_attempts=3, stale_minutes=30, ticket_budget=25, now=NOW)


def cell(e):
    return (e["column"], e["status"], e["live"], e["parked_reason"])


class ColumnRulesTest(FactoryTestCase):
    def test_every_state(self):
        merged = PullRequest(7, "https://pr/7", "closed", True, "gh-1")
        unmerged = PullRequest(7, "https://pr/7", "open", False, "gh-1")
        question = [{"id": "q1", "question": "CSV?", "recommendation": "yes", "why_human": "product"}]
        cases = [
            ("branch, no status yet", entry(None), ("define", "queued", False, None)),
            ("running, fresh heartbeat", entry(status("build", "running", None)), ("build", "running", True, None)),
            ("running, stale heartbeat", entry(status("build", "running", None, minutes_ago=90)),
             ("build", "running", False, None)),
            ("passed, next due", entry(status("define", "pass", "plan")), ("plan", "pass", False, None)),
            ("failed, back to build", entry(status("verify", "fail", "build")), ("build", "fail", False, None)),
            ("spec approval", entry(status("define", "blocked", "human", questions=question)),
             ("needs_you", "blocked", False, "spec-approval")),
            ("a question", entry(status("plan", "blocked", "human", questions=question)),
             ("needs_you", "blocked", False, "question")),
            ("blocked at the cap", entry(status("verify", "blocked", "human", attempts={"verify": 3})),
             ("needs_you", "blocked", False, "attempt-cap")),
            ("parked by the daemon", entry(status("verify", "fail", "build"), parked="attempt-cap"),
             ("needs_you", "fail", False, "attempt-cap")),
            ("parked: budget, from the label", entry(status("review", "fail", "build"), cost=30,
                                                     labels=["factory", "ready-for-human"]),
             ("needs_you", "fail", False, "budget")),
            ("waiting for the merge", entry(status("ship", "pass", "done"), pr=unmerged),
             ("needs_you", "pass", False, "merge")),
            ("merged", entry(status("ship", "pass", "done"), pr=merged), ("done", "merged", False, None)),
            ("merged, per the done label", entry(status("ship", "pass", "done"), labels=["factory:done"]),
             ("done", "merged", False, None)),
            ("split at define", entry(status("define", "pass", "done")), ("done", "pass", False, None)),
            ("our run: the gate", entry(status("build", "pass", "verify"),
                                        running={"step": "gate", "agent": None, "model": None}),
             ("build", "pass", True, None)),
            ("our run after an answer", entry(status("define", "blocked", "human", questions=question),
                                              running={"step": "define", "agent": "a", "model": "m"},
                                              parked="spec-approval"),
             ("define", "blocked", True, None)),
            ("our retro beside a parked ticket", entry(status("verify", "fail", "build"), parked="attempt-cap",
                                                       running={"step": "retro", "agent": "a", "model": "m"}),
             ("needs_you", "fail", False, "attempt-cap")),
        ]
        for name, got, want in cases:
            with self.subTest(name):
                self.assertEqual(cell(got), want)
                self.assertIn(got["column"], board_mod.COLUMNS)
                self.assertIn(got["status"], board_mod.STATUSES)

    def test_fields(self):
        findings = [{"id": "v1", "severity": "blocker", "title": "drops rows", "evidence": "e", "open": True},
                    {"id": "r1", "severity": "minor", "title": "naming", "open": False}]
        question = [{"id": "q1", "question": "CSV?", "recommendation": "yes", "why_human": "product"}]
        e = entry(status("define", "blocked", "human", findings=findings, questions=question))
        self.assertEqual(e["findings_open"], 1)
        self.assertEqual(e["findings"], [{"id": "v1", "severity": "blocker", "title": "drops rows", "open": True},
                                         {"id": "r1", "severity": "minor", "title": "naming", "open": False}])
        self.assertEqual(e["questions"], question)
        self.assertEqual(e["max_attempts"], 3)
        self.assertEqual(set(e["run"]), {"agent", "model", "host", "started_at", "heartbeat_at"})

    def test_queue_entries(self):
        issue = Issue(4, "Slow page", "b", "alice", ["factory"], "open", None, "t", "2026-11-12T09:00:00Z")
        view = LedgerView(steps=[])
        e = queue_ticket(project="app", ticket_id="gh-4", issue=issue, issue_url="u", view=view, running=None,
                         host="mbp", labels=LABELS, max_attempts=3, now=NOW)
        self.assertEqual(cell(e), ("queue", "queued", False, None))
        e = queue_ticket(project="app", ticket_id="gh-4", issue=issue, issue_url="u", view=view,
                         running={"step": "triage", "agent": "claude", "model": "m", "started_at": "s"},
                         host="mbp", labels=LABELS, max_attempts=3, now=NOW)
        self.assertEqual(cell(e), ("queue", "triage", True, None))
        self.assertEqual(e["run"]["host"], "mbp")
        waiting = Issue(4, "Slow page", "b", "alice", ["factory", "ready-for-human"], "open", None, "t", "u")
        view = LedgerView(steps=[], last_triage={"result": "needs-info", "note": "Which page?",
                                                 "questions": ["Which page?", "How slow?"]})
        e = queue_ticket(project="app", ticket_id="gh-4", issue=waiting, issue_url="u", view=view, running=None,
                         host="mbp", labels=LABELS, max_attempts=3, now=NOW)
        self.assertEqual(cell(e), ("queue", "needs-info", False, None))
        self.assertEqual(e["questions"], [
            {"id": "t1", "question": "Which page?", "recommendation": None, "why_human": None},
            {"id": "t2", "question": "How slow?", "recommendation": None, "why_human": None}])

    def test_artifact_names(self):
        good = ["spec.md", "decisions.tsv", "evidence/ac1-export.txt", "evidence/a.b_c-1.log"]
        bad = ["", "../status.json", "evidence/../x", "/etc/passwd", "a/b.md", ".hidden", "evidence/", "evidence/.x",
               "evidence/a/b", "spec.md\n", "spec md", "..", None, 3, "x" * 200]
        self.assertTrue(all(board_mod.valid_artifact_name(n) for n in good))
        self.assertFalse(any(board_mod.valid_artifact_name(n) for n in bad))
        self.assertEqual(board_mod.order_artifacts(["status.json", "evidence/z.txt", "build.md", "factory.json",
                                                    "notes.md", "ticket.md", "spec.md"]),
                         ["ticket.md", "spec.md", "build.md", "notes.md", "evidence/z.txt"])


class BoardBuildTest(FactoryTestCase):
    """The board over a real repo and local tracker, after the daemon has moved a few issues."""

    def setUp(self):
        super().setUp()
        self.checkout, _ = make_repo(self.tmp)
        steps = {step: {"agent": "stub-a", "model": "m-1", "effort": "medium"} for step in cfg.STEPS}
        steps["verify"] = steps["review"] = {"agent": "stub-b", "model": "m-2", "effort": "medium"}
        cfg.save_user_config({"agents": stub_agents(), "steps": steps, "autonomy": {"answers": "human"},
            "followups": "propose", "projects": {
            "app": {"repo": "owner/app", "path": str(self.checkout), "tracker": "local", "operator": "eunho"}}})
        self.config = cfg.load_config()
        self.tracker = make_tracker(self.config, "app")
        scenario = self.tmp / "scenario.json"
        scenario.write_text(json.dumps({"triage": [
            {"decision": {"decision": "accept", "risk": "low", "surfaces": ["ui"], "sensitive": [], "scope": "s",
                          "why": "w"}},
            {"decision": {"decision": "needs-info", "why": "Which page?", "questions": ["Which page?"]}},
            {"decision": {"decision": "reject", "why": "Too broad."}},
        ]}))
        os.environ["STUB_SCENARIO"] = str(scenario)
        for title in ("Export orders as CSV", "Make it fast", "Rewrite everything"):
            self.tracker.create_issue(title, "body", ["factory"], author="alice")
        self.daemon = Daemon(self.config, run_timeout_s=60)
        self.addCleanup(self.daemon.close)
        # The three triages run one at a time (max_tickets_per_project 2 would allow two).
        self.config["limits"]["max_tickets_total"] = 1
        for _ in range(3):
            self.daemon.tick(wait=True)
        self.daemon.tick(wait=True)  # define of #1 blocks for the spec approval
        self.tracker.create_issue("Dark mode", "body", ["factory"], author="alice")  # stays queued
        self.daemon.poll()  # the board reuses the daemon's last listing

    def by_id(self, board):
        return {t["id"]: t for t in board["tickets"]}

    def test_board_with_the_daemon(self):
        b = Board(daemon=self.daemon).build()
        tickets = self.by_id(b)
        self.assertEqual({k: cell(t) for k, t in tickets.items()}, {
            "local-1": ("needs_you", "blocked", False, "spec-approval"),
            "local-2": ("queue", "needs-info", False, None),
            "local-3": ("done", "rejected", False, None),
            "local-4": ("queue", "queued", False, None),
        })
        one = tickets["local-1"]
        self.assertEqual(one["title"], "Export orders as CSV")
        self.assertEqual(one["owner_host"], "testhost")
        self.assertEqual(one["artifacts"], ["ticket.md", "define.md", "live.log"])
        self.assertEqual([(s["step"], s["result"]) for s in one["steps"]], [("triage", "accept"),
                                                                            ("define", "blocked")])
        self.assertEqual(one["questions"][0]["id"], "q1")
        self.assertEqual(set(one["questions"][0]), {"id", "question", "recommendation", "why_human"})
        self.assertEqual(one["max_attempts"], 3)
        durations = [r["duration_s"] for r in ledger.read_records("app")
                     if r.get("ticket") == "local-1" and r["kind"] in ("run", "triage")]
        self.assertEqual(len(durations), 2)
        self.assertEqual(one["elapsed_s"], round(sum(durations)))
        self.assertEqual(tickets["local-2"]["questions"][0]["id"], "t1")
        self.assertEqual(tickets["local-2"]["summary"], "Which page?")
        self.assertEqual(tickets["local-3"]["title"], "Rewrite everything")
        self.assertEqual(tickets["local-3"]["summary"], "Too broad.")
        self.assertEqual(b["factory"], {"paused": False, "breaker": None, "day_cost_usd": 0.0,
                                        "day_budget_usd": 100, "queue_label": "factory"})
        self.assertEqual(b["projects"], [{"name": "app", "repo": "owner/app", "running": 0, "max_tickets": 2,
                                          "day_cost_usd": 0.0, "day_budget_usd": 100}])
        me = b["machines"][0]
        self.assertEqual((me["name"], me["self"], me["state"], me["slots"]), ("testhost", True, "online",
                                                                              {"used": 0, "max": 1}))
        self.assertEqual(b["columns"], board_mod.COLUMNS)

    def test_keys_are_a_superset_of_the_fixture(self):
        daemon_mod.pause()
        b = Board(daemon=self.daemon).build()
        self.assertLessEqual(set(FIXTURE), set(b))
        self.assertLessEqual(set(FIXTURE["factory"]), set(b["factory"]))
        for name, have, want in (("projects", b["projects"], FIXTURE["projects"]),
                                 ("machines", b["machines"], FIXTURE["machines"]),
                                 ("tickets", b["tickets"], FIXTURE["tickets"])):
            wanted = set().union(*(set(x) for x in want))
            for item in have:
                with self.subTest(name, item=item.get("id") or item.get("name")):
                    self.assertLessEqual(wanted, set(item))
        running_keys = set().union(*(set(r) for m in FIXTURE["machines"] for r in m["running"]))
        self.daemon.running[("app", "local-4")] = daemon_mod.RunningEntry("app", "local-4", 4, "triage", "triage",
                                                                         "stub-a", "m-1", "2026-11-12T10:00:00Z")
        board = Board(daemon=self.daemon).build()
        self.assertEqual(set(board["machines"][0]["running"][0]), running_keys)
        self.assertEqual(cell(self.by_id(board)["local-4"]), ("queue", "triage", True, None))
        self.assertTrue(board["factory"]["paused"])
        step_keys = set().union(*(set(s) for t in FIXTURE["tickets"] for s in t["steps"]))
        for ticket in board["tickets"]:
            for step in ticket["steps"]:
                self.assertEqual(set(step), step_keys)
        self.daemon.running.clear()

    def test_without_a_daemon(self):
        self.daemon.close()
        daemon_mod.state_path().unlink()
        daemon_mod.trip_breaker("2 environment failures in a row", 2, "testhost")
        b = Board(cfg.load_config(), fetch=True).build()
        tickets = self.by_id(b)
        # No daemon memory: the park reason comes from status.json.
        self.assertEqual(cell(tickets["local-1"]), ("needs_you", "blocked", False, "spec-approval"))
        self.assertEqual(b["machines"][0]["state"], "offline")
        self.assertEqual(b["factory"]["breaker"]["reason"], "2 environment failures in a row")
        self.assertTrue(b["factory"]["breaker"]["since"].endswith("Z"))

    def test_cached_reads(self):
        board = Board(daemon=self.daemon)
        first = board.project_git("app")
        self.assertIs(board.project_git("app"), first)  # within the TTL
        board.clock = lambda: 1e12
        again = board.project_git("app")
        self.assertIsNot(again, first)
        self.assertEqual(set(again.branches), set(first.branches))

    def test_old_done_tickets_leave_the_board(self):
        records = ledger.read_records("app")
        path = self.home / "ledger" / "app.jsonl"
        path.write_text("".join(json.dumps(dict(r, at="2020-01-01T00:00:00Z") if r.get("result") == "reject"
                                           else r) + "\n" for r in records))
        ids = {t["id"] for t in Board(daemon=self.daemon).build()["tickets"]}
        self.assertNotIn("local-3", ids)
