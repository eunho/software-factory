import io
import json
import os
import threading
import time
from contextlib import redirect_stderr, redirect_stdout

from helpers import FactoryTestCase, make_repo, run_git, stub_agents, write

from factory import cli, gitops, ledger, proc, runner
from factory import config as cfg
from factory import daemon as daemon_mod
from factory.daemon import Daemon, Job
from factory.timeutil import utc_now_iso
from factory.tracker import TrackerError, make_tracker


def run_cli(*argv):
    out, err = io.StringIO(), io.StringIO()
    with redirect_stdout(out), redirect_stderr(err):
        code = cli.main(list(argv))
    return code, out.getvalue(), err.getvalue()


def save_config(checkout, extra=None, project_extra=None):
    steps = {step: {"agent": "stub-a", "model": "m-1", "effort": "medium"} for step in cfg.STEPS}
    steps["verify"] = {"agent": "stub-b", "model": "m-2", "effort": "medium"}
    steps["review"] = {"agent": "stub-b", "model": "m-2", "effort": "high"}
    data = {"agents": stub_agents(), "steps": steps, "autonomy": {"answers": "human"},
            "followups": "propose",
            "projects": {"app": {"repo": "owner/app", "path": str(checkout), "tracker": "local", "operator": "eunho",
                                 **(project_extra or {})}}}
    if extra:
        data = cfg.deep_merge(data, extra)
    cfg.save_user_config(data)
    return cfg.load_config()


class DaemonGitTestCase(FactoryTestCase):
    """A repo with a bare remote, a saved config with stub agents, project `app` on a local tracker."""

    def setUp(self):
        super().setUp()
        self.checkout, self.bare = make_repo(self.tmp)
        self.config = save_config(self.checkout)
        self.tracker = make_tracker(self.config, "app")
        self.scenario = self.tmp / "scenario.json"
        self.scenario.write_text("{}")
        os.environ["STUB_SCENARIO"] = str(self.scenario)

    def set_scenario(self, scenario):
        self.scenario.write_text(json.dumps(scenario))

    def daemon(self, **kw):
        d = Daemon(kw.pop("config", self.config), run_timeout_s=60, **kw)
        self.addCleanup(d.close)
        return d

    def calls(self):
        path = self.tmp / "scenario.json.log"
        return [json.loads(line) for line in path.read_text().splitlines()] if path.exists() else []

    def runs(self, **match):
        return ledger.filter_records(ledger.read_records("app"), **match)


