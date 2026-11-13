import json
import re

from helpers import ROOT, FactoryTestCase, write

from factory import config as cfg


class DefaultsTest(FactoryTestCase):
    def test_defaults_match_design(self):
        design = (ROOT / "docs" / "DESIGN.md").read_text()
        section = design.split("## Configuration", 1)[1]
        block = re.search(r"```json\n(.*?)```", section, re.S).group(1)
        self.assertEqual(json.loads(block), cfg.load_defaults())

    def test_paths_follow_factory_home(self):
        self.assertEqual(cfg.factory_home(), self.home)
        self.assertEqual(cfg.ledger_dir(), self.home / "ledger")
        self.assertEqual(cfg.logs_dir(), self.home / "logs")
        self.assertEqual(cfg.state_dir(), self.home / "state")
        self.assertEqual(cfg.ticket_log_dir("p", "gh-1"), self.home / "logs" / "p" / "gh-1")


class MergeTest(FactoryTestCase):
    def test_deep_merge_objects_merge_lists_replace(self):
        base = {"a": {"x": 1, "y": [1, 2]}, "b": 1}
        merged = cfg.deep_merge(base, {"a": {"y": [3], "z": 2}, "c": None})
        self.assertEqual(merged, {"a": {"x": 1, "y": [3], "z": 2}, "b": 1, "c": None})
        self.assertEqual(base["a"]["y"], [1, 2])

    def test_user_config_and_overrides(self):
        write(self.home / "config.json", json.dumps({
            "limits": {"ticket_budget_usd": 5},
            "protected_paths": ["only/this"],
            "projects": {"app": {"repo": "o/app", "path": "~/code/app", "steps": {"build": {"effort": "high"}},
                                 "limits": {"day_budget_usd": 7}}},
        }))
        config = cfg.load_config({"poll_seconds": 5})
        self.assertEqual(config["limits"]["ticket_budget_usd"], 5)
        self.assertEqual(config["limits"]["day_budget_usd"], 100)
        self.assertEqual(config["protected_paths"], ["only/this"])
        self.assertEqual(config["poll_seconds"], 5)
        eff = cfg.effective_config(config, "app", {"limits": {"day_budget_usd": 9}})
        self.assertEqual(eff["steps"]["build"]["effort"], "high")
        self.assertEqual(eff["steps"]["build"]["model"], "claude-opus-5-5")
        self.assertEqual(eff["limits"]["day_budget_usd"], 9)
        self.assertEqual(cfg.effective_config(config, "app")["limits"]["day_budget_usd"], 7)
        self.assertFalse(cfg.project_entry(config, "app")["path"].startswith("~"))
        self.assertTrue(str(cfg.project_path(config, "app")).endswith("/code/app"))

    def test_unknown_project(self):
        with self.assertRaises(cfg.ConfigError):
            cfg.project_entry(cfg.load_config(), "nope")

    def test_bad_user_config(self):
        write(self.home / "config.json", "{not json")
        with self.assertRaises(cfg.ConfigError):
            cfg.load_config()

    def test_save_user_config_round_trip(self):
        cfg.save_user_config({"projects": {"x": {"repo": "o/x"}}})
        self.assertEqual(cfg.load_user_config()["projects"]["x"]["repo"], "o/x")


