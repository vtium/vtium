#!/usr/bin/env python3
"""Self-test for tools/ci/pages and its table, tools/ci/pages.tsv.

    python3 -I -B tools/ci/test_pages.py

The first tests run the script on small git repositories they make, each
with a table of its own, and read its exit status and its output. The rest
read the real table: each command it runs names a package, a test or a make
target that exists, none builds the vtium crate, and each page that the code
in crates/ and tools/ and the Makefile names is matched by a row or listed
in ALLOWED with why.
"""

import contextlib
import importlib.machinery
import importlib.util
import io
import json
import os
import re
import shlex
import subprocess
import tempfile
import tomllib
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SCRIPT = HERE / "pages"

_loader = importlib.machinery.SourceFileLoader("pages", str(SCRIPT))
_spec = importlib.util.spec_from_loader("pages", _loader)
pages = importlib.util.module_from_spec(_spec)
_loader.exec_module(pages)

HEADER = "pattern\tkind\tcommand\twhy\n"

# Pages that the Makefile and the code in crates/ and tools/ name, which no
# row of the table needs to match: each is a file or a folder, a pattern of
# the pages it names, and why no test that a change to pages alone could
# break reads them.
ALLOWED = [
    ("tools/site/", "docs/**", "vtium-site reads the pages, and the Docs workflow runs its tests on every change."),
    ("tools/site/", "docs", "vtium-site reads the pages, and the Docs workflow runs its tests on every change."),
    ("tools/site/", "*.md", "vtium-site's tests link the root's pages, and the Docs workflow runs its tests on every change."),
    ("tools/site/", "zensical.toml", "vtium-site reads the menu, and the Docs workflow runs its tests on every change."),
    ("Makefile", "docs/scripts/adr", "the gate line names the script, and the Docs workflow runs it on every change."),
    ("Makefile", "docs/scripts/issue-refs", "the gate line names the script, and the Docs workflow runs it on every change."),
    ("Makefile", "docs/scripts/notices", "the gate line names the script, and the Docs workflow runs it on every change."),
    ("crates/vtium-settings/tests/syntax.rs", "docs", "the test reads the head files that docs/heads.md links, which the rows of docs/heads/** match."),
    ("tools/tier3/guest/screens/showcase-glyph-fit.sh", "README.md", "the screen draws the name in a listing of a folder; no code reads the page."),
    ("crates/", "docs/architecture.md", "a message and a test's name quote the page; no code reads it."),
    ("crates/vtium/src/", "docs/systemd.md", "vtium's message names the page, and a test checks the message; no code reads the page."),
    ("crates/vtium/src/check/tests.rs", "docs", "a fixture's folder is named docs."),
    ("tools/strings/", "docs/contributing/strings.md", "the check's message names the page."),
    ("tools/unused/", "docs/contributing/unused.md", "the check's message names the page."),
    ("tools/release/", "docs/contributing/steering.md", "the script's messages name the page."),
    ("tools/vt/", "docs/vt-review.md", "the VT tools' messages and help name the page."),
    ("crates/vtium-term/src/terminal/modes.rs", "docs/*", "the test that writes the generated docs/modes.md and docs/modes.tsv names them by a placeholder."),
    ("tools/use-cases/tests/", "docs/*.md", "the tests' fixtures name pages that the tests write themselves."),
    ("tools/vendor/test_archive.py", "docs/guide/**", "the test's fixture writes the page itself."),
]


def git_env():
    """An environment in which git reads no configuration of this machine's
    and signs nothing."""
    return dict(
        os.environ,
        GIT_CONFIG_GLOBAL=os.devnull,
        GIT_CONFIG_NOSYSTEM="1",
        GIT_AUTHOR_NAME="Test",
        GIT_AUTHOR_EMAIL="test@example.invalid",
        GIT_COMMITTER_NAME="Test",
        GIT_COMMITTER_EMAIL="test@example.invalid",
    )


