import io
import json
import os
import subprocess
import sys
from contextlib import redirect_stderr, redirect_stdout

from helpers import ROOT, FactoryTestCase, make_repo, stub_agents, write

from factory import cli, ledger
from factory import config as cfg
from factory.tracker import LocalTracker


def run_cli(*argv):
    out, err = io.StringIO(), io.StringIO()
    with redirect_stdout(out), redirect_stderr(err):
        code = cli.main(list(argv))
    return code, out.getvalue(), err.getvalue()


class CliTest(FactoryTestCase):
    def test_steps_table(self):
        code, out, _ = run_cli("steps", "--risk", "low")
        self.assertEqual(code, 0)
        lines = out.splitlines()
        self.assertEqual(lines[0], "risk low, attempt 1")
        self.assertRegex(lines[1], r"^step\s+agent\s+model\s+effort\s+family$")
        rows = {line.split()[0]: line.split()[1:] for line in lines[2:]}
        self.assertEqual(set(rows), set(cfg.STEPS))
        self.assertEqual(rows["build"], ["claude", "claude-sonnet-5-5", "medium", "anthropic"])
        self.assertEqual(rows["review"], ["codex", "gpt-6.1-sol", "high", "openai"])
        code, out, _ = run_cli("steps", "--attempt", "3")
        self.assertIn("claude-fable-5-2", [line.split()[2] for line in out.splitlines()[2:] if line.startswith("build")])

    def test_project_add_and_list(self):
        checkout, _ = make_repo(self.tmp)
        code, out, err = run_cli("project", "add", "app", "--repo", "owner/app", "--path", str(checkout))
        self.assertEqual(code, 0, err)
        self.assertEqual(err, "")
        saved = json.loads((self.home / "config.json").read_text())
        self.assertEqual(saved["projects"]["app"], {"repo": "owner/app", "path": str(checkout), "tracker": "github"})
        run_cli("project", "add", "loc", "--repo", "owner/loc", "--path", "~/nowhere", "--tracker", "local")
        saved = json.loads((self.home / "config.json").read_text())
        self.assertEqual(saved["projects"]["loc"]["path"], "~/nowhere")
        code, out, _ = run_cli("project", "list")
        self.assertEqual(code, 0)
        self.assertIn("owner/app", out)
        self.assertIn("local", out)

    def test_project_without_subcommand_prints_help(self):
        code, out, _ = run_cli("project")
        self.assertEqual(code, 2)
        self.assertIn("add", out)

    def test_ledger(self):
        code, out, _ = run_cli("ledger")
        self.assertEqual((code, out.strip()), (0, "no ledger records"))
        ledger.append({"at": "2026-11-12T10:00:00Z", "project": "app", "ticket": "gh-1", "kind": "run",
                       "step": "build", "attempt": 1, "agent": "claude", "model": "m", "effort": "medium",
                       "result": "pass", "cost_usd": 1.5, "duration_s": 60})
        ledger.append({"at": "2026-11-12T11:00:00Z", "project": "app", "ticket": "gh-2", "kind": "run",
                       "step": "define", "cost_usd": 0.25})
        code, out, _ = run_cli("ledger", "--project", "app", "--ticket", "gh-1")
        self.assertEqual(code, 0)
        self.assertIn("1.50", out)
        self.assertNotIn("gh-2", out)
        code, out, _ = run_cli("ledger", "--json")
        self.assertEqual(len(out.splitlines()), 2)

    def test_config_error_is_reported(self):
        write(self.home / "config.json", "{broken")
        code, _, err = run_cli("steps")
        self.assertEqual(code, 1)
        self.assertIn("invalid JSON", err)

    def test_run_drives_a_ticket(self):
        checkout, _ = make_repo(self.tmp)
        steps = {step: {"agent": "stub-a", "model": "m-1", "effort": "medium"} for step in cfg.STEPS}
        steps["verify"] = steps["review"] = {"agent": "stub-b", "model": "m-2", "effort": "medium"}
        cfg.save_user_config({"agents": stub_agents(), "steps": steps, "autonomy": {"answers": "human"},
            "followups": "propose",
                              "projects": {"app": {"repo": "owner/app", "path": str(checkout), "tracker": "local"}}})
        tracker = LocalTracker(cfg.issues_dir("app"), name="app")
        tracker.create_issue("Export", "body", ["factory"], author="alice")
        os.environ["STUB_SCENARIO"] = str(self.tmp / "scenario.json")
        code, out, err = run_cli("run", "app", "1")
        self.assertEqual(code, 2, err)
        self.assertEqual(out.splitlines(), ["define blocked - docs/sdlc/local-1/define.md ($0.00, m-1)",
                                            "parked (spec-approval): define blocked (stub run 1)"])
        tracker.add_comment(1, "operator", "approved")
        code, out, err = run_cli("run", "app", "1", "--steps", "2")
        self.assertEqual(code, 0, err)
        self.assertEqual(out.splitlines()[:2], ["define pass - docs/sdlc/local-1/define.md ($0.00, m-1)",
                                                "plan pass - docs/sdlc/local-1/plan.md ($0.00, m-1)"])
        self.assertEqual(out.splitlines()[2], "stepped: next: build")

    def test_run_refuses_a_family_violation(self):
        cfg.save_user_config({"steps": {"verify": {"agent": "claude"}},
                              "projects": {"app": {"repo": "o/app", "path": str(self.tmp), "tracker": "local"}}})
        code, _, err = run_cli("run", "app", "1")
        self.assertEqual(code, 1)
        self.assertIn("author and judge share a family", err)


