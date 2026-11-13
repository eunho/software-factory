import json
import os
import stat
import sys
import textwrap

from helpers import FactoryTestCase, write

from factory import config as cfg
from factory.tracker import GitHubTracker, LocalTracker, TrackerError, make_tracker

FAKE_GH = textwrap.dedent("""\
    #!{python}
    import json, os, sys
    args = sys.argv[1:]
    stdin = sys.stdin.read()
    with open(os.environ["FAKE_GH_LOG"], "a") as fh:
        fh.write(json.dumps({{"args": args, "stdin": stdin}}) + "\\n")
    responses = json.load(open(os.environ["FAKE_GH_RESPONSES"]))
    method, path = args[2], args[3]
    key = method + " " + path
    if key not in responses:
        print("gh: Not Found (HTTP 404)", file=sys.stderr)
        sys.exit(1)
    out = responses[key]
    if isinstance(out, list) and "--paginate" in args:
        for page in out:
            print(json.dumps(page))
    else:
        print(json.dumps(out))
""")


class LocalTrackerTest(FactoryTestCase):
    def setUp(self):
        super().setUp()
        self.tracker = LocalTracker(self.tmp / "issues", operator="eunho", name="app")

    def test_ids(self):
        self.assertEqual(self.tracker.ticket_ref(3), "LOCAL-3")
        self.assertEqual(self.tracker.ticket_id(3), "local-3")
        self.assertEqual(self.tracker.issue_number("local-3"), 3)
        self.assertIsNone(self.tracker.issue_number("gh-3"))
        self.assertIn("issue #3 of app", self.tracker.describe(3))

    def test_issue_lifecycle(self):
        issue = self.tracker.create_issue("Export CSV", "Please add it", ["factory"], author="alice")
        self.assertEqual((issue.number, issue.author, issue.labels), (1, "alice", ["factory"]))
        second = self.tracker.create_issue("Other", "", [])
        self.assertEqual(second.number, 2)
        self.assertEqual([i.number for i in self.tracker.list_issues("factory")], [1])
        self.assertEqual(len(self.tracker.list_issues()), 2)
        self.tracker.add_labels(1, ["factory:running", "factory"])
        self.assertEqual(self.tracker.get_issue(1).labels, ["factory", "factory:running"])
        self.tracker.remove_labels(1, ["factory", "absent"])
        self.assertEqual(self.tracker.get_issue(1).labels, ["factory:running"])
        posted = self.tracker.comment(1, "hello")
        self.tracker.add_comment(1, "alice", "reply", created_at="2026-11-12T10:00:00Z")
        comments = self.tracker.comments(1)
        self.assertEqual([(c.author, c.body) for c in comments], [("eunho", "hello"), ("alice", "reply")])
        self.assertEqual(posted.id, comments[0].id)
        self.tracker.set_state(2, "closed")
        self.assertEqual([i.number for i in self.tracker.list_issues(state="open")], [1])
        self.assertEqual(len(self.tracker.list_issues(state="all")), 2)
        with self.assertRaises(TrackerError):
            self.tracker.get_issue(99)

    def test_prs_and_labels(self):
        self.assertIsNone(self.tracker.find_pr("local-1"))
        self.tracker.set_pr("local-1", merged=False, number=4, url="u")
        pr = self.tracker.find_pr("local-1")
        self.assertEqual((pr.number, pr.merged, pr.state), (4, False, "open"))
        self.tracker.set_pr("local-1", merged=True, number=4)
        self.assertTrue(self.tracker.find_pr("local-1").merged)
        self.tracker.ensure_labels(["factory", "factory:done"])
        self.tracker.ensure_labels(["factory"])
        self.assertEqual(self.tracker.labels(), ["factory", "factory:done"])

    def test_make_tracker(self):
        config = cfg.deep_merge(cfg.load_config(), {"projects": {
            "gh": {"repo": "o/gh", "path": "/tmp/x"},
            "loc": {"repo": "o/loc", "path": "/tmp/y", "tracker": "local"},
            "bad": {"path": "/tmp/z", "tracker": "jira"}}})
        self.assertIsInstance(make_tracker(config, "gh"), GitHubTracker)
        local = make_tracker(config, "loc")
        self.assertIsInstance(local, LocalTracker)
        self.assertEqual(local.directory, self.home / "issues" / "loc")
        with self.assertRaises(cfg.ConfigError):
            make_tracker(config, "bad")


