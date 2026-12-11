#!/usr/bin/env python3
"""Self-test for tools/gates/status, with a stand-in for gh.

    python3 -I -B tools/gates/test_status.py

Each test makes a small git repository and a record file, and runs the
script with a PATH whose gh is a stand-in that writes its arguments to a
file and posts nothing. No test reaches GitHub.
"""

import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
STATUS = HERE / "status"


class Status(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp = Path(self._tmp.name)
        self.repo = self.tmp / "repo"
        self.repo.mkdir()
        # A PATH with git and, unless a test removes it, the stand-in gh.
        self.bin = self.tmp / "bin"
        self.bin.mkdir()
        (self.bin / "git").symlink_to(shutil.which("git"))
        self.calls = self.tmp / "gh-calls"
        self.gh = self.bin / "gh"
        self.gh_says(0)
        # The tests read no git configuration of this machine's, and sign
        # nothing.
        self.env = dict(os.environ, PATH=str(self.bin), GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1",
                        GIT_AUTHOR_NAME="Test", GIT_AUTHOR_EMAIL="test@example.invalid",
                        GIT_COMMITTER_NAME="Test", GIT_COMMITTER_EMAIL="test@example.invalid")
        self.git("init", "-q")
        (self.repo / "src.rs").write_text("fn main() {}\n")
        self.git("add", ".")
        self.git("commit", "-q", "-m", "first")
        self.record = self.tmp / "passed.tsv"

    def tearDown(self):
        self._tmp.cleanup()

    def gh_says(self, code, err=""):
        """Makes the stand-in gh write its arguments, one a line, and exit
        with CODE after writing ERR to its standard error."""
        self.gh.write_text("#!/bin/sh\n"
                           f"for a in \"$@\"; do printf '%s\\n' \"$a\"; done >> {self.calls}\n"
                           f"printf '%s' '{err}' >&2\n"
                           f"exit {code}\n")
        self.gh.chmod(0o755)

    def git(self, *args):
        p = subprocess.run(["git", *args], cwd=self.repo, env=getattr(self, "env", None), capture_output=True,
                           text=True)
        self.assertEqual(p.returncode, 0, f"git {' '.join(args)}: {p.stderr}")
        return p.stdout.strip()

    def status(self, *args):
        return subprocess.run([sys.executable, "-I", "-B", str(STATUS), "--record", str(self.record), *args],
                              cwd=self.repo, env=self.env, capture_output=True, text=True, timeout=60)

    def calls_made(self):
        try:
            return self.calls.read_text().splitlines()
        except FileNotFoundError:
            return []

    def pass_recorded(self, tree, head, count="26"):
        with open(self.record, "a") as f:
            f.write(f"{tree}\t{head}\t{count}\t2026-12-10T12:00:00Z\n")

    def test_a_recorded_tree_is_posted_on_the_commit(self):
        head = self.git("rev-parse", "HEAD")
        tree = self.git("rev-parse", "HEAD^{tree}")
        self.pass_recorded("0" * 40, "1" * 40, "3")
        self.pass_recorded(tree, head)
        p = self.status()
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
        self.assertEqual(self.calls_made(), [
            "api", "--method", "POST", f"repos/vtium/vtium/statuses/{head}",
            "-f", "state=success", "-f", "context=gates (local)",
            "-f", f"description=make gates: all 26 gates passed on tree {tree[:12]}"])
        self.assertIn(f"gates-status: posted 'gates (local)' on {head}", p.stdout)

    def test_a_commit_with_the_same_tree_takes_the_pass(self):
        # A merge that brings no other change has the tree that passed.
        first = self.git("rev-parse", "HEAD")
        tree = self.git("rev-parse", "HEAD^{tree}")
        self.pass_recorded(tree, first, "5")
        self.git("commit", "-q", "--allow-empty", "-m", "the same tree")
        second = self.git("rev-parse", "HEAD")
        p = self.status("--repo", "owner/name", second)
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
        self.assertIn(f"repos/owner/name/statuses/{second}", self.calls_made())
        self.assertIn(f"description=make gates: all 5 gates passed on tree {tree[:12]}", self.calls_made())

    def test_a_commit_whose_tree_has_no_pass_is_refused(self):
        first = self.git("rev-parse", "HEAD")
        self.pass_recorded(self.git("rev-parse", "HEAD^{tree}"), first)
        (self.repo / "src.rs").write_text("fn main() { }\n")
        self.git("commit", "-q", "-am", "another tree")
        head = self.git("rev-parse", "HEAD")
        tree = self.git("rev-parse", "HEAD^{tree}")
        for record in (True, False):
            with self.subTest(record=record):
                if not record:
                    self.record.unlink()
                p = self.status()
                self.assertEqual(p.returncode, 1, p.stdout + p.stderr)
                self.assertEqual(self.calls_made(), [])
                self.assertIn(f"gates-status: no passing run of make gates is recorded for the tree of {head} "
                              f"(tree {tree}) in {self.record}, so nothing was posted.", p.stderr)

    def test_without_gh_nothing_is_posted(self):
        self.pass_recorded(self.git("rev-parse", "HEAD^{tree}"), self.git("rev-parse", "HEAD"))
        self.gh.unlink()
        p = self.status()
        self.assertEqual(p.returncode, 2, p.stdout + p.stderr)
        self.assertIn("posting the status needs gh, GitHub's command line tool, which is not installed.", p.stderr)

    def test_a_failure_of_gh_is_reported(self):
        head = self.git("rev-parse", "HEAD")
        self.pass_recorded(self.git("rev-parse", "HEAD^{tree}"), head)
        self.gh_says(1, "error connecting to api.github.com")
        p = self.status()
        self.assertEqual(p.returncode, 2, p.stdout + p.stderr)
        self.assertIn(f"gh could not post the status on {head}: error connecting to api.github.com", p.stderr)
        self.assertIn("Posting needs the network, gh auth login, and the commit pushed to vtium/vtium.",
                      p.stderr)

    def test_a_name_of_no_commit_is_refused(self):
        p = self.status("no-such-commit")
        self.assertEqual(p.returncode, 2, p.stdout + p.stderr)
        self.assertIn("no-such-commit names no commit in this repository.", p.stderr)
        self.assertEqual(self.calls_made(), [])

    def test_make_names_the_record_of_make_gates_and_the_commit(self):
        environ = {k: v for k, v in os.environ.items()
                   if k not in ("MAKEFLAGS", "MFLAGS", "CARGO_TARGET_DIR", "COMMIT")}
        for args, commit, target in (((), "HEAD", ROOT / "target"),
                                     (("COMMIT=abc123",), "abc123", ROOT / "target"),
                                     (("CARGO_TARGET_DIR=/elsewhere/build",), "HEAD", Path("/elsewhere/build"))):
            with self.subTest(args=args):
                p = subprocess.run(["make", "--no-print-directory", "-n", "-C", str(ROOT), "gates-status", *args],
                                   env=environ, capture_output=True, text=True, timeout=60)
                self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
                self.assertIn(f"tools/gates/status --record {target}/gates/passed.tsv '{commit}'", p.stdout)


if __name__ == "__main__":
    unittest.main()
