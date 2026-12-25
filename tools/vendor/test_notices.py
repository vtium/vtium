#!/usr/bin/env python3
"""Self-test for tools/vendor/notices, the notices of the crates that a program links.

    python3 -I -B tools/vendor/test_notices.py

Most tests run the script on a workspace of their own, whose outside crates are in a vendor/ folder that the tests write, so cargo needs no network and no registry. The tests of vtium's own tree need the crates that Cargo.lock names, which `cargo fetch --locked` gets.
"""

import importlib.machinery
import importlib.util
import json
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SCRIPT = HERE / "notices"
_loader = importlib.machinery.SourceFileLoader("notices", str(SCRIPT))
_spec = importlib.util.spec_from_loader("notices", _loader)
notices = importlib.util.module_from_spec(_spec)
_loader.exec_module(notices)

TARGET = "x86_64-unknown-linux-gnu"
MIT = (HERE / "notices-data" / "MIT.txt").read_text()
APACHE = "Apache License\nVersion 2.0, January 2004\n\n(c) You must retain all copyright notices.\n\nCopyright 2021 The Alpha Authors\n"
ZLIB = "This software is provided 'as-is', without any express or implied warranty.\nAltered source versions must be plainly marked as such.\n"

# The outside crates of the test workspace: Cargo.toml's lines after the name and the version, and the crate's other files.
CRATES = {
    "alpha": ('license = "MIT OR Apache-2.0"\nrepository = "https://example.invalid/alpha"\n[dependencies]\nbeta = "1"',
              {"LICENSE-MIT": "Copyright (c) 2020 Ada Alpha\n\n" + MIT, "LICENSE-APACHE": APACHE}),
    # The same text as alpha's, wrapped in another way.
    "beta": ('license = "MIT"', {"LICENSE": "The MIT License\n\nCopyright (c) 2019 Bo Beta\nCopyright (c) 2022 Bea Beta\n\n" + " ".join(MIT.split()) + "\n",
                                 "src/table.rs": "/*\n * Copyright 1999 Table Makers\n *\n * Permission to use, copy, modify this table for any purpose is granted.\n */\npub const T: u8 = 0;\n// Copyright 2018 Cy Coder\npub const U: u8 = 0;\n",
                                 "tests/data/LICENSE": "Copyright 2001 Test Data\n"}),
    "bare": ('license = "MIT"\nauthors = ["Gil Bare <gil@example.invalid>"]\nrepository = "https://example.invalid/bare"', {}),
    "deriver": ('license = "Zlib"\n[lib]\nproc-macro = true\n[dependencies]\nmacro-parser = "1"', {"LICENSE": "Copyright (c) 2023 Dee Deriver\n" + ZLIB}),
    "macro-parser": ('license = "MIT"', {"LICENSE": MIT}),
    "extra": ('license = "MIT"', {"LICENSE": "Copyright 2024 Ed Extra\n" + MIT}),
    "only-dev": ('license = "MIT"', {"LICENSE": MIT}),
    "only-windows": ('license = "MIT"', {"LICENSE": MIT}),
    "generator": ('license = "MIT"', {"LICENSE": "Copyright 2017 Jo Generator\n" + MIT}),
}
PROGRAM = """[package]
name = "program"
version = "0.1.0"
edition = "2021"
license = "MIT"
build = "build.rs"
[workspace]
members = ["helper"]
[features]
more = ["dep:extra"]
[dependencies]
alpha = "1"
bare = "1"
deriver = "1"
extra = { version = "1", optional = true }
[build-dependencies]
generator = "1"
[dev-dependencies]
only-dev = "1"
[target.'cfg(windows)'.dependencies]
only-windows = "1"
"""
HELPER = '[package]\nname = "helper"\nversion = "0.1.0"\nedition = "2021"\nlicense = "MIT"\n[[bin]]\nname = "the-helper"\npath = "src/main.rs"\n[dependencies]\nbeta = "1"\n'
CONFIG = '[source.crates-io]\nreplace-with = "vendored-sources"\n[source.vendored-sources]\ndirectory = "vendor"\n'
ROWS = "kind\tcrate\tvalue\treason\nbuild\tgenerator\tabsent\tIt prints flags.\n"


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def entries(text):
    """Each entry of the file by its crate's name and version."""
    crates = text.split("\nThe crates\n")[1].split("\nThe texts that several entries share\n")[0]
    out = {}
    for part in re.split(r"^-{72}\n", crates, flags=re.M)[1:]:
        out[part.split("\n", 1)[0]] = part
    return out


