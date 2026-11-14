import io
import json
import os
import plistlib
from contextlib import redirect_stderr, redirect_stdout
from unittest import mock

from helpers import ROOT, FactoryTestCase, make_repo, run_git, stub_agents, write

from factory import cli, service
from factory import config as cfg
from factory import daemon as daemon_mod
from factory.daemon import Daemon
from factory.tracker import LocalTracker, make_tracker


def run_cli(*argv):
    out, err = io.StringIO(), io.StringIO()
    with redirect_stdout(out), redirect_stderr(err):
        code = cli.main(list(argv))
    return code, out.getvalue(), err.getvalue()


def save(checkout, **project):
    steps = {step: {"agent": "stub-a", "model": "m-1", "effort": "medium"} for step in cfg.STEPS}
    steps["verify"] = steps["review"] = {"agent": "stub-b", "model": "m-2", "effort": "medium"}
    cfg.save_user_config({"agents": stub_agents(), "steps": steps, "autonomy": {"answers": "human"},
            "followups": "propose", "projects": {
        "app": {"repo": "owner/app", "path": str(checkout), "tracker": "local", "operator": "eunho", **project}}})


class AddApproveTest(FactoryTestCase):
    def setUp(self):
        super().setUp()
        self.checkout, _ = make_repo(self.tmp)
        save(self.checkout)
        self.tracker = LocalTracker(cfg.issues_dir("app"), operator="eunho", name="app")

    def test_add_files_the_idea_verbatim(self):
        idea = "Export orders as CSV\n\nWith a `totals` row; *no* JSON.\n"
        code, out, err = run_cli("add", idea, "--project", "app")
        self.assertEqual(code, 0, err)
        self.assertEqual(out.strip(), "LOCAL-1: issue #1 of app in the factory's local tracker")
        issue = self.tracker.get_issue(1)
        self.assertEqual((issue.title, issue.body, issue.labels), ("Export orders as CSV", idea, ["factory"]))
        run_cli("add", "x" * 200, "--project", "app", "--title", "Short title")
        self.assertEqual(self.tracker.get_issue(2).title, "Short title")
        self.assertEqual(cli.idea_title("y" * 100), "y" * 77 + "...")
        self.assertEqual(run_cli("add", "  ", "--project", "app")[0], 1)
        code, _, err = run_cli("add", "idea", "--project", "nope")
        self.assertEqual(code, 1)
        self.assertIn("unknown project", err)

    def test_approve_posts_an_unmarked_comment(self):
        self.tracker.create_issue("Export", "body", ["factory"], author="alice")
        code, out, err = run_cli("approve", "app", "1")
        self.assertEqual(code, 0, err)
        code, out, err = run_cli("approve", "app", "1", "q1: JSON, and keep the totals row")
        self.assertEqual(code, 0, err)
        bodies = [(c.author, c.body) for c in self.tracker.comments(1)]
        self.assertEqual(bodies, [("eunho", "approved"), ("eunho", "q1: JSON, and keep the totals row")])
        code, _, err = run_cli("approve", "app", "1", "<!-- factory:block define 3 --> approved")
        self.assertEqual(code, 1)
        self.assertEqual(len(self.tracker.comments(1)), 2)

    def test_status_text_and_json(self):
        self.tracker.create_issue("Export orders as CSV", "body", ["factory"], author="alice")
        scenario = self.tmp / "scenario.json"
        scenario.write_text("{}")
        os.environ["STUB_SCENARIO"] = str(scenario)
        d = Daemon(cfg.load_config(), run_timeout_s=60)
        d.tick(wait=True)
        d.tick(wait=True)  # parked for the spec approval
        d.close()
        code, out, err = run_cli("status")
        self.assertEqual(code, 0, err)
        lines = out.splitlines()
        self.assertTrue(lines[0].startswith("factory on testhost: "))
        self.assertIn("today $0.00 of $100.00", lines[0])
        self.assertEqual(lines[1], "queue 0  define 0  plan 0  build 0  verify 0  review 0  ship 0  needs_you 1  done 0")
        self.assertIn("needs you: 1", out)
        self.assertIn('app local-1 "Export orders as CSV": spec-approval', out)
        self.assertIn("q1: Export CSV or JSON? (recommended: CSV)", out)
        self.assertIn("local issue #1", out)
        code, out, _ = run_cli("status", "--json")
        board = json.loads(out)
        self.assertEqual(board["tickets"][0]["parked_reason"], "spec-approval")
        run_cli("pause")
        self.assertIn("paused (factory resume)", run_cli("status")[1])
        daemon_mod.trip_breaker("agent missing", 2, "testhost")
        self.assertIn("breaker tripped: agent missing", run_cli("status")[1])
        code, out, _ = run_cli("resume")
        self.assertEqual(out.strip(), "pause lifted; breaker cleared (agent missing)")
        self.assertIsNone(daemon_mod.read_breaker())
        self.assertFalse(daemon_mod.is_paused())


