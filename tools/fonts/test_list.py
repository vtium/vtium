"""Tests of tools/fonts/list, which writes the list of the fonts the
vtium-fonts package activates, of its table packages.tsv, and of the line
make install-fonts stages the list with. Runs with no network and no
pacman: the Arch check is not run here.

The list must read as vtium-settings' batch reader reads a package's list,
so the tests hold it to that reader's rules: a line is a comment, blank,
or an absolute path with no `..` step and no NUL, at most PATH_MAX bytes,
and never a `-` line, which only batch.conf may hold. The file holds at
most BATCH_MAX bytes and its paths at most MERGED_BATCH_MAX, the values
crates/vtium-settings/src/bounds.rs gives them.

References:
- ADR-1205 D4, as amended on 2026-11-27: what vtium-fonts's list holds,
  where make install-fonts writes it, the table it is written from, and
  the format and bounds of a package's list.
- ADR-1204 D9: make install-fonts stages the catalog but the sets and
  layers a console package ships.
"""

import os
import re
import shutil
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
SCRIPT = os.path.join(HERE, "list")
TABLE = os.path.join(HERE, "packages.tsv")
CATALOG = os.path.join(ROOT, "crates", "vtium-config", "frits")
BOUNDS = os.path.join(ROOT, "crates", "vtium-settings", "src", "bounds.rs")
LIST = "share/vtium/batch.d/vtium-fonts.conf"
# The folder of the fonts every vtium build installs, which the list of a
# fresh install activates; the sets name it under /usr.
OWN = "/usr/share/vtium/fonts/"
# vtium-settings' batch.rs: the longest line it reads as a path.
PATH_MAX = 4096
# The sets the console packages ship, the Makefile's CONSOLE_FRITS.
CONSOLE_FRITS = ("terminus", "cullet-mono", "jetbrains-mono", "unifont-icons", "unscii-icons")


def bound(name):
    """The value bounds.rs gives the bound `name`, such as 64 * 1024."""
    with open(BOUNDS) as f:
        text = f.read()
    m = re.search(r'name: "' + name + r'",\s*value: ([0-9 *]+),', text)
    if not m:
        raise AssertionError(f"bounds.rs defines no {name}")
    value = 1
    for factor in m.group(1).split("*"):
        value *= int(factor)
    return value


def catalog_files():
    return sorted(os.path.join(d, n) for d, _, names in os.walk(CATALOG) for n in names
                  if n.endswith((".vtfrit", ".vtlayer")))


def sources(path):
    """The font sources the set or layer at `path` names, as the frit
    reader reads its lines: up to a `#`, trimmed, split at the first `=`."""
    out = []
    with open(path) as f:
        for line in f:
            body = line.split("#", 1)[0].strip()
            key, eq, value = body.partition("=")
            key = key.strip()
            if eq and (key == "source" or key.startswith("glyph-source-")):
                out.append(value.strip())
    return out


def table():
    with open(TABLE) as f:
        return [line.rstrip("\n").split("\t") for line in f if not line.startswith("#")]


def batch_lines(data):
    """The paths of a list as vtium-settings' batch reader takes them, or
    the first line it would ignore."""
    paths = []
    for n, raw in enumerate(data.split(b"\n"), 1):
        if len(raw) > PATH_MAX:
            raise AssertionError(f"line {n} is longer than {PATH_MAX} bytes")
        text = raw.decode("utf-8").strip()
        if not text or text.startswith("#"):
            continue
        if text.startswith("-"):
            raise AssertionError(f"line {n} is a - line, which a package's list cannot hold: {text}")
        if "\0" in text or not text.startswith("/") or ".." in text.split("/"):
            raise AssertionError(f"line {n} is not a plain absolute path: {text!r}")
        paths.append(text)
    return paths