class Workspace(unittest.TestCase):
    """The script on a workspace whose crates the tests write."""

    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.src = Path(self._tmp.name) / "src"
        self.out = Path(self._tmp.name) / "out" / "crate-notices.txt"
        write(self.src / "Cargo.toml", PROGRAM)
        write(self.src / "helper/Cargo.toml", HELPER)
        for main in ("src/main.rs", "build.rs", "helper/src/main.rs"):
            write(self.src / main, "fn main() {}\n")
        write(self.src / ".cargo/config.toml", CONFIG)
        write(self.src / "deny.toml", '[licenses]\nallow = ["Apache-2.0", "MIT", "Zlib"]\n')
        write(self.src / "tools/vendor/notices-data/crates.tsv", ROWS)
        lock = "version = 4\n"
        for name, (manifest, files) in CRATES.items():
            self.crate(name, manifest, files)
            needs = re.findall(r'^([a-z-]+) = "1"$', manifest, re.M)
            lock += f'\n[[package]]\nname = "{name}"\nversion = "1.0.0"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\nchecksum = "{"0" * 64}"\n'
            lock += f"dependencies = {json.dumps(needs)}\n" if needs else ""
        lock += '\n[[package]]\nname = "helper"\nversion = "0.1.0"\ndependencies = ["beta"]\n'
        lock += '\n[[package]]\nname = "program"\nversion = "0.1.0"\ndependencies = ["alpha", "bare", "deriver", "extra", "generator", "only-dev", "only-windows"]\n'
        write(self.src / "Cargo.lock", lock)

    def tearDown(self):
        self._tmp.cleanup()

    def crate(self, name, manifest, files):
        folder = self.src / "vendor" / name
        write(folder / "Cargo.toml", f'[package]\nname = "{name}"\nversion = "1.0.0"\nedition = "2021"\n{manifest}\n')
        write(folder / "src/lib.rs", "")
        write(folder / ".cargo-checksum.json", json.dumps({"files": {}, "package": "0" * 64}))
        for path, text in files.items():
            write(folder / path, text)

    def run_script(self, *programs, target=TARGET):
        return subprocess.run(["python3", "-I", "-B", str(SCRIPT), "write", str(self.src), str(self.out), "--target", target, *programs],
                              capture_output=True, text=True, check=False)

    def written(self, *programs, **more):
        done = self.run_script(*programs, **more)
        self.assertEqual(done.returncode, 0, done.stderr)
        return self.out.read_text(encoding="utf-8")

    def refused(self, *programs):
        done = self.run_script(*programs)
        self.assertEqual(done.returncode, 1, done.stdout + done.stderr)
        self.assertFalse(self.out.exists())
        return done.stderr

    def test_the_file_lists_what_the_program_links_and_nothing_else(self):
        # No dev dependency, no build dependency whose output is not in the
        # program, no crate of another target or of a feature that is off,
        # and none that only a procedural macro runs on.
        text = self.written("program")
        self.assertEqual(list(entries(text)), ["alpha 1.0.0", "bare 1.0.0", "beta 1.0.0", "deriver 1.0.0"])
        self.assertIn("- program 0.1.0\n", text)
        self.assertIn("Writes code that is compiled into: program\n", entries(text)["deriver 1.0.0"])

    def test_a_feature_and_a_target_bring_their_crates(self):
        text = self.written("program:more")
        self.assertIn("    Copyright 2024 Ed Extra\n", entries(text)["extra 1.0.0"])
        self.assertIn("- program 0.1.0, with the features more\n", text)
        self.assertIn("only-windows 1.0.0", entries(self.written("program", target="x86_64-pc-windows-gnu")))

    def test_every_copyright_line_is_there(self):
        # Those above a text that is printed once, those of the license
        # that is not taken, and those in a comment.
        crates = entries(self.written("program"))
        self.assertIn("LICENSE-MIT:\n    Copyright (c) 2020 Ada Alpha\n    [text 1]\n", crates["alpha 1.0.0"])
        self.assertIn("LICENSE:\n    The MIT License\n    Copyright (c) 2019 Bo Beta\n    Copyright (c) 2022 Bea Beta\n    [text 1]\n", crates["beta 1.0.0"])
        self.assertIn("Other copyright lines in its files:\n    Copyright 2021 The Alpha Authors\n", crates["alpha 1.0.0"])
        self.assertIn("Other copyright lines in its files:\n    Copyright 2018 Cy Coder\n", crates["beta 1.0.0"])

    def test_a_permission_notice_in_a_comment_is_printed_whole(self):
        beta = entries(self.written("program"))["beta 1.0.0"]
        self.assertIn("In src/table.rs:\n    Copyright 1999 Table Makers\n\n    Permission to use, copy, modify this table for any purpose is granted.\n", beta)
        self.assertNotIn("Test Data", beta)

    def test_a_shared_text_is_printed_once(self):
        text = self.written("program")
        self.assertEqual(" ".join(text.split()).count("Permission is hereby granted, free of charge"), 1)
        self.assertIn(" ".join(MIT.split()), " ".join(text.split("several entries share")[-1].split()))

    def test_a_choice_of_licenses_names_the_one_taken(self):
        text = self.written("program")
        self.assertIn("License: MIT OR Apache-2.0, taken under MIT\n", entries(text)["alpha 1.0.0"])
        self.assertIn("License: MIT\n", entries(text)["beta 1.0.0"])
        self.assertNotIn("Version 2.0, January 2004", text)

    def test_a_choice_that_ships_its_text_comes_before_one_that_does_not(self):
        (self.src / "vendor/alpha/LICENSE-MIT").unlink()
        alpha = entries(self.written("program"))["alpha 1.0.0"]
        self.assertIn("taken under Apache-2.0\n", alpha)
        self.assertIn("Version 2.0, January 2004", alpha)

    def test_a_license_that_deny_toml_does_not_allow_stops_it(self):
        write(self.src / "deny.toml", '[licenses]\nallow = ["MIT"]\n')
        self.assertIn("deny.toml allows no license of deriver 1.0.0, which is under Zlib", self.refused("program"))

    def test_a_crate_without_a_license_file_gets_the_standard_text(self):
        bare = entries(self.written("program"))["bare 1.0.0"]
        for line in ("Repository: https://example.invalid/bare\n", "License: MIT\n",
                     "The crate ships no text of its license. Its Cargo.toml names these authors: Gil Bare <gil@example.invalid>\n",
                     "The standard text of MIT:\n    [text 1]\n"):
            self.assertIn(line, bare)

    def test_a_crate_with_neither_a_text_nor_a_row_stops_it(self):
        (self.src / "vendor/deriver/LICENSE").unlink()
        self.assertIn("deriver 1.0.0 ships no text of Zlib", self.refused("program"))
        # A row for another license of the crate does not cover this one.
        rows = self.src / "tools/vendor/notices-data/crates.tsv"
        write(rows, ROWS + "text\tderiver\tMIT\tNo.\n")
        self.assertIn("deriver 1.0.0 ships no text of Zlib", self.refused("program"))
        write(rows, ROWS + "text\tderiver\tZlib\tIts README gives the license.\n")
        self.assertIn("Zlib: Its README gives the license.\n", entries(self.written("program"))["deriver 1.0.0"])

    def test_a_program_s_own_standard_text_is_read_too(self):
        (self.src / "vendor/deriver/LICENSE").unlink()
        write(self.src / "tools/vendor/notices-data/Zlib.txt", ZLIB)
        self.assertIn("The standard text of Zlib:\n", entries(self.written("program"))["deriver 1.0.0"])

    def test_a_build_dependency_needs_a_row(self):
        rows = self.src / "tools/vendor/notices-data/crates.tsv"
        write(rows, "kind\tcrate\tvalue\treason\n")
        self.assertIn("the build script of program uses generator", self.refused("program"))
        write(rows, ROWS.replace("absent", "output"))
        self.assertIn("    Copyright 2017 Jo Generator\n", entries(self.written("program"))["generator 1.0.0"])

    def test_several_programs_share_one_file(self):
        crates = entries(self.written("program", "helper"))
        self.assertIn("Linked into: program, the-helper\n", crates["beta 1.0.0"])
        self.assertIn("Linked into: program\n", crates["alpha 1.0.0"])
        self.assertEqual(list(entries(self.written("helper"))), ["beta 1.0.0"])

    def test_the_same_programs_give_the_same_bytes(self):
        first = self.written("program:more", "helper")
        self.assertEqual(first, self.written("program:more", "helper"))
        self.assertEqual(self.written("program+helper"), self.written("program", "helper"))
        self.assertNotIn(str(self.src), first)

    def test_a_row_it_cannot_read_and_wrong_arguments(self):
        write(self.src / "tools/vendor/notices-data/crates.tsv", ROWS + "build\tx\tperhaps\tNo.\n")
        self.assertIn("cannot read line 3", self.refused("program"))
        self.assertIn("cannot read the program 'a b'", self.refused("a b"))
        self.assertEqual(self.run_script().returncode, 2)
        self.assertEqual(self.run_script("--features", "x").returncode, 2)


