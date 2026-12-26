#!/usr/bin/env python3
"""Checks that nothing in this repository depends on vtium-config or on
vtium-tools.

    python3 -I -B tools/ci/test_no_config.py

vtium-config, the configuration tool, and vtium-tools, the small tools that a
person runs as `vt`, have repositories of their own, which take crates from
this one. A dependency the other way round would tie two repositories in a
circle, and the console could no longer be built, tested and released alone.
So the check fails on:

- a crate of theirs in a Cargo.toml, as the crate itself, a dependency or a
  workspace member, by its name, its path or its repository, and a program of
  vtium-tools that a Cargo.toml builds;
- a crate of theirs in a Cargo.lock;
- a path into their folders or into a checkout of their repositories
  beside this one, or a cargo command or list of cargo's arguments that names
  one of their packages or programs, in any other file but the pages, which
  may tell a reader about them. The programs under docs/scripts are no pages;
- the names vtium-ansi, vtium-clipboard and vticlip anywhere in those same
  files, and an installed file bin/vt or bin/vtium-tools. The first three
  name programs that this repository held, which are `vt art` and `vt copy`
  in vtium-tools now.

vtium-config-terminal stays here, because vtium-widgets and the tools in
other repositories use it. The vtium-config program is no
dependency either: `vtium config` runs the one that is installed, and so do
the locale scripts and the VT review.

References:
- ADR-1531: each part of vtium has a repository of its own, and the console
  depends on none of its tools.
"""

import os
import re
import subprocess
import tempfile
import tomllib
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

# The packages of vtium-config's repository. vtium-config-terminal and its
# fuzz targets are here.
CONFIG = r"vtium-(?:config(?!-terminal)(?:-[a-z-]+)?|spectrum|tui-review|use-cases)(?![\w-])"
# The packages of vtium-tools' repository.
TOOLS = r"vtium-(?:tools|art)(?:-fuzz)?(?![\w-])"
# The two programs that were crates here, by each of their names. The
# capability vtium-clipboard-copy keeps its name, and this passes over it.
OLD = r"(?<![\w-])(?:vtium[-_](?:ansi|clipboard)(?:-fuzz)?|vticlip)(?![\w-])"
PACKAGE = rf"(?:{CONFIG}|{TOOLS}|{OLD})"
LEFT = re.compile(PACKAGE)
# What may stand between cargo's option and the package it names: spaces, an
# equals sign, a line's continuation, or the quotes, commas and .arg() calls
# of a list of arguments in Python or Rust.
BETWEEN = r"""(?:[\s"',=\\()\[\]&]|\.args?\b)*"""
# A path into the folders that went with them or into a checkout of their
# repositories, a package or a program cargo is told of, one of the old names
# anywhere, or vtium-tools' program and its short name vt as installed files.
# A test gives tools/vt/units.sh the path "/usr/bin/vt ium", which is no such
# file.
USE = re.compile(rf"crates/{PACKAGE}|tools/(?:tui-review|use-cases)(?![\w-])"
                 r"|\.\./vtium-(?:config|tools)(?![\w-])|vtium-(?:config|tools)/(?:crates|tools|packaging|src/|Cargo\.)"
                 rf"|{OLD}|(?<![\w-])bin/(?:vtium-tools|vt)(?![\w-]| ium)"
                 rf"|(?<![\w-])(?:-p|--package|--bin){BETWEEN}{PACKAGE}")
REPOSITORY = re.compile(r"vtium/vtium-(?:config|tools)(?![\w-])")

# The files that may name a path or a package of theirs: this one; the
# dictionary of vtium's terms, which says where each word stands in the code
# of vtium's and vtium-config's repositories; and the scenario that explains
# why its capability is named for vtium-clipboard.
MAY_NAME = {"tools/ci/test_no_config.py", "tools/strings/dictionary.tsv",
            "tools/conformance/scenarios/vtium-clipboard-copy.scenario"}


def home(name):
    """The repository that holds `name`, a match of PACKAGE or USE."""
    return "vtium-config" if re.search(rf"{CONFIG}|tools/(?:tui-review|use-cases)", name) else "vtium-tools"


def dependencies(value, table=""):
    """Each dependency below a parsed Cargo.toml: (its name there, its
    package, its path, its repository)."""
    if not isinstance(value, dict):
        return
    for key, inner in value.items():
        if table.endswith("dependencies") or table == "patch":
            inner = inner if isinstance(inner, dict) else {}
            if table == "patch":
                yield from dependencies(inner, "dependencies")
            else:
                yield key, inner.get("package", key), inner.get("path", ""), inner.get("git", "")
        else:
            yield from dependencies(inner, key)