class EndToEndTest(DaemonGitTestCase):
    def test_issue_to_merged_with_one_approval(self):
        self.tracker.create_issue("Export orders as CSV", "Please add CSV export.", ["factory"], author="alice")
        d = self.daemon()

        started = d.tick(wait=True)
        self.assertEqual([(j.kind, j.ticket_id) for j in started], [("triage", "local-1")])
        self.assertTrue(gitops.remote_branch_exists(self.checkout, "local-1"))
        self.assertIn("in-progress", self.tracker.get_issue(1).labels)

        started = d.tick(wait=True)
        self.assertEqual([(j.kind, j.ticket_id) for j in started], [("advance", "local-1")])
        self.assertEqual(d.parked[("app", "local-1")].reason, "spec-approval")
        self.assertIn("ready-for-human", self.tracker.get_issue(1).labels)
        self.assertRegex(self.tracker.comments(1)[-1].body, r"^<!-- factory:block define \d+ -->")

        # Parked: nothing runs, nothing is commented again.
        n_comments = len(self.tracker.comments(1))
        self.assertEqual(d.tick(wait=True), [])
        self.assertEqual(len(self.tracker.comments(1)), n_comments)
        self.assertEqual(len(self.runs(kind="run")), 1)

        code, out, err = run_cli("approve", "app", "1")
        self.assertEqual(code, 0, err)
        self.assertIn("answered LOCAL-1 as eunho: approved", out)
        self.assertNotIn("<!--", self.tracker.comments(1)[-1].body)
        # The ship phase merges (gates.merge auto); the local tracker stands in for the forge.
        self.tracker.set_pr("local-1", merged=True, number=7, url="https://example.test/pr/7")

        started = d.tick(wait=True)
        self.assertEqual([j.ticket_id for j in started], ["local-1"])
        steps = [(r["step"], r["result"]) for r in self.runs(kind="run")]
        self.assertEqual(steps, [("define", "blocked"), ("define", "pass"), ("plan", "pass"), ("build", "pass"),
                                 ("verify", "pass"), ("review", "pass"), ("ship", "pass")])
        self.assertIn(("app", "local-1"), d.finished)
        self.assertIn("factory:done", self.tracker.get_issue(1).labels)
        followups = self.tracker.list_issues("factory:proposed")
        self.assertEqual([i.title for i in followups], ["Add pagination to the export", "Document the CSV format"])
        self.assertTrue(all("factory" not in i.labels for i in followups))
        self.assertEqual(self.runs(kind="run", step="retro"), [])  # no trouble, no retro

        self.assertEqual(d.tick(wait=True), [])  # finished, and follow-ups wait for a person
        self.assertTrue(all(r["host"] == "testhost" for r in ledger.read_records("app")))

    def test_two_daemons_racing_on_one_issue(self):
        other = self.tmp / "work2" / "app"
        other.parent.mkdir()
        run_git(self.tmp, "clone", "-q", str(self.bare), str(other))
        config_b = cfg.deep_merge(self.config, {"projects": {"app": {"path": str(other)}}})
        self.tracker.create_issue("Export orders as CSV", "Please add CSV export.", ["factory"], author="alice")
        a, b = self.daemon(host="m1"), self.daemon(host="m2", config=config_b)
        a.poll()
        b.poll()
        a.dispatch()
        b.dispatch()
        a.wait_idle()
        b.wait_idle()

        gitops.fetch(self.checkout)
        meta = json.loads(gitops.read_branch_file(self.checkout, "local-1", "docs/sdlc/local-1/factory.json"))
        owner = meta["owner_host"]
        self.assertIn(owner, ("m1", "m2"))
        accepts = [c for c in self.tracker.comments(1) if "<!-- factory:triage accept" in c.body]
        self.assertEqual(len(accepts), 1)
        loser_checkout = other if owner == "m1" else self.checkout
        self.assertFalse(gitops.local_branch_exists(loser_checkout, "local-1"))

        a.tick(wait=True)
        b.tick(wait=True)
        defines = self.runs(kind="run", step="define")
        self.assertEqual([r["host"] for r in defines], [owner])


class OwnershipTest(DaemonGitTestCase):
    def test_a_ticket_owned_elsewhere_is_left_alone_until_takeover(self):
        self.tracker.create_issue("Export", "body", ["factory"], author="alice")
        elsewhere = self.daemon(host="elsewhere")
        elsewhere.tick(wait=True)  # triage: owner is "elsewhere"
        elsewhere.close()

        here = self.daemon()
        self.assertEqual(here.tick(wait=True), [])
        self.assertEqual(here.due_advance["app"], [])
        self.assertEqual(self.runs(kind="run"), [])

        code, out, err = run_cli("takeover", "app", "1")
        self.assertEqual(code, 0, err)
        self.assertIn("owner_host elsewhere -> testhost", out)
        subject = run_git(self.checkout, "log", "-1", "--format=%s", "origin/local-1").strip()
        self.assertEqual(subject, "chore(sdlc): takeover local-1")
        self.assertEqual(run_cli("takeover", "app", "1")[1].strip(), "LOCAL-1 is already owned by testhost")

        started = here.tick(wait=True)
        self.assertEqual([j.ticket_id for j in started], ["local-1"])
        self.assertEqual([(r["step"], r["host"]) for r in self.runs(kind="run")], [("define", "testhost")])

    def test_removing_the_queue_label_stops_a_ticket(self):
        self.tracker.create_issue("Export", "body", ["factory"], author="alice")
        d = self.daemon()
        d.tick(wait=True)
        self.tracker.remove_labels(1, ["factory"])
        self.assertEqual(d.tick(wait=True), [])
        self.assertEqual(self.runs(kind="run"), [])


