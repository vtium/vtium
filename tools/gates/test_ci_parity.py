#!/usr/bin/env python3
"""Self-test for tools/gates/ci-parity.

    python3 -I -B tools/gates/test_ci_parity.py

Most tests give the script's parity() a small gate line, a small ci.yml, a
small docs.yml, a small Makefile and a table of exemptions of their own. The
last tests run the script itself: on the repository's own files with the
Makefile's gate line, and without a gate line.
"""

import importlib.machinery
import importlib.util
import os
import subprocess
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SCRIPT = HERE / "ci-parity"

_loader = importlib.machinery.SourceFileLoader("ci_parity", str(SCRIPT))
_spec = importlib.util.spec_from_loader("ci_parity", _loader)
cp = importlib.util.module_from_spec(_spec)
_loader.exec_module(cp)

GATES = """\
cargo fmt --all --check
make test-default
make specimens-check
docs/scripts/claims
"""

MAKEFILE = """\
.PHONY: test-default
test-default: ## Run the tests
\tcargo test

specimens-check: specimens-fonts ## Draw the specimens
\t$(MAKE) --no-print-directory specimens-draw

specimens-fonts: ## Fetch the fonts
\tcurl -o fonts

specimens-draw:
\ttrue

site-claims: ## Build the site, then check its claims
\t$(MAKE) claims-inner

advisories: ## Not a gate
\tcargo deny check advisories

tier2 test-default: export MESA_SHADER_CACHE_DIR = /tmp/x
"""

CI = """\
name: CI
on:
  workflow_dispatch:
jobs:
  changes:
    runs-on: ubuntu-latest
    outputs:
      run: ${{ steps.nightly.outputs.run }}
    steps:
      - uses: actions/checkout@v4
  check:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      # A setup step: packages, a toolchain, a cached tool.
      - run: sudo apt-get update && sudo apt-get install -y libudev-dev
      - id: toolchain
        run: echo "channel=$(sed -n 's/^channel = "\\(.*\\)"$/\\1/p' rust-toolchain.toml)" >> "$GITHUB_OUTPUT"
      - uses: dtolnay/rust-toolchain@master
        with:
          toolchain: ${{ steps.toolchain.outputs.channel }}
      - run: cargo install --locked cargo-deny --version "$(sed -n 's/^DENY_VERSION *= *//p' Makefile)"
      - if: matrix.build == 'all-features'
        run: cargo fmt --all --check
      - name: tests
        run: |
          df -h /
          make test-default
  specimens:
    runs-on: ubuntu-latest
    steps:
      - run: rm -rf target/cullet-mono
      - run: make specimens-fonts
      - run: make specimens-check
"""

DOCS = """\
name: Docs
jobs:
  docs:
    runs-on: ubuntu-latest
    steps:
      - run: python -m venv --clear target/site-venv
      - run: target/site-venv/bin/python docs/scripts/claims
"""

EXEMPT = [("docs/scripts/claims", cp.DOCS_YML, "The Docs workflow runs it.")]


def parity(gates=GATES, ci=CI, docs=DOCS, make=MAKEFILE, exempt=EXEMPT):
    return cp.parity(gates, ci, docs, make, exempt)


