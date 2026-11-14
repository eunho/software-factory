"""Events and the notify hook, the launcher, rendering, the push guard, needs-human triage, logs and events commands."""
import io
import json
import os
import subprocess
import sys
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

from helpers import FactoryTestCase, make_repo, run_git, stub_config, write

from factory import agents, cli, events, gitops, launch, render, triage
from factory import config as cfg
from factory.daemon import Daemon, ParkedEntry
from factory.tracker import LocalTracker


def run_cli(*argv):
    out, err = io.StringIO(), io.StringIO()
    with redirect_stdout(out), redirect_stderr(err):
        code = cli.main(list(argv))
    return code, out.getvalue(), err.getvalue()


class EventsTest(FactoryTestCase):
    def notify_config(self, wanted=("needs-you", "done", "failed")):
        self.sink = self.tmp / "pings.txt"
        script = f'printf "%s|%s|%s\\n" "$1" "$2" "$3" >> {self.sink}'
        return {"notify": {"command": ["sh", "-c", script, "notify", "{event}", "{project}", "{message}"],
                           "events": list(wanted)}}

    def test_emit_records_and_notifies_only_the_listed_events(self):
        config = self.notify_config()
        events.emit("step-started", "app", "gh-1", config=config, step="build")
        events.emit("needs-you", "app", "gh-1", config=config, ref="GH-1", issue=1, url="https://x/1",
                    detail="question, 2 questions")
        events.emit("reminder", "app", "gh-1", config=config, ref="GH-1", issue=1, detail="question")
        events.emit("done", "app", "gh-1", config=config, ref="GH-1", detail="merged")
        records = events.read()
        self.assertEqual([r["event"] for r in records], ["step-started", "needs-you", "reminder", "done"])
        self.assertEqual(records[0]["host"], "testhost")
        pings = self.sink.read_text().splitlines()
        self.assertEqual([p.split("|")[0] for p in pings], ["needs-you", "reminder", "done"])
        self.assertEqual(pings[0], "needs-you|app|factory: app GH-1 needs you (question, 2 questions). https://x/1 "
                                   "Answer on the issue, or run: factory approve app 1")
        self.assertIn("still needs you", pings[1])
        self.assertEqual(events.read(1)[0]["event"], "done")

    def test_a_failing_or_missing_notify_command_never_raises(self):
        for command in (["/no/such/binary", "{message}"], ["sh", "-c", "exit 3"]):
            record = events.emit("failed", "app", None, config={"notify": {"command": command, "events": ["failed"]}},
                                 detail="boom")
            self.assertEqual(record["event"], "failed")
        self.assertFalse(events.notify({}, {"event": "failed"}))
        self.assertEqual(len(events.read()), 2)

    def test_events_command(self):
        events.emit("done", "app", "gh-1", ref="GH-1", detail="merged")
        code, out, _ = run_cli("events")
        self.assertEqual(code, 0)
        self.assertIn("factory: app GH-1 is done (merged).", out)
        code, out, _ = run_cli("events", "--json", "-n", "1")
        self.assertEqual(json.loads(out)["event"], "done")

    def test_the_daemon_reminds_once_about_a_ticket_that_waits(self):
        checkout, _ = make_repo(self.tmp)
        config = stub_config(checkout, extra={**self.notify_config(), })
        config["notify"]["remind_hours"] = 1
        daemon = Daemon(config)
        self.addCleanup(daemon.close)
        daemon.parked[("app", "local-1")] = ParkedEntry("question", "plan", "", "2020-01-01T00:00:00Z", "abc", 1)
        daemon.parked[("app", "local-2")] = ParkedEntry("question", "plan", "", events.utc_now_iso(), "abc", 2)
        daemon._remind()
        daemon._remind()
        reminders = [e for e in events.read() if e["event"] == "reminder"]
        self.assertEqual([e["ticket"] for e in reminders], ["local-1"])
        self.assertEqual(len(self.sink.read_text().splitlines()), 1)