class RetroTest(DaemonGitTestCase):
    CAPPED = {"define": [{"status": "pass"}], "verify": [{"status": "fail"}] * 3}

    def test_retro_runs_once_after_the_attempt_cap(self):
        self.set_scenario(self.CAPPED)
        self.tracker.create_issue("Export", "body", ["factory"], author="alice")
        d = self.daemon()
        d.tick(wait=True)  # triage
        d.tick(wait=True)  # define ... verify x3 -> parked attempt-cap, then the retro
        self.assertEqual(d.parked[("app", "local-1")].reason, "attempt-cap")
        retros = self.runs(kind="run", step="retro")
        self.assertEqual(len(retros), 1)
        self.assertEqual(retros[0]["result"], "pass")
        self.assertIn("reached 3 attempts", retros[0]["note"])
        call = [c for c in self.calls() if c["phase"] == "retro"][0]
        self.assertEqual(call["first_line"], "/sdlc-retro LOCAL-1")
        self.assertEqual(os.path.realpath(call["cwd"]), os.path.realpath(self.checkout))
        self.assertIn("list each guardrail in your final report", call["prompt"])

        # An answer lifts the cap; the next cap (or the finish) does not run a second retro.
        self.tracker.add_comment(1, "eunho", "continue")
        self.set_scenario({**self.CAPPED, "verify": [{"status": "fail"}] * 6})
        d.tick(wait=True)
        self.assertEqual(len(self.runs(kind="run", step="retro")), 1)

    def test_retro_off_and_retro_failure(self):
        self.config = save_config(self.checkout, extra={"retro": "off"})
        self.set_scenario(self.CAPPED)
        self.tracker.create_issue("Export", "body", ["factory"], author="alice")
        d = self.daemon()
        d.tick(wait=True)
        d.tick(wait=True)
        self.assertEqual(d.parked[("app", "local-1")].reason, "attempt-cap")
        self.assertEqual(self.runs(kind="run", step="retro"), [])

        d.config["retro"] = "auto"
        self.set_scenario({**self.CAPPED, "retro": [{"status": "crash"}]})
        self.tracker.add_comment(1, "eunho", "continue")
        d.tick(wait=True)  # relayed, build/verify fail again until the cap, the retro crashes
        retros = self.runs(kind="run", step="retro")
        self.assertEqual([r["result"] for r in retros], ["fail"])
        self.assertEqual(d.parked[("app", "local-1")].reason, "attempt-cap")


class WatchdogTest(DaemonGitTestCase):
    def test_base_ci_red_pauses_the_project_until_green(self):
        self.tracker.create_issue("Export", "body", ["factory"], author="alice")
        self.tracker.set_base_ci("main", "red")
        d = self.daemon()
        self.assertEqual(d.tick(wait=True), [])
        self.assertIn("app", d.ci_red)
        events = self.runs(kind="event")
        self.assertEqual([e["result"] for e in events], ["ci-red"])
        self.tracker.set_base_ci("main", "unknown")
        d.watchdog()
        self.assertIn("app", d.ci_red)  # unknown keeps it paused
        self.tracker.set_base_ci("main", "green")
        d.watchdog()
        self.assertNotIn("app", d.ci_red)
        self.assertEqual([j.kind for j in d.dispatch()], ["triage"])
        d.wait_idle()
        self.assertEqual([e["result"] for e in self.runs(kind="event")], ["ci-red", "ci-green"])

    def test_waiting_work_while_nothing_runs_is_an_event(self):
        clock = [1000.0]
        self.tracker.create_issue("Export", "body", ["factory"], author="alice")
        daemon_mod.pause()
        d = self.daemon(clock=lambda: clock[0])
        d.tick(wait=True)  # the watchdog runs on the first tick and notes the start of the wait
        period = d.watchdog_period()
        clock[0] += 3 * period
        d.watchdog()
        self.assertEqual(self.runs(kind="event"), [])
        clock[0] += 1
        d.watchdog()
        events = self.runs(kind="event")
        self.assertEqual([e["result"] for e in events], ["idle"])
        self.assertIn("paused", events[0]["note"])
        d.watchdog()
        self.assertEqual(len(self.runs(kind="event")), 1)  # once per wait