class Matching(unittest.TestCase):
    def rows(self, *lines):
        with tempfile.NamedTemporaryFile("w", suffix=".tsv", delete=False) as f:
            f.write(HEADER + "".join("\t".join(line) + "\n" for line in lines))
        self.addCleanup(os.unlink, f.name)
        return pages.read_table(f.name)

    def test_a_star_stays_in_one_folder_and_two_cross_folders(self):
        self.assertTrue(pages.Row(2, "docs/a/*", "test", "x", "y").matches("docs/a/b.md"))
        self.assertFalse(pages.Row(2, "docs/a/*", "test", "x", "y").matches("docs/a/b/c.md"))
        self.assertTrue(pages.Row(2, "docs/a/**", "test", "x", "y").matches("docs/a/b/c.md"))
        self.assertFalse(pages.Row(2, "docs/a/**", "test", "x", "y").matches("docs/ab/c.md"))
        self.assertTrue(pages.Row(2, "docs/**/x.md", "test", "x", "y").matches("docs/x.md"))
        self.assertTrue(pages.Row(2, "docs/**/x.md", "test", "x", "y").matches("docs/a/b/x.md"))
        self.assertFalse(pages.Row(2, "docs/a.md", "test", "x", "y").matches("docs/a_md"))

    def test_the_pages_are_docs_the_roots_markdown_and_the_menu(self):
        for path in ("docs/a.md", "docs/a/b.png", "README.md", "zensical.toml"):
            self.assertTrue(pages.in_pages(path), path)
        for path in ("crates/a/README.md", "tools/x.py", "Makefile", "zensical.toml.bak", ".github/workflows/ci.yml"):
            self.assertFalse(pages.in_pages(path), path)

    def test_each_kind_goes_where_it_belongs(self):
        rows = self.rows(
            ("docs/gen/**", "generated", "make gen", "made by make gen"),
            ("docs/gen/hand.tsv", "test", "run b", "a person edits it"),
            ("docs/read.md", "test", "run b", "b reads it"),
            ("docs/read.md", "test", "run a", "a reads it"),
            ("docs/other.md", "test", "run a", "a reads it"),
            ("docs/wait/**", "later", "-", "waits on #1"),
        )
        p = pages.plan(["docs/other.md", "docs/read.md", "docs/gen/x.png", "docs/gen/hand.tsv",
                        "docs/wait/w.conf", "docs/free.md"], rows)
        self.assertEqual([path for path, _ in p.generated], ["docs/gen/x.png"])
        # each command once, in the table's order
        self.assertEqual(p.commands, ["run b", "run a"])
        self.assertEqual([(path, r.why) for path, r in p.later], [("docs/wait/w.conf", "waits on #1")])
        self.assertEqual(p.unread, ["docs/free.md"])

    def test_a_malformed_table_names_its_line(self):
        for lines, want in (
            ([("docs/a.md", "tested", "x", "y")], ":2: the kind 'tested'"),
            ([("docs/a.md", "test", "", "y")], ":2: a test row names its command"),
            ([("docs/a.md", "test", "x")], ":2: a row has 4 cells"),
        ):
            with self.subTest(want):
                with self.assertRaises(ValueError) as e:
                    self.rows(*lines)
                self.assertIn(want, str(e.exception))


class Scan(unittest.TestCase):
    """How the completeness test finds the pages that code names."""

    def test_each_way_of_naming_a_page_is_found(self):
        for kind, text, want in (
            ("rust", 'let d = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs");', {"docs"}),
            ("rust", 'Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs")).join("looks.md")', {"docs/looks.md"}),
            ("rust", 'read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../AGENTS.md"))', {"AGENTS.md"}),
            ("rust", 'read(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md"))', set()),
            ("rust", '"see https://example.com/docs and README.md"', set()),
            ("rust", '// reads "docs/looks.md"', set()),
            ("python", "open('docs/looks.md')", {"docs/looks.md"}),
            ("python", 'shutil.copytree(f"{ROOT}/docs", out)', {"docs"}),
            ("line", 'cp -r "$ROOT/docs" "$out"', {"docs"}),
            ("line", 'cp -r "$HERE/docs" "$out"', set()),
            ("python", "os.path.join(HERE, '..', 'docs', 'heads.md')", {"docs/heads.md"}),
            ("python", 'name = "README.md"', set()),
            ("line", "\tawk '/x/' AGENTS.md", {"AGENTS.md"}),
            ("line", 'cat > "$stage/vendor/README.md"', set()),
            ("line", "specimens: ## Draw the card into docs/specimens", set()),
            # in this tool's own folder, only a path joined onto the root
            ("rooted", "x = " + "RO" + "OT / 'docs' / 'AGENTS.md'\nfixture = 'docs/a.md'", {"docs/AGENTS.md"}),
        ):
            with self.subTest(text):
                self.assertEqual(pages_named(kind, text), want)