class Parts(unittest.TestCase):
    def test_alternatives(self):
        self.assertEqual(notices.alternatives("MIT/Apache-2.0"), [("MIT",), ("Apache-2.0",)])
        self.assertEqual(notices.alternatives("(MIT OR Apache-2.0) AND Unicode-3.0"), [("MIT", "Unicode-3.0"), ("Apache-2.0", "Unicode-3.0")])
        self.assertEqual(notices.alternatives("MIT OR Apache-2.0 AND ISC"), [("MIT",), ("Apache-2.0", "ISC")])
        self.assertEqual(notices.alternatives("Apache-2.0 WITH LLVM-exception OR MIT"), [("Apache-2.0 WITH LLVM-exception",), ("MIT",)])
        for wrong in ("", "MIT OR", "(MIT", "MIT Apache-2.0", "MIT)"):
            with self.assertRaisesRegex(notices.NoticesError, "cannot read the license expression"):
                notices.alternatives(wrong)

    def test_copyright_lines(self):
        for line in ("Copyright (c) 2015", "Copyright (c) The Rust Project Developers", "© 2025 Unicode®, Inc.", "COPYRIGHT 2020 Someone",
                     "Copyright The HarfBuzz Authors", "Copyright © 2017 Victoria Brekenfeld", "(c) 2012 Someone"):
            self.assertTrue(notices.is_copyright(line), line)
        for line in ("Copyright [yyyy] [name of copyright owner]", "copyright notice, this list of conditions", "(c) You must retain, in the Source form",
                     "Copyright (c) <year> <owner>", "copyright license to reproduce, prepare Derivative Works of,", "COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES"):
            self.assertFalse(notices.is_copyright(line), line)

    def test_a_git_crate_leaves_out_what_its_vendored_copy_lacks(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write(root / "Cargo.toml", '[package]\nname = "x"\nversion = "1.0.0"\nexclude = ["data/**", "*.tmp", "/top"]\n')
            for path in ("LICENSE", "src/lib.rs", "src/top", "data/LICENSE", "a.tmp", "src/b.tmp", "top", "gen/Cargo.toml", "gen/LICENSE", ".git/LICENSE", "tests/LICENSE"):
                write(root / path, "x")
            package = {"manifest_path": str(root / "Cargo.toml"), "source": "git+https://example.invalid/x#0"}
            self.assertEqual(notices.files_of(package)[1], ["Cargo.toml", "LICENSE", "src/lib.rs", "src/top"])
            write(root / "Cargo.toml", '[package]\nname = "x"\nversion = "1.0.0"\ninclude = ["src", "LICENSE"]\n')
            self.assertEqual(notices.files_of(package)[1], ["LICENSE", "data/LICENSE", "src/b.tmp", "src/lib.rs", "src/top"])


class Vtium(unittest.TestCase):
    """The script on vtium's own tree, so that a new crate without a license text, or a new build dependency without a row, fails here and not in a package build."""

    MINSPEC = ("vtium", "vtium-font-helper")
    ORDINARY = ("vtium:images logind gpu", "vtium-font-helper+vtium-image-helper")
    EVERY = ("vtium:images logind gpu bidi libseat filters scroll-pan split session-processes smooth-scroll", "vtium-font-helper+vtium-image-helper")

    def tree(self, target, program):
        """The outside crates that `cargo tree` names for a program, but those a procedural macro runs on."""
        packages, _, features = program.partition(":")
        args = [a for p in packages.split("+") for a in ("-p", p)] + (["--features", features] if features else [])
        out = set()
        for edges in ("normal,no-proc-macro", "normal"):
            done = subprocess.run(["cargo", "tree", *args, "--target", target, "-e", edges, "--prefix", "none", "--no-dedupe", "--offline", "--locked"],
                                  cwd=ROOT, capture_output=True, text=True, check=True)
            for line in filter(None, done.stdout.splitlines()):
                name, version, *rest = line.split(" ")
                if (edges != "normal" or "(proc-macro)" in rest) and not any(r.startswith("(/") for r in rest):
                    out.add(f"{name} {version[1:]}")
        return out

    def test_the_file_lists_the_crates_of_cargo_tree(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "crate-notices.txt"
            for target in (TARGET, "aarch64-unknown-linux-gnu", "armv7-unknown-linux-gnueabihf"):
                for programs in (self.MINSPEC, self.ORDINARY, self.EVERY):
                    with self.subTest(target=target, programs=programs):
                        done = subprocess.run([str(SCRIPT), "write", str(ROOT), str(out), "--target", target, *programs], capture_output=True, text=True, check=False)
                        self.assertEqual(done.returncode, 0, done.stderr)
                        listed = entries(out.read_text(encoding="utf-8"))
                        self.assertEqual(set(listed), set().union(*(self.tree(target, p) for p in programs)))


if __name__ == "__main__":
    unittest.main()
