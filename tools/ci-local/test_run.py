#!/usr/bin/env python3
"""Self-test for tools/ci-local/run's choice of the tests to run.

    python3 -I -B tools/ci-local/test_run.py

The script's --dry-run prints the two cargo commands of each build and runs
nothing, so these tests need neither podman nor docker. They check that the
arguments given to the script, which make ci-local takes as TEST_ARGS,
replace the whole workspace as the scope of both commands.
"""

import shlex
import subprocess
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "run"


def commands(*args):
    """The commands the script would run for `args`, by build, each split
    into its words."""
    done = subprocess.run([str(SCRIPT), "--dry-run", *args], capture_output=True, text=True)
    if done.returncode != 0:
        raise AssertionError(f"exit {done.returncode}: {done.stderr}")
    out = {}
    for line in done.stdout.splitlines():
        build, _, command = line.partition(": ")
        out.setdefault(build, []).append(shlex.split(command))
    return out


class Scope(unittest.TestCase):
    def test_with_no_arguments_both_builds_test_the_whole_workspace(self):
        out = commands()
        self.assertEqual(sorted(out), ["all-features", "default"])
        self.assertEqual(
            out["all-features"],
            [
                ["cargo", "nextest", "run", "--no-fail-fast", "--workspace", "--all-features"],
                ["cargo", "test", "--doc", "--workspace", "--all-features"],
            ],
        )
        self.assertEqual(
            out["default"],
            [
                ["cargo", "nextest", "run", "--no-fail-fast", "--workspace"],
                ["cargo", "test", "--doc", "--workspace"],
            ],
        )

    def test_a_crate_named_in_the_arguments_takes_the_workspace_s_place(self):
        out = commands("-p", "vtium-clipboard")
        for build, flags in (("all-features", ["--all-features"]), ("default", [])):
            self.assertEqual(
                out[build],
                [
                    ["cargo", "nextest", "run", "--no-fail-fast", *flags, "-p", "vtium-clipboard"],
                    ["cargo", "test", "--doc", *flags, "-p", "vtium-clipboard"],
                ],
            )

    def test_builds_picks_the_builds_and_an_argument_keeps_its_spaces(self):
        out = commands("--builds", "default", "-p", "a b", "--", "--nocapture")
        self.assertEqual(
            out,
            {
                "default": [
                    ["cargo", "nextest", "run", "--no-fail-fast", "-p", "a b", "--", "--nocapture"],
                    ["cargo", "test", "--doc", "-p", "a b", "--", "--nocapture"],
                ]
            },
        )


if __name__ == "__main__":
    unittest.main()