class ProjectInitTest(FactoryTestCase):
    def setUp(self):
        super().setUp()
        self.checkout, _ = make_repo(self.tmp, repo_config=None)
        save(self.checkout)

    def test_writes_the_config_once_and_never_commits(self):
        write(self.checkout / "package.json", json.dumps({"scripts": {
            "test": "vitest run", "lint": "eslint .", "typecheck": "tsc --noEmit", "dev": "vite"}}))
        write(self.checkout / "pnpm-lock.yaml", "lockfileVersion: 9\n")
        write(self.checkout / "Makefile", "build:\n\tpnpm build\n\nlint:\n\techo other\n")
        head = run_git(self.checkout, "rev-parse", "HEAD")
        code, out, err = run_cli("project", "init", "app")
        self.assertEqual(code, 0, err)
        path = self.checkout / "docs" / "sdlc" / "config.json"
        data = json.loads(path.read_text())
        self.assertEqual(data["commands"], {"install": "pnpm install", "typecheck": "pnpm typecheck",
                                            "lint": "pnpm lint", "test": "pnpm test", "build": "make build"})
        self.assertEqual(data["gates"], {"define": "human", "merge": "auto"})
        self.assertEqual(data["limits"], {"max_attempts": 3, "stale_minutes": 30, "run_minutes": 90})
        self.assertEqual((data["base_branch"], data["tracker"]), ("main", "local"))
        self.assertIn("git add docs/sdlc/config.json", out)
        self.assertIn("git push origin main", out)
        self.assertEqual(run_git(self.checkout, "rev-parse", "HEAD"), head)
        self.assertIn("?? docs/", run_git(self.checkout, "status", "--porcelain"))
        labels = LocalTracker(cfg.issues_dir("app")).labels()
        self.assertEqual(set(labels), set(cfg.load_defaults()["labels"].values()))

        code, out, _ = run_cli("project", "init", "app")
        self.assertEqual(code, 0)
        self.assertIn("its gates match", out)

        data["gates"] = {"define": "human", "merge": "human"}
        path.write_text(json.dumps(data, indent=2))
        code, out, _ = run_cli("project", "init", "app")
        self.assertEqual(code, 1)
        self.assertIn('-    "merge": "human"', out)
        self.assertIn('+    "merge": "auto"', out)
        self.assertEqual(json.loads(path.read_text())["gates"]["merge"], "human")  # never rewritten

    def test_detects_only_what_is_there(self):
        self.assertEqual(cli.detect_commands(self.checkout), {})
        write(self.checkout / "pyproject.toml", "[tool.pytest.ini_options]\n[tool.ruff]\n[tool.mypy]\n")
        write(self.checkout / "package.json", json.dumps({"scripts": {
            "test": 'echo "Error: no test specified" && exit 1'}}))
        self.assertEqual(cli.detect_commands(self.checkout), {
            "install": "npm install", "typecheck": "mypy .", "lint": "ruff check .", "test": "python3 -m pytest"})


