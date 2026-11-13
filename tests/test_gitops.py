import subprocess
from unittest import mock

from helpers import FactoryTestCase, make_repo, run_git, write

from factory import gitops


class GitopsTest(FactoryTestCase):
    def setUp(self):
        super().setUp()
        self.checkout, self.bare = make_repo(self.tmp)

    def other_clone(self, name: str = "other"):
        path = self.tmp / name
        run_git(self.tmp, "clone", "-q", str(self.bare), str(path))
        return path

    def test_base_branch_and_remote(self):
        self.assertTrue(gitops.has_remote(self.checkout))
        self.assertEqual(gitops.base_branch(self.checkout), "main")
        self.assertTrue(gitops.fetch(self.checkout))
        self.assertTrue(gitops.remote_branch_exists(self.checkout, "main"))
        self.assertFalse(gitops.remote_branch_exists(self.checkout, "gh-1"))
        self.assertEqual(gitops.branch_ref(self.checkout, "main"), "origin/main")

    def test_fresh_worktree_branches_from_origin_base(self):
        path = gitops.ensure_worktree(self.checkout, "gh-1", "main")
        self.assertEqual(path, self.tmp / "work" / "app.gh-1")
        self.assertEqual(run_git(path, "rev-parse", "--abbrev-ref", "HEAD").strip(), "gh-1")
        self.assertEqual(gitops.head(path), gitops.head(self.checkout, "origin/main"))
        self.assertEqual(gitops.ensure_worktree(self.checkout, "gh-1", "main"), path)  # idempotent

    def test_agent_tool_files_are_hidden_from_git_in_a_worktree(self):
        path = gitops.ensure_worktree(self.checkout, "gh-1", "main")
        (path / ".serena").mkdir()
        (path / ".serena" / "project.yml").write_text("x\n")
        (path / "real.txt").write_text("x\n")
        self.assertEqual(run_git(path, "status", "--porcelain").split(), ["??", "real.txt"])
        gitops.ensure_worktree(self.checkout, "gh-1", "main")
        exclude = (self.checkout / ".git" / "info" / "exclude").read_text()
        self.assertEqual(exclude.count(".serena/"), 1)  # added once

    def test_worktree_from_existing_remote_branch_and_sync(self):
        other = self.other_clone()
        run_git(other, "checkout", "-q", "-b", "gh-2")
        write(other / "docs/sdlc/gh-2/status.json", "{}\n")
        run_git(other, "add", "-A")
        run_git(other, "commit", "-q", "-m", "claim")
        run_git(other, "push", "-q", "origin", "gh-2")
        path = gitops.ensure_worktree(self.checkout, "gh-2", "main")
        self.assertTrue((path / "docs/sdlc/gh-2/status.json").exists())
        # another commit arrives on origin: sync fast-forwards
        write(other / "docs/sdlc/gh-2/spec.md", "spec\n")
        run_git(other, "add", "-A")
        run_git(other, "commit", "-q", "-m", "spec")
        run_git(other, "push", "-q", "origin", "gh-2")
        result = gitops.sync(path, "gh-2")
        self.assertTrue(result.updated)
        self.assertTrue((path / "docs/sdlc/gh-2/spec.md").exists())
        self.assertEqual(gitops.list_ticket_branches(self.checkout), ["gh-2"])
        self.assertEqual(gitops.read_branch_file(self.checkout, "gh-2", "docs/sdlc/gh-2/spec.md"), "spec\n")
        self.assertIsNone(gitops.read_branch_file(self.checkout, "gh-2", "docs/sdlc/gh-2/nope.md"))

    def test_sync_divergence_fails_clearly(self):
        path = gitops.ensure_worktree(self.checkout, "gh-3", "main")
        write(path / "a.txt", "local\n")
        gitops.commit_files(path, ["a.txt"], "local")
        self.assertTrue(gitops.push(path, "gh-3").ok)
        write(path / "b.txt", "local only\n")
        gitops.commit_files(path, ["b.txt"], "unpushed")
        other = self.other_clone()
        run_git(other, "checkout", "-q", "gh-3")
        write(other / "c.txt", "remote\n")
        run_git(other, "add", "-A")
        run_git(other, "commit", "-q", "-m", "remote")
        run_git(other, "push", "-q", "origin", "gh-3")
        with self.assertRaises(gitops.DivergedError):
            gitops.sync(path, "gh-3")
        rejected = gitops.push(path, "gh-3")
        self.assertFalse(rejected.ok)
        self.assertTrue(rejected.rejected)

    def test_commit_files_only_named_and_noop(self):
        path = gitops.ensure_worktree(self.checkout, "gh-4", "main")
        write(path / "keep.txt", "x\n")
        write(path / "other.txt", "y\n")
        self.assertTrue(gitops.commit_files(path, ["keep.txt"], "one"))
        self.assertFalse(gitops.commit_files(path, ["keep.txt"], "again"))
        self.assertIn("other.txt", run_git(path, "status", "--porcelain"))
        self.assertEqual(gitops.last_commit(path, "keep.txt"), gitops.head(path))

    def test_changed_files_letters(self):
        path = gitops.ensure_worktree(self.checkout, "gh-5", "main")
        write(path / "new.txt", "n\n")
        write(path / "README.md", "# changed\n")
        run_git(path, "rm", "-q", ".github/workflows/ci.yml")
        run_git(path, "mv", "docs/sdlc/config.json", "docs/sdlc/moved.json")
        run_git(path, "add", "-A")
        run_git(path, "commit", "-q", "-m", "changes")
        changes = {(c.status, c.path, c.old_path) for c in gitops.changed_files(path, "main")}
        self.assertIn(("A", "new.txt", None), changes)
        self.assertIn(("M", "README.md", None), changes)
        self.assertIn(("D", ".github/workflows/ci.yml", None), changes)
        self.assertIn(("R", "docs/sdlc/moved.json", "docs/sdlc/config.json"), changes)

    def test_remove_worktree_and_merged_branch(self):
        path = gitops.ensure_worktree(self.checkout, "gh-6", "main")
        write(path / "x.txt", "x\n")
        gitops.commit_files(path, ["x.txt"], "x")
        gitops.push(path, "gh-6")
        self.assertTrue(gitops.remove_worktree(self.checkout, "gh-6"))
        self.assertFalse(path.exists())
        self.assertFalse(gitops.local_branch_exists(self.checkout, "gh-6"))

    def test_remove_dirty_worktree_is_refused(self):
        path = gitops.ensure_worktree(self.checkout, "gh-7", "main")
        write(path / "README.md", "dirty\n")
        with self.assertLogs("factory.gitops", "WARNING"):
            self.assertFalse(gitops.remove_worktree(self.checkout, "gh-7"))
        self.assertTrue(path.exists())


