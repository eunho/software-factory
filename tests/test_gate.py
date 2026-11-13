import json

from helpers import REPO_CONFIG, FactoryTestCase, make_repo, run_git, write

from factory import gate, gitops
from factory import status as st

PROTECTED = ["docs/sdlc/config.json", ".github/workflows/*"]
TID = "gh-1"


class GateTest(FactoryTestCase):
    def setUp(self):
        super().setUp()
        self.checkout, self.bare = make_repo(self.tmp)
        self.wt = self.start_branch(self.checkout)

    def start_branch(self, checkout):
        wt = gitops.ensure_worktree(checkout, TID, "main")
        st.write_status(wt, TID, {"ticket": TID, "phase": "build", "status": "pass", "next": "verify",
                                  "findings": [{"id": "v1", "severity": "major", "title": "x", "open": False}]})
        gitops.commit_files(wt, [st.status_rel(TID)], f"chore(sdlc): build {TID}")
        gitops.push(wt, TID)
        return wt

    def commit(self, message="change"):
        run_git(self.wt, "add", "-A")
        run_git(self.wt, "commit", "-q", "-m", message)

    def test_pass(self):
        result = gate.run_gate(self.wt, TID, "main", PROTECTED)
        self.assertTrue(result.passed)
        self.assertEqual(result.config_source, "base")
        self.assertEqual([c.name for c in result.checks], ["test"])
        self.assertFalse((self.wt / "docs/sdlc" / TID / "evidence").exists())

    def test_failing_command_writes_finding_commits_and_pushes(self):
        write(self.wt / "gate-fail.flag", "x")
        self.commit()
        result = gate.run_gate(self.wt, TID, "main", PROTECTED, log_path=self.tmp / "gate.log")
        self.assertFalse(result.passed)
        self.assertEqual(result.failed_check, "test")
        self.assertEqual(result.evidence, f"docs/sdlc/{TID}/evidence/gate-test.log")
        self.assertIn("test ! -e gate-fail.flag", (self.wt / result.evidence).read_text())
        status = st.read_status(self.wt, TID)
        self.assertEqual((status["status"], status["next"]), ("fail", "build"))
        gate_findings = [f for f in status["findings"] if f["id"] == "gate"]
        self.assertEqual(gate_findings[0]["title"], "Deterministic gate failed: test ! -e gate-fail.flag")
        self.assertTrue(gate_findings[0]["open"])
        self.assertTrue(result.committed)
        self.assertTrue(result.push.ok)
        self.assertEqual(run_git(self.wt, "log", "-1", "--format=%s").strip(), f"chore(sdlc): gate failed {TID}")
        self.assertEqual(gitops.head(self.wt), gitops.head(self.checkout, f"origin/{TID}"))
        self.assertTrue((self.tmp / "gate.log").exists())
        # a second failure replaces the gate finding
        gate.run_gate(self.wt, TID, "main", PROTECTED)
        self.assertEqual(len([f for f in st.read_status(self.wt, TID)["findings"] if f["id"] == "gate"]), 1)

    def test_protected_path_modified_fails(self):
        write(self.wt / ".github/workflows/ci.yml", "name: hacked\n")
        self.commit()
        result = gate.run_gate(self.wt, TID, "main", PROTECTED)
        self.assertFalse(result.passed)
        self.assertEqual(result.failed_check, "protected")
        self.assertIn(".github/workflows/ci.yml", result.command)
        self.assertEqual(result.checks, [])  # no command ran
        self.assertIn(".github/workflows/ci.yml", (self.wt / result.evidence).read_text())

    def test_protected_path_deleted_fails(self):
        run_git(self.wt, "rm", "-q", ".github/workflows/ci.yml")
        self.commit()
        self.assertEqual(gate.run_gate(self.wt, TID, "main", PROTECTED).failed_check, "protected")

    def test_added_file_under_protected_glob_is_ok(self):
        write(self.wt / ".github/workflows/new.yml", "name: new\n")
        self.commit()
        self.assertTrue(gate.run_gate(self.wt, TID, "main", PROTECTED).passed)

    def test_commands_come_from_base_not_branch(self):
        branch_config = dict(REPO_CONFIG, commands={"test": "true"})
        write(self.wt / "docs/sdlc/config.json", json.dumps(branch_config))
        write(self.wt / "gate-fail.flag", "x")
        self.commit()
        result = gate.run_gate(self.wt, TID, "main", [])  # nothing protected, to reach the commands
        self.assertFalse(result.passed)
        self.assertEqual(result.config_source, "base")
        self.assertEqual(result.command, "test ! -e gate-fail.flag")

    def test_branch_config_used_only_when_base_has_none(self):
        other = self.tmp / "other"
        other.mkdir()
        checkout, _ = make_repo(other, repo_config=None)
        self.wt = self.start_branch(checkout)
        write(self.wt / "docs/sdlc/config.json", json.dumps({"commands": {"lint": "echo lint-bad; exit 3"}}))
        self.commit()
        result = gate.run_gate(self.wt, TID, "main", PROTECTED)
        self.assertEqual(result.config_source, "branch")
        self.assertEqual(result.failed_check, "lint")
        self.assertIn("lint-bad", (self.wt / result.evidence).read_text())

    def test_check_order_and_timeout(self):
        other = self.tmp / "other"
        other.mkdir()
        config = {"commands": {"test": "echo test-ran", "lint": "sleep 5", "typecheck": "true"}}
        checkout, _ = make_repo(other, repo_config=config)
        self.wt = self.start_branch(checkout)
        with self.assertLogs("factory.proc", "WARNING"):
            result = gate.run_gate(self.wt, TID, "main", PROTECTED, timeout_s=0.5)
        self.assertEqual([c.name for c in result.checks], ["typecheck", "lint"])
        self.assertTrue(result.checks[1].timed_out)
        self.assertEqual(result.failed_check, "lint")
        self.assertIn("timed out", (self.wt / result.evidence).read_text())

    def test_repo_limits(self):
        self.assertEqual(gate.repo_limits({}), {"max_attempts": 3, "stale_minutes": 30, "run_minutes": 90})
        self.assertEqual(gate.repo_limits({"limits": {"max_attempts": 5}})["max_attempts"], 5)