class ShutdownTest(DaemonGitTestCase):
    def test_shutdown_terminates_a_hanging_agent_after_the_grace_period(self):
        self.set_scenario({"define": [{"status": "hang"}]})
        self.tracker.create_issue("Export", "body", ["factory"], author="alice")
        d = self.daemon()
        d.tick(wait=True)  # triage
        d.tick()  # define starts and hangs
        deadline = time.monotonic() + 20
        while not proc.live_groups() and time.monotonic() < deadline:
            time.sleep(0.05)
        self.assertTrue(proc.live_groups())
        started = time.monotonic()
        d.shutdown(grace_s=0.5)
        self.assertLess(time.monotonic() - started, 30)
        self.assertEqual(proc.live_groups(), [])
        self.assertEqual(d.running, {})
        self.assertEqual(d.dispatch(), [])  # stopping: nothing new starts
        self.assertEqual(daemon_mod.read_state()["running"], [])


# ---------------------------------------------------------------- dispatch rules, without git


class FakeDaemon(Daemon):
    """Jobs block until released and return a scripted outcome."""

    def __init__(self, config, **kw):
        super().__init__(config, **kw)
        self.release = threading.Event()
        self.outcomes = {}
        self.executed = []

    def execute(self, job):
        self.executed.append(job.key)
        self.release.wait(20)
        result = self.outcomes.get(job.key, runner.Outcome("held"))
        return result() if callable(result) else result


