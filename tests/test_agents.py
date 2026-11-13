import sys
import time

from helpers import FIXTURES, FactoryTestCase

from factory import agents
from factory import config as cfg

PRICES = {"gpt-6.1-sol": {"input": 2.0, "cached_input": 0.2, "output": 10.0}}


def py_agent(code: str, output: str = "text") -> dict:
    """An agent whose command runs a Python snippet (the prompt arrives as the last argument)."""
    return {"family": "test", "cmd": [sys.executable, "-c", code], "skill_prefix": "/", "output": output}


class CommandAndPromptTest(FactoryTestCase):
    def setUp(self):
        super().setUp()
        self.config = cfg.load_config()

    def test_build_command_substitutes_and_appends_prompt(self):
        argv = agents.build_command(self.config["agents"]["codex"], "gpt-6.1-sol", "high", "PROMPT")
        self.assertEqual(argv, ["codex", "exec", "-m", "gpt-6.1-sol", "-c", "model_reasoning_effort=high",
                                "--dangerously-bypass-approvals-and-sandbox", "--json", "PROMPT"])
        argv = agents.build_command(self.config["agents"]["claude"], "claude-opus-5-5", "medium", "P")
        self.assertEqual(argv[:6], ["claude", "-p", "--model", "claude-opus-5-5", "--effort", "medium"])
        self.assertEqual(argv[-1], "P")

    def test_skill_invocation(self):
        self.assertEqual(agents.skill_invocation(self.config["agents"]["claude"], "build", "GH-12"), "/sdlc-build GH-12")
        self.assertEqual(agents.skill_invocation(self.config["agents"]["codex"], "verify", "GH-12", takeover=True),
                         "$sdlc-verify GH-12 takeover")

    def test_phase_prompt(self):
        prompt = agents.phase_prompt(self.config["agents"]["claude"], "build", ticket_ref="GH-12", ticket_id="gh-12",
                                     issue_description="GitHub issue #12 of owner/name", queue_label="factory")
        lines = prompt.splitlines()
        self.assertEqual(lines[0], "/sdlc-build GH-12")
        self.assertEqual(lines[1], "")
        self.assertEqual(lines[2], "Ticket GH-12 is GitHub issue #12 of owner/name. Ticket id and branch: gh-12.")
        self.assertIn("never invoke\nsdlc-orchestrate", prompt)
        self.assertIn("including the claim and the final push of status.json", prompt)
        self.assertTrue(prompt.rstrip().endswith("The label for agent-ready tickets in this tracker is `factory`."))
        takeover = agents.phase_prompt(self.config["agents"]["codex"], "build", ticket_ref="GH-12",
                                       ticket_id="gh-12", issue_description="x", queue_label="q", takeover=True)
        self.assertEqual(takeover.splitlines()[0], "$sdlc-build GH-12 takeover")


class ParseTest(FactoryTestCase):
    def test_claude_json(self):
        parsed = agents.parse_claude_json((FIXTURES / "claude_ok.json").read_text())
        self.assertAlmostEqual(parsed.cost_usd, 1.2345)
        self.assertFalse(parsed.is_error)
        self.assertEqual(parsed.final_message, "build pass - docs/sdlc/gh-12/build.md")

    def test_claude_json_error(self):
        parsed = agents.parse_claude_json((FIXTURES / "claude_error.json").read_text())
        self.assertTrue(parsed.is_error)
        self.assertAlmostEqual(parsed.cost_usd, 0.02)

    def test_claude_json_with_noise_and_garbage(self):
        noisy = "warning: something\n" + (FIXTURES / "claude_ok.json").read_text()
        self.assertAlmostEqual(agents.parse_claude_json(noisy).cost_usd, 1.2345)
        garbage = agents.parse_claude_json("not json at all")
        self.assertEqual(garbage.cost_usd, 0.0)
        self.assertIn("not json", garbage.error_text)

    def test_codex_jsonl_sums_and_prices_usage(self):
        parsed = agents.parse_codex_jsonl((FIXTURES / "codex_ok.jsonl").read_text(), "gpt-6.1-sol", PRICES)
        self.assertEqual(parsed.usage, {"input_tokens": 1_500_000, "cached_input_tokens": 900_000,
                                        "output_tokens": 50_000})
        # 600k uncached * $2 + 900k cached * $0.2 + 50k out * $10, per million
        self.assertAlmostEqual(parsed.cost_usd, 1.2 + 0.18 + 0.5)
        self.assertEqual(parsed.final_message, "verify pass - docs/sdlc/gh-12/verify.md")
        self.assertFalse(parsed.is_error)

    def test_codex_unknown_price_is_zero(self):
        with self.assertLogs("factory.agents", "WARNING"):
            parsed = agents.parse_codex_jsonl((FIXTURES / "codex_ok.jsonl").read_text(), "mystery", PRICES)
        self.assertEqual(parsed.cost_usd, 0.0)

    def test_codex_failure(self):
        parsed = agents.parse_codex_jsonl((FIXTURES / "codex_ratelimit.jsonl").read_text(), "gpt-6.1-sol", PRICES)
        self.assertTrue(parsed.is_error)
        self.assertIn("usage limit", parsed.error_text)

    def test_rate_limit_patterns(self):
        for text in ("Rate limit exceeded", "rate_limit_error", "usage limit reached", "Overloaded",
                     "HTTP 429", "quota exhausted"):
            self.assertTrue(agents.is_rate_limited(text), text)
        for text in ("all good", "line 4290 of file", "error 1429x"):
            self.assertFalse(agents.is_rate_limited(text), text)