class Table(unittest.TestCase):
    """packages.tsv names, for each font source the catalog names, the
    Arch package and the files the list activates."""

    def test_every_font_of_the_catalog_has_rows_and_every_row_a_font(self):
        named = {s for f in catalog_files() for s in sources(f)}
        rows = table()
        listed = {r[0] for r in rows}
        # vtium's own fonts are the fresh install's, not the package's
        missing = sorted(s for s in named - listed if OWN not in s)
        self.assertEqual(missing, [], "sources of the catalog with no row in packages.tsv")
        self.assertEqual(sorted(listed - named), [], "rows for a source no set or layer names")
        self.assertEqual(sorted(s for s in listed if OWN in s), [])

    def test_the_rows_are_sorted_whole_and_name_absolute_paths(self):
        rows = table()
        self.assertGreater(len(rows), 200)
        self.assertEqual(rows, sorted(rows, key=lambda r: (r[0], r[2])))
        self.assertEqual(len({(r[0], r[2]) for r in rows}), len(rows))
        for r in rows:
            self.assertEqual(len(r), 3, r)
            source, package, path = r
            self.assertRegex(package, r"^[a-z0-9][a-z0-9+._-]*$", r)
            self.assertTrue(path.startswith("/usr/share/") and ".." not in path.split("/"), r)
        # the four fonts vtium-fonts carries, in /usr/share/fonts/vtium
        carried = sorted(r[2] for r in rows if r[1] == "vtium-fonts")
        self.assertEqual(carried, ["/usr/share/fonts/vtium/Glass_TTY_VT220.ttf",
                                   "/usr/share/fonts/vtium/Px437_IBM_VGA_9x16.ttf",
                                   "/usr/share/fonts/vtium/Tiny5Mono.bdf",
                                   "/usr/share/fonts/vtium/unscii-8.bdf"])


class Install(unittest.TestCase):
    """make install-fonts stages the list beside the sets and layers."""

    def setUp(self):
        self.t = tempfile.mkdtemp(prefix="vtium-fontlist-")
        self.addCleanup(shutil.rmtree, self.t)

    def install(self, *args):
        dest = os.path.join(self.t, "stage")
        p = subprocess.run(["make", "--no-print-directory", "-C", ROOT, "install-fonts", f"DESTDIR={dest}", *args],
                           capture_output=True, text=True)
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
        return dest

    def test_the_list_names_each_file_of_every_font_the_sets_name(self):
        dest = self.install("PREFIX=/usr")
        path = os.path.join(dest, "usr", LIST)
        self.assertEqual(os.stat(path).st_mode & 0o7777, 0o644)
        with open(path, "rb") as f:
            data = f.read()
        self.assertLessEqual(len(data), bound("BATCH_MAX"))
        self.assertTrue(data.startswith(b"# "), data[:80])
        head = data.decode().split("\n\n", 1)[0]
        self.assertIn("make install-fonts", head)
        self.assertIn("pacman owns", head)
        paths = batch_lines(data)
        self.assertEqual(paths, sorted(set(paths)), "sorted, each path once")
        self.assertLessEqual(sum(len(p.encode()) for p in paths), bound("MERGED_BATCH_MAX"))
        self.assertEqual(paths, sorted({r[2] for r in table()}))
        # fira-code's own font and the fonts of its three layers, of which
        # unifont draws from vtium's own file
        for want in ("/usr/share/fonts/TTF/FiraCode-Regular.ttf", "/usr/share/fonts/TTF/FiraCode-Bold.ttf",
                     "/usr/share/fonts/TTF/FiraCode-Retina.ttf",
                     "/usr/share/fonts/TTF/SymbolsNerdFontMono-Regular.ttf",
                     "/usr/share/fonts/noto/NotoColorEmoji.ttf",
                     # a console package's set: its font is the package's to activate too
                     "/usr/share/fonts/TTF/JetBrainsMono-Regular.ttf",
                     "/usr/share/fonts/TTF/JetBrainsMono-BoldItalic.ttf",
                     # a script layer's font, and Noto Sans Mono under every script set
                     "/usr/share/fonts/noto/NotoSansArabic-Regular.ttf",
                     "/usr/share/fonts/noto/NotoSansMono-Regular.ttf",
                     # an optional package's, missing until noto-fonts-cjk arrives
                     "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
                     # console fonts by kbd's name, from kbd and terminus-font
                     "/usr/share/kbd/consolefonts/sun12x22.psfu.gz",
                     "/usr/share/kbd/consolefonts/ter-i32b.psf.gz",
                     # the four the package carries
                     "/usr/share/fonts/vtium/Px437_IBM_VGA_9x16.ttf",
                     "/usr/share/fonts/vtium/Glass_TTY_VT220.ttf",
                     "/usr/share/fonts/vtium/Tiny5Mono.bdf",
                     "/usr/share/fonts/vtium/unscii-8.bdf"):
            self.assertIn(want, paths)
        # every face of a layer's family, as the font helper may pick any
        for layer, prefix in (("nerd-symbols", "/usr/share/fonts/TTF/SymbolsNerdFontMono-"),
                              ("hebrew", "/usr/share/fonts/noto/NotoSansHebrew-")):
            with self.subTest(layer=layer):
                named = sources(os.path.join(CATALOG, "layers", layer + ".vtlayer"))
                rows = [r[2] for r in table() if r[0] in named and r[2].startswith(prefix)]
                self.assertTrue(rows, layer)
                self.assertEqual([p for p in paths if p.startswith(prefix)], sorted(rows))
        # never vtium's own fonts, which the fresh install activates
        self.assertEqual([p for p in paths if p.startswith(OWN)], [])
        # nor a set a console package ships, which make install stages
        staged = [n for _, _, ns in os.walk(os.path.join(dest, "etc")) for n in ns]
        self.assertEqual([n for n in staged if os.path.splitext(n)[0] in CONSOLE_FRITS], [])

    def test_the_list_lands_under_prefix(self):
        dest = self.install()
        self.assertTrue(os.path.isfile(os.path.join(dest, "usr/local", LIST)))
        self.assertFalse(os.path.exists(os.path.join(dest, "usr", LIST)))


