import json

from test_runner import RunnerTestCase

from factory import answers, events, ledger
from factory.runner import file_followups

AUTO = {"autonomy": {"answers": "auto"}}


class ParseVerdictTest(RunnerTestCase):
    def test_parse_and_the_rule(self):
        text = 'Here:\n```json\n' + json.dumps({"answers": [
            {"id": "q1", "important": False, "confidence": "high", "why": "fine"},
            {"id": "q2", "important": True, "confidence": "low", "why": "unsure"},
            {"id": "q3", "important": False, "confidence": "high", "person_only": True, "why": "needs a login"},
            {"id": "q4", "important": True, "confidence": "medium", "why": "ok"},
            {"id": "q5", "important": True, "confidence": "high", "why": "the agent wanted to ask; the rule says no"},
        ]}) + "\n```"
        entries = answers.parse_verdict(text, ["q1", "q2", "q3", "q4", "q5"])
        self.assertEqual([answers.needs_human(e) for e in entries], [False, True, True, False, False])
        with self.assertRaisesRegex(answers.AnswerError, "no answer for q9"):
            answers.parse_verdict(text, ["q1", "q9"])
        for bad in ("nothing here", '{"answers": [{"id": "q1", "important": true, "confidence": "sure"}]}',
                    '{"answers": [{"id": "q1", "important": "yes", "confidence": "high"}]}',
                    '{"answers": [{"id": "q1", "confidence": "high", "person_only": "no"}]}'):
            with self.assertRaises(answers.AnswerError):
                answers.parse_verdict(bad, ["q1"])

    def test_settings_defaults(self):
        self.assertEqual(answers.settings({}), {"answers": "auto", "human_risks": ["high"],
                                                "max_answers_per_phase": 3})
        self.assertEqual(answers.settings({"autonomy": {"answers": "bogus"}})["answers"], "human")