class ServiceTest(FactoryTestCase):
    def test_launchd_plist(self):
        unit = service.service_file("darwin", home=self.home, user_home=self.tmp, python="/opt/py/bin/python3",
                                    uid=501)
        data = plistlib.loads(unit.content.encode())
        self.assertEqual(data["ProgramArguments"], ["/opt/py/bin/python3", str(ROOT / "bin" / "factory"), "serve"])
        self.assertEqual(data["StandardOutPath"], str(self.home / "logs" / "serve.out.log"))
        self.assertEqual(data["StandardErrorPath"], str(self.home / "logs" / "serve.err.log"))
        self.assertEqual(data["EnvironmentVariables"]["FACTORY_HOME"], str(self.home))
        self.assertTrue(data["RunAtLoad"])
        self.assertEqual(unit.path, self.tmp / "Library" / "LaunchAgents" / "com.software-factory.serve.plist")
        self.assertEqual(unit.load_command, f"launchctl bootstrap gui/501 {unit.path}")

    def test_systemd_unit(self):
        unit = service.service_file("linux", home=self.home, user_home=self.tmp, python="/usr/bin/python3")
        self.assertEqual(unit.path, self.tmp / ".config" / "systemd" / "user" / "software-factory.service")
        self.assertIn(f'ExecStart="/usr/bin/python3" "{ROOT / "bin" / "factory"}" "serve"', unit.content)
        self.assertIn(f"StandardOutput=append:{self.home / 'logs' / 'serve.out.log'}", unit.content)
        self.assertIn(f'Environment="FACTORY_HOME={self.home}"', unit.content)
        self.assertIn("WantedBy=default.target", unit.content)
        self.assertIn("systemctl --user enable --now software-factory.service", unit.load_command)

    def test_install_writes_the_file_and_prints_the_command(self):
        with mock.patch.dict(os.environ, {"HOME": str(self.tmp / "home")}):
            code, out, err = run_cli("service")
            self.assertEqual(code, 0, err)
            self.assertIn("serve", out)
            self.assertFalse((self.tmp / "home").exists())
            code, out, err = run_cli("service", "--install")
        self.assertEqual(code, 0, err)
        unit = service.service_file(user_home=self.tmp / "home")
        self.assertTrue(unit.path.exists())
        self.assertIn(f"wrote {unit.path}", out)
        self.assertIn(unit.load_command.split(" && ")[0], out)


class SkillTest(FactoryTestCase):
    def test_skill_frontmatter_and_install_script(self):
        text = (ROOT / "skills" / "sdlc-factory" / "SKILL.md").read_text()
        self.assertTrue(text.startswith("---\nname: sdlc-factory\ndescription: "))
        self.assertLessEqual(len(text.splitlines()), 120)
        script = ROOT / "scripts" / "install-skill.sh"
        self.assertTrue(os.access(script, os.X_OK))
        import subprocess
        home = self.tmp / "home"
        env = {**os.environ, "HOME": str(home)}
        cp = subprocess.run([str(script)], env=env, capture_output=True, text=True, timeout=30)
        self.assertEqual(cp.returncode, 0, cp.stderr)
        link = home / ".claude" / "skills" / "sdlc-factory"
        self.assertTrue(link.is_symlink())
        self.assertEqual(link.resolve(), (ROOT / "skills" / "sdlc-factory").resolve())
        cp = subprocess.run([str(script)], env=env, capture_output=True, text=True, timeout=30)
        self.assertEqual(cp.returncode, 0, cp.stderr)  # already linked: fine
        link.unlink()
        link.mkdir()
        cp = subprocess.run([str(script)], env=env, capture_output=True, text=True, timeout=30)
        self.assertNotEqual(cp.returncode, 0)
        self.assertIn("not a symlink", cp.stderr)