class Script(unittest.TestCase):
    """The script, run on a repository of its own with this table."""

    TABLE = (
        ("docs/gen.md", "generated", "make gen", "made by make gen"),
        ("docs/read.md", "test", "touch read-ran", "the code reads it"),
        ("docs/bad.md", "test", "exit 3", "a test that fails"),
        ("docs/wait.md", "later", "-", "checked later, after #540"),
    )

    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.repo = Path(self._tmp.name)
        self.env = git_env()
        self.git("init", "-q", "-b", "main")
        (self.repo / ".gitignore").write_text("read-ran\n")
        table = self.repo / "tools" / "ci" / "pages.tsv"
        table.parent.mkdir(parents=True)
        table.write_text(HEADER + "".join("\t".join(r) + "\n" for r in self.TABLE))
        self.base = self.commit({"docs/index.md": "home\n"})

    def tearDown(self):
        self._tmp.cleanup()

    def git(self, *args):
        done = subprocess.run(["git", *args], cwd=self.repo, env=self.env, capture_output=True, text=True)
        self.assertEqual(done.returncode, 0, f"git {' '.join(args)}: {done.stderr}")
        return done.stdout.strip()

    def commit(self, files):
        for name, text in files.items():
            path = self.repo / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "change")
        return self.git("rev-parse", "HEAD")

    def run_script(self, *extra):
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            status = pages.main(["--base", self.base, *extra], root=str(self.repo))
        return status, out.getvalue()

    def test_a_change_to_the_code_passes_through_and_runs_nothing(self):
        self.commit({"docs/read.md": "x\n", "docs/gen.md": "x\n", "src/main.rs": "fn main() {}\n"})
        status, out = self.run_script()
        self.assertEqual(status, 0, out)
        self.assertIn("src/main.rs", out)
        self.assertIn("CI runs the full checks", out)
        self.assertFalse((self.repo / "read-ran").exists())

    def test_a_generated_page_fails_and_names_its_command(self):
        self.commit({"docs/gen.md": "edited by hand\n"})
        status, out = self.run_script()
        self.assertEqual(status, 1, out)
        self.assertIn("docs/gen.md is generated from the code", out)
        self.assertIn("`make gen`", out)

    def test_a_page_no_code_reads_passes(self):
        self.commit({"docs/free.md": "x\n", "README.md": "x\n", "zensical.toml": "x\n"})
        status, out = self.run_script()
        self.assertEqual(status, 0, out)
        self.assertIn("docs/free.md: no code reads it.", out)

    def test_the_test_of_a_page_runs_and_a_failing_one_fails(self):
        self.commit({"docs/read.md": "x\n"})
        status, out = self.run_script()
        self.assertEqual(status, 0, out)
        self.assertTrue((self.repo / "read-ran").exists())
        self.commit({"docs/bad.md": "x\n"})
        status, out = self.run_script()
        self.assertEqual(status, 1, out)
        self.assertIn("failed: exit 3", out)

    def test_a_later_row_prints_its_reason_and_passes(self):
        self.commit({"docs/wait.md": "x\n"})
        status, out = self.run_script()
        self.assertEqual(status, 0, out)
        self.assertIn("docs/wait.md: checked later, after #540", out)

    def test_a_name_outside_ascii_is_still_a_page(self):
        # git quotes such a name by default, and the quoted name would look
        # like code, so the change would pass with CI skipped.
        self.commit({"docs/gen.md": "edited by hand\n", "docs/café.png": "x\n"})
        status, out = self.run_script()
        self.assertEqual(status, 1, out)
        self.assertIn("docs/gen.md is generated from the code", out)
        self.assertIn("docs/café.png: no code reads it.", out)

    def test_the_scope_says_pages_or_code_and_runs_nothing(self):
        self.commit({"docs/read.md": "x\n", "docs/café.png": "x\n"})
        self.assertEqual(self.run_script("--scope"), (0, "pages\n"))
        self.assertFalse((self.repo / "read-ran").exists())
        self.commit({"src/main.rs": "fn main() {}\n"})
        self.assertEqual(self.run_script("--scope"), (0, "code\n"))

    def test_a_dry_run_of_a_generated_page_fails(self):
        self.commit({"docs/gen.md": "edited by hand\n"})
        status, out = self.run_script("--dry-run")
        self.assertEqual(status, 1, out)
        self.assertIn("`make gen`", out)

    def test_a_dry_run_runs_nothing(self):
        self.commit({"docs/read.md": "x\n"})
        status, out = self.run_script("--dry-run")
        self.assertEqual(status, 0, out)
        self.assertIn("would run: touch read-ran", out)
        self.assertFalse((self.repo / "read-ran").exists())

    def test_a_base_the_clone_lacks_is_an_error(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            status = pages.main(["--base", "0" * 40], root=str(self.repo))
        self.assertEqual(status, 2, out.getvalue())
        self.assertIn("names no commit", out.getvalue())


def dependency_graph():
    """Each package's name, with the names of the packages it depends on,
    of every kind, from `cargo metadata`, which builds nothing."""
    out = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--manifest-path", str(ROOT / "Cargo.toml")],
        check=True, capture_output=True, text=True,
    ).stdout
    data = json.loads(out)
    names = {p["id"]: p["name"] for p in data["packages"]}
    return {names[n["id"]]: {names[d["pkg"]] for d in n["deps"]} for n in data["resolve"]["nodes"]}