class RenderTest(FactoryTestCase):
    def test_claude_and_codex_events_become_readable_lines(self):
        raw = "\n".join([
            "# started 2026 in /x",
            json.dumps({"type": "system", "subtype": "init", "model": "claude-opus-5-5"}),
            json.dumps({"type": "assistant", "message": {"content": [
                {"type": "text", "text": "Reading the spec."},
                {"type": "tool_use", "name": "Bash", "input": {"command": "pytest -q"}}]}}),
            json.dumps({"type": "user", "message": {"content": [{"type": "tool_result", "content": "SECRET"}]}}),
            json.dumps({"type": "result", "total_cost_usd": 1.234, "num_turns": 7, "is_error": False}),
            json.dumps({"type": "item.completed", "item": {"type": "command_execution", "command": "ls",
                                                           "exit_code": 2}}),
            json.dumps({"type": "item.completed", "item": {"type": "agent_message", "text": "Found a bug."}}),
            json.dumps({"type": "turn.completed", "usage": {"input_tokens": 10, "output_tokens": 3}}),
            "plain text line",
        ])
        self.assertEqual(render.render_text(raw).splitlines(), [
            "# started 2026 in /x", "[session started: claude-opus-5-5]", "Reading the spec.", "-> Bash: pytest -q",
            "[done: 7 turns, $1.23]", "$ ls  [exit 2]", "Found a bug.", "[turn done: 10 in, 3 out]",
            "plain text line"])

    def test_line_renderer_handles_split_chunks(self):
        seen = []
        r = render.LineRenderer(seen.append)
        line = json.dumps({"type": "assistant", "message": {"content": [{"type": "text", "text": "hi"}]}})
        r.feed(line[:10].encode())
        r.feed((line[10:] + "\npartial").encode())
        self.assertEqual(seen, ["hi"])
        r.close()
        self.assertEqual(seen, ["hi", "partial"])

    def test_stream_output_is_parsed_like_the_single_result(self):
        stream = "\n".join([json.dumps({"type": "system", "subtype": "init"}),
                            json.dumps({"type": "assistant", "message": {"content": []}}),
                            json.dumps({"type": "result", "subtype": "success", "is_error": False,
                                        "result": "build pass", "total_cost_usd": 0.42})])
        parsed = agents.parse_claude_json(stream)
        self.assertEqual((parsed.cost_usd, parsed.final_message, parsed.is_error), (0.42, "build pass", False))
        cut = agents.parse_claude_json(stream.rsplit("\n", 1)[0])  # killed before the result event
        self.assertEqual((cut.cost_usd, cut.final_message), (0.0, ""))


