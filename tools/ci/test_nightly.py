#!/usr/bin/env python3
"""Self-test for tools/ci/nightly, with a stand-in for gh.

    python3 -I -B tools/ci/test_nightly.py

Each test of the script makes a small git repository and runs the script
there, with a PATH whose gh is a stand-in. The stand-in answers `gh api PATH`
from a table the test writes, records each PATH it was asked, and fails on a
PATH the table lacks. No test reaches GitHub. The last test reads
.github/workflows/ci.yml: its job `changes` runs the script, `advisories`
runs every night, and every other job waits on `changes` and runs only when
the script said `run=true`.
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
CI = HERE.parent.parent / ".github" / "workflows" / "ci.yml"
SCRIPT = HERE / "nightly"
REPO = "owner/name"
RUNS = (f"repos/{REPO}/actions/workflows/ci.yml/runs"
        "?event=schedule&status=completed&branch=main&per_page=30")

GH = """#!{python} -I
import json, sys
table = json.load(open({table!r}))
with open({calls!r}, "a") as f:
    f.write(" ".join(sys.argv[1:]) + "\\n")
if sys.argv[1:2] != ["api"] or sys.argv[2] not in table:
    print("no such path", file=sys.stderr)
    sys.exit(1)
print(json.dumps(table[sys.argv[2]]))
"""


class Nightly(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp = Path(self._tmp.name)
        self.repo = self.tmp / "repo"
        self.repo.mkdir()
        self.bin = self.tmp / "bin"
        self.bin.mkdir()
        (self.bin / "git").symlink_to(shutil.which("git"))
        self.table = self.tmp / "table.json"
        self.calls = self.tmp / "calls"
        self.answers({})
        gh = self.bin / "gh"
        gh.write_text(GH.format(python=sys.executable, table=str(self.table), calls=str(self.calls)))
        gh.chmod(0o755)
        self.env = dict(os.environ, PATH=str(self.bin), GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1",
                        GIT_AUTHOR_NAME="Test", GIT_AUTHOR_EMAIL="test@example.invalid",
                        GIT_COMMITTER_NAME="Test", GIT_COMMITTER_EMAIL="test@example.invalid")
        self.git("init", "-q")
        (self.repo / "a").write_text("a\n")
        self.git("add", ".")
        self.git("commit", "-q", "-m", "first")
        self.tree = self.git("rev-parse", "HEAD^{tree}")
        self.output = self.tmp / "output"
        self.summary = self.tmp / "summary"

    def tearDown(self):
        self._tmp.cleanup()

    def git(self, *args):
        p = subprocess.run(["git", *args], cwd=self.repo, env=getattr(self, "env", None), capture_output=True,
                           text=True)
        self.assertEqual(p.returncode, 0, f"git {' '.join(args)}: {p.stderr}")
        return p.stdout.strip()

    def answers(self, table):
        self.table.write_text(json.dumps(table))

    def runs(self, *runs, commits):
        """Makes GitHub list RUNS, each (number, sha, conclusion), newest
        first, and name the tree of each commit in COMMITS, {sha: tree}."""
        table = {RUNS: {"workflow_runs": [
            {"run_number": n, "head_sha": sha, "conclusion": c, "html_url": f"https://example.invalid/runs/{n}"}
            for n, sha, c in runs]}}
        for sha, tree in commits.items():
            table[f"repos/{REPO}/git/commits/{sha}"] = {"sha": sha, "tree": {"sha": tree}}
        self.answers(table)

    def nightly(self, event="schedule", *extra):
        p = subprocess.run([sys.executable, "-I", "-B", str(SCRIPT), "--event", event, "--repo", REPO,
                            "--output", str(self.output), "--summary", str(self.summary), *extra],
                           cwd=self.repo, env=self.env, capture_output=True, text=True, timeout=60)
        return p

    def decided(self, p):
        self.assertEqual(p.returncode, 0, p.stderr)
        out = self.output.read_text().splitlines()
        self.assertEqual(len(out), 1, out)
        self.assertIn(out[0], ("run=true", "run=false"))
        summary = self.summary.read_text()
        self.assertTrue(summary.strip(), "the summary says why")
        self.assertIn(summary.strip(), p.stdout)
        return out[0] == "run=true", summary

    def asked(self):
        try:
            return self.calls.read_text().splitlines()
        except FileNotFoundError:
            return []

    def test_a_run_by_hand_always_runs_and_asks_github_nothing(self):
        self.runs((5, "c5", "success"), commits={"c5": self.tree})
        run, why = self.decided(self.nightly("workflow_dispatch"))
        self.assertTrue(run)
        self.assertIn("workflow_dispatch", why)
        self.assertEqual(self.asked(), [])

    def test_a_night_with_no_earlier_run_runs(self):
        self.runs(commits={})
        run, why = self.decided(self.nightly())
        self.assertTrue(run)
        self.assertIn("No earlier scheduled run", why)

    def test_a_night_whose_tree_changed_runs(self):
        self.runs((5, "c5", "success"), commits={"c5": "0" * 40})
        run, why = self.decided(self.nightly())
        self.assertTrue(run)
        self.assertIn(self.tree[:12], why)
        self.assertIn("#5", why)

    def test_a_night_with_the_tree_of_a_passing_run_skips(self):
        self.runs((5, "c5", "success"), commits={"c5": self.tree})
        run, why = self.decided(self.nightly())
        self.assertFalse(run)
        self.assertIn("#5", why)
        self.assertIn("https://example.invalid/runs/5", why)
        self.assertIn("ended in success", why)
        self.assertIn(self.tree[:12], why)

    def test_a_night_with_the_tree_of_a_failed_run_skips_and_names_the_failure(self):
        self.runs((5, "c5", "failure"), commits={"c5": self.tree})
        run, why = self.decided(self.nightly())
        self.assertFalse(run)
        self.assertIn("ended in failure", why)

    def test_a_skipped_night_names_the_run_that_tested_the_tree(self):
        # Run 7 and run 6 skipped on the tree that run 5 tested and failed;
        # run 4 tested another tree.
        self.runs((7, "c7", "success"), (6, "c6", "success"), (5, "c5", "failure"), (4, "c4", "success"),
                  commits={"c7": self.tree, "c6": self.tree, "c5": self.tree, "c4": "1" * 40})
        run, why = self.decided(self.nightly())
        self.assertFalse(run)
        self.assertIn("#5", why)
        self.assertIn("ended in failure", why)
        self.assertNotIn("#7", why)

    def test_a_cancelled_run_did_not_test_its_tree(self):
        self.runs((6, "c6", "cancelled"), (5, "c5", "success"),
                  commits={"c6": self.tree, "c5": "0" * 40})
        run, why = self.decided(self.nightly())
        self.assertTrue(run)
        self.assertIn("#5", why)

    def test_a_failing_gh_runs_every_job(self):
        self.answers({})
        run, why = self.decided(self.nightly())
        self.assertTrue(run)
        self.assertIn("cannot tell", why)

    def test_an_answer_without_a_tree_runs_every_job(self):
        self.runs((5, "c5", "success"), commits={})
        self.answers({**json.loads(self.table.read_text()), f"repos/{REPO}/git/commits/c5": {"sha": "c5"}})
        run, why = self.decided(self.nightly())
        self.assertTrue(run)
        self.assertIn("cannot tell", why)

    def test_it_asks_for_completed_scheduled_runs_on_main(self):
        self.runs(commits={})
        self.decided(self.nightly())
        self.assertEqual(self.asked(), [f"api {RUNS}"])

    def test_without_a_tree_to_read_it_exits_2(self):
        shutil.rmtree(self.repo / ".git")
        p = self.nightly()
        self.assertEqual(p.returncode, 2)
        self.assertFalse(self.output.exists())


def jobs_of(text):
    """{job: [lines of its block]} for the jobs under ci.yml's `jobs:`."""
    jobs, name, inside = {}, None, False
    for line in text.splitlines():
        if line == "jobs:":
            inside = True
            continue
        if not inside:
            continue
        if line and not line.startswith(" ") and not line.startswith("#"):
            break
        if line.startswith("  ") and not line.startswith("   ") and line.rstrip().endswith(":") \
                and not line.strip().startswith("#"):
            name = line.strip()[:-1]
            jobs[name] = []
        elif name:
            jobs[name].append(line)
    return jobs