class ResolveStepTest(FactoryTestCase):
    def setUp(self):
        super().setUp()
        self.config = cfg.load_config()

    def test_medium_uses_steps(self):
        c = cfg.resolve_step(self.config, None, "build", "medium", 1)
        self.assertEqual(c.as_dict(), {"agent": "claude", "model": "claude-opus-5-5", "effort": "medium",
                                       "family": "anthropic"})

    def test_unknown_or_missing_risk_is_medium(self):
        for risk in (None, "", "extreme"):
            self.assertEqual(cfg.resolve_step(self.config, None, "build", risk, 1),
                             cfg.resolve_step(self.config, None, "build", "medium", 1))

    def test_risk_overrides(self):
        self.assertEqual(cfg.resolve_step(self.config, None, "build", "low", 1).model, "claude-sonnet-5-5")
        self.assertEqual(cfg.resolve_step(self.config, None, "define", "low", 1).model, "claude-opus-5-5")
        self.assertEqual(cfg.resolve_step(self.config, None, "review", "high", 1).effort, "xhigh")
        self.assertEqual(cfg.resolve_step(self.config, None, "verify", "high", 1).effort, "high")

    def test_project_steps_and_risk_overrides(self):
        config = cfg.deep_merge(self.config, {"projects": {"p": {
            "path": "/tmp/p",
            "steps": {"build": {"model": "claude-fable-5-2"}},
            "risk_overrides": {"low": {"build": {"effort": "low"}}},
        }}})
        medium = cfg.resolve_step(config, "p", "build", "medium", 1)
        self.assertEqual((medium.model, medium.effort), ("claude-fable-5-2", "medium"))
        low = cfg.resolve_step(config, "p", "build", "low", 1)
        # global risk override (model) applies after the project's step; the project's risk override after that
        self.assertEqual((low.model, low.effort), ("claude-sonnet-5-5", "low"))

    def test_escalation_by_attempt(self):
        a2 = cfg.resolve_step(self.config, None, "build", "medium", 2)
        self.assertEqual((a2.model, a2.effort), ("claude-opus-5-5", "high"))
        a3 = cfg.resolve_step(self.config, None, "build", "medium", 3)
        self.assertEqual((a3.model, a3.effort), ("claude-fable-5-2", "high"))
        a5 = cfg.resolve_step(self.config, None, "build", "medium", 5)
        self.assertEqual((a5.model, a5.effort), ("claude-fable-5-2", "high"))

    def test_ladder_tops_and_off_ladder_values_stay(self):
        review = cfg.resolve_step(self.config, None, "review", "high", 3)
        self.assertEqual((review.model, review.effort), ("gpt-6.1-sol", "xhigh"))
        define = cfg.resolve_step(self.config, None, "define", "medium", 3)
        self.assertEqual(define.model, "claude-fable-5-2")
        config = cfg.deep_merge(self.config, {"steps": {"build": {"model": "custom", "effort": "weird"}}})
        odd = cfg.resolve_step(config, None, "build", "medium", 3)
        self.assertEqual((odd.model, odd.effort), ("custom", "weird"))

    def test_unknown_agent_or_step(self):
        config = cfg.deep_merge(self.config, {"steps": {"build": {"agent": "ghost"}}})
        with self.assertRaises(cfg.ConfigError):
            cfg.resolve_step(config, None, "build", "medium", 1)
        with self.assertRaises(cfg.ConfigError):
            cfg.resolve_step(self.config, None, "deploy", "medium", 1)


class FamilySplitTest(FactoryTestCase):
    def test_defaults_pass(self):
        self.assertEqual(cfg.check_family_split(cfg.load_config()), [])

    def test_violation_is_an_error(self):
        config = cfg.deep_merge(cfg.load_config(), {"steps": {"review": {"agent": "claude"}}})
        with self.assertRaises(cfg.FamilySplitError) as ctx:
            cfg.check_family_split(config)
        self.assertTrue(all("review" in p for p in ctx.exception.problems))
        self.assertEqual(len(ctx.exception.problems), 3)  # low, medium, high

    def test_violation_in_one_risk_level_of_a_project(self):
        config = cfg.deep_merge(cfg.load_config(), {"projects": {"p": {
            "path": "/tmp/p", "risk_overrides": {"high": {"verify": {"agent": "claude"}}}}}})
        with self.assertRaises(cfg.FamilySplitError) as ctx:
            cfg.check_family_split(config)
        self.assertEqual(len(ctx.exception.problems), 1)
        self.assertIn("project p, risk high: verify", ctx.exception.problems[0])

    def test_warn_mode_returns_problems(self):
        config = cfg.deep_merge(cfg.load_config(), {"family_split": "warn", "steps": {"verify": {"agent": "claude"}}})
        with self.assertLogs("factory.config", "WARNING"):
            problems = cfg.check_family_split(config)
        self.assertEqual(len(problems), 3)