class LaunchTest(FactoryTestCase):
    def test_mode(self):
        self.assertEqual(launch.mode({"launcher": "hc"}), "direct")  # FACTORY_LAUNCHER=direct in tests wins
        os.environ["FACTORY_LAUNCHER"] = "auto"
        os.environ["PATH"] = str(self.tmp)
        self.assertEqual(launch.mode({}), "direct")  # no hc on PATH
        write(self.tmp / "hc", "#!/bin/sh\nexit 1\n").chmod(0o755)
        self.assertEqual(launch.mode({}), "hc")
        self.assertEqual(launch.mode({"launcher": "direct"}), "hc")  # the environment wins over the config
        os.environ["FACTORY_LAUNCHER"] = "direct"
        self.assertEqual(launch.mode({}), "direct")

    def test_terminal_names_are_valid_and_distinct(self):
        a = launch.terminal_name("My Project", "gh-12", "build", "7")
        b = launch.terminal_name("other", "gh-12", "build", "7")
        self.assertRegex(a, r"^[a-z0-9_-]{1,32}$")
        self.assertNotEqual(a, b)
        self.assertLessEqual(len(launch.terminal_name("p", "a-very-long-ticket-identifier-indeed", "verify", "123")), 32)
        self.assertEqual(launch.for_step({}, "app", "gh-1", "plan", "/x/12-plan.log").name,
                         launch.terminal_name("app", "gh-1", "plan", "12"))

    def test_falls_back_to_a_direct_run_when_hc_cannot_start_the_terminal(self):
        log = self.tmp / "logs" / "1-build.log"
        broken = launch.Launch(mode="hc", name="x", labels={"step": "build"}, hc=str(self.tmp / "no-hc"))
        result = launch.run(["sh", "-c", "echo direct"], cwd=self.tmp, timeout_s=20, log_path=log, launch=broken)
        self.assertEqual((result.exit_code, result.stdout), (0, "direct\n"))
        self.assertEqual(sorted(p.name for p in log.parent.iterdir()), ["1-build.log"])  # no spec left behind

    def test_the_wrapper_runs_the_step_and_leaves_its_result(self):
        """What a Herdr terminal runs: `factory _exec <spec>` (here with a fake hc that just runs it)."""
        fake = write(self.tmp / "hc", '#!/bin/sh\nwhile [ "$1" != "--" ]; do shift; done\nshift\nexec "$@"\n')
        fake.chmod(0o755)
        log = self.tmp / "logs" / "3-build.log"
        line = json.dumps({"type": "result", "result": "ok", "total_cost_usd": 0.1})
        argv = ["sh", "-c", f"echo '{line}'; echo \"V=$FACTORY_TEST_VALUE\"; echo oops >&2; exit 4"]
        env = dict(os.environ, FACTORY_TEST_VALUE="from-the-daemon")
        how = launch.Launch(mode="hc", name="t", labels={"project": "app", "step": "build"}, hc=str(fake))
        result = launch.run(argv, cwd=self.tmp, timeout_s=30, log_path=log, env=env, launch=how)
        self.assertEqual(result.exit_code, 4)
        self.assertIn("V=from-the-daemon", result.stdout)
        self.assertEqual(result.stderr, "oops\n")
        self.assertFalse(result.timed_out)
        self.assertIn(line, log.read_text())
        self.assertEqual(sorted(p.name for p in log.parent.iterdir()), ["3-build.log"])  # spec, pid, result removed

    def test_the_wrapper_times_out_and_reports_it(self):
        fake = write(self.tmp / "hc", '#!/bin/sh\nwhile [ "$1" != "--" ]; do shift; done\nshift\nexec "$@"\n')
        fake.chmod(0o755)
        how = launch.Launch(mode="hc", name="t", hc=str(fake))
        result = launch.run(["sh", "-c", "sleep 30"], cwd=self.tmp, timeout_s=1, log_path=self.tmp / "l" / "1-x.log",
                            launch=how)
        self.assertTrue(result.timed_out)


class PushGuardTest(FactoryTestCase):
    GUARD = "#!/bin/sh\n# sdlc-push-guard\nexit 0\n"

    def setUp(self):
        super().setUp()
        self.checkout, _ = make_repo(self.tmp)
        self.source = write(self.tmp / "guard" / "pre-push", self.GUARD)
        os.environ["FACTORY_PUSH_GUARD"] = str(self.source)
        self.hook = self.checkout / ".git" / "hooks" / "pre-push"

    def test_installed_with_the_worktree_and_kept_current(self):
        gitops.ensure_worktree(self.checkout, "gh-1", "main")
        self.assertEqual(self.hook.read_text(), self.GUARD)
        self.assertTrue(os.access(self.hook, os.X_OK))
        self.assertEqual(gitops.install_push_guard(self.checkout), "current")
        self.source.write_text(self.GUARD + "# v2\n")
        self.assertEqual(gitops.install_push_guard(self.checkout), "installed")
        self.assertIn("# v2", self.hook.read_text())

    def test_a_repos_own_hook_is_left_alone(self):
        write(self.hook, "#!/bin/sh\necho mine\n")
        self.assertEqual(gitops.install_push_guard(self.checkout), "foreign")
        self.assertIn("echo mine", self.hook.read_text())

    def test_off_and_inactive(self):
        run_git(self.checkout, "config", "core.hooksPath", str(self.tmp / "elsewhere"))
        self.assertEqual(gitops.install_push_guard(self.checkout), "inactive")
        os.environ["FACTORY_PUSH_GUARD"] = "off"
        self.assertEqual(gitops.install_push_guard(self.checkout), "absent")

    def test_the_real_guard_lets_the_factorys_pushes_through_and_refuses_the_base_branch(self):
        real = next((Path.home() / d / "skills/sdlc-git/hooks/pre-push" for d in (".agents", ".claude")
                     if (Path.home() / d / "skills/sdlc-git/hooks/pre-push").is_file()), None)
        if real is None:
            self.skipTest("the sdlc-git skill is not installed")
        os.environ["FACTORY_PUSH_GUARD"] = str(real)
        path = gitops.ensure_worktree(self.checkout, "gh-1", "main")
        write(path / "a.txt", "x\n")
        gitops.commit_files(path, ["a.txt"], "a")
        self.assertTrue(gitops.push(path, "gh-1").ok)
        cp = subprocess.run(["git", "-C", str(path), "push", "origin", "gh-1:main"], capture_output=True, text=True)
        self.assertNotEqual(cp.returncode, 0)
        self.assertIn("sdlc push guard", cp.stderr)


