from datetime import timedelta

from helpers import FactoryTestCase, make_repo, write

from factory import gitops
from factory import status as st
from factory.timeutil import iso, utc_now


def running(minutes_ago: float, phase: str = "build") -> dict:
    beat = iso(utc_now() - timedelta(minutes=minutes_ago))
    return {"phase": phase, "status": "running", "next": "build",
            "run": {"id": "r1", "started_at": beat, "heartbeat_at": beat}}


class NextPhaseTest(FactoryTestCase):
    def test_no_status_is_define(self):
        self.assertEqual(st.next_phase(None), st.PhaseChoice("run", "define"))

    def test_follows_next(self):
        choice = st.next_phase({"phase": "verify", "status": "fail", "next": "build"})
        self.assertEqual((choice.action, choice.phase, choice.takeover), ("run", "build", False))

    def test_human_waits_until_answered(self):
        status = {"phase": "define", "status": "blocked", "next": "human"}
        self.assertEqual(st.next_phase(status).action, "human")
        choice = st.next_phase(status, answered=True)
        self.assertEqual((choice.action, choice.phase), ("run", "define"))

    def test_running_fresh_is_held(self):
        choice = st.next_phase(running(1))
        self.assertEqual(choice.action, "held")
        self.assertIn("r1", choice.reason)

    def test_running_stale_or_exited_is_takeover(self):
        stale = st.next_phase(running(45), stale_minutes=30)
        self.assertEqual((stale.action, stale.phase, stale.takeover), ("run", "build", True))
        exited = st.next_phase(running(1), run_exited=True)
        self.assertEqual((exited.action, exited.takeover), ("run", True))
        self.assertEqual(st.next_phase({"phase": "plan", "status": "running"}).takeover, True)  # no heartbeat

    def test_done_and_invalid(self):
        self.assertEqual(st.next_phase({"phase": "ship", "status": "pass", "next": "done"}).action, "done")
        self.assertEqual(st.next_phase({"phase": "ship", "status": "pass", "next": "deploy"}).action, "invalid")
        self.assertEqual(st.next_phase({"phase": "ship", "status": "pass"}).action, "invalid")


class FieldsTest(FactoryTestCase):
    def test_attempts_and_findings(self):
        status = {"attempts": {"build": 2}, "findings": [
            {"id": "v1", "open": True}, {"id": "v2", "open": False}, {"id": "r1", "open": True}]}
        self.assertEqual(st.attempts(status, "build"), 2)
        self.assertEqual(st.attempts(status, "verify"), 0)
        self.assertEqual(st.attempts(None, "verify"), 0)
        self.assertEqual(st.open_findings_count(status), 2)
        self.assertEqual(st.open_findings_count(None), 0)

    def test_heartbeat_age(self):
        age = st.heartbeat_age_s(running(10))
        self.assertAlmostEqual(age, 600, delta=5)
        self.assertIsNone(st.heartbeat_age_s({}))
        self.assertTrue(st.is_stale(running(31)))
        self.assertFalse(st.is_stale(running(29)))

    def test_gate_finding_replaces_earlier(self):
        status = {"phase": "build", "status": "pass", "next": "verify",
                  "findings": [{"id": "gate", "open": True, "title": "old"}, {"id": "v1", "open": True}]}
        updated = st.with_gate_finding(status, "pnpm test", "docs/sdlc/gh-1/evidence/gate-test.log")
        self.assertEqual((updated["status"], updated["next"]), ("fail", "build"))
        gates = [f for f in updated["findings"] if f["id"] == "gate"]
        self.assertEqual(gates, [{"id": "gate", "severity": "blocker", "title": "Deterministic gate failed: pnpm test",
                                  "evidence": "docs/sdlc/gh-1/evidence/gate-test.log", "open": True}])
        self.assertEqual(len(updated["findings"]), 2)
        self.assertEqual(status["status"], "pass")  # the input is untouched

    def test_read_write_and_malformed(self):
        checkout, _ = make_repo(self.tmp)
        self.assertIsNone(st.read_status(checkout, "gh-1"))
        st.write_status(checkout, "gh-1", {"phase": "define"})
        self.assertEqual(st.read_status(checkout, "gh-1"), {"phase": "define"})
        write(checkout / st.status_rel("gh-1"), "[1, 2]")
        with self.assertRaises(st.StatusError):
            st.read_status(checkout, "gh-1")

    def test_answered_since_block(self):
        checkout, _ = make_repo(self.tmp)
        path = gitops.ensure_worktree(checkout, "gh-1", "main")
        self.assertFalse(st.answered_since_block(path, "gh-1"))
        st.write_status(path, "gh-1", {"phase": "define", "status": "blocked", "next": "human"})
        gitops.commit_files(path, [st.status_rel("gh-1")], "blocked")
        self.assertFalse(st.answered_since_block(path, "gh-1"))
        write(path / "docs/sdlc/gh-1/answers.md", "approved\n")
        gitops.commit_files(path, ["docs/sdlc/gh-1/answers.md"], "answers")
        self.assertTrue(st.answered_since_block(path, "gh-1"))
        st.write_status(path, "gh-1", {"phase": "define", "status": "running"})
        gitops.commit_files(path, [st.status_rel("gh-1")], "claim")
        self.assertFalse(st.answered_since_block(path, "gh-1"))

    def test_read_status_from_origin(self):
        checkout, _ = make_repo(self.tmp)
        path = gitops.ensure_worktree(checkout, "gh-1", "main")
        st.write_status(path, "gh-1", {"phase": "plan"})
        gitops.commit_files(path, [st.status_rel("gh-1")], "s")
        gitops.push(path, "gh-1")
        self.assertEqual(st.read_status_from_origin(checkout, "gh-1"), {"phase": "plan"})
        self.assertIsNone(st.read_status_from_origin(checkout, "gh-9"))