class DispatchTest(FactoryTestCase):
    def setUp(self):
        super().setUp()
        self.config = cfg.deep_merge(cfg.load_defaults(), {
            "limits": {"max_tickets_total": 3, "max_tickets_per_project": 2, "day_budget_usd": 100,
                       "breaker_env_failures": 2, "provider_wait_seconds": 900},
            "projects": {"a": {"repo": "o/a", "path": str(self.tmp / "a"), "tracker": "local"},
                         "b": {"repo": "o/b", "path": str(self.tmp / "b"), "tracker": "local",
                               "day_budget_usd": 5}},
        })
        self.clock = [0.0]

    def make(self):
        d = FakeDaemon(self.config, clock=lambda: self.clock[0])
        self.addCleanup(d.close)
        self.addCleanup(d.release.set)
        return d

    @staticmethod
    def queue(d, project, *numbers):
        d.due_advance[project] = [Job(project, "advance", n, f"local-{n}", "build") for n in numbers]

    def finish(self, d):
        d.release.set()
        self.assertTrue(d.wait_idle(20))
        d.release.clear()

    def test_slots_total_and_per_project_with_turns(self):
        d = self.make()
        self.queue(d, "a", 1, 2, 3)
        self.queue(d, "b", 1, 2, 3)
        started = [j.key for j in d.dispatch()]
        self.assertEqual(started, [("a", "local-1"), ("b", "local-1"), ("a", "local-2")])
        self.assertEqual(d.dispatch(), [])  # all slots used
        self.assertEqual(daemon_mod.read_state()["slots"], {"used": 3, "max": 3})
        self.finish(d)
        # b goes first now, and a may not exceed its 2 per project
        started = [j.key for j in d.dispatch()]
        self.assertEqual(started, [("b", "local-2"), ("a", "local-3"), ("b", "local-3")])
        self.finish(d)

    def test_project_max_tickets(self):
        self.config["projects"]["a"]["max_tickets"] = 1
        d = self.make()
        self.queue(d, "a", 1, 2)
        self.assertEqual([j.key for j in d.dispatch()], [("a", "local-1")])
        self.finish(d)

    def test_pause_and_resume(self):
        d = self.make()
        self.queue(d, "a", 1)
        run_cli("pause")
        self.assertTrue(daemon_mod.is_paused())
        self.assertEqual(d.dispatch(), [])
        self.assertEqual(d.blocked_reason(), "paused")
        code, out, _ = run_cli("resume")
        self.assertEqual((code, out.strip()), (0, "pause lifted"))
        self.assertEqual(len(d.dispatch()), 1)
        self.finish(d)

    def test_budget_drain(self):
        d = self.make()
        self.queue(d, "a", 1)
        self.queue(d, "b", 1)
        ledger.append({"project": "b", "ticket": "local-9", "kind": "run", "cost_usd": 5.0})
        self.assertEqual([j.key for j in d.dispatch()], [("a", "local-1")])  # b spent its day budget
        self.finish(d)
        ledger.append({"project": "a", "ticket": "local-9", "kind": "run", "cost_usd": 95.0})
        self.queue(d, "a", 2)
        self.assertEqual(d.dispatch(), [])  # the day's budget is spent
        self.assertIn("day budget", d.blocked_reason())
        yesterday = {"at": "2020-01-01T00:00:00Z"}
        self.assertEqual(ledger.day_cost([dict(r, **yesterday) for r in ledger.read_records()]), 0)

    def test_breaker_trips_after_consecutive_env_failures_and_resume_clears_it(self):
        d = self.make()
        env = runner.Outcome("env-failure", detail="cannot start claude")
        d.outcomes = {("a", "local-1"): env, ("a", "local-2"): env, ("b", "local-1"): runner.Outcome("held")}
        self.queue(d, "a", 1)
        d.dispatch()
        self.finish(d)
        self.assertIsNone(daemon_mod.read_breaker())
        self.queue(d, "a", 2)
        d.dispatch()
        self.finish(d)
        breaker = daemon_mod.read_breaker()
        self.assertIn("2 environment failures in a row", breaker["reason"])
        self.assertIn("cannot start claude", breaker["reason"])
        self.assertTrue(breaker["since"].endswith("Z"))
        self.queue(d, "b", 1)
        self.assertEqual(d.dispatch(), [])
        code, out, _ = run_cli("resume")
        self.assertIn("breaker cleared", out)
        self.assertEqual([j.key for j in d.dispatch()], [("b", "local-1")])
        self.assertEqual((d.job_failures, d.loop_failures), (0, 0))
        self.finish(d)

    def test_a_success_between_failures_keeps_the_breaker_closed(self):
        d = self.make()
        env = runner.Outcome("env-failure", detail="x")
        d.outcomes = {("a", "local-1"): env, ("a", "local-2"): runner.Outcome("parked", reason="question"),
                      ("a", "local-3"): env}
        for n in (1, 2, 3):
            self.queue(d, "a", n)
            d.dispatch()
            self.finish(d)
        self.assertIsNone(daemon_mod.read_breaker())

    def test_unreachable_tracker_trips_the_breaker(self):
        d = self.make()

        class Down:
            def list_issues(self, *a, **kw):
                raise TrackerError("gh api: could not resolve host", env=True)

        d.tracker = lambda project: Down()
        d.poll()
        self.assertIsNone(daemon_mod.read_breaker())
        d.poll()
        self.assertIn("could not resolve host", daemon_mod.read_breaker()["reason"])

    def test_provider_wait_backs_off_the_ticket(self):
        d = self.make()
        d.outcomes = {("a", "local-1"): runner.Outcome("provider-wait", retry_after_s=900)}
        self.queue(d, "a", 1)
        d.dispatch()
        self.finish(d)
        self.assertEqual(d.wait_until[("a", "local-1")], 900)
        self.queue(d, "a", 1)
        self.assertEqual(d.dispatch(), [])
        self.assertEqual(daemon_mod.read_state()["provider_wait"], [{"project": "a", "ticket": "local-1",
                                                                      "in_s": 900}])
        self.clock[0] = 901
        self.queue(d, "a", 1)
        self.assertEqual(len(d.dispatch()), 1)
        self.finish(d)
        self.assertEqual(d.job_failures, 0)  # a provider wait is not an environment failure

    def test_running_record_is_rebuildable(self):
        d = self.make()
        self.queue(d, "a", 1)
        d.dispatch()
        on_start = d._starter(("a", "local-1"))
        on_start("verify", cfg.StepChoice("codex", "gpt-6.1-sol", "medium", "openai"))
        entry = daemon_mod.read_state()["running"][0]
        self.assertEqual({k: entry[k] for k in ("project", "ticket", "step", "agent", "model")},
                         {"project": "a", "ticket": "local-1", "step": "verify", "agent": "codex",
                          "model": "gpt-6.1-sol"})
        daemon_mod.state_path().unlink()
        self.finish(d)
        self.assertEqual(daemon_mod.read_state()["running"], [])
        self.assertTrue(daemon_mod.read_state()["alive"])