class GitHubTrackerTest(FactoryTestCase):
    def setUp(self):
        super().setUp()
        self.gh = write(self.tmp / "bin" / "gh", FAKE_GH.format(python=sys.executable))
        self.gh.chmod(self.gh.stat().st_mode | stat.S_IEXEC)
        self.log = self.tmp / "gh.log"
        self.responses = self.tmp / "responses.json"
        os.environ["FAKE_GH_LOG"] = str(self.log)
        os.environ["FAKE_GH_RESPONSES"] = str(self.responses)
        self.tracker = GitHubTracker("owner/app", gh=str(self.gh))

    def respond(self, mapping):
        self.responses.write_text(json.dumps(mapping))

    def calls(self):
        return [json.loads(line) for line in self.log.read_text().splitlines()]

    def test_list_issues_filters_prs_and_paginates(self):
        issue = {"number": 12, "title": "Export", "body": "b", "user": {"login": "alice"},
                 "labels": [{"name": "factory"}], "state": "open", "html_url": "https://github.com/owner/app/issues/12",
                 "created_at": "2026-11-12T10:00:00Z", "updated_at": "2026-11-12T10:00:00Z"}
        pr = dict(issue, number=13, pull_request={})
        self.respond({"GET repos/owner/app/issues": [[issue, pr], [dict(issue, number=14)]]})
        issues = self.tracker.list_issues("factory")
        self.assertEqual([i.number for i in issues], [12, 14])
        self.assertEqual(issues[0].labels, ["factory"])
        args = self.calls()[0]["args"]
        self.assertIn("labels=factory", args)
        self.assertIn("--paginate", args)

    def test_writes_send_text_on_stdin_never_argv(self):
        hostile = "$(rm -rf ~); `echo pwned` \"quotes\" 'single'"
        self.respond({
            "POST repos/owner/app/issues/12/comments": {"id": 5, "user": {"login": "eunho"}, "body": hostile,
                                                        "created_at": "2026-11-12T10:00:00Z"},
            "POST repos/owner/app/issues": {"number": 20, "title": hostile, "body": hostile, "user": {"login": "eunho"},
                                            "labels": [{"name": "factory:proposed"}], "state": "open"},
            "POST repos/owner/app/issues/12/labels": [],
        })
        comment = self.tracker.comment(12, hostile)
        self.assertEqual((comment.id, comment.author), ("5", "eunho"))
        issue = self.tracker.create_issue(hostile, hostile, ["factory:proposed"])
        self.assertEqual(issue.number, 20)
        self.tracker.add_labels(12, ["factory:needs-you"])
        for call in self.calls():
            self.assertFalse(any(hostile in a for a in call["args"]), call["args"])
            self.assertIn("--input", call["args"])
        self.assertEqual(json.loads(self.calls()[0]["stdin"]), {"body": hostile})
        self.assertEqual(json.loads(self.calls()[2]["stdin"]), {"labels": ["factory:needs-you"]})

    def test_remove_label_encodes_and_ignores_404(self):
        self.respond({"DELETE repos/owner/app/issues/12/labels/factory%3Aneeds-you": []})
        self.tracker.remove_labels(12, ["factory:needs-you", "absent"])
        self.assertEqual(self.calls()[0]["args"][3], "repos/owner/app/issues/12/labels/factory%3Aneeds-you")

    def test_comments_operator_and_pr(self):
        self.respond({
            "GET repos/owner/app/issues/12/comments": [[
                {"id": 1, "user": {"login": "alice"}, "body": "hi", "created_at": "2026-11-12T10:00:00Z"}]],
            "GET user": {"login": "eunho"},
            "GET repos/owner/app/pulls": [
                {"number": 3, "html_url": "u3", "state": "closed", "merged_at": None, "created_at": "2026-11-10T00:00:00Z",
                 "head": {"ref": "gh-12"}},
                {"number": 4, "html_url": "u4", "state": "closed", "merged_at": "2026-11-12T00:00:00Z",
                 "created_at": "2026-11-11T00:00:00Z", "head": {"ref": "gh-12"}}],
        })
        self.assertEqual([(c.id, c.author) for c in self.tracker.comments(12)], [("1", "alice")])
        self.assertEqual(self.tracker.operator(), "eunho")
        self.assertEqual(self.tracker.operator(), "eunho")
        pr = self.tracker.find_pr("gh-12")
        self.assertEqual((pr.number, pr.merged, pr.url), (4, True, "u4"))
        pulls = [c for c in self.calls() if c["args"][3] == "repos/owner/app/pulls"][0]["args"]
        self.assertIn("head=owner:gh-12", pulls)
        self.assertEqual(len([c for c in self.calls() if c["args"][3] == "user"]), 1)  # cached

    def test_ensure_labels_creates_missing(self):
        self.respond({"GET repos/owner/app/labels": [[{"name": "factory"}]], "POST repos/owner/app/labels": {}})
        self.tracker.ensure_labels(["factory", "factory:done"])
        posts = [c for c in self.calls() if c["args"][2] == "POST"]
        self.assertEqual(len(posts), 1)
        self.assertEqual(json.loads(posts[0]["stdin"])["name"], "factory:done")

    def test_errors(self):
        self.respond({})
        with self.assertRaises(TrackerError) as ctx:
            self.tracker.get_issue(1)
        self.assertTrue(ctx.exception.not_found)
        missing = GitHubTracker("owner/app", gh=str(self.tmp / "no-gh"))
        with self.assertRaises(TrackerError) as ctx:
            missing.get_issue(1)
        self.assertTrue(ctx.exception.env)