def reach(graph, package):
    """The names of every package that building `package` and its tests
    builds, `package` included."""
    seen, todo = set(), [package]
    while todo:
        name = todo.pop()
        if name not in seen:
            seen.add(name)
            todo.extend(graph.get(name, ()))
    return seen


def workspace():
    """Each package of the workspace and of the tools beside it, by name:
    its folder and its manifest."""
    found = {}
    for manifest in list(ROOT.glob("crates/*/Cargo.toml")) + list(ROOT.glob("tools/**/Cargo.toml")):
        if "target" in manifest.parts:
            continue
        with open(manifest, "rb") as f:
            data = tomllib.load(f)
        if "package" in data:
            found[data["package"]["name"]] = (manifest.parent, data)
    return found


def has_test(folder, data, name):
    if any(t.get("name") == name for t in data.get("test", [])):
        return True
    return (folder / "tests" / f"{name}.rs").is_file() or (folder / "tests" / name / "main.rs").is_file()


def test_source(folder, name):
    """The text of the test target `name`'s main file, or nothing."""
    for path in (folder / "tests" / f"{name}.rs", folder / "tests" / name / "main.rs"):
        if path.is_file():
            return path.read_text()
    return ""


def has_bin(folder, data):
    return bool(data.get("bin")) or (folder / "src" / "main.rs").is_file()


def make_recipe(target):
    """The recipe lines of the Makefile's target `target`, or None when the
    Makefile defines no such target."""
    lines = (ROOT / "Makefile").read_text().splitlines()
    head = re.compile(rf"^(?:[\w.-]+ +)*{re.escape(target)}(?: +[\w.-]+)* *:(?!=)")
    for i, line in enumerate(lines):
        if head.match(line):
            recipe = []
            for body in lines[i + 1:]:
                if not body.startswith("\t"):
                    break
                recipe.append(body)
            return recipe
    return None


CARGO = re.compile(r"\bcargo\b")
PACKAGE = re.compile(r"""(?<![\w-])(?:-p|--package)(?:=|\s+|["']\s*,\s*["'])([A-Za-z][\w-]*)""")


def cargo_calls(text):
    """Each stretch of `text` that starts at the word cargo and ends with
    its statement: at the bracket that closes around it, or at the end of a
    line outside brackets that does not end in a comma or a backslash."""
    for m in CARGO.finditer(text):
        depth, i = 0, m.end()
        while i < len(text):
            c = text[i]
            if c in "([{":
                depth += 1
            elif c in ")]}":
                if depth == 0:
                    break
                depth -= 1
            elif c == "\n" and depth == 0 and not text[:i].rstrip(" \t").endswith((",", "\\")):
                break
            i += 1
        yield text[m.start():i]


def packages_named(text):
    """The packages that the cargo commands in `text` name with -p or
    --package, as shell words or as items of a Python list."""
    return {name for call in cargo_calls(text) for name in PACKAGE.findall(call)}


