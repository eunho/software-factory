import json
import subprocess
import sys
import textwrap

from helpers import ROOT, FactoryTestCase

from factory import ledger


def rec(at, project="app", ticket="gh-1", kind="run", step="build", cost=1.0, **extra):
    return {"at": at, "project": project, "ticket": ticket, "kind": kind, "step": step, "cost_usd": cost,
            "duration_s": 60, **extra}


class LedgerTest(FactoryTestCase):
    def test_append_fills_defaults_and_reads_back(self):
        written = ledger.append({"project": "app", "ticket": "gh-1", "kind": "event", "note": "hello"})
        self.assertEqual(written["host"], "testhost")
        self.assertTrue(written["at"].endswith("Z"))
        path = self.home / "ledger" / "app.jsonl"
        self.assertEqual(json.loads(path.read_text()), written)
        self.assertEqual(ledger.read_records("app"), [written])
        self.assertEqual(ledger.read_records(), [written])
        with self.assertRaises(ValueError):
            ledger.append({"kind": "event"})

    def test_malformed_lines_are_skipped(self):
        ledger.append(rec("2026-11-12T10:00:00Z"))
        with open(self.home / "ledger" / "app.jsonl", "a") as fh:
            fh.write("{broken\n")
        ledger.append(rec("2026-11-12T11:00:00Z"))
        with self.assertLogs("factory.ledger", "WARNING"):
            self.assertEqual(len(ledger.read_records("app")), 2)

    def test_concurrent_writers(self):
        script = textwrap.dedent(f"""
            import sys
            sys.path.insert(0, {str(ROOT)!r})
            from factory import ledger
            for i in range(50):
                ledger.append({{"project": "app", "ticket": "gh-" + sys.argv[1], "kind": "event", "note": "x" * 2000}})
        """)
        procs = [subprocess.Popen([sys.executable, "-c", script, str(n)]) for n in range(4)]
        for proc in procs:
            self.assertEqual(proc.wait(timeout=60), 0)
        records = ledger.read_records("app")
        self.assertEqual(len(records), 200)

    def test_summaries(self):
        records = [
            rec("2026-11-11T23:30:00Z", cost=1.0),
            rec("2026-11-12T00:30:00Z", cost=2.0),
            rec("2026-11-12T01:00:00Z", ticket="gh-2", cost=0.5),
            rec("2026-11-12T02:00:00Z", project="web", ticket="gh-7", cost=4.0),
            rec("2026-11-12T03:00:00Z", kind="gate", step="gate", cost=0.0),
        ]
        self.assertEqual(ledger.cost_by_ticket(records),
                         {("app", "gh-1"): 3.0, ("app", "gh-2"): 0.5, ("web", "gh-7"): 4.0})
        self.assertEqual(ledger.cost_by_project_day(records),
                         {("app", "2026-11-11"): 1.0, ("app", "2026-11-12"): 2.5, ("web", "2026-11-12"): 4.0})
        self.assertEqual(ledger.cost_by_day(records), {"2026-11-11": 1.0, "2026-11-12": 6.5})
        self.assertEqual(ledger.ticket_cost(records, "app", "gh-1"), 3.0)
        self.assertEqual(ledger.day_cost(records, "2026-11-12"), 6.5)
        self.assertEqual(ledger.day_cost(records, "2026-11-12", project="app"), 2.5)
        steps = ledger.ticket_steps(records, "app", "gh-1")
        self.assertEqual(len(steps), 2)
        self.assertEqual(set(steps[0]), {"step", "agent", "model", "effort", "result", "cost_usd", "duration_s",
                                         "at", "host"})
        self.assertEqual(len(ledger.ticket_steps(records, "app", "gh-1", include_gates=True)), 3)
        self.assertEqual(ledger.last_record(records, project="app", kind="run")["ticket"], "gh-2")
        self.assertIsNone(ledger.last_record(records, project="nope"))
        # 23:30 on the 11th to 03:01 on the 12th
        self.assertEqual(ledger.ticket_elapsed_s(records, "app", "gh-1"), 3.5 * 3600 + 60)