class NeedsHumanTriageTest(FactoryTestCase):
    def test_a_product_call_goes_to_the_operator_and_a_reply_retriages(self):
        checkout, _ = make_repo(self.tmp)
        config = stub_config(checkout)
        tracker = LocalTracker(self.tmp / "issues", operator="eunho", name="app")
        tracker.create_issue("Paid tier", "Add a paid tier.", ["factory"], author="alice")
        scenario = self.tmp / "scenario.json"
        scenario.write_text(json.dumps({"triage": [
            {"decision": {"decision": "needs-human", "why": "Pricing is a product call.",
                          "questions": ["Charge per seat or flat? Recommended: flat."]}},
            {"decision": {"decision": "accept", "risk": "low", "scope": "Flat price tier.", "why": "Decided.",
                          "category": "enhancement", "verified": "No tier exists today.", "where": "billing"}}]}))
        os.environ["STUB_SCENARIO"] = str(scenario)
        outcome = triage.triage_issue(config, "app", 1, tracker, timeout_s=60)
        self.assertEqual(outcome.kind, "needs-human")
        self.assertIn("ready-for-human", tracker.get_issue(1).labels)
        self.assertTrue(tracker.comments(1)[-1].body.startswith("<!-- factory:triage needs-human local-1 1 -->"))
        self.assertTrue(triage.awaiting_reply(tracker.get_issue(1), tracker.comments(1), "eunho", []))
        self.assertEqual([e["event"] for e in events.read() if e["event"] == "needs-you"], ["needs-you"])
        tracker.add_comment(1, "eunho", "Flat.")
        self.assertFalse(triage.awaiting_reply(tracker.get_issue(1), tracker.comments(1), "eunho", []))
        outcome = triage.triage_issue(config, "app", 1, tracker, timeout_s=60)
        self.assertEqual(outcome.kind, "accepted", outcome.detail)
        labels = tracker.get_issue(1).labels
        self.assertIn("in-progress", labels)
        self.assertNotIn("ready-for-human", labels)
        body = tracker.comments(1)[-1].body
        self.assertIn("- Category: enhancement", body)
        self.assertIn("- Verified: No tier exists today.", body)
        self.assertIn("- Where it lives: billing", body)


class LogsCommandTest(FactoryTestCase):
    def test_logs_prints_the_latest_run_rendered(self):
        checkout, _ = make_repo(self.tmp)
        cfg.save_user_config({"projects": {"app": {"repo": "o/app", "path": str(checkout), "tracker": "local"}}})
        directory = cfg.ticket_log_dir("app", "local-1")
        write(directory / "1-define.log", "old run\n")
        write(directory / "2-build.log", json.dumps(
            {"type": "assistant", "message": {"content": [{"type": "text", "text": "building"}]}}) + "\n")
        code, out, _ = run_cli("logs", "app", "1")
        self.assertEqual(code, 0)
        self.assertIn("2-build.log", out)
        self.assertIn("building", out)
        self.assertNotIn("old run", out)
        code, out, _ = run_cli("logs", "app", "1", "--step", "define", "--raw")
        self.assertIn("old run", out)
        code, out, _ = run_cli("logs", "app", "1", "--list")
        self.assertEqual(len(out.splitlines()), 2)
        code, _, err = run_cli("logs", "app", "9")
        self.assertEqual(code, 1)
        self.assertIn("no logs", err)