def python_source(path, keep=None):
    """The text of the Python file `path`. When `keep` names one of its
    test classes, the file's other test classes are left out, because
    unittest runs only the class named."""
    text = path.read_text()
    if keep is None:
        return text
    blocks = re.split(r"(?m)^(?=\S)", text)
    out = []
    for block in blocks:
        m = re.match(r"class (\w+)\(.*TestCase", block)
        if m is None or m.group(1) == keep:
            out.append(block)
    return "".join(out)


def packages_run(command):
    """The packages that the row's command builds: those it names, those
    that each Python file it runs names in a cargo command, and those that
    each make target it runs names in its recipe."""
    found = packages_named(command)
    for part in command.split("&&"):
        words = shlex.split(part)
        while words and re.fullmatch(r"[A-Z_]+=.*", words[0]):
            words.pop(0)
        if not words:
            continue
        if words[0].startswith("python3"):
            files = [w for w in words[1:] if not w.startswith("-")]
            if files and (ROOT / files[0]).is_file():
                found |= packages_named(python_source(ROOT / files[0], files[1] if len(files) > 1 else None))
        elif words[0] == "make":
            for target in words[1:]:
                if not target.startswith("-") and "=" not in target:
                    found |= packages_named("\n".join(make_recipe(target) or []))
    return found