class RunAgentTest(FactoryTestCase):
    def run_agent(self, agent: dict, timeout_s: float = 30, model: str = "gpt-6.1-sol"):
        return agents.run_agent(agent, model, "medium", "/sdlc-build GH-1", cwd=self.tmp,
                                log_path=self.tmp / "logs" / "1-build.log", timeout_s=timeout_s, prices=PRICES)

    def test_success_and_log_tee(self):
        code = ("import sys; print(open(sys.argv[1]).read()); "
                "print('to stderr', file=sys.stderr); assert sys.argv[-1] == '/sdlc-build GH-1'")
        agent = py_agent(code, "claude-json")
        agent["cmd"].append(str(FIXTURES / "claude_ok.json"))
        result = self.run_agent(agent)
        self.assertEqual(result.exit_code, 0)
        self.assertFalse(result.failed)
        self.assertAlmostEqual(result.cost_usd, 1.2345)
        log = (self.tmp / "logs" / "1-build.log").read_text()
        self.assertIn("total_cost_usd", log)
        self.assertIn("to stderr", log)

    def test_stdin_is_dev_null(self):
        result = self.run_agent(py_agent("import sys; data = sys.stdin.read(); print(repr(data))"), timeout_s=10)
        self.assertFalse(result.timed_out)
        self.assertEqual(result.final_message, "''")

    def test_codex_cost_from_process(self):
        agent = py_agent("import sys; sys.stdout.write(open(sys.argv[1]).read())", "codex-jsonl")
        agent["cmd"].append(str(FIXTURES / "codex_ok.jsonl"))
        result = self.run_agent(agent)
        self.assertAlmostEqual(result.cost_usd, 1.88)
        self.assertEqual(result.final_message, "verify pass - docs/sdlc/gh-12/verify.md")

    def test_provider_wait_on_failed_run(self):
        agent = py_agent("import sys; print('API Error: rate limit exceeded', file=sys.stderr); sys.exit(1)")
        result = self.run_agent(agent)
        self.assertTrue(result.failed)
        self.assertTrue(result.provider_wait)
        self.assertFalse(result.env_failure)

    def test_codex_rate_limit_events(self):
        agent = py_agent("import sys; sys.stdout.write(open(sys.argv[1]).read()); sys.exit(1)", "codex-jsonl")
        agent["cmd"].append(str(FIXTURES / "codex_ratelimit.jsonl"))
        self.assertTrue(self.run_agent(agent).provider_wait)

    def test_no_provider_wait_on_success_or_in_tool_output(self):
        ok = py_agent("print('429 rate limit mentioned in passing')")
        self.assertFalse(self.run_agent(ok).provider_wait)
        # A failed codex run whose transcript mentions 429 only inside command output is not a provider wait.
        agent = py_agent("import sys; sys.stdout.write(open(sys.argv[1]).read()); sys.exit(1)", "codex-jsonl")
        agent["cmd"].append(str(FIXTURES / "codex_ok.jsonl"))
        self.assertFalse(self.run_agent(agent).provider_wait)

    def test_timeout_kills_process_group(self):
        marker = self.tmp / "grandchild-alive"
        grandchild = self.tmp / "grandchild.py"
        grandchild.write_text(f"import time\ntime.sleep(4)\nopen({str(marker)!r}, 'w').close()\n")
        code = (f"import subprocess, sys, time; subprocess.Popen([sys.executable, {str(grandchild)!r}]); "
                "time.sleep(60)")
        started = time.monotonic()
        with self.assertLogs("factory.proc", "WARNING"):
            result = self.run_agent(py_agent(code), timeout_s=1)
        self.assertTrue(result.timed_out)
        self.assertTrue(result.failed)
        self.assertFalse(result.provider_wait)
        self.assertLess(time.monotonic() - started, 15)
        time.sleep(4.5)
        self.assertFalse(marker.exists(), "the grandchild survived the group kill")

    def test_missing_binary_is_env_failure(self):
        agent = {"family": "x", "cmd": [str(self.tmp / "no-such-agent")], "output": "text"}
        result = self.run_agent(agent)
        self.assertTrue(result.env_failure)
        self.assertIsNone(result.exit_code)
        self.assertIn("cannot start", result.error)

    def test_cannot_exec_exit_code_is_env_failure(self):
        result = self.run_agent(py_agent("import sys; sys.exit(127)"))
        self.assertTrue(result.env_failure)