class Parity(unittest.TestCase):
    def test_a_workflow_that_runs_each_gate_passes(self):
        problems, note = parity()
        self.assertEqual(problems, [])
        self.assertIn("ci.yml runs 3 of the gate line's 4 gates, the Docs workflow 1 more", note)

    def test_a_gate_that_no_job_runs_fails(self):
        problems, _ = parity(ci=CI.replace("          make test-default\n", ""))
        self.assertEqual(len(problems), 1, problems)
        self.assertIn("no job of ci.yml runs the gate `make test-default`", problems[0])

    def test_a_check_that_is_no_gate_fails(self):
        problems, _ = parity(ci=CI.replace("          make test-default\n",
                                           "          make test-default && cargo test --workspace\n"))
        self.assertEqual(len(problems), 1, problems)
        self.assertIn("the job check of ci.yml runs `cargo test --workspace`, which is no gate", problems[0])

    def test_a_stray_make_target_or_script_fails(self):
        problems, _ = parity(ci=CI + "      - run: make advisories\n      - run: python3 -I -B tools/ci/nightly --event x\n")
        self.assertEqual(len(problems), 2, problems)
        self.assertIn("runs `make advisories`", problems[0])
        self.assertIn("runs `tools/ci/nightly --event x`", problems[1])

    def test_a_check_with_a_row_of_its_own_passes(self):
        exempt = EXEMPT + [("make advisories", None, "No gate."), ("tools/ci/nightly", None, "No check.")]
        problems, _ = parity(ci=CI + "      - run: make advisories\n      - run: python3 -I -B tools/ci/nightly --event x\n",
                             exempt=exempt)
        self.assertEqual(problems, [])

    def test_an_exempted_gate_passes_only_when_docs_yml_runs_it(self):
        problems, _ = parity(docs=DOCS.replace("docs/scripts/claims", "docs/scripts/prose --check"))
        self.assertEqual(len(problems), 1, problems)
        self.assertIn("says the Docs workflow runs it, and no step of docs.yml does", problems[0])

    def test_an_exempted_gate_run_only_here_passes(self):
        problems, _ = parity(docs=DOCS.replace("docs/scripts/claims", "true"),
                             exempt=[("docs/scripts/claims", None, "Only this machine can run it.")])
        self.assertEqual(problems, [])

    def test_a_gate_without_a_row_and_outside_ci_yml_fails(self):
        problems, _ = parity(exempt=[])
        self.assertEqual(len(problems), 1, problems)
        self.assertIn("no job of ci.yml runs the gate `docs/scripts/claims`", problems[0])

    def test_a_row_for_a_gate_that_ci_yml_runs_is_stale(self):
        problems, _ = parity(ci=CI + "      - run: docs/scripts/claims\n")
        self.assertEqual(len(problems), 1, problems)
        self.assertIn("the exemption of `docs/scripts/claims` is stale", problems[0])

    def test_a_row_that_matches_nothing_fails(self):
        problems, _ = parity(exempt=EXEMPT + [("make gone", None, "Gone.")])
        self.assertEqual(len(problems), 1, problems)
        self.assertIn("the exemption of `make gone` matches no gate and no check", problems[0])

    def test_setup_steps_are_no_checks(self):
        checks = [c for _, c in cp.workflow_checks(CI)]
        self.assertEqual(checks, [("cargo", "fmt", "--all", "--check"), ("make", "test-default"),
                                  ("make", "specimens-fonts"), ("make", "specimens-check")])
        for command in ("sudo apt-get install -y x", "echo hi >> f", "rm -rf target/x", "df -h /",
                        "python -m venv --clear v", "v/bin/pip install -r r.txt", "cargo install --locked x",
                        "version=$(sed -n 's/x/y/p' Cargo.toml)"):
            for c in cp.words(command):
                self.assertEqual(cp.checks(c), [], command)

    def test_a_target_that_a_gate_runs_passes_on_either_side(self):
        # specimens-fonts is a prerequisite of the gate specimens-check, and
        # specimens-draw a target its recipe runs through $(MAKE).
        problems, _ = parity(ci=CI + "      - run: make specimens-draw\n")
        self.assertEqual(problems, [])
        # A docs.yml target that runs the gate's target through $(MAKE).
        gates = GATES.replace("docs/scripts/claims", "make claims-inner")
        make = MAKEFILE + "claims-inner:\n\ttrue\n"
        problems, _ = parity(gates=gates, make=make, docs=DOCS + "      - run: make site-claims\n",
                             exempt=[("make claims-inner", cp.DOCS_YML, "The Docs workflow runs it.")])
        self.assertEqual(problems, [])

    def test_a_target_specific_variable_names_no_prerequisite(self):
        graph = cp.make_graph(MAKEFILE)
        self.assertNotIn("export", graph["test-default"])
        self.assertEqual(cp.closure(graph, "specimens-check"), {"specimens-check", "specimens-fonts", "specimens-draw"})

    def test_make_runs_one_check_per_target(self):
        self.assertEqual(cp.checks(["make", "-C", "dir", "conformance", "conformance-probes", "JOBS=1"]),
                         [("make", "conformance"), ("make", "conformance-probes")])

    def test_the_jobs_outputs_named_run_are_no_steps(self):
        self.assertEqual([j for j, _ in cp.steps_run(CI)], ["check", "check", "check", "check", "check",
                                                            "specimens", "specimens", "specimens"])

    def test_a_block_scalar_and_a_quoted_scalar(self):
        text = ("jobs:\n  a:\n    steps:\n    - name: x\n      run: |\n        one\n\n        two\n"
                "    -   run: 'it''s'\n    - run: >\n        make\n        api\n  b:\n    steps:\n"
                "      - run: plain\n          continued\n")
        self.assertEqual(cp.steps_run(text), [("a", "one\n\ntwo"), ("a", "it's"), ("a", "make api"),
                                              ("b", "plain continued")])

    def test_nothing_to_check_is_an_error(self):
        with self.assertRaises(cp.Unreadable):
            parity(gates="\n")
        with self.assertRaises(cp.Unreadable):
            parity(ci="jobs:\n  a:\n    steps:\n      - run: echo hi\n")

    def test_the_reading_matches_pyyaml_on_the_real_workflows(self):
        try:
            import yaml
        except ImportError:
            self.skipTest("PyYAML is not installed")
        for name in ("ci.yml", "docs.yml"):
            text = (ROOT / ".github" / "workflows" / name).read_text()
            data = yaml.safe_load(text)
            want = [(j, s["run"].rstrip("\n")) for j, v in data["jobs"].items() for s in v.get("steps", [])
                    if "run" in s]
            self.assertGreater(len(want), 10, name)
            self.assertEqual(cp.steps_run(text), want, name)


class Script(unittest.TestCase):
    def gate_line(self):
        p = subprocess.run(["make", "--no-print-directory", "-s", "-C", str(ROOT), "-f", "-", "print-gate-line"],
                           input="include Makefile\nprint-gate-line:\n\t@printf '%s\\n' \"$$GATE_LINE\"\n",
                           capture_output=True, text=True)
        self.assertEqual(p.returncode, 0, p.stderr)
        return p.stdout

    def run_script(self, env):
        return subprocess.run([sys.executable, "-I", "-B", str(SCRIPT)], env=env, capture_output=True, text=True)

    def test_the_repository_passes(self):
        env = dict(os.environ, GATE_LINE=self.gate_line())
        p = self.run_script(env)
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("ci.yml runs", p.stdout)

    def test_without_a_gate_line_it_checks_nothing(self):
        env = {k: v for k, v in os.environ.items() if k != "GATE_LINE"}
        p = self.run_script(env)
        self.assertEqual(p.returncode, 2)
        self.assertIn("GATE_LINE is not set", p.stderr)


if __name__ == "__main__":
    unittest.main()