class Table(unittest.TestCase):
    """The real table, read without building anything."""

    @classmethod
    def setUpClass(cls):
        cls.rows = pages.read_table()
        cls.packages = workspace()

    def faults_of(self, command):
        """What is wrong with one simple command of a test row."""
        words = shlex.split(command)
        while words and re.fullmatch(r"[A-Z_]+=.*", words[0]):
            words.pop(0)
        if not words:
            return ["it is empty"]
        if words[0] == "cargo":
            return self.cargo_faults(words)
        if words[0] == "make":
            targets = [w for w in words[1:] if not w.startswith("-") and "=" not in w]
            if not targets:
                return ["it names no make target"]
            return [f"the Makefile has no target {t}" for t in targets if make_recipe(t) is None]
        if words[0].startswith("python3"):
            files = [w for w in words[1:] if not w.startswith("-")]
            if not files or not (ROOT / files[0]).is_file():
                return [f"{files[:1]} is no file"]
            if len(files) > 1 and f"class {files[1]}(" not in (ROOT / files[0]).read_text():
                return [f"{files[0]} has no class {files[1]}"]
            return []
        if (ROOT / words[0]).is_file():
            return [] if os.access(ROOT / words[0], os.X_OK) else [f"{words[0]} is not executable"]
        return [f"{words[0]} is neither cargo, python3, make nor a script of the repository"]

    def cargo_faults(self, words):
        if words[1] not in ("test", "build", "run"):
            return [f"cargo {words[1]} is not a command a row runs"]
        names = [words[i + 1] for i, w in enumerate(words) if w == "-p"]
        if len(names) != 1:
            return ["it names no single package with -p"]
        if names[0] not in self.packages:
            return [f"no package is named {names[0]}"]
        folder, data = self.packages[names[0]]
        faults = []
        features = {f for i, w in enumerate(words) if w == "--features" for f in words[i + 1].split(",")}
        for i, w in enumerate(words):
            if w == "--test" and not has_test(folder, data, words[i + 1]):
                faults.append(f"{names[0]} has no test target {words[i + 1]}")
            elif w == "--test":
                # a target that a feature turns on runs no test without it
                for gate in re.findall(r'^#!\[cfg\(feature = "([^"]+)"\)\]', test_source(folder, words[i + 1]), re.M):
                    if gate not in features and "--all-features" not in words:
                        faults.append(f"{names[0]}'s test {words[i + 1]} runs only with the feature {gate}")
            if w in ("--lib", "--doc") and not (folder / "src" / "lib.rs").is_file():
                faults.append(f"{names[0]} has no library")
        if words[1] == "run" and not has_bin(folder, data):
            faults.append(f"{names[0]} has no program to run")
        return faults

    def test_every_command_names_a_package_and_a_test_that_exist(self):
        commands = {r.command for r in self.rows if r.kind == "test"}
        self.assertTrue(commands)
        for command in sorted(commands):
            with self.subTest(command):
                faults = [f for part in command.split("&&") for f in self.faults_of(part.strip())]
                self.assertEqual(faults, [])

    def test_no_test_builds_the_vtium_crate(self):
        # A change to pages alone never builds the vtium crate, the longest
        # build of all, either as a package a command builds or as one of
        # that package's dependencies of any kind. A command builds the
        # packages it names, and those that a Python file or a make target
        # it runs names in a cargo command. A generated row names the
        # command that writes the page again, which may build it.
        graph = dependency_graph()
        for row in self.rows:
            if row.kind != "test":
                continue
            for package in sorted(packages_run(row.command)):
                with self.subTest(row=row.line, package=package):
                    self.assertFalse("vtium" in reach(graph, package), f"{package} builds the vtium crate")

    def test_the_packages_a_command_builds_include_those_its_files_build(self):
        # positive controls for packages_run, on the files themselves
        self.assertIn("vtium-specimens", packages_run("python3 -I tools/vt/tests/test_accept.py"))
        self.assertEqual(packages_run("python3 -I -B tools/tier3/test_t3.py ShowcaseTest") & {"vtium"}, set())
        self.assertIn("vtium", packages_run("python3 -I -B tools/tier3/test_t3.py ImplementationTest"))
        self.assertIn("vtium-config", packages_run("make test-tools"))
        text = (
            'p = run(["cargo", "build", "-q",\n'
            '         "-p", "one"], cwd=ROOT)\n'
            'q = "cargo test --package two --lib"\n'
            'r = ["cargo", "test", "--package=three"]\n'
            'os.makedirs("x") or run("mkdir -p four")\n'
        )
        self.assertEqual(packages_named(text), {"one", "two", "three"})

    def test_a_later_row_runs_nothing(self):
        for row in self.rows:
            if row.kind == "later":
                self.assertEqual(row.command, "-", row.line)

    def test_the_hand_written_specimen_list_is_tested_and_the_rest_generated(self):
        [provisional] = [r.kind for r in pages.rows_for("docs/specimens/provisional.tsv", self.rows)]
        self.assertIn(provisional, ("test", "later"))
        for path in ("docs/specimens/640x480/screen-1.png", "docs/specimens/README.md"):
            self.assertEqual([r.kind for r in pages.rows_for(path, self.rows)], ["generated"], path)

    def test_each_generated_page_of_the_docs_rules_is_generated_here(self):
        # docs/AGENTS.md's table "Generated pages" lists the pages written
        # from the code; each is a generated row here.
        text = (ROOT / "docs" / "AGENTS.md").read_text()
        section = text.split("## Generated pages", 1)[1].split("\n## ", 1)[0]
        cells = [[c.strip() for c in line.strip().strip("|").split("|")]
                 for line in section.splitlines() if line.startswith("|")]
        # the header names its columns, and the line under it is dashes
        listed = [row[0] for row in cells if row[0] != "Page" and not re.fullmatch(r":?-+:?", row[0])]
        names = {name for cell in listed for name in re.findall(r"`([^`]+)`", cell)}
        self.assertIn("config.md", names)
        for name in sorted(names):
            path = "docs/" + name + ("x.png" if name.endswith("/") else "")
            with self.subTest(path):
                self.assertIn("generated", [r.kind for r in pages.rows_for(path, self.rows)])

    def test_each_page_the_showcase_borrows_from_runs_its_tests(self):
        borrowed = ROOT / "docs" / "figures" / "showcase-borrowed.tsv"
        lines = [line.split("\t") for line in borrowed.read_text().splitlines() if line and not line.startswith("#")]
        self.assertTrue(lines)
        for fields in lines:
            path = "docs/" + fields[2]
            with self.subTest(path):
                commands = [r.command for r in pages.rows_for(path, self.rows)]
                self.assertTrue(any("ShowcaseTest" in c for c in commands), commands)

    def test_ci_skips_exactly_the_pages_this_script_checks(self):
        # ci.yml's two triggers carry the same paths: every file but the
        # pages, as in_pages sorts them. A path that CI's filter takes back
        # would leave a page to both workflows, and a page this script did
        # not know would be left to neither.
        ci = (ROOT / ".github" / "workflows" / "ci.yml").read_text()
        on = ci.split("\non:\n", 1)[1].split("\njobs:", 1)[0]
        lists = re.findall(r"    paths:\n((?:      - .*\n)+)", on)
        self.assertEqual(len(lists), 2, on)
        want = ['"**"', '"!docs/**"', '"!*.md"', '"!zensical.toml"']
        for found in lists:
            self.assertEqual([line.strip()[2:] for line in found.splitlines()], want)

    def test_every_docs_path_the_code_names_has_a_row(self):
        found = docs_paths()
        # a positive control: a read that a row must match
        self.assertIn(("crates/vtium-settings/tests/looks_doc.rs", "docs/looks.md"), found)
        loose = []
        for source, path in sorted(found):
            if covered(path, self.rows) or allowed(source, path):
                continue
            loose.append(f"{source}: {path}")
        self.assertEqual(loose, [], "give each a row in tools/ci/pages.tsv, or add it to ALLOWED with why")

    def test_the_allow_list_has_no_entry_that_matches_nothing(self):
        found = docs_paths()
        for prefix, pattern, _ in ALLOWED:
            row = pages.Row(0, pattern, "test", "-", "-")
            with self.subTest(prefix=prefix, pattern=pattern):
                self.assertTrue(any(s.startswith(prefix) and covered(p, [row]) for s, p in found))