class DoctorTest(FactoryTestCase):
    def test_doctor_checks_with_fakes(self):
        skills = self.tmp / "skills"
        for name in cli.PHASE_SKILLS:
            write(skills / name / "SKILL.md", "---\n")
        partial = self.tmp / "partial"
        write(partial / "sdlc-build" / "SKILL.md", "---\n")
        found = {"git": "/usr/bin/git", "gh": "/usr/bin/gh", "claude": "/bin/claude"}
        checks = cli.doctor_checks(
            cfg.load_config(),
            which=found.get,
            probe=lambda argv: (0, "git version 9") if argv[0] == "git" else (1, "You are not logged into any GitHub hosts"),
            skill_dirs=(str(skills), str(partial)),
        )
        by_name = {c.name: c for c in checks}
        self.assertEqual(by_name["python"].status, "ok")
        self.assertEqual(by_name["git"].detail, "git version 9")
        self.assertEqual(by_name["gh auth"].status, "fail")
        self.assertEqual(by_name["agent claude"].status, "ok")
        self.assertEqual(by_name["agent codex"].status, "fail")
        self.assertEqual(by_name["family split"].status, "ok")
        self.assertEqual(by_name[f"skills {skills}"].status, "ok")
        self.assertEqual(by_name[f"skills {partial}"].status, "fail")
        self.assertIn("sdlc-define", by_name[f"skills {partial}"].detail)


class LauncherTest(FactoryTestCase):
    def test_bin_factory_runs_from_any_cwd_and_through_a_symlink(self):
        link = self.tmp / "bin" / "factory"
        link.parent.mkdir()
        link.symlink_to(ROOT / "bin" / "factory")
        cp = subprocess.run([str(link), "--version"], cwd=str(self.tmp), capture_output=True, text=True, timeout=60)
        self.assertEqual(cp.returncode, 0, cp.stderr)
        self.assertEqual(cp.stdout.strip(), "factory 0.1.0")
        cp = subprocess.run([sys.executable, "-m", "factory", "steps"], cwd=str(ROOT), capture_output=True, text=True,
                            timeout=60)
        self.assertEqual(cp.returncode, 0, cp.stderr)