class Workflow(unittest.TestCase):
    def test_every_job_but_advisories_waits_on_changes(self):
        jobs = jobs_of(CI.read_text())
        self.assertIn("changes", jobs)
        self.assertIn("advisories", jobs)
        self.assertGreater(len(jobs), 2)
        run = [line for line in jobs["changes"] if "tools/ci/nightly" in line]
        self.assertEqual(len(run), 1, "the job changes runs tools/ci/nightly")
        for flag in ('--event "$GITHUB_EVENT_NAME"', '--output "$GITHUB_OUTPUT"', '--summary "$GITHUB_STEP_SUMMARY"'):
            self.assertIn(flag, run[0])
        self.assertIn("      run: ${{ steps.nightly.outputs.run }}", jobs["changes"])
        for name, block in jobs.items():
            keys = [line for line in block if line.startswith("    ") and not line.startswith("     ")]
            needs = [k for k in keys if k.startswith("    needs:")]
            ifs = [k for k in keys if k.startswith("    if:")]
            if name in ("changes", "advisories"):
                self.assertEqual((needs, ifs), ([], []), f"the job {name} runs every night")
            else:
                self.assertEqual(needs, ["    needs: changes"], f"the job {name} waits on changes")
                self.assertEqual(ifs, ["    if: needs.changes.outputs.run == 'true'"],
                                 f"the job {name} runs only when changes says run=true")


if __name__ == "__main__":
    unittest.main()