def covered(path, rows):
    """Whether a row matches `path`, or a file in the folder `path`."""
    return any(r.matches(path) or r.matches(path + "/x") for r in rows)


def allowed(source, path):
    """Whether ALLOWED lists `path`, or a file in the folder `path`, for
    the file `source`."""
    return any(source.startswith(prefix) and covered(path, [pages.Row(0, pattern, "test", "-", "-")])
               for prefix, pattern, _ in ALLOWED)


LITERAL = re.compile(r'"((?:[^"\\\n]|\\.)*)"')
# Python's strings may be single-quoted too; in Rust a single quote starts a
# character or a lifetime, so only Python reads these.
LITERAL_PY = re.compile(r'"((?:[^"\\\n]|\\.)*)"|' + r"'((?:[^'\\\n]|\\.)*)'")
# docs/ and what follows it, or docs at the end of a path such as
# "/../../docs"
DOCS = re.compile(r"docs(?:/|(?![\w.-]))")
# A tail of path segments joined on with /, a comma, .join( or .joinpath(.
TAIL = r"""(?:\s*(?:,|/|\)*\s*\.join\(|\)*\s*\.joinpath\()\s*["'][^"'\n]+["'])"""
# "docs", "../docs" or "/../../docs", and the segments joined after it
JOIN = re.compile(r"""["'](?:\.\./|/)*docs["'](""" + TAIL + "*)")
# a variable or a function that holds the repository's root, and the
# segments joined after it; a lower-case name after a full stop is a field
# of an object, such as a test's own folder, and not the root
ROOTED = re.compile(r"(?:(?<![\w.])(?:root|repo|repo_root)(?:\(\))?|(?<!\w)(?:ROOT|REPO|REPO_ROOT))(?!\w)("
                    + TAIL + "+)")
# a variable that holds the repository's root, as a path's first folder
ROOT_VAR = re.compile(r"\$?\{?(?:ROOT|REPO|REPO_ROOT|root|repo|repo_root)\}?")
SEGMENT = re.compile(r"""["']([^"'\n]+)["']""")
# the markdown files at the repository's root, which are pages too
ROOT_PAGES = sorted(p.name for p in ROOT.glob("*.md"))
ROOT_PAGE = re.compile(r"(?<![\w.-])(" + "|".join(map(re.escape, ROOT_PAGES)) + r")(?![\w.-])")
# a Makefile target's line, whose help after ## names no file it reads
MAKE_HELP = re.compile(r"^([\w.-][\w. -]*:[^=#]*?)\s*##.*$")


def scanned_files():
    """The files whose pages count, each with how its pages are read: the
    Rust, Python and shell under crates/ and tools/, each script without a
    suffix that starts with #!, and the Makefile. Fuzz inputs, goldens and
    build output are left out. This tool's own folder is read only for the
    paths it joins onto the repository's root, because its tests and their
    fixtures spell out page names that no code reads."""
    yield "Makefile", ROOT / "Makefile", "line"
    for top in ("crates", "tools"):
        for path in sorted((ROOT / top).rglob("*")):
            rel = path.relative_to(ROOT).as_posix()
            if not path.is_file():
                continue
            if any(p in ("target", "corpus", "goldens", "fuzz") for p in path.parts):
                continue
            if rel.startswith("tools/ci/"):
                kind = "rooted"
            elif path.suffix == ".sh":
                kind = "line"
            elif path.suffix == ".rs":
                kind = "rust"
            elif path.suffix == ".py":
                kind = "python"
            elif path.suffix == "":
                with open(path, "rb") as f:
                    first = f.readline()
                if not first.startswith(b"#!"):
                    continue
                kind = "python" if b"python" in first else "line"
            else:
                continue
            yield rel, path, kind