class ServeTest(FactoryTestCase):
    def test_sigterm_stops_serve(self):
        import signal
        import subprocess
        import sys

        from helpers import ROOT
        child = subprocess.Popen([sys.executable, str(ROOT / "bin" / "factory"), "serve", "--no-hub"],
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        self.addCleanup(lambda: child.poll() is None and child.kill())
        deadline = time.monotonic() + 30
        while not daemon_mod.state_path().exists() and time.monotonic() < deadline:
            time.sleep(0.05)
        self.assertTrue(daemon_mod.state_path().exists())
        child.send_signal(signal.SIGTERM)
        _, err = child.communicate(timeout=30)
        self.assertEqual(child.returncode, 0, err)
        self.assertIn("stopping: nothing new starts", err)
        self.assertTrue(daemon_mod.read_state()["stopping"])

    def test_a_failed_triage_backs_off(self):
        d = FakeDaemon(cfg.deep_merge(cfg.load_defaults(), {"projects": {"a": {"repo": "o/a", "path": "/x",
                                                                                 "tracker": "local"}}}),
                       clock=lambda: 0.0)
        self.addCleanup(d.close)
        from factory.triage import TriageOutcome
        d.outcomes = {("a", "local-1"): TriageOutcome("error", "local-1", detail="HTTP 403")}
        d.due_triage["a"] = [Job("a", "triage", 1, "local-1", "triage")]
        d.release.set()
        d.dispatch()
        d.wait_idle(20)
        self.assertEqual(d.wait_until[("a", "local-1")], 900)
        self.assertEqual(d.job_failures, 0)

    def test_serve_once_without_projects_exits_cleanly(self):
        code, out, err = run_cli("serve", "--once")
        self.assertEqual(code, 0, err)
        state = daemon_mod.read_state()
        self.assertEqual(state["running"], [])
        self.assertTrue(state["updated_at"] <= utc_now_iso())


class HandoverTest(DaemonGitTestCase):
    def start_by_hand(self, number):
        """A person ran a phase by hand: the ticket branch has status.json and no factory.json."""
        other = self.tmp / "by-hand"
        run_git(self.tmp, "clone", "-q", str(self.bare), str(other))
        run_git(other, "checkout", "-q", "-b", f"local-{number}")
        status = {"ticket": f"local-{number}", "phase": "define", "status": "pass", "next": "plan",
                  "attempts": {"define": 1}, "findings": [], "questions": [], "summary": "spec written by hand"}
        write(other / f"docs/sdlc/local-{number}/status.json", json.dumps(status) + "\n")
        write(other / f"docs/sdlc/local-{number}/spec.md", "# spec\n")
        run_git(other, "add", "-A")
        run_git(other, "commit", "-q", "-m", "define by hand")
        run_git(other, "push", "-q", "origin", f"local-{number}")

    def test_a_ticket_started_by_hand_is_adopted_when_it_gets_the_queue_label(self):
        self.tracker.create_issue("Export", "body", [], author="eunho")
        self.start_by_hand(1)
        d = self.daemon()
        self.assertEqual(d.tick(wait=True), [])  # no queue label: left to the person
        self.tracker.add_labels(1, ["factory"])
        started = d.tick(wait=True)
        self.assertEqual([(j.kind, j.ticket_id) for j in started], [("adopt", "local-1")])
        gitops.fetch(self.checkout)
        meta = json.loads(gitops.read_branch_file(self.checkout, "local-1", "docs/sdlc/local-1/factory.json"))
        self.assertEqual((meta["owner_host"], meta["adopted"], meta["risk"]), ("testhost", True, "medium"))
        self.assertIn("plan", [c["phase"] for c in self.calls()])  # it went on from where the person left it
        self.assertNotIn("define", [c["phase"] for c in self.calls()])
        self.assertTrue(any("factory:adopt local-1" in c.body for c in self.tracker.comments(1)))

    def test_define_waits_for_open_blockers(self):
        self.tracker.create_issue("Base", "body", [], author="alice")
        self.tracker.create_issue("On top", "body", ["factory"], author="alice")
        self.set_scenario({"triage": [{"decision": {"decision": "accept", "risk": "low", "scope": "s", "why": "w",
                                                    "blocked_by": ["#1 must merge first"]}}]})
        d = self.daemon()
        d.tick(wait=True)  # triage
        gitops.fetch(self.checkout)
        meta = json.loads(gitops.read_branch_file(self.checkout, "local-2", "docs/sdlc/local-2/factory.json"))
        self.assertEqual(meta["blocked_by"], [1])
        self.assertEqual(d.tick(wait=True), [])
        self.tracker.set_state(1, "closed")
        self.assertEqual([j.kind for j in d.tick(wait=True)], ["advance"])