class NoRemoteTest(FactoryTestCase):
    def test_works_without_a_remote(self):
        checkout, _ = make_repo(self.tmp, remote=False)
        self.assertFalse(gitops.has_remote(checkout))
        self.assertFalse(gitops.fetch(checkout))
        self.assertEqual(gitops.base_branch(checkout), "main")
        path = gitops.ensure_worktree(checkout, "gh-1", "main")
        write(path / "docs/sdlc/gh-1/status.json", "{}\n")
        gitops.commit_files(path, ["docs/sdlc/gh-1/status.json"], "claim")
        self.assertTrue(gitops.push(path, "gh-1").skipped)
        self.assertFalse(gitops.sync(path, "gh-1").remote_exists)
        self.assertEqual(gitops.branch_ref(checkout, "gh-1"), "gh-1")
        self.assertEqual(gitops.list_ticket_branches(checkout), ["gh-1"])
        self.assertEqual(gitops.read_branch_file(checkout, "gh-1", "docs/sdlc/gh-1/status.json"), "{}\n")
        self.assertEqual([c.path for c in gitops.changed_files(path, "main")], ["docs/sdlc/gh-1/status.json"])


class PushClassificationTest(FactoryTestCase):
    def test_a_push_that_lost_a_race_at_the_remote_is_rejected(self):
        checkout, _ = make_repo(self.tmp)
        lost = ("remote: error: cannot lock ref 'refs/heads/gh-1': reference already exists\n"
                " ! [remote rejected] gh-1 -> gh-1 (reference already exists)\n"
                "error: failed to push some refs to 'origin'")
        real = gitops.git

        def fake(repo, *args, **kw):
            if args and args[0] == "push":
                return subprocess.CompletedProcess(["git", *args], 1, "", lost)
            return real(repo, *args, **kw)

        with mock.patch.object(gitops, "git", fake):
            result = gitops.push(checkout, "gh-1")
        self.assertEqual((result.ok, result.rejected), (False, True))

        def denied(repo, *args, **kw):
            if args and args[0] == "push":
                return subprocess.CompletedProcess(["git", *args], 128, "", "fatal: could not read from remote")
            return real(repo, *args, **kw)

        with mock.patch.object(gitops, "git", denied):
            result = gitops.push(checkout, "gh-1")
        self.assertEqual((result.ok, result.rejected), (False, False))

    def test_repo_lock_is_shared_by_a_checkout_and_its_worktrees(self):
        checkout, _ = make_repo(self.tmp)
        path = gitops.ensure_worktree(checkout, "gh-3", "main")
        self.assertIs(gitops.repo_lock(checkout), gitops.repo_lock(path))
        other, _ = make_repo(self.tmp / "second", name="other")
        self.assertIsNot(gitops.repo_lock(checkout), gitops.repo_lock(other))

    def test_batch_reads(self):
        checkout, _ = make_repo(self.tmp)
        blobs = gitops.read_blobs(checkout, ["origin/main:README.md", "origin/main:missing.txt"])
        self.assertEqual(blobs, {"origin/main:README.md": "# app\n", "origin/main:missing.txt": None})
        self.assertIn("main", gitops.branch_heads(checkout))
        self.assertEqual(gitops.list_files(checkout, "origin/main", "docs/sdlc"), ["config.json"])
        self.assertEqual(gitops.list_files(checkout, "origin/nope", "docs/sdlc"), [])