def leads_there(path):
    """Whether `path`, from a Cargo.toml, leads to a crate of vtium-config's or
    vtium-tools': one of their folders, or a checkout of their repositories,
    whatever the crate's folder is named there."""
    return bool(USE.search(path)) or any(LEFT.fullmatch(part) for part in path.split("/"))


def manifest_findings(text):
    """Why the Cargo.toml `text` holds or takes a crate of theirs, one line
    each."""
    manifest = tomllib.loads(text)
    package = manifest.get("package", {}).get("name", "")
    if LEFT.fullmatch(package):
        yield f"the package {package} belongs to {home(package)}"
    for target in [manifest.get("lib", {}), *manifest.get("bin", [])]:
        name = target.get("name", "")
        if LEFT.fullmatch(name) or name == "vt":
            yield f"the program {name} belongs to {home(name)}"
    for name, package, path, git in dependencies(manifest):
        if LEFT.fullmatch(package) or leads_there(path) or REPOSITORY.search(git):
            yield f"the dependency {name} is a crate of {home(f'{package} {path} {git}')}"
    for member in manifest.get("workspace", {}).get("members", []):
        if leads_there(member):
            yield f"the workspace member {member} is a crate of {home(member)}"


def findings(root, files):
    """Each dependency on vtium-config or vtium-tools in `files`, paths below
    `root`, as `path: why`."""
    out = []
    for path in files:
        page = path.startswith("docs/") and not path.startswith("docs/scripts/")
        if path in MAY_NAME or page or path.endswith(".md"):
            continue
        try:
            with open(os.path.join(root, path), encoding="utf-8") as f:
                text = f.read()
        except (UnicodeDecodeError, FileNotFoundError, IsADirectoryError):
            continue  # a picture, a file deleted and not yet committed, or a link to a folder
        name = os.path.basename(path)
        if name == "Cargo.toml":
            out += [f"{path}: {why}" for why in manifest_findings(text)]
        elif name == "Cargo.lock":
            for package in tomllib.loads(text).get("package", []):
                if LEFT.fullmatch(package["name"]):
                    out.append(f"{path}: the package {package['name']} is a crate of {home(package['name'])}")
        else:
            # a list of arguments can spread over lines, so the whole text is read
            for use in USE.finditer(text):
                n = text.count("\n", 0, use.start()) + 1
                out.append(f"{path}:{n}: {' '.join(use.group().split())} is in the repository {home(use.group())}")
    return out