def is_comment(line):
    t = line.strip()
    if t.startswith("#[") or t.startswith("#!["):
        return False
    return t.startswith(("//", "#", "*", "/*"))


def normal(rest):
    """The docs path that `rest`, the text after "docs/" in a literal,
    names: a placeholder becomes x, and a glob or a trailing slash or full
    stop ends it."""
    rest = re.sub(r"\{[^}]*\}", "x", rest)
    rest = re.match(r"[\w.*/-]*", rest).group(0)
    rest = rest.split("*", 1)[0].rstrip("./")
    return "docs/" + rest if rest else "docs"


def joined(tail):
    """The path that the segments in `tail` join to."""
    return "/".join(s.strip("/") for s in SEGMENT.findall(tail) if s.strip("/"))


def last_path(before):
    """The path that `before` ends in: on a line, a path starts after the
    last space, quote or opening bracket."""
    return re.split(r"[\s\"'(=`\[]", before)[-1]


def after_folder(before):
    """Whether a docs/ that `before` precedes in its literal may start at
    the repository's root: `before` ends in a folder named .. or in a
    word, such as a variable."""
    segment = last_path(before).rstrip("/").rsplit("/", 1)[-1]
    return segment in ("", "..") or re.fullmatch(r"\$?\{?\w*\}?", segment) is not None


def at_root(before, on_a_line):
    """Whether a name that `before` precedes in its literal is a file or a
    folder at the repository's root: `before` climbs two folders or more,
    as from a crate's folder, or ends in a variable that holds the root,
    or, on a line of the Makefile or of a shell script, the name stands as
    a word of its own."""
    if before.endswith("/"):
        segments = last_path(before).rstrip("/").split("/")
        trailing = 0
        for segment in reversed(segments):
            if segment != "..":
                break
            trailing += 1
        return trailing >= 2 or ROOT_VAR.fullmatch(segments[-1]) is not None
    return on_a_line and (not before or before[-1] in " \t(`'\"=[")


def pages_named(kind, text):
    """Each page that one file's `text` names outside comments, for a file
    read as `kind`: rust, python, line (the Makefile and shell scripts,
    where a whole line counts) or rooted (only the paths joined onto a
    variable that holds the repository's root)."""
    found = set()
    for line in text.splitlines():
        if is_comment(line):
            continue
        for m in ROOTED.finditer(line):
            path = joined(m.group(1))
            if pages.in_pages(path):
                found.add(path)
        if kind == "rooted":
            continue
        if kind == "line":
            line = MAKE_HELP.sub(r"\1", line)
            pieces = [(0, line)]
        else:
            literal = LITERAL_PY if kind == "python" else LITERAL
            pieces = [(m.start(), m.group(1) if m.group(1) is not None else m.group(2))
                      for m in literal.finditer(line)]
        heads = set()
        for m in JOIN.finditer(line):
            tail = joined(m.group(1))
            found.add("docs/" + tail if tail else "docs")
            if tail:
                heads.add(m.start())
        for start, piece in pieces:
            if start in heads:
                continue
            for m in DOCS.finditer(piece):
                before = piece[:m.start()]
                bare = not m.group(0).endswith("/")
                if bare and not at_root(before, False):
                    continue
                if before and before[-1] not in " \t(`'=[" and not after_folder(before):
                    continue
                found.add("docs" if bare else normal(piece[m.end():]))
            for m in ROOT_PAGE.finditer(piece):
                if at_root(piece[:m.start()], kind == "line"):
                    found.add(m.group(1))
    return found


def docs_paths():
    """Each (file, page) that the Makefile and the code under crates/ and
    tools/ name outside comments: a path under docs/ or a markdown file at
    the root, in a string literal (in the Makefile or a shell script,
    anywhere on the line), as a path joined from "docs" and the literals
    after it, or as a path joined onto the repository's root."""
    found = set()
    for rel, path, kind in scanned_files():
        try:
            text = path.read_text()
        except UnicodeDecodeError:
            continue
        found |= {(rel, page) for page in pages_named(kind, text)}
    return found


if __name__ == "__main__":
    unittest.main()