class Script(unittest.TestCase):
    """list write on sets of a test's own."""

    def setUp(self):
        self.t = tempfile.mkdtemp(prefix="vtium-fontlist-")
        self.addCleanup(shutil.rmtree, self.t)
        self.out = os.path.join(self.t, "out", "vtium-fonts.conf")
        os.makedirs(os.path.dirname(self.out))

    def set(self, name, text):
        path = os.path.join(self.t, name)
        with open(path, "w") as f:
            f.write(text)
        return path

    def write(self, *sets):
        return subprocess.run([SCRIPT, "write", self.out, *sets], capture_output=True, text=True)

    def test_it_lists_the_rows_of_each_source_once(self):
        a = self.set("a.vtfrit", "name=a\nsource = font:Hack  # the text\nlayer=x\n"
                                 "source=bdf:/usr/share/vtium/fonts/ter-u16n.bdf.gz\n")
        b = self.set("b.vtlayer", "# source=font:Fira Code\nsource=font:Hack\nsource=kbd:sun12x22\n")
        p = self.write(a, b)
        self.assertEqual(p.returncode, 0, p.stderr)
        with open(self.out) as f:
            paths = batch_lines(f.read().encode())
        want = sorted(r[2] for r in table() if r[0] in ("font:Hack", "kbd:sun12x22"))
        self.assertEqual(len(want), 5)
        self.assertEqual(paths, want)

    def test_a_font_with_no_row_stops_it_and_writes_nothing(self):
        a = self.set("a.vtfrit", "name=a\nsource=font:Hack\nsource=font:No Such Mono\n")
        p = self.write(a)
        self.assertNotEqual(p.returncode, 0)
        self.assertIn(f"{a} names font:No Such Mono, which", p.stderr)
        self.assertIn("packages.tsv", p.stderr)
        self.assertEqual(os.listdir(os.path.dirname(self.out)), [])


if __name__ == "__main__":
    unittest.main()