class NoConfig(unittest.TestCase):
    def check(self, path, text):
        with tempfile.TemporaryDirectory() as root:
            os.makedirs(os.path.dirname(os.path.join(root, path)), exist_ok=True)
            with open(os.path.join(root, path), "w", encoding="utf-8") as f:
                f.write(text)
            return findings(root, [path])

    def test_nothing_here_depends_on_vtium_config_or_vtium_tools(self):
        files = subprocess.run(["git", "-C", ROOT, "ls-files", "-z"], check=True, capture_output=True,
                               text=True).stdout.split("\0")[:-1]
        # The list holds the manifests, so an empty or a wrong one fails.
        self.assertIn("crates/vtium/Cargo.toml", files)
        self.assertIn("Cargo.lock", files)
        self.assertEqual(findings(ROOT, files), [])

    def test_a_manifest_that_takes_a_crate_of_vtium_configs_is_found(self):
        for table, line in (
                ("dependencies", 'vtium-config-core = { path = "../vtium-config-core" }'),
                ("dev-dependencies", 'vtium-config = { git = "https://github.com/vtium/vtium-config", rev = "1" }'),
                ("dependencies", 'core = { package = "vtium-config-core", version = "1" }'),
                ("dependencies", 'core = { path = "../vtium-config-core" }'),
                ("dependencies", 'core = { git = "ssh://git@github.com/vtium/vtium-config.git" }'),
                ("dependencies", "vtium-spectrum.workspace = true"),
                ("dependencies", 'vtium-config = "0.1"'),
                ("target.'cfg(unix)'.dependencies", 'vtium-config-tui = "0.1"'),
                ("workspace.dependencies", 'vtium-config-macro = { path = "crates/vtium-config-macro" }'),
                ("patch.crates-io", 'vtium-use-cases = { path = "tools/use-cases" }'),
                ("workspace", 'members = ["crates/*", "tools/tui-review"]')):
            with self.subTest(table=table, line=line):
                self.assertEqual(len(self.check("crates/a/Cargo.toml", f"[{table}]\n{line}\n")), 1)

    def test_a_lock_file_a_path_and_a_cargo_command_are_found(self):
        lock = '[[package]]\nname = "vtium-config-core"\nversion = "0.1.0"\n'
        self.assertEqual(len(self.check("crates/a/fuzz/Cargo.lock", lock)), 1)
        for path, line in (("crates/a/src/lib.rs", 'include_str!("../../../crates/vtium-config-core/src/a.tsv")'),
                           ("Makefile", "\tcargo test -p vtium-config --test screens"),
                           ("Makefile", "\tcargo build --package=vtium-config-tui"),
                           ("tools/a/run", "tools/use-cases/plan"),
                           (".github/workflows/ci.yml", "      - run: cargo run -p vtium-spectrum")):
            with self.subTest(line=line):
                found = self.check(path, "first\n" + line + "\n")
                self.assertEqual(len(found), 1, found)
                self.assertTrue(found[0].startswith(f"{path}:2: "), found)

    def test_a_path_into_a_checkout_beside_this_one_is_found(self):
        path = "../../../vtium-config/crates/core"
        for table, line in (
                ("dependencies", f'x = {{ path = "{path}" }}'),
                ("target.'cfg(unix)'.dependencies", f'x = {{ path = "{path}" }}'),
                ("target.x86_64-unknown-linux-gnu.dev-dependencies.x", f'path = "{path}"'),
                ("target.'cfg(unix)'.build-dependencies", f'x = {{ path = "{path}/" }}'),
                ("workspace.dependencies", 'x = { path = "../vtium-config" }'),
                ("patch.'https://github.com/vtium/vtium'", f'x = {{ path = "{path}" }}'),
                ("workspace", 'members = ["crates/*", "../vtium-config/crates/core"]')):
            with self.subTest(table=table, line=line):
                self.assertEqual(len(self.check("crates/a/Cargo.toml", f"[{table}]\n{line}\n")), 1)
        for line in ("\tcargo build --manifest-path ../vtium-config/Cargo.toml",
                     "\tcp $(HOME)/src/vtium-config/crates/core/src/a.tsv ."):
            with self.subTest(line=line):
                self.assertEqual(len(self.check("Makefile", line + "\n")), 1)

    def test_a_package_in_a_list_of_arguments_is_found(self):
        for path, text in (("tools/a/run.py", 'run(["cargo", "run", "-p", "vtium-config"])'),
                           ("tools/a/run.py", "run(['cargo', 'test', '--package', 'vtium-config-core'])"),
                           ("tools/a/run.py", 'run(["cargo", "run", "--package=vtium-config"])'),
                           ("crates/a/tests/a.rs", '.args(["run", "-p", "vtium-spectrum"])'),
                           ("crates/a/tests/a.rs", '.arg("-p").arg("vtium-config")'),
                           ("tools/a/run.py", 'run(["cargo", "run",\n     "-p",\n     "vtium-config",\n])'),
                           ("Makefile", "\tcargo build -p \\\n\t  'vtium-config'")):
            with self.subTest(text=text):
                self.assertEqual(len(self.check(path, text + "\n")), 1)

    def test_a_program_that_cargo_builds_by_name_is_found(self):
        for text in ("cargo build --bin vtium-config", "cargo build --release --bin=vtium-config",
                     'run(["cargo", "build", "--bin", "vtium-config"])'):
            with self.subTest(text=text):
                self.assertEqual(len(self.check("tools/a/run", text + "\n")), 1)

    def test_a_script_of_the_docs_is_read_and_a_page_is_not(self):
        line = "cargo run -p vtium-config\n"
        self.assertEqual(len(self.check("docs/scripts/a", line)), 1)
        self.assertEqual(len(self.check("docs/scripts/lib/a.py", "open('crates/vtium-config/src/a.rs')\n")), 1)
        for page in ("docs/a.md", "docs/a.claims.tsv", "docs/scripts/README.md"):
            with self.subTest(page):
                self.assertEqual(self.check(page, line), [])

    def test_a_crate_that_builds_a_program_of_vtium_tools_is_found(self):
        for text in ('[package]\nname = "vtium-ansi"\n', '[package]\nname = "vtium-clipboard"\n',
                     '[package]\nname = "vtium-ansi-fuzz"\n', '[package]\nname = "vtium-tools"\n',
                     '[package]\nname = "copy"\n[[bin]]\nname = "vticlip"\npath = "src/main.rs"\n',
                     '[package]\nname = "copy"\n[[bin]]\nname = "vt"\n',
                     '[package]\nname = "art"\n[lib]\nname = "vtium_ansi"\n'):
            with self.subTest(text=text):
                found = self.check("crates/a/Cargo.toml", text)
                self.assertEqual(len(found), 1, found)
                self.assertIn("belongs to vtium-tools", found[0])

    def test_a_manifest_or_a_lock_file_that_takes_a_crate_of_vtium_tools_is_found(self):
        for line in ('vtium-ansi = { path = "../vtium-ansi" }', "vtium-clipboard.workspace = true",
                     'art = { package = "vtium-art", version = "0.1" }',
                     'art = { path = "../../../vtium-tools/crates/art" }',
                     'vtium-art = { git = "https://github.com/vtium/vtium-tools", rev = "1" }'):
            for table in ("dependencies", "dev-dependencies"):
                with self.subTest(line=line, table=table):
                    found = self.check("crates/a/Cargo.toml", f"[{table}]\n{line}\n")
                    self.assertEqual(len(found), 1, found)
                    self.assertIn("a crate of vtium-tools", found[0])
        for name in ("vtium-ansi", "vtium-clipboard", "vtium-tools", "vtium-art"):
            with self.subTest(name=name):
                self.assertEqual(len(self.check("Cargo.lock", f'[[package]]\nname = "{name}"\n')), 1)

    def test_an_install_rule_for_a_program_of_vtium_tools_is_found(self):
        for path, line in (("Makefile", "\tinstall -Dm755 a $(DESTDIR)$(PREFIX)/bin/vtium-clipboard"),
                           ("Makefile", "\tln -sfn a $(DESTDIR)$(PREFIX)/bin/vticlip"),
                           ("Makefile", "\tinstall -Dm755 a $(DESTDIR)/usr/bin/vtium-ansi"),
                           ("Makefile", "\tinstall -Dm644 -t $(1)/man1 $(MAN_DIR)/vtium-clipboard.1"),
                           ("Makefile", "\tln -sfn a $(DESTDIR)$(PREFIX)/bin/vt"),
                           ("Makefile", "\tinstall -Dm755 a $(DESTDIR)$(PREFIX)/bin/vtium-tools"),
                           ("Makefile", "\tcargo build --release -p vtium-tools"),
                           ("tools/strings/crates.tsv", "vtium-ansi"),
                           ("tools/a/src/lib.rs", "use vtium_clipboard::run;")):
            with self.subTest(line=line):
                found = self.check(path, "first\n" + line + "\n")
                self.assertEqual(len(found), 1, found)
                self.assertTrue(found[0].startswith(f"{path}:2: "), found)
                self.assertTrue(found[0].endswith("the repository vtium-tools"), found)

    def test_a_mention_of_vtium_tools_passes(self):
        for line in ("vt copy, from vtium-tools, sends the same sequence", "https://github.com/vtium/vtium-tools",
                     "# capability: vtium-clipboard-copy", "scenarios/vtium-clipboard-copy.scenario",
                     "tools/vt/units.sh", "/usr/bin/vtium", "$(DESTDIR)/usr/bin/vtium-gallery"):
            with self.subTest(line=line):
                self.assertEqual(self.check("tools/a/run", line + "\n"), [])

    def test_vtium_config_terminal_and_the_installed_program_pass(self):
        self.assertEqual(self.check("crates/a/Cargo.toml", '[dependencies]\nvtium-config-terminal = '
                                    '{ path = "../vtium-config-terminal" }\n'), [])
        self.assertEqual(self.check("crates/a/Cargo.lock", '[[package]]\nname = "vtium-config-terminal"\n'
                                    '[[package]]\nname = "vtium-config-terminal-fuzz"\n'), [])
        for line in ('Command::new("vtium-config").arg("get")', "/usr/bin/vtium-config apply DIR",
                     "command vtium-config look use locale-ja", 'dir.join("vtium-config")',
                     "cargo test -p vtium-config-terminal", "crates/vtium-config-terminal/src/query.rs",
                     '["cargo", "test", "-p", "vtium-config-terminal"]',
                     "https://github.com/vtium/vtium-config", "https://github.com/vtium/vtium-config/issues/1",
                     "https://github.com/vtium/vtium-config/blob/main/docs/design-notes/vtium-config/index.md",
                     "/run/vtium-vt/vtium-config", '"$disc"/vtium-config',
                     "make tier3 VARIANTS=trial VTIUM_CONFIG_BIN=PATH",
                     "$(if $(VTIUM_CONFIG_BIN),--vtium-config '$(VTIUM_CONFIG_BIN)')"):
            for path in ("tools/a/run", "docs/scripts/a"):
                with self.subTest(line=line, path=path):
                    self.assertEqual(self.check(path, line + "\n"), [])


if __name__ == "__main__":
    unittest.main()