class AnswerStepTest(RunnerTestCase):
    def setUp(self):
        super().setUp()
        self.config["autonomy"]["answers"] = "auto"
        self.tracker.set_pr("local-1", merged=True, number=7, url="https://example.test/pr/7")

    def test_the_factory_answers_and_the_ticket_runs_to_done_without_a_person(self):
        outcome = self.advance()
        self.assertEqual(outcome.kind, "done", outcome.line())
        self.assertEqual(self.sequence(outcome)[:3], ["define blocked", "answer answered", "define pass"])
        text = self.origin_file("answers.md")
        self.assertIn("## The factory, for the operator (stub-a m-1)", text)
        self.assertRegex(text, r"<!-- factory:answered define \d+ -->\n\napproved\n\n- q1: CSV \(Easy to change later\.\)")
        bodies = [c.body for c in self.tracker.comments(1)]
        answered = [b for b in bodies if "factory:answered define" in b]
        self.assertEqual(len(answered), 1)
        self.assertIn("**The factory answered for you**", answered[0])
        self.assertFalse(any("factory:block" in b for b in bodies))
        labels = self.tracker.get_issue(1).labels
        self.assertNotIn("ready-for-human", labels)
        self.assertNotIn("in-progress", labels)
        self.assertIn("factory:done", labels)
        record = ledger.filter_records(ledger.read_records("app"), kind="answer")[0]
        self.assertEqual((record["result"], record["step"], record["phase"], record["agent"]),
                         ("answered", "answer", "define", "stub-a"))
        kinds = [e["event"] for e in events.read()]
        self.assertIn("answered", kinds)
        self.assertNotIn("needs-you", kinds)
        self.assertEqual(kinds[-1], "done")
        # The answer prompt names files only.
        call = next(c for c in self.calls() if c["phase"] == "answer")
        self.assertNotIn("Export CSV or JSON", call["prompt"])
        self.assertIn("docs/sdlc/local-1/status.json", call["prompt"])

    def test_an_important_low_confidence_question_goes_to_the_person_with_the_factorys_view(self):
        self.set_scenario({"answer": [{"rating": {"important": True, "confidence": "low", "why": "Hard to undo."}}]})
        outcome = self.advance()
        self.assertEqual((outcome.kind, outcome.reason), ("parked", "spec-approval"))
        self.assertEqual(self.sequence(outcome), ["define blocked", "answer human"])
        body = self.tracker.comments(1)[-1].body
        self.assertIn("factory:block define", body)
        self.assertIn("The factory's view: needs you (important, confidence low). Hard to undo.", body)
        self.assertIn("Why a person: product choice", body)
        self.assertIn("ready-for-human", self.tracker.get_issue(1).labels)
        self.assertIsNone(self.origin_file("answers.md"))
        needs = [e for e in events.read() if e["event"] == "needs-you"]
        self.assertEqual(len(needs), 1)
        self.assertIn("spec-approval, 1 question", needs[0]["message"])
        self.assertNotIn("Export", needs[0]["message"])  # no issue or question text in a ping

        # Looking again runs no second answer agent and pings no second time.
        again = self.advance()
        self.assertEqual((again.kind, again.steps), ("parked", []))
        self.assertEqual(len([c for c in self.calls() if c["phase"] == "answer"]), 1)
        self.assertEqual(len([e for e in events.read() if e["event"] == "needs-you"]), 1)

        # The person's reply still carries it on.
        self.tracker.add_comment(1, "eunho", "approved")
        self.assertEqual(self.advance().kind, "done")

    def test_a_high_risk_ticket_is_never_answered_for_the_person(self):
        self.advance(max_steps=0)  # creates the worktree
        path = self.ticket.worktree / self.ticket.dir_rel / "factory.json"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps({"risk": "high", "owner_host": "testhost"}))
        outcome = self.advance()
        self.assertEqual((outcome.kind, outcome.reason), ("parked", "spec-approval"))
        self.assertEqual(self.sequence(outcome), ["define blocked"])
        self.assertIn("rated high risk", self.tracker.comments(1)[-1].body)
        self.assertEqual([c for c in self.calls() if c["phase"] == "answer"], [])

    def test_a_spec_without_questions_is_approved_by_policy_without_an_agent(self):
        self.set_scenario({"define": [{"status": "blocked", "questions": [],
                                       "write": {"docs/sdlc/local-1/spec.md": "# spec\n"}}]})
        outcome = self.advance()
        self.assertEqual(outcome.kind, "done", outcome.line())
        self.assertEqual([c for c in self.calls() if c["phase"] == "answer"], [])
        self.assertIn("No open questions: the spec is approved as written.", self.origin_file("answers.md"))
        self.assertIn("(policy)", self.origin_file("answers.md"))
        record = ledger.filter_records(ledger.read_records("app"), kind="answer")[0]
        self.assertEqual((record["result"], record["agent"], record["cost_usd"]), ("answered", None, 0.0))

    def test_a_block_with_no_question_and_no_spec_goes_to_the_person(self):
        self.set_scenario({"define": [{"status": "blocked", "questions": []}]})
        outcome = self.advance()
        self.assertEqual((outcome.kind, outcome.reason), ("parked", "spec-approval"))
        self.assertIn("without a question the factory could answer", self.tracker.comments(1)[-1].body)

    def test_a_broken_answer_goes_to_the_person(self):
        self.set_scenario({"answer": [{"raw": "I approve."}]})
        outcome = self.advance()
        self.assertEqual((outcome.kind, outcome.reason), ("parked", "spec-approval"))
        self.assertIn("gave no usable verdict", self.tracker.comments(1)[-1].body)

    def test_the_cap_stops_a_phase_that_keeps_asking(self):
        self.config["autonomy"]["max_answers_per_phase"] = 2
        self.set_scenario({"define": [{"status": "blocked"}] * 5})
        outcome = self.advance()
        self.assertEqual((outcome.kind, outcome.reason), ("parked", "spec-approval"))
        self.assertEqual(self.sequence(outcome).count("answer answered"), 2)
        self.assertIn("already answered 2 times in define", self.tracker.comments(1)[-1].body)

    def test_a_reply_after_the_factorys_answer_reaches_the_next_run(self):
        self.assertEqual(self.advance(max_steps=2).kind, "stepped")  # define, answered, define pass
        self.tracker.add_comment(1, "eunho", "Actually use JSON, not CSV.")
        self.advance(max_steps=1)
        self.assertIn("Actually use JSON, not CSV.", self.origin_file("answers.md"))

    def test_the_same_family_as_the_asker_is_avoided(self):
        self.config["steps"]["answer"] = {"agent": "stub-a", "model": "m-1", "effort": "medium"}
        self.config["steps"]["triage"] = {"agent": "stub-b", "model": "m-9", "effort": "low"}
        self.assertEqual(answers.choose_agent(self.config, None, "fam-a").agent, "stub-b")
        self.assertEqual(answers.choose_agent(self.config, None, "fam-b").agent, "stub-a")
        self.assertEqual(answers.choose_agent(self.config, None, None).agent, "stub-a")


class FollowupChainTest(RunnerTestCase):
    def test_a_followup_of_a_followup_is_only_proposed(self):
        self.config["followups"] = "execute"
        first = file_followups(self.ticket, self.tracker, self.config, ["Do more"])
        self.assertIn("factory", self.tracker.get_issue(first[0]).labels)
        body = self.tracker.get_issue(first[0]).body
        self.ticket.issue, self.ticket.ticket_id = first[0], f"local-{first[0]}"
        second = file_followups(self.ticket, self.tracker, self.config, ["And more"], parent_body=body)
        labels = self.tracker.get_issue(second[0]).labels
        self.assertEqual(labels, ["factory:proposed"])
