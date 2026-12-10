#!/usr/bin/env python3
"""Self-test for tools/ci/pages and its table, tools/ci/pages.tsv.

    python3 -I -B tools/ci/test_pages.py

The first tests run the script on small git repositories they make, each
with a table of its own, and read its exit status and its output. The rest
read the real table: each command it runs names a package and a test that
exist, none builds the vtium crate, and each docs path that the code in
crates/ and tools/ names is matched by a row or listed in ALLOWED with why.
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

# Docs paths that the code in crates/ and tools/ names, which no row of the
# table needs to match: each is a file and a pattern of docs paths it names,
# with why no test that a change to pages alone could break reads them.
ALLOWED = [
    ("tools/site/", "docs/**", "vtium-site reads the pages, and the Docs workflow runs its tests on every change."),
    ("tools/site/", "docs", "vtium-site reads the pages, and the Docs workflow runs its tests on every change."),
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
        if words[0].startswith("python3"):
            files = [w for w in words[1:] if not w.startswith("-")]
            if not files or not (ROOT / files[0]).is_file():
                return [f"{files[:1]} is no file"]
            if len(files) > 1 and f"class {files[1]}(" not in (ROOT / files[0]).read_text():
                return [f"{files[0]} has no class {files[1]}"]
            return []
        if (ROOT / words[0]).is_file():
            return [] if os.access(ROOT / words[0], os.X_OK) else [f"{words[0]} is not executable"]
        return [f"{words[0]} is neither cargo, python3 nor a script of the repository"]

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
        # build of all, either as the package a command names or as one of
        # that package's dependencies of any kind. A generated row names the
        # command that writes the page again, which may build it.
        graph = dependency_graph()
        for row in self.rows:
            if row.kind != "test":
                continue
            for package in re.findall(r"-p (\S+)", row.command):
                with self.subTest(row=row.line, package=package):
                    self.assertFalse("vtium" in reach(graph, package), f"{package} builds the vtium crate")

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
        listed = re.findall(r"^\| (.+?) \|", section, re.M)[2:]
        self.assertTrue(listed)
        for cell in listed:
            for name in re.findall(r"`([^`]+)`", cell):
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
DOCS = re.compile(r"docs/")
JOIN = re.compile(r'"docs"((?:\s*(?:,|/|\)\s*\.join\()\s*"[^"]+")*)')
SEGMENT = re.compile(r'"([^"]+)"')


def scanned_files():
    """The source files under crates/ and tools/ whose docs paths count:
    Rust, Python and shell, and each script without a suffix that starts
    with #!. This tool and its table are left out, and so are fuzz inputs,
    goldens and build output."""
    for top in ("crates", "tools"):
        for path in sorted((ROOT / top).rglob("*")):
            rel = path.relative_to(ROOT).as_posix()
            if not path.is_file() or rel.startswith("tools/ci/"):
                continue
            if any(p in ("target", "corpus", "goldens", "fuzz") for p in path.parts):
                continue
            if path.suffix in (".rs", ".py", ".sh"):
                yield rel, path
            elif path.suffix == "":
                with open(path, "rb") as f:
                    if f.read(2) == b"#!":
                        yield rel, path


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


def docs_paths():
    """Each (file, docs path) that the code under crates/ and tools/ names
    outside comments: in a string literal (in a shell script, anywhere on
    the line), or as a path joined from "docs" and the literals after it."""
    found = set()
    for rel, path in scanned_files():
        try:
            text = path.read_text()
        except UnicodeDecodeError:
            continue
        for line in text.splitlines():
            if is_comment(line):
                continue
            pieces = [line] if rel.endswith(".sh") else LITERAL.findall(line)
            for piece in pieces:
                for m in DOCS.finditer(piece):
                    before = piece[:m.start()]
                    segment = before.rstrip("/").rsplit("/", 1)[-1] if before.endswith("/") else None
                    if before and not before[-1] in " \t(`'=[" and not (
                            segment is not None and (segment in ("", "..") or re.fullmatch(r"\$?\{?\w*\}?", segment))):
                        continue
                    found.add((rel, normal(piece[m.end():])))
            for m in JOIN.finditer(line):
                found.add((rel, "/".join(["docs"] + SEGMENT.findall(m.group(1)))))
    return found


if __name__ == "__main__":
    unittest.main()