class EdgeCaseTest(FactoryTestCase):
    def test_state_label_changes_only_what_differs(self):
        from factory.runner import set_state_label
        tracker = LocalTracker(self.tmp / "issues", operator="eunho", name="app")
        tracker.create_issue("x", "b", ["factory", "needs-info", "ready-for-human"], author="a")
        labels = cfg.load_defaults()["labels"]
        calls = []
        real_add, real_remove = tracker.add_labels, tracker.remove_labels
        tracker.add_labels = lambda n, l: (calls.append(("add", list(l))), real_add(n, l))
        tracker.remove_labels = lambda n, l: (calls.append(("remove", list(l))), real_remove(n, l))
        set_state_label(tracker, 1, labels, "running")
        self.assertEqual(calls, [("add", ["in-progress"]), ("remove", ["needs-info", "ready-for-human"])])
        calls.clear()
        set_state_label(tracker, 1, labels, "running")
        self.assertEqual(calls, [])
        set_state_label(tracker, 1, labels, None)
        self.assertEqual(tracker.get_issue(1).labels, ["factory"])

    def test_a_queued_proposal_loses_the_proposed_label_on_any_state_change(self):
        from factory.runner import set_state_label
        tracker = LocalTracker(self.tmp / "issues", operator="eunho", name="app")
        labels = cfg.load_defaults()["labels"]
        for state in ("running", "needs_you", "needs_info", None):
            number = tracker.create_issue("x", "b", ["factory", "factory:proposed"], author="a").number
            set_state_label(tracker, number, labels, state)
            have = tracker.get_issue(number).labels
            self.assertNotIn("factory:proposed", have, state)
            self.assertIn("factory", have)

    def test_a_cut_stream_is_never_a_provider_wait(self):
        stream = "\n".join([json.dumps({"type": "system", "subtype": "init"}),
                            json.dumps({"type": "user", "message": {"content": [
                                {"type": "tool_result", "content": "HTTP 429 quota exceeded in the test fixture"}]}})])
        self.assertEqual(agents.parse_claude_json(stream).error_text, "")
        self.assertFalse(agents.is_rate_limited(agents.parse_claude_json(stream).error_text))

    def test_the_wrapper_runs_the_factorys_code_even_in_a_repo_with_a_factory_package(self):
        fake = write(self.tmp / "hc", '#!/bin/sh\nwhile [ "$1" != "--" ]; do shift; done\nshift\nexec "$@"\n')
        fake.chmod(0o755)
        work = self.tmp / "project"
        write(work / "factory" / "__init__.py", "raise SystemExit('the project package ran')\n")
        write(work / "factory" / "__main__.py", "raise SystemExit('the project package ran')\n")
        how = launch.Launch(mode="hc", name="t", hc=str(fake))
        result = launch.run(["sh", "-c", "echo ran"], cwd=work, timeout_s=30, log_path=self.tmp / "l" / "1-x.log",
                            launch=how)
        self.assertEqual((result.exit_code, result.stdout), (0, "ran\n"))

    def test_needs_info_on_the_operators_own_issue_pings_the_operator(self):
        checkout, _ = make_repo(self.tmp)
        config = stub_config(checkout)
        tracker = LocalTracker(self.tmp / "issues", operator="eunho", name="app")
        tracker.create_issue("Mine", "b", ["factory"], author="eunho")
        tracker.create_issue("Theirs", "b", ["factory"], author="alice")
        scenario = self.tmp / "scenario.json"
        ask = {"decision": {"decision": "needs-info", "why": "w", "questions": ["Which page?"]}}
        scenario.write_text(json.dumps({"triage": [ask, ask]}))
        os.environ["STUB_SCENARIO"] = str(scenario)
        triage.triage_issue(config, "app", 1, tracker, timeout_s=60)
        triage.triage_issue(config, "app", 2, tracker, timeout_s=60)
        pinged = [e["ticket"] for e in events.read() if e["event"] == "needs-you"]
        self.assertEqual(pinged, ["local-1"])
        self.assertEqual(triage.blocking_issues(["#12 first", "GH-3", "after issue 7", "#12 again", "none"]),
                         [12, 3, 7])
