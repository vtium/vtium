#!/usr/bin/env python3
"""Self-test for the parts of tier 3 that run on the host without a guest:
the caption and screen text a case's report carries (t3_evaluate.py), the
colors and cells of the sixel baselines, the tree a run installs and the
guest's account of it (t3_impl.py, t3_scenario.py), the machine each variant
boots, the console lines the driver waits for and the QEMU command line
(t3_qemu.py), the power cases' verdicts (t3_power.py), the pointer case's
reading of the arrow and the planes (t3_pointer.py), the outputs, keyboards and
udev examples of the device variants (t3_devices.py), a benchmark screen's
figures (t3_bench.py), the frames and the ffmpeg command line of a
demonstration video (t3_demo.py), the checks a run makes before it starts,
and the image cache and the logger a worker process receives (t3_common.py).

    python3 -I -B tools/tier3/test_t3.py
"""

import argparse
import base64
import contextlib
import csv
import glob
import gzip
import hashlib
import io
import json
import multiprocessing
import os
import pickle
import pwd
import re
import shlex
import shutil
import signal
import socket
import struct
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
import types
import unittest
import zipfile
import zlib
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import t3  # noqa: E402
import t3_batch  # noqa: E402
import t3_bench  # noqa: E402
import t3_apply  # noqa: E402
import t3_builtin  # noqa: E402
import t3_clock  # noqa: E402
import t3_demo  # noqa: E402
import t3_devices  # noqa: E402
import t3_fonts  # noqa: E402
import t3_legacy  # noqa: E402
import t3_ghostty  # noqa: E402
import t3_identify  # noqa: E402
import t3_evaluate  # noqa: E402
import t3_heads  # noqa: E402
import t3_images  # noqa: E402
import t3_impl  # noqa: E402
import t3_pictures  # noqa: E402
import t3_sessions  # noqa: E402
import t3_split  # noqa: E402
import t3_testcases  # noqa: E402
import t3_trial  # noqa: E402
import t3_unapproved  # noqa: E402
import t3_use_cases  # noqa: E402
import t3_pointer  # noqa: E402
import t3_power  # noqa: E402
import t3_requirements  # noqa: E402
import t3_rootchecks  # noqa: E402
import t3_scrolltiming  # noqa: E402
import t3_seat  # noqa: E402
import t3_handover  # noqa: E402
import t3_keyecho  # noqa: E402
import t3_qemu  # noqa: E402
import t3_runner  # noqa: E402
import t3_scenario  # noqa: E402
import t3_showcase  # noqa: E402
import t3_showcase_gallery  # noqa: E402
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "gallery",
                                "tests"))
import terminal as gallery_terminal  # noqa: E402
import t3img  # noqa: E402
import t3_common  # noqa: E402
from t3_common import Logger  # noqa: E402

LOG = Logger()

# What a run writes, the tests write into a directory of their own, never
# into the checkout's target/tier3/run, which `make tier3` writes. Each
# module that took RUNDIR from t3_common when it was imported reads this
# directory instead, and the directory is removed when the tests end.
_RUN = tempfile.TemporaryDirectory(prefix="vtium-test-t3-run-")
for _module in (t3_common, t3_demo, t3_evaluate, t3_impl, t3_runner, t3_scenario, t3_showcase):
    _module.RUNDIR = _RUN.name
t3_common.TREE_RECORD = os.path.join(_RUN.name, "tree.json")

SCRIPTS = {
    "colors": r"printf '\033[1;31mred\033[0m plain\nnext\n'",
    "fails": "echo partial; exit 3",
    "hangs": "sleep 5; echo late",
    "reads": 'read -r x; echo "got:$x"',
    "moves": r"printf 'a\033[2;5Hb\n'",
    "tab": r"printf 'a\tb\n'",
    "charset": r"printf '\033(0q\033(B\n'",
    "title": r"printf '\033]0;title\007x\n'",
    "scrolls": "# A screen.\n# screen-text: none, it scrolls.\necho never-run",
}


class NativePackagesTest(unittest.TestCase):
    def test_requires_clean_vm_shutdown_after_pass(self):
        from pathlib import Path
        from native import qemu
        with mock.patch.object(qemu, "Qemu") as machine, mock.patch.object(qemu, "make_iso"):
            vm = machine.return_value
            for status in (0, 1, None):
                with self.subTest(status=status):
                    vm.reset_mock()
                    vm.wait_exit.return_value = status
                    with self.assertRaises(RuntimeError) if status != 0 else contextlib.nullcontext():
                        qemu.boot("install", Path(_RUN.name), "disk", "clean")
                    vm.wait_exit.assert_called_once_with(40)
                    vm.stop.assert_called_once()

    def guest_commands(self, phase, stubs):
        # Run only the unit checks with an empty search path and fake services.
        with open(os.path.join(t3_common.HERE, "native", "check")) as source:
            body = source.read()
        if phase == "remove":
            commands = body.split("\nremove)\n", 1)[1].split(";;", 1)[0]
        else:
            commands = body.split("\nlive|login|getty)\n", 1)[1].split("echo A18-READY", 1)[0]
        return subprocess.run(["/bin/bash", "-ec", stubs + commands], capture_output=True, text=True,
                              env={"phase": phase, "candidate": "test", "PATH": "/nonexistent"})

    def test_failed_unit_enumeration_stops_removal(self):
        unrelated = "getty@.service enabled"
        for status, unit in [(1, ""), (1, unrelated), (0, ""), (0, unrelated),
                             (0, unrelated + "\nvtium@.service disabled")]:
            with self.subTest(status=status, unit=unit):
                result = self.guest_commands("remove", f"""
                    expect_pair() {{ :; }}
                    remove_pair() {{ :; }}
                    systemctl() {{
                        test "$1" = list-unit-files
                        echo '{unit}'
                        return {status}
                    }}
                """)
                self.assertEqual(result.returncode == 0, status == 0 and unit == unrelated)
                self.assertEqual("A18-REMOVED" in result.stdout, result.returncode == 0)

    def test_unit_snapshot_follows_readiness(self):
        for phase, unit in [("getty", "getty@tty1"), ("login", "vtium@tty3")]:
            with self.subTest(phase=phase):
                result = self.guest_commands(phase, """
                    expect_pair() { :; }
                    vtium() { :; }
                    command() { return 1; }
                    sleep() { ready=yes; }
                    systemctl() {
                        case "$1" in
                        is-active) test "$ready" = yes ;;
                        list-units) echo "$ready $2" ;;
                        esac
                    }
                """)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn("yes " + unit, result.stdout)

    def test_serial_evidence(self):
        with tempfile.TemporaryDirectory() as tmp:
            binary = os.path.join(tmp, "native-tests")
            source = os.path.join(t3_common.HERE, "native", "check.rs")
            subprocess.run(["rustc", "--edition=2021", "--test", source, "-o", binary], check=True)
            subprocess.run([binary], check=True)


class ScreenTextTest(unittest.TestCase):
    def test_real_screens(self):
        self.assertTrue(t3_evaluate.screen_text("sgr", LOG)[2]
                        .startswith("bold underline reverse "))
        self.assertEqual(t3_evaluate.screen_text("cjk", LOG)[2], "|一|二|三|四|五|")
        self.assertEqual(t3_evaluate.screen_text("vt-restore", LOG),
                         t3_evaluate.screen_text(t3_evaluate.SCREENS[-1], LOG))
        self.assertIsNone(t3_evaluate.screen_text("vt-switch", LOG))
        # wide-margin moves the cursor to reach the screen's real edge,
        # s1-scroll prints 500 000 lines of which the screen shows the last,
        # the sixel and kitty screens draw pictures, flood clears what it
        # streamed, and sync-hold redraws its frames in place and prints the
        # terminal's replies, so they have no text on purpose; every other
        # screen has its rows.
        textless = ("wide-margin", "s1-scroll", "sixel", "sixel-ramps", "sixel-article",
                    "sixel-bound", "sixel-evict", "photos", "photo-scroll", "mpv-sixel",
                    "tmux-2x2", "tmux-3x3", "kitty", "kitty-photo", "kitty-files", "kitty-layers",
                    "flood", "sync-hold", "sync-clock")
        with contextlib.redirect_stderr(io.StringIO()):
            for name in textless:
                self.assertIsNone(t3_evaluate.screen_text(name, LOG))
        for name in t3_evaluate.SCREENS:
            if name not in textless:
                with self.subTest(name):
                    self.assertTrue(t3_evaluate.screen_text(name, LOG))
        # small-console fits 40 columns, its ruler ending at the 40th
        small = t3_evaluate.screen_text("small-console", LOG)
        self.assertEqual(len(small[0]), 40)
        self.assertTrue(small[0].endswith("40"))
        self.assertLessEqual(max(len(line) for line in small), 40)
        # e and U+0301 between bars: one cell built from two code points.
        self.assertEqual(t3_evaluate.screen_text("combining", LOG)[1][27:31], "|e\u0301|")

    def test_cjk_last(self):
        # vt-restore compares the screen left on tty2 with the last screen's
        # baseline; its caption and the tier 3 README name cjk. A screen added
        # after cjk would move that check without a word.
        self.assertEqual(t3_evaluate.SCREENS[-1], "cjk")
        self.assertIn("the cjk baseline", t3_evaluate.describe("vt-restore")[0])

    def text(self, name):
        with tempfile.TemporaryDirectory() as guest, contextlib.redirect_stderr(io.StringIO()):
            os.mkdir(os.path.join(guest, "screens"))
            with open(os.path.join(guest, "screens", name + ".sh"), "w") as f:
                f.write(SCRIPTS[name] + "\n")
            saved = t3_evaluate.GUEST, t3_evaluate.SCREENS, t3_evaluate.SCREEN_TIMEOUT
            t3_evaluate.GUEST, t3_evaluate.SCREENS, t3_evaluate.SCREEN_TIMEOUT = guest, [name], 1
            try:
                return t3_evaluate.screen_text(name, LOG)
            finally:
                t3_evaluate.GUEST, t3_evaluate.SCREENS, t3_evaluate.SCREEN_TIMEOUT = saved

    def test_colors_removed(self):
        self.assertEqual(self.text("colors"), ["red plain", "next"])

    def test_failure_gives_none(self):
        self.assertIsNone(self.text("fails"))

    def test_hang_gives_none(self):
        self.assertIsNone(self.text("hangs"))

    def test_input_not_inherited(self):
        # The run's own stdin carries a line the script must not see.
        r, w = os.pipe()
        os.write(w, b"secret\n")
        os.close(w)
        saved = os.dup(0)
        os.dup2(r, 0)
        try:
            self.assertEqual(self.text("reads"), ["got:"])
        finally:
            os.dup2(saved, 0)
            os.close(saved)
            os.close(r)

    def test_marked_none_not_run(self):
        # The script would print a line; its header says its lines are not
        # its rows, so it is not run.
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            self.assertIsNone(self.text("scrolls"))
        self.assertNotIn("never-run", err.getvalue())

    def test_other_controls_give_none(self):
        # Each would make line N of the output something other than row N.
        for name in ("moves", "tab", "charset", "title"):
            with self.subTest(name):
                self.assertIsNone(self.text(name))


class DescribeTest(unittest.TestCase):
    def describe(self, header):
        with tempfile.TemporaryDirectory() as guest:
            os.mkdir(os.path.join(guest, "screens"))
            with open(os.path.join(guest, "screens", "s.sh"), "w") as f:
                f.write(header + "echo body\n# not header\n")
            saved = t3_evaluate.GUEST
            t3_evaluate.GUEST = guest
            try:
                return t3_evaluate.describe("s")
            finally:
                t3_evaluate.GUEST = saved

    def test_guidance(self):
        # The demo's guidance lines, in any order among the caption's, after
        # the interpreter line.
        self.assertEqual(self.describe("#!/bin/bash\n# look-for: Lines\n# look-for: joined.\n"
                                       "# wrong-looks-like: A gap.\n# A screen.\n"),
                         ("A screen. Correct: Lines joined.", "A gap."))

    def test_plain_caption(self):
        self.assertEqual(self.describe("# A screen. Correct: x: y.\n"),
                         ("A screen. Correct: x: y.", None))

    def test_check(self):
        self.assertEqual(t3_evaluate.describe("vt-switch"),
                         (t3_evaluate.CHECKS["vt-switch"], None))

    def test_screen_text_not_in_caption(self):
        self.assertEqual(self.describe("# A screen.\n# screen-text: none, it scrolls.\n"),
                         ("A screen.", None))
        caption, _ = t3_evaluate.describe("s1-scroll")
        self.assertTrue(caption.startswith("S1 (ADR-103): text scrolling"))  # adr-cite-ignore: kmscon's record
        self.assertNotIn("screen-text", caption)
        self.assertIn("Correct: Numbered lines", caption)

    def test_benchmarks_are_screens(self):
        # A benchmark is drawn and compared like any screen, before cjk.
        for name in t3_evaluate.BENCHMARKS:
            self.assertIn(name, t3_evaluate.SCREENS[:-1] + t3_evaluate.PICTURE_SCREENS[:-1])

    def test_kit_not_in_caption(self):
        # The demo's kit line names the review kit a page belongs to.
        self.assertEqual(self.describe("# A screen.\n# kit: sixel\n# look-for: Lines.\n"),
                         ("A screen. Correct: Lines.", None))

    def test_covers_not_in_caption(self):
        # The requirement link stays out of the caption, after the
        # interpreter line or before the caption.
        self.assertEqual(self.describe("#!/bin/bash\n# covers: sgr.bold\n# A screen.\n"),
                         ("A screen.", None))
        caption, _ = t3_evaluate.describe("sgr")
        self.assertTrue(caption.startswith("SGR attributes and colours"), caption)
        self.assertNotIn("covers", caption)


class RequirementsTest(unittest.TestCase):
    """The requirement each screen and each end-to-end variant links to
    (t3_requirements, ADR-1503 D11)."""

    def test_every_link_names_a_row_or_a_decision(self):
        screens = t3_requirements.screen_links()
        self.assertEqual(len(screens), len(glob.glob(os.path.join(t3_common.GUEST, "screens",
                                                                   "*.sh"))))
        self.assertEqual(t3_requirements.check(screens), [])
        self.assertEqual(t3_requirements.check(t3_requirements.variant_links()), [])
        # Links that the tables and records hold, so the checks above read
        # them: a feature's row, a mode's row and a decision.
        self.assertEqual(screens["sgr"].split(", ")[0], "sgr.bold")
        self.assertIn("DEC-2026", t3_requirements.parse(screens["sync-hold"]))
        self.assertIn("ADR-1401 D16", t3_requirements.parse(screens["hand-over"]))
        # A run view scene has no line of its own, and links its test
        # cases' requirements.
        for scene, link in t3_showcase.run_view_links().items():
            self.assertTrue(link, scene)
            self.assertEqual(screens[scene], link, scene)

    def test_an_unknown_row_or_decision_is_refused(self):
        rows = {"sgr.bold", "DEC-2026"}
        self.assertEqual(t3_requirements.check({"a": "sgr.bold, DEC-2026, ADR-1401 D16"}, rows),
                         [])
        for link, error in (("sgr.bolt", "a: sgr.bolt is no row of ADR-1000's tables"),
                            ("ADR-1401 D99", "a: ADR-1401 has no decision D99"),
                            ("ADR-9999 D1", "a: ADR-9999 D1 names no record"),  # adr-cite-ignore: no such record, on purpose
                            ("ADR-1401", "a: ADR-1401 is no row of ADR-1000's tables"),
                            ("sgr.bold DEC-2026", "a: 'sgr.bold DEC-2026' is neither a row's id "
                                                  "nor a decision written as ADR-NNNN DN"),
                            (",", "a: the link ',' names no requirement")):
            with self.subTest(link=link):
                self.assertEqual(t3_requirements.check({"a": link}, rows), [error])

    def test_each_variant_is_a_configuration_or_an_end_to_end_test(self):
        # A new variant says which it is; an end-to-end test names its
        # requirements, or stays an orphan with an empty entry.
        configurations = t3_scenario.CONFIGURATIONS
        linked = set(t3_scenario.REQUIREMENTS)
        self.assertEqual(configurations | linked, set(t3_scenario.VARIANTS))
        self.assertEqual(configurations & linked, set())
        # A configuration's cases are its screens: no check, power key or
        # case of the guest's own.
        for name in configurations:
            v = t3_scenario.VARIANTS[name]
            with self.subTest(variant=name):
                self.assertFalse({"checks", "power", "panic", "kmsg", "builtin", "login_shot",
                                  "heads", "pointer"} & set(v), sorted(v))
                self.assertTrue(t3_scenario.screens_of(name))

    def test_the_report_lists_the_orphans(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.assertEqual(t3_requirements.main(), 0)
        lines = out.getvalue().splitlines()
        self.assertRegex(lines[0], r"^screens: \d+ linked, \d+ orphans: ")
        self.assertIn("power-off", lines[1])
        self.assertNotIn("2d-1280x800", out.getvalue())


class AcceptanceTest(unittest.TestCase):
    """The sixel acceptance scenarios as tier 3 cases: A1 (photos,
    photo-scroll and its two key steps), A2 (mpv-sixel) and A4 (the tmux
    grids)."""

    def test_screens(self):
        for name in ("photos", "photo-scroll", "mpv-sixel", "tmux-2x2", "tmux-3x3"):
            self.assertIn(name, t3_evaluate.SCREENS[:-1])
        for name in ("mpv-sixel", "tmux-2x2", "tmux-3x3"):
            self.assertIn(name, t3_evaluate.BENCHMARKS)

    def test_key_steps(self):
        # After photo-scroll, Shift+PageUp shows the picture again from the
        # scrollback and Shift+PageDown must give back photo-scroll's screen.
        self.assertEqual([(case, chords) for screen, case, chords in t3_evaluate.KEYED
                          if screen == "photo-scroll"],
                         [("photo-scrollback", [("shift", "pgup")]),
                          ("photo-scrollforward", [("shift", "pgdn")])])
        i = t3_evaluate.CASES.index("photo-scroll")
        self.assertEqual(t3_evaluate.CASES[i:i + 3],
                         ["photo-scroll", "photo-scrollback", "photo-scrollforward"])
        self.assertEqual(t3_evaluate.CASES[-2:], ["vt-switch", "vt-restore"])
        self.assertEqual(t3_evaluate.baseline_for("v", "photo-scrollforward"),
                         t3_evaluate.baseline_for("v", "photo-scroll"))
        self.assertTrue(t3_evaluate.baseline_for("v", "photo-scrollback")[0]
                        .endswith(os.path.join("v", "photo-scrollback.png")))
        for step in ("photo-scrollback", "photo-scrollforward"):
            self.assertIn(step, t3_evaluate.CHECKS)
            self.assertEqual(t3_evaluate.describe(step), (t3_evaluate.CHECKS[step], None))
        self.assertEqual(t3_evaluate.screen_text("photo-scrollforward", LOG), None)


class SixelBaselineTest(unittest.TestCase):
    # The sixel page's colors (sixel.sh), as kmscon draws them: the bars,
    # the seven discs and swatches, each beside its text twin, the ring
    # around its blue disc, and the grey band under the swatches.
    BARS = [(255, 0, 0), (255, 255, 0), (0, 255, 0), (0, 255, 255), (0, 0, 255),
            (255, 0, 255), (255, 255, 255), (128, 128, 128)]
    DISCS = {"red": (255, 0, 0), "green": (0, 255, 0), "blue": (0, 0, 255),
             "cyan": (0, 255, 255), "magenta": (255, 0, 255), "yellow": (255, 255, 0),
             "orange": (255, 128, 0)}
    GREY = (128, 128, 128)

    @classmethod
    def grid(cls, variant):
        """The cell size and the screen's top-left cell in a variant's sixel
        baseline: the red bar is the first red pixel and one cell, at column
        2, row 2 of a grid kmscon may centre on the display."""
        img = t3img.read(t3_evaluate.baseline_for(variant, "sixel")[0])
        x0, y0 = next((x, y) for y in range(200) for x in range(200)
                      if cls.pixel(img, x, y) == cls.BARS[0])
        cw = next(n for n in range(1, 200) if cls.pixel(img, x0 + n, y0) != cls.BARS[0])
        ch = next(n for n in range(1, 200) if cls.pixel(img, x0, y0 + n) != cls.BARS[0])
        return cw, ch, x0 - 2 * cw, y0 - 2 * ch

    @staticmethod
    def pixel(img, x, y):
        i = (y * img.width + x) * 3
        return tuple(img.data[i:i + 3])

    def screen(self, variant, case):
        """The baseline of a sixel screen, read at (column, row) in cells."""
        cw, ch, left, top = self.grid(variant)
        img = t3img.read(t3_evaluate.baseline_for(variant, case)[0])
        return (lambda col, row: self.pixel(img, left + int(col * cw), top + int(row * ch)),
                img.width // cw, cw, ch)

    def test_colors_in_cells(self):
        # Every default variant's baseline holds each picture in the cells the
        # page puts it in, in its colors.
        for variant in t3_scenario.DEFAULT_VARIANTS:
            with self.subTest(variant):
                at, _, cw, ch = self.screen(variant, "sixel")
                self.assertEqual([at(2.5 + i, 2.5) for i in range(8)], self.BARS)
                # each slot is 10 columns from column 2: the disc and its
                # text square on rows 9 and 10, the swatch and its text
                # square on rows 15 to 17 of the grey band
                for k, (name, rgb) in enumerate(self.DISCS.items()):
                    c = 2 + 10 * k
                    self.assertEqual(at(c + 1.5, 10), rgb, name + " disc")
                    self.assertEqual(at(c + 5.5, 10), rgb, name + " text square")
                    self.assertEqual(at(c + 2, 16.5), rgb, name + " swatch")
                    self.assertEqual(at(c + 6, 16.5), rgb, name + " text swatch")
                    self.assertEqual(at(c + 9, 16.5), self.GREY, name + " band")
                d = min(4 * cw, 2 * ch)
                self.assertEqual(at(42 - 3 * d / 8 / cw, 4), self.DISCS["orange"])
                self.assertEqual(at(42, 4), self.DISCS["blue"])

    def test_ramps_match_their_text(self):
        # sixel-ramps.sh: each ramp on rows 4, 7, 10, 13 and 16 from column
        # 2, one cell a step, over its text strip on the next row; the
        # swatches on rows 19 and 20, 7 columns apart, over their text twins
        # on rows 21 and 22. Every step and swatch equals its text twin.
        ends = {4: ((0, 0, 0), (255, 0, 0)), 7: ((0, 0, 0), (0, 255, 0)),
                10: ((0, 0, 0), (0, 0, 255)), 13: ((0, 0, 0), (255, 255, 255)),
                16: ((255, 0, 0), None)}
        for variant in t3_scenario.DEFAULT_VARIANTS:
            with self.subTest(variant):
                at, cols, _, _ = self.screen(variant, "sixel-ramps")
                # the steps the page chose: the most that divide 100% evenly
                # and fit the columns (registers are 1024 here)
                n = next(n for n in (101, 51, 26, 21, 11, 6, 5, 3, 2) if n <= cols - 4)
                for row, (first, last) in ends.items():
                    steps = [at(2.5 + i, row + 0.5) for i in range(n)]
                    self.assertEqual(steps, [at(2.5 + i, row + 1.5) for i in range(n)],
                                     "ramp on row %d" % row)
                    self.assertEqual(steps[0], first, "ramp on row %d" % row)
                    if last:
                        self.assertEqual(steps[-1], last, "ramp on row %d" % row)
                    self.assertEqual(len(set(steps)), n, "ramp on row %d" % row)
                for k in range(10):
                    self.assertEqual(at(5 + 7 * k, 20), at(5 + 7 * k, 22), "swatch %d" % k)


def write_tree(root, files):
    """Write {relative path: text} under `root`."""
    for name, text in files.items():
        os.makedirs(os.path.join(root, os.path.dirname(name)), exist_ok=True)
        with open(os.path.join(root, name), "w") as f:
            f.write(text)


class ImplementationTest(unittest.TestCase):
    """The tree under test (t3_impl.py, `t3.py run`): vtium's install tree,
    its size on disk and its binary's against the budget, and the guest's
    account of what it installed."""

    UNIT = t3_impl.VT_UNIT
    TREE = {"usr/bin/vtium": "12345678", UNIT: "[Service]\n", "usr/share/doc/x": "abc"}
    # what make install-tree adds to it with images in FEATURES (ADR-1101 D1)
    IMAGES = {f: "x" for f in t3_impl.IMAGE_FILES}
    LINE = "[  12.3] TIER3-INSTALL-OK packages: ; kernel: 6.17.2-arch1-1; tree: %s"

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.tree = os.path.join(self.dir.name, "tree")
        write_tree(self.tree, self.TREE)
        self.tar = os.path.join(self.dir.name, "out", "tree.tar")

    def test_a_tree_installs_no_udev_file(self):
        # vtium's udev material is examples alone (ADR-1401 D4): a tree with
        # anything under a directory udev reads is refused, a link included.
        for path in ("etc/udev/hwdb.d/vtium.hwdb", "usr/lib/udev/rules.d/70-vtium.rules",
                     "lib/udev/hwdb.d/vtium.hwdb"):
            with self.subTest(path), tempfile.TemporaryDirectory() as d:
                tree = os.path.join(d, "tree")
                write_tree(tree, self.TREE)
                os.makedirs(os.path.dirname(os.path.join(tree, path)))
                with open(os.path.join(tree, path), "w") as f:
                    f.write("x")
                udev = "/" + "/".join(path.split("/")[:3 if path.startswith("usr") else 2])
                with self.assertRaisesRegex(SystemExit, "installs %s, where udev reads" % udev):
                    t3_impl.tree(tree, os.path.join(d, "tree.tar"))
        with tempfile.TemporaryDirectory() as d:
            tree = os.path.join(d, "tree")
            write_tree(tree, self.TREE)
            os.makedirs(os.path.join(tree, "etc"))
            os.symlink("/tmp", os.path.join(tree, "etc", "udev"))
            with self.assertRaisesRegex(SystemExit, "installs /etc/udev, where udev reads"):
                t3_impl.tree(tree, os.path.join(d, "tree.tar"))
        # the examples under the documentation are fine
        write_tree(self.tree, {"usr/share/doc/vtium/examples/vtium.hwdb": "x"})
        t3_impl.tree(self.tree, self.tar)

    def test_tree(self):
        # The bytes of the regular files a tree installs; a link counts nothing.
        os.symlink("vtium", os.path.join(self.tree, "usr/bin/kmscon"))
        impl = t3_impl.tree(self.tree, self.tar)
        self.assertEqual((impl["binary_bytes"], impl["installed_bytes"]), (8, 8 + 10 + 3))
        # packed for the disc owned by root, without the tree's own directory
        with tarfile.open(impl["tar"]) as t:
            members = t.getmembers()
        self.assertEqual({m.name for m in members},
                         {"usr", "usr/bin", "usr/bin/vtium", "usr/bin/kmscon", "usr/lib",
                          "usr/lib/systemd", "usr/lib/systemd/system", self.UNIT, "usr/share",
                          "usr/share/doc", "usr/share/doc/x"})
        self.assertEqual({(m.uid, m.gid, m.uname, m.gname) for m in members},
                         {(0, 0, "root", "root")})
        # the same tree gives the same archive, so the digest names the tree
        again = t3_impl.tree(self.tree, self.tar + "2")
        self.assertEqual(again["tree_sha256"], impl["tree_sha256"])
        self.assertRegex(impl["tree_sha256"], r"^[0-9a-f]{64}$")
        self.assertEqual(t3_impl.describe(impl), {
            "tree": t3_common.rel(self.tree), "tree_sha256": impl["tree_sha256"],
            "features": [], "binary_bytes": 8, "installed_bytes": 21,
            "budget": {"binary_bytes": t3_impl.BINARY_BUDGET, "met": True}})

    def test_budget(self):
        # The operator's budget is the minspec binary's bytes, 4 MiB + 320 KiB
        # (ADR-1200 D19): at it the run passes, one byte past it fails. The
        # rest of the tree does not count.
        budget = t3_impl.BINARY_BUDGET
        self.assertEqual(budget, 4521984)
        impl = t3_impl.tree(self.tree, self.tar)
        for size, met in ((budget, True), (budget + 1, False)):
            impl["binary_bytes"] = size
            self.assertEqual(t3_impl.within_budget(impl), met, size)
            self.assertEqual(t3_impl.describe(impl)["budget"],
                             {"binary_bytes": budget, "met": met})
        # A tree whose console is built with features is no minspec tree:
        # the budget does not judge it, however large its binary.
        write_tree(self.tree, self.IMAGES)
        impl = t3_impl.tree(self.tree, self.tar, features=["logind", "images"])
        impl["binary_bytes"] = budget + 1
        self.assertFalse(t3_impl.judged_by_budget(impl))
        self.assertTrue(t3_impl.within_budget(impl))
        self.assertEqual((t3_impl.describe(impl)["features"], t3_impl.describe(impl)["budget"]),
                         (["images", "logind"], None))

    def test_install_tree_features(self):
        # make install-tree builds the console with the features its command
        # line names, and with none from a FEATURES exported in the shell. An
        # enclosing make's command line, which reaches these through
        # MAKEFLAGS, is kept out.
        bare = {k: v for k, v in os.environ.items() if k not in ("MAKEFLAGS", "MFLAGS")}

        def rustc(argv, env):
            r = subprocess.run(["make", "-n", "--no-print-directory", "install-tree",
                                "DESTDIR=/D"] + argv, cwd=t3_common.ROOT, capture_output=True,
                               text=True, check=True, env=dict(bare, **env))
            return [l for l in r.stdout.splitlines() if "cargo rustc" in l]

        for argv, env, want in ((["FEATURES=images logind"], {}, " --features 'images logind' "),
                                (["FEATURES=images"], {}, " --features 'images' ")):
            with self.subTest(argv):
                lines = rustc(argv, env)
                self.assertEqual(len(lines), 1)
                self.assertIn(want, lines[0])
        for argv, env in (([], {}), ([], {"FEATURES": "images"}), (["FEATURES="], {})):
            with self.subTest(argv=argv, env=env):
                lines = rustc(argv, env)
                self.assertEqual(len(lines), 1)
                self.assertNotIn("--features", lines[0])
        # the tier 3 targets hand the same list to t3.py, which builds the
        # tree with it and judges the budget by it, and hand none when make's
        # command line names none, so tier3-run reads the last run's record
        for goal in ("tier3-run", "tier3", "tier3-minimal", "tier3-nosystemd"):
            for argv, env, want in ((["FEATURES=images"], {}, r" --features 'images'( |$)"),
                                    (["FEATURES="], {}, r" --features ''( |$)"),
                                    ([], {"FEATURES": "images"}, None), ([], {}, None)):
                with self.subTest(goal=goal, argv=argv, env=env):
                    r = subprocess.run(["make", "-n", "--no-print-directory", goal] + argv,
                                       cwd=t3_common.ROOT, capture_output=True, text=True,
                                       check=True, env=dict(bare, **env))
                    lines = r.stdout.replace("\\\n", " ").splitlines()
                    runs = [l for l in lines if "/t3.py run " in l]
                    self.assertEqual(len(runs), 1)
                    if want:
                        self.assertRegex(runs[0], want)
                    else:
                        self.assertNotIn("--features", runs[0])

    def test_refused(self):
        # No tree, a file in its place, or a tree without the binary or the
        # VT unit the guest starts.
        binary = os.path.join(self.tree, "usr/bin/vtium")
        for path, why in ((os.path.join(self.dir.name, "missing"), "no install tree at"),
                          (binary, "no install tree at")):
            with self.subTest(why):
                with self.assertRaisesRegex(SystemExit, why):
                    t3_impl.tree(path, self.tar)
        for name in (self.UNIT, "usr/bin/vtium"):
            with self.subTest(name):
                write_tree(self.tree, self.TREE)
                os.unlink(os.path.join(self.tree, name))
                with self.assertRaisesRegex(SystemExit, "holds no /%s" % re.escape(name)):
                    t3_impl.tree(self.tree, self.tar)

    def test_install_checked(self):
        # No kmscon, libtsm or vtium package in the guest, and the tree the
        # run packed; anything else, or no account, fails the variant.
        impl = t3_impl.tree(self.tree, self.tar)
        sha = impl["tree_sha256"]
        self.assertEqual(t3_scenario.check_install(self.LINE % sha, impl),
                         {"kernel": "6.17.2-arch1-1", "tree": sha})
        # a guest that names no kernel leaves the result without the kernel
        # it ran on, so the variant fails
        for line in ((self.LINE % sha).replace(" kernel: 6.17.2-arch1-1;", ""),
                     (self.LINE % sha).replace("6.17.2-arch1-1", "")):
            with self.assertRaisesRegex(RuntimeError, "the guest reported no kernel version"):
                t3_scenario.check_install(line, impl)
        with self.assertRaisesRegex(RuntimeError, "the guest installed tree 0+, the run's is"):
            t3_scenario.check_install(self.LINE % ("0" * 64), impl)
        with self.assertRaisesRegex(RuntimeError, "packages installed that are not the run's "
                                                  "tree: kmscon-aaronsb 10-1"):
            t3_scenario.check_install((self.LINE % sha).replace(
                "packages: ;", "packages: kmscon-aaronsb 10-1 ;"), impl)
        with self.assertRaisesRegex(RuntimeError, "cannot read"):
            t3_scenario.check_install("TIER3-INSTALL-OK", impl)

    def test_setup_reports_install(self):
        # guest/setup's report line is the one check_install reads.
        with open(os.path.join(t3_common.GUEST, "setup")) as f:
            text = f.read()
        self.assertIn('"TIER3-INSTALL-OK packages: ', text)
        self.assertIn('"kernel: $(uname -r);"', text)
        self.assertIn('"tree: $tree"', text)
        self.assertNotIn("pacman -U", text)

    def test_disc(self):
        # The tree goes on the disc as tree.tar, with the variant's config,
        # the pointer variant's carries the `pointer` file, on which
        # guest/setup lets the screens read the DRM state, and a PSF
        # variant's its frits, which guest/setup builds into the store, and
        # the batch file that activates its font (t3_batch).
        impl = t3_impl.tree(self.tree, self.tar)
        disc = os.path.join(self.dir.name, "disc")
        for variant, extra in (("2d-potato-min", ["pointer"]),
                               ("2d-potato-min-psf", ["frits", "batch.conf"])):
            with self.subTest(variant), mock.patch.object(t3_scenario, "make_iso"):
                t3_scenario.build_disc(variant, self.dir.name, impl)
                self.assertEqual(sorted(os.listdir(disc)),
                                 sorted(["vtium.conf", "screens", "setup", "t3", "tree.tar"]
                                        + extra))
                with open(os.path.join(disc, "vtium.conf")) as f:
                    self.assertIn("render-timer=log", f.read())
                if "frits" in extra:
                    self.assertEqual(os.listdir(os.path.join(disc, "frits")),
                                     ["default8x16.vtfrit"])
        with open(os.path.join(t3_common.GUEST, "setup")) as f:
            self.assertIn('if [ -f "$disc"/pointer ]; then', f.read())
        # Each guest installs the disc's configuration where vtium reads it,
        # /etc/vtium/vtium.conf (ADR-1500 D4), as root's, which the start's
        # ownership check trusts (ADR-1403 D3), and nothing into /etc/kmscon.
        for guest in (t3_common.GUEST, t3_common.GUEST_SYSVINIT):
            with self.subTest(guest), open(os.path.join(guest, "setup")) as f:
                setup = f.read()
                self.assertIn('install -Dm644 -o root -g root "$disc"/vtium.conf '
                              '/etc/vtium/vtium.conf\n', setup)
                self.assertNotIn("/etc/kmscon", setup)

    def test_frit_variants(self):
        # A configured frit generated at run time (ADR-1301 D2): two 640x480
        # variants on the minspec machine, in tier3-minimal, judged by
        # vtium's baselines; the disc carries the frit to be installed with no
        # set built, and the held variant's `helper-held`, on which
        # guest/setup puts a helper that never answers in place.
        small = t3_scenario.VARIANTS["2d-640x480-psf16"]
        with open(os.path.join(t3_common.ROOT, "Makefile")) as f:
            minimal = re.search(r"^tier3-minimal:.*\n\t(.*)", f.read(), re.M).group(1)
        impl = t3_impl.tree(self.tree, self.tar)
        disc = os.path.join(self.dir.name, "disc")
        for name, held in (("2d-640x480-frit", False), ("2d-640x480-frit-held", True)):
            with self.subTest(name), mock.patch.object(t3_scenario, "make_iso"):
                v = t3_scenario.VARIANTS[name]
                for key in ("device", "cpus", "memory_mb", "renderer", "images"):
                    self.assertEqual(v[key], small[key])
                self.assertIn(name, minimal)
                self.assertNotIn("frits", v)
                self.assertEqual(t3_scenario.screens_of(name), ["small-console", "cjk"])
                with open(os.path.join(t3_common.GUEST, v["conf"])) as f:
                    font = re.search(r"^font-name=(.*)$", f.read(), re.M).group(1)
                self.assertEqual(v["deferred_frits"], [font + ".vtfrit"])
                with open(os.path.join(t3_common.GUEST, "frits", font + ".vtfrit")) as f:
                    self.assertIn("source=outline:/usr/share/fonts/TTF/DejaVuSansMono.ttf\n",
                                  f.read())
                t3_scenario.build_disc(name, self.dir.name, impl)
                self.assertEqual(sorted(os.listdir(disc)),
                                 sorted(["vtium.conf", "screens", "setup", "t3", "tree.tar",
                                         "deferred-frits", "batch.conf"]
                                        + (["helper-held"] if held else [])))
                self.assertEqual(os.listdir(os.path.join(disc, "deferred-frits")),
                                 [font + ".vtfrit"])
        with open(os.path.join(t3_common.GUEST, "setup")) as f:
            setup = f.read()
        self.assertIn('if [ -d "$disc"/deferred-frits ]; then', setup)
        self.assertIn('if [ -f "$disc"/helper-held ]; then', setup)
        # the program held is the font helper, its own program
        self.assertIn("> /usr/bin/vtium-font-helper", setup)

    def test_fonts_disc(self):
        # A variant drawing with the test fonts carries them, which
        # guest/setup installs where its frit names them; others carry none.
        impl = t3_impl.tree(self.tree, self.tar)
        fonts = os.path.join(self.dir.name, "fonts")
        os.mkdir(fonts)
        for name in ("vtium-test-8x8.psf", "vtium-test-8x16.psf"):
            with open(os.path.join(fonts, name), "w") as f:
                f.write(name)
        impl["fonts"] = fonts
        disc = os.path.join(self.dir.name, "disc")
        for variant, frit in (("2d-320x240-psf8", "vtium-test-8x8"),
                              ("2d-640x480-psf16", "vtium-test-8x16")):
            with self.subTest(variant), mock.patch.object(t3_scenario, "make_iso"):
                t3_scenario.build_disc(variant, self.dir.name, impl)
                self.assertEqual(sorted(os.listdir(os.path.join(disc, "fonts"))),
                                 ["vtium-test-8x16.psf", "vtium-test-8x8.psf"])
                with open(os.path.join(disc, "vtium.conf")) as f:
                    self.assertIn("font-name=%s\n" % frit, f.read())
                with open(os.path.join(disc, "frits", frit + ".vtfrit")) as f:
                    self.assertIn("source=file:/usr/local/share/tier3-fonts/%s.psf\n" % frit,
                                  f.read())
        with mock.patch.object(t3_scenario, "make_iso"):
            t3_scenario.build_disc("2d-potato-min", self.dir.name, impl)
        self.assertNotIn("fonts", os.listdir(disc))
        with open(os.path.join(t3_common.GUEST, "setup")) as f:
            self.assertIn('install -Dm644 -t /usr/local/share/tier3-fonts "$disc"/fonts/*',
                          f.read())

    def test_text_font_set(self):
        # Tier 3's default 2D variants and its GPU variants draw from its
        # text font set, the frit tier3-text (ADR-1503 D9): each one's
        # configuration names the frit, which the disc carries to be
        # installed with no set built, beside the set's outline fonts, the
        # files tier 2 pins, which guest/setup installs where the frit names
        # them.
        cache = os.path.join(self.dir.name, "cache")
        os.makedirs(cache)
        for font in t3_scenario.TEXT_FONTS:
            with open(os.path.join(cache, font.file), "w") as f:
                f.write(font.name)
        impl = dict(t3_impl.tree(self.tree, self.tar), text_fonts=cache)
        disc = os.path.join(self.dir.name, "disc")
        drawn = ["2d-1280x800", "2d-1366x768-potato", "2d-7680x2160", "2d-7680x2160-font32",
                 "gl-1280x800", "gpu-1280x800", *t3_scenario.CLOCK_VARIANTS,
                 "gl-1280x800-ghostty"]
        self.assertEqual(sorted(v for v, conf in t3_scenario.VARIANTS.items()
                                if conf.get("text_fonts")), sorted(drawn))
        self.assertLessEqual(set(t3_scenario.DEFAULT_VARIANTS), set(drawn))
        for variant in drawn:
            with self.subTest(variant), mock.patch.object(t3_scenario, "make_iso"):
                v = t3_scenario.VARIANTS[variant]
                self.assertEqual(v["deferred_frits"], ["tier3-text.vtfrit"])
                with open(os.path.join(t3_common.GUEST, v["conf"])) as f:
                    conf = f.read()
                self.assertIn("\nfont-name=tier3-text\n", conf)
                self.assertNotIn("font-engine", conf)
                t3_scenario.build_disc(variant, self.dir.name, impl)
                self.assertEqual(os.listdir(os.path.join(disc, "deferred-frits")),
                                 ["tier3-text.vtfrit"])
                self.assertEqual(sorted(os.listdir(os.path.join(disc, "text-fonts"))),
                                 sorted(f.file for f in t3_scenario.TEXT_FONTS))
        with mock.patch.object(t3_scenario, "make_iso"):
            t3_scenario.build_disc("2d-potato-min", self.dir.name, impl)
        self.assertNotIn("text-fonts", os.listdir(disc))
        # The frit names DejaVu Sans Mono's four faces, each style by
        # style=, then the CJK font, then Noto Color Emoji, each where
        # guest/setup installs it, then GNU Unifont with the layer
        # unifont's two cover= lines, and states no size or cell, so each
        # configuration's font-size sets the cell by the W rule. Its
        # outline fonts are TEXT_FONTS, in order: the files tier 2 draws
        # its configurations tier3-text-19 and tier3-text-38 from.
        with open(os.path.join(t3_common.GUEST, "frits", "tier3-text.vtfrit")) as f:
            frit = [line for line in f.read().splitlines() if line and not line.startswith("#")]
        dir = t3_scenario.TEXT_FONTS_DIR
        self.assertEqual([line for line in frit if not line.startswith("license=")], [
            "name=tier3-text",
            "source=outline:%s/DejaVuSansMono.ttf" % dir,
            "source=outline:%s/DejaVuSansMono-Bold.ttf" % dir, "style=bold",
            "source=outline:%s/DejaVuSansMono-Oblique.ttf" % dir, "style=italic",
            "source=outline:%s/DejaVuSansMono-BoldOblique.ttf" % dir, "style=bold-italic",
            "source=outline:%s/NotoSansCJKsc-Regular.otf" % dir,
            "source=outline:%s/NotoColorEmoji.ttf" % dir,
            "source=hex:/usr/share/vtium/fonts/unifont_all-17.0.03.hex",
            "cover=U+0000-U+DFFF", "cover=U+F900-U+EFFFF"])
        self.assertEqual([line[len("source=outline:%s/" % dir):] for line in frit
                          if line.startswith("source=outline:")],
                         [f.file for f in t3_scenario.TEXT_FONTS])
        with open(os.path.join(t3_common.GUEST, "setup")) as f:
            self.assertIn('install -Dm644 -t %s "$disc"/text-fonts/*' % t3_scenario.TEXT_FONTS_DIR,
                          f.read())

    def test_text_fonts_fetch(self):
        # A run fetches the text font set's pinned fonts into the cache
        # before any variant boots, and only when one of its variants draws
        # from the set; a fetch that fails stops the run with the reason.
        fetched = []
        fetch = lambda fonts: fetched.append(fonts) or "/cache"
        self.assertIsNone(t3.text_fonts(["2d-potato-min"], LOG, fetch))
        self.assertEqual(fetched, [])
        self.assertEqual(t3.text_fonts(["2d-potato-min", "2d-1280x800"], LOG, fetch), "/cache")
        self.assertEqual(fetched, [t3_scenario.TEXT_FONTS])
        # Each font file is the one tier 2 pins, by its SHA-256: DejaVu
        # Sans Mono 2.37's four faces from the release's archive, Noto Sans
        # CJK SC 2.004 and Noto Color Emoji 2.051.
        self.assertEqual([(f.file, f.file_sha256[:16], f.member) for f in t3_scenario.TEXT_FONTS], [
            ("DejaVuSansMono.ttf", "b4a6c3e4faab8773",
             "dejavu-fonts-ttf-2.37/ttf/DejaVuSansMono.ttf"),
            ("DejaVuSansMono-Bold.ttf", "bce60f1b4421acd9",
             "dejavu-fonts-ttf-2.37/ttf/DejaVuSansMono-Bold.ttf"),
            ("DejaVuSansMono-Oblique.ttf", "742097840c541870",
             "dejavu-fonts-ttf-2.37/ttf/DejaVuSansMono-Oblique.ttf"),
            ("DejaVuSansMono-BoldOblique.ttf", "91713a71d550bba2",
             "dejavu-fonts-ttf-2.37/ttf/DejaVuSansMono-BoldOblique.ttf"),
            ("NotoSansCJKsc-Regular.otf", "2c76254f6fc379fd", None),
            ("NotoColorEmoji.ttf", "72a635cb3d2f3524", None)])
        self.assertEqual({f.url for f in t3_scenario.TEXT_FONTS[:4]},
                         {"https://github.com/dejavu-fonts/dejavu-fonts/releases/download/"
                          "version_2_37/dejavu-fonts-ttf-2.37.tar.bz2"})

        def fail(fonts):
            raise subprocess.CalledProcessError(6, ["curl"])

        with self.assertRaisesRegex(SystemExit, "fetching the text font set's fonts failed"):
            t3.text_fonts(["gl-1280x800"], LOG, fail)
        with self.assertRaisesRegex(ValueError, "pins no font X.ttf"):
            t3_showcase.pinned("X.ttf")
        with self.assertRaisesRegex(ValueError, "fonts.rs pins no font X.ttf by a URL or an "
                                    "archive"):
            t3_showcase.tier2_pinned("X.ttf")

    def test_power_disc(self):
        # The hard reboot's disc carries its sysctl settings, which
        # guest/setup applies; the other power variants' carry none. Each
        # power variant's disc carries no-serial-getty, so its guest starts
        # no getty on the serial console and systemd's own lines about the
        # power cases reach that console whenever the key comes.
        impl = t3_impl.tree(self.tree, self.tar)
        disc = os.path.join(self.dir.name, "disc")
        built = os.path.join(self.dir.name, "vtium-logind")
        with open(built, "w") as f:
            f.write("logind build")
        minspec = os.path.join(self.dir.name, "vtium-minspec")
        with open(minspec, "w") as f:
            f.write("minspec build")
        verbose = "kernel.printk = 7 4 1 7\n"
        # The minspec console goes on power-suspend-off's disc when the
        # tree's console carries features, and none goes when the tree's
        # console is the minspec build already (t3.build_features: None).
        for variant, sysctl, binary, features in (
                ("power-reboot-hard", "kernel.ctrl-alt-del = 1\n", None, {}),
                ("power-reboot", None, None, {}), ("power-off", None, None, {}),
                ("power-suspend-off", verbose, "minspec build", {"": minspec}),
                ("power-suspend-off", verbose, None, {"": None}),
                ("power-suspend-logind", verbose, "logind build", {"logind": built})):
            impl["features"] = features
            with self.subTest(variant, features=features), \
                    mock.patch.object(t3_scenario, "make_iso"):
                t3_scenario.build_disc(variant, self.dir.name, impl)
                path = os.path.join(disc, "sysctl.conf")
                if sysctl is None:
                    self.assertFalse(os.path.exists(path))
                else:
                    with open(path) as f:
                        self.assertEqual(f.read(), sysctl)
                path = os.path.join(disc, "vtium")
                if binary is None:
                    self.assertFalse(os.path.exists(path))
                else:
                    with open(path) as f:
                        self.assertEqual(f.read(), binary)
                with open(os.path.join(disc, "vtium.conf")) as f:
                    self.assertIn("key-reboot=", f.read())
                self.assertTrue(os.path.exists(os.path.join(disc, "no-serial-getty")))
        with mock.patch.object(t3_scenario, "make_iso"):
            t3_scenario.build_disc("2d-potato-min", self.dir.name, impl)
        self.assertFalse(os.path.exists(os.path.join(disc, "no-serial-getty")))
        with open(os.path.join(t3_common.GUEST, "setup")) as f:
            text = f.read()
        self.assertIn('sysctl -q -p "$disc"/sysctl.conf', text)
        # The setup reads the file before its daemon-reload, which takes in
        # the condition before the boot's queued start of the getty runs.
        block = text[text.index('if [ -f "$disc"/no-serial-getty ]; then'):]
        block = block[:block.index("\nfi\n")]
        self.assertIn("/etc/systemd/system/serial-getty@ttyS0.service.d", block)
        self.assertIn("ConditionPathExists=", block)
        self.assertLess(text.index('if [ -f "$disc"/no-serial-getty ]; then'),
                        text.index("systemctl daemon-reload"))
        self.assertIn('install -m755 "$disc"/vtium /usr/bin/vtium', text)

    def test_setup_keeps_directory_links(self):
        # Arch links /bin, /lib and /sbin to directories under /usr; a tree
        # holding bin/ or lib/ must land through those links, never replace
        # them. Runs guest/setup's own tar command over a stand-in root.
        with open(os.path.join(t3_common.GUEST, "setup")) as f:
            line = next(x for x in f if x.strip().startswith("tar ") and "tree.tar" in x)
        args = shlex.split(line.replace('"$disc"/tree.tar', "TREE"))
        root = os.path.join(self.dir.name, "root")
        os.makedirs(os.path.join(root, "usr/bin"))
        os.symlink("usr/bin", os.path.join(root, "bin"))
        write_tree(self.tree, {"bin/vtium-helper": "x"})
        tar = t3_impl.pack_tree(self.tree, self.tar)["tar"]
        args = [tar if a == "TREE" else root if a == "/" else a for a in args]
        subprocess.run(args, check=True)
        self.assertTrue(os.path.islink(os.path.join(root, "bin")))
        self.assertTrue(os.path.isfile(os.path.join(root, "usr/bin/vtium-helper")))

    def test_resident(self):
        # The minspec figures: after the first screen, and the peak with the
        # screen it followed.
        got = t3_scenario.resident({"sgr": 10547, "s1-scroll": 16077, "cjk": 15900})
        self.assertEqual(got, {"first_screen": "sgr", "first_kib": 10547,
                               "peak_kib": 16077, "peak_screen": "s1-scroll"})
        self.assertEqual(t3_scenario.resident({}), {"first_screen": "sgr", "first_kib": None,
                                                    "peak_kib": None, "peak_screen": None})
        self.assertEqual(t3_scenario.failure_meta("x")["resident"], t3_scenario.resident({}))
        # a variant with screens of its own counts from its first
        self.assertEqual(t3_scenario.resident({"small-console": 9000}, ["small-console", "cjk"]),
                         {"first_screen": "small-console", "first_kib": 9000,
                          "peak_kib": 9000, "peak_screen": "small-console"})
        # the pointer case's readings, after the VT switch, are no screen
        self.assertEqual(t3_scenario.resident({"sgr": 10547, "pointer": 20000})["peak_screen"],
                         "sgr")

    def test_variant_errors(self):
        # The scenario's own error comes first and the renderer's after it, so
        # a console that never started reports why. A drawn screen without a
        # resident-memory reading fails the variant, as does a console that
        # does not log itself as vtium. A failure drops the captures, so
        # every case fails.
        bbulk = ["Display x with backend [drm2d] text renderer [bbulk]"]
        caps = {"sgr": "a", "cjk": "b", "vt-switch": "c"}
        waited = "no 'vt: using tty /dev/tty2' within 60 s"
        vtium = {"name": "vtium", "revision": "0.1"}
        kmscon = {"name": "kmscon", "revision": "v10"}
        none = "the console logged no Revision line, so nothing shows vtium drew"

        def errors(error, displays, caps, rss, console=vtium):
            return t3_scenario.variant_errors(error, displays, "bbulk", caps, rss, console)

        self.assertEqual(errors(waited, [], {}, {}, None),
                         ([waited, "the console did not draw with bbulk: []", none], True))
        self.assertEqual(errors(None, bbulk, caps, {"sgr": 1}),
                         (["no resident memory reading (T3-RSS) after cjk"], True))
        rss = {"sgr": 1, "cjk": 2}
        self.assertEqual(errors(None, bbulk, caps, rss), ([], False))
        # a scenario that stopped part way keeps the captures it took
        self.assertEqual(errors(waited, bbulk, {"sgr": "a"}, {"sgr": 1}), ([waited], False))
        self.assertEqual(errors(None, bbulk, caps, rss, kmscon),
                         (["the console that drew logged itself as kmscon v10, not vtium"],
                          True))
        self.assertEqual(errors(None, bbulk, caps, rss, None), ([none], True))
        # a variant's own screens are the ones read
        small = {"small-console": "a", "cjk": "b"}
        self.assertEqual(t3_scenario.variant_errors(None, bbulk, "bbulk", small, {"cjk": 1},
                                                    vtium, ["small-console", "cjk"]),
                         (["no resident memory reading (T3-RSS) after small-console"], True))

    def test_console_revision(self):
        # The guest's own account of the console that ran: its log's
        # "NAME Revision" line, the first one on the console.
        with tempfile.NamedTemporaryFile("w", delete=False) as f:
            f.write("[    9.1] vtium[502]: log: vtium Revision 0.1.0\n"
                    "[    9.6] kmscon[459]: log: kmscon Revision v10.1.0-890-gb1f7a7c5\n")
        try:
            self.assertEqual(t3_scenario.console_revision(f.name),
                             {"name": "vtium", "revision": "0.1.0"})
            with open(f.name, "w") as g:
                g.write("[    9.1] vtium[502]: vt: using tty /dev/tty2\n")
            self.assertIsNone(t3_scenario.console_revision(f.name))
        finally:
            os.unlink(f.name)
        # the report names every console its variants logged
        metas = {"a": {"console": {"name": "vtium", "revision": "0.1"}},
                 "b": {"console": {"name": "vtium", "revision": "0.1"}}, "c": {"console": None}}
        self.assertEqual(t3_scenario.consoles(metas), ["vtium 0.1"])

    def test_summary(self):
        budget = t3_impl.BINARY_BUDGET
        impl = t3_impl.tree(self.tree, self.tar)
        impl["binary_bytes"], impl["installed_bytes"] = budget + 1, 2630443
        metas = {"2d-potato-min": {"resident": t3_scenario.resident({"sgr": 10547,
                                                                     "s1-scroll": 16077}),
                                   "console": {"name": "vtium", "revision": "0.1"},
                                   "kernel": "6.17.2-arch1-1"},
                 "2d-potato-min-psf": {"resident": t3_scenario.resident({}), "console": None,
                                       "kernel": None}}
        metas["heads-policy-typo"] = {"resident": t3_scenario.resident({}, []),
                                      "console": None, "kernel": "7.2.11-arch1-1"}
        self.assertEqual(t3.summary(impl, metas).splitlines(), [
            "tree %s: binary %d B, over the budget of %d B by 1 B; 2.51 MiB "
            "installed; the console logged vtium 0.1"
            % (t3_common.rel(self.tree), budget + 1, budget),
            "2d-potato-min: kernel 6.17.2-arch1-1, resident 10.30 MiB after sgr, peak "
            "15.70 MiB after s1-scroll",
            "2d-potato-min-psf: kernel not reported, resident none after sgr, peak none "
            "after none",
            "heads-policy-typo: kernel 7.2.11-arch1-1, resident none after none, peak none "
            "after none"])
        impl["binary_bytes"] = 2368120
        self.assertTrue(t3.summary(impl, {}).startswith(
            "tree %s: binary 2368120 B, within the budget of %d B; "
            % (t3_common.rel(self.tree), budget)))
        write_tree(self.tree, self.IMAGES)
        impl = t3_impl.tree(self.tree, self.tar, features=["images"])
        impl["binary_bytes"] = budget + 1
        self.assertTrue(t3.summary(impl, {}).startswith(
            "tree %s: built with images: binary %d B, which the budget, the minspec tree's "
            "alone, does not judge; " % (t3_common.rel(self.tree), budget + 1)))

    def test_vtium_process(self):
        # vtium's process logs as vtium[pid]; its render-timer and startup
        # lines are read like the console's.
        line = timer_line(100.5, 60, 60).replace("kmscon[505]", "vtium[505]")
        self.assertEqual(t3_bench.timer_lines(line)[0]["pid"], 505)
        with tempfile.NamedTemporaryFile("w", delete=False) as f:
            f.write("[    6.663227] vtium[459]: log: vtium Revision 0.1\n"
                    "[    6.700000] kmscon[459]: terminal: Display a with backend [x]\n"
                    "[    6.739898] vtium[459]: terminal: Display b with backend [drm2d] "
                    "text renderer [bbulk]\n")
        try:
            self.assertEqual(t3_scenario.console_startup_ms(f.name), 76.7)
        finally:
            os.unlink(f.name)
        # vtium logs its Display line without the "terminal:" the earlier console wrote
        with tempfile.NamedTemporaryFile("w", delete=False) as f:
            f.write("[    6.663227] vtium[459]: log: vtium Revision 0.1\n"
                    "[    6.700000] vtium[459]: vt: using tty /dev/tty2\n"
                    "[    6.739898] vtium[459]: Display Virtual-1 with backend [drm2d] "
                    "text renderer [bbulk], cell size 8x16\n")
        try:
            self.assertEqual(t3_scenario.console_startup_ms(f.name), 76.7)
        finally:
            os.unlink(f.name)
        with open(os.path.join(t3_common.GUEST, "t3")) as f:
            self.assertIn("pidof kmscon vtium", f.read())

    def test_tools(self):
        # The report names vtium's commit and the guest's pins.
        env = {"T3_VTIUM_REV": "84eec92+dirty", "T3_ARCHIVE": "2026/10/20"}
        with mock.patch.dict(os.environ, env, clear=True):
            tools = t3_runner.run_tools()
        self.assertEqual(tools, {"vtium": "84eec92+dirty", "guest_image": None,
                                 "guest_image_sha256": None, "guest_archive": "2026/10/20"})

    def test_option(self):
        # --tree names a tree built already; --tree-target builds the default
        # one, so the two are refused together, before run is called.
        with mock.patch.object(t3, "run", side_effect=lambda args, log: args) as run:
            args = t3.main(["run", "--tree", "a", "2d-potato-min"])
        self.assertEqual((args.tree, args.tree_target, args.features, args.variants),
                         ("a", None, None, ["2d-potato-min"]))
        self.assertTrue(run.called)
        # --features names them as cargo takes them, by commas or spaces
        for text, want in (("", []), ("images", ["images"]), ("logind,images", ["images", "logind"]),
                           (" images  logind images ", ["images", "logind"])):
            self.assertEqual(t3.feature_list(text), want, text)
        for argv, why in ((["--tree", "a", "--tree-target", "install-tree"],
                           "--tree names a tree built already"),
                          (["2d-potato-min", "2d-potato-min"], "a variant is named twice"),
                          (["no-such-variant"], "unknown variant(s): no-such-variant"),
                          (["--jobs", "0"], "--jobs must be at least 1")):
            with self.subTest(argv), mock.patch.object(t3, "run") as run:
                err = io.StringIO()
                with contextlib.redirect_stderr(err), self.assertRaises(SystemExit):
                    t3.main(["run"] + argv)
                self.assertIn(why, err.getvalue())
                self.assertFalse(run.called)

    def test_build_tree(self):
        # The tree is staged afresh: what an earlier build left is gone
        # before make runs, and make is given the tree as DESTDIR.
        tree = os.path.join(self.dir.name, "install")
        write_tree(tree, {"stale": "from an earlier build"})
        seen = []

        def make(args, cwd):
            seen.append((args, cwd, os.path.exists(tree)))
            return subprocess.CompletedProcess(args, 0)

        # build_tree removes the tree's record first; the test's record is
        # its own, so the last real run's stays for make tier3-run
        record = os.path.join(self.dir.name, "tree.json")
        self.addCleanup(mock.patch.object(t3_common, "TREE_RECORD", record).stop)
        mock.patch.object(t3_common, "TREE_RECORD", record).start()
        write_tree(self.dir.name, {"tree.json": "{}"})
        with mock.patch.object(t3.subprocess, "run", side_effect=make):
            t3.build_tree("install-tree", tree, [], lambda msg: None)
            self.assertFalse(os.path.exists(record))
            write_tree(tree, {"stale": "from an earlier build"})
            t3.build_tree("install-tree", tree, ["images", "logind"], lambda msg: None)
        # FEATURES is always given, empty for the minspec tree, so make's
        # own command line never adds features to it.
        self.assertEqual(seen, [(["make", "--no-print-directory", "install-tree",
                                  "DESTDIR=" + tree, "FEATURES="], t3_common.ROOT, False),
                                (["make", "--no-print-directory", "install-tree",
                                  "DESTDIR=" + tree, "FEATURES=images logind"], t3_common.ROOT,
                                 False)])
        with mock.patch.object(t3.subprocess, "run",
                               return_value=subprocess.CompletedProcess([], 2)):
            with self.assertRaisesRegex(SystemExit, "make install-tree failed with exit code 2"):
                t3.build_tree("install-tree", tree, [], lambda msg: None)

    def test_build_features_builds_each_console_the_tree_lacks(self):
        # A variant's feature set that differs from the tree's is built with
        # cargo, the empty set without --features; the set the tree's
        # console was built with builds nothing and maps to None, so the
        # variant runs the tree's console.
        seen = []

        def cargo(args, cwd, env=None, **kwargs):
            if args[0] == "git":
                return subprocess.CompletedProcess(args, 0, stdout="rev\n")
            seen.append(args)
            return subprocess.CompletedProcess(args, 0)

        variants = ["power-suspend-off", "power-suspend-logind"]
        with mock.patch.object(t3.subprocess, "run", side_effect=cargo):
            out = t3.build_features(variants, ["libseat", "logind"], lambda msg: None)
        none = os.path.join(t3_common.OUT, "features-none")
        logind = os.path.join(t3_common.OUT, "features-logind")
        self.assertEqual(out, {"": os.path.join(none, "minspec", "vtium"),
                               "logind": os.path.join(logind, "minspec", "vtium")})
        self.assertEqual(seen, [["cargo", "build", "--profile", "minspec", "-p", "vtium",
                                 "--target-dir", none],
                                ["cargo", "build", "--profile", "minspec", "-p", "vtium",
                                 "--features", "logind", "--target-dir", logind]])
        seen.clear()
        with mock.patch.object(t3.subprocess, "run", side_effect=cargo):
            out = t3.build_features(variants, [], lambda msg: None)
        self.assertEqual(out, {"": None, "logind": os.path.join(logind, "minspec", "vtium")})
        self.assertEqual([a[-3:] for a in seen], [["logind", "--target-dir", logind]])



class BatchTest(unittest.TestCase):
    """The batch file a variant installs (t3_batch.py): none when the list
    of a fresh install holds every font it draws, else that list followed
    by its own fonts (ADR-1205 D4)."""

    # The list of a fresh install, spelled out: Terminus in each size and
    # weight, GNU Unifont and Cullet Mono's two faces in the package's font
    # folder, then the tree's color schemes, then the shaders of a tree
    # built with filters, then its pointer file.
    FRESH = (["/usr/share/vtium/fonts/ter-u%d%s.bdf.gz" % (size, weight)
              for size in (12, 14, 16, 18, 20, 22, 24, 28, 32) for weight in "nb"]
             + ["/usr/share/vtium/fonts/unifont_all-17.0.03.hex",
                "/usr/share/vtium/fonts/CulletMono-Regular.ttf",
                "/usr/share/vtium/fonts/CulletMono-Bold.ttf",
                "/usr/share/vtium/palettes/amber.palette",
                "/usr/share/vtium/palettes/zenith.palette",
                "/usr/share/vtium/shaders/afterglow.vtshader",
                "/usr/share/vtium/shaders/roll.vtshader",
                "/usr/share/vtium/pointers.svg"])
    # The fonts beyond that list that each variant draws, as its
    # configuration and its frits name them.
    EXTRA = {
        "2d-potato-min-psf": ["/usr/share/kbd/consolefonts/default8x16.psfu.gz"],
        "2d-320x240-psf8": ["/usr/local/share/tier3-fonts/vtium-test-8x8.psf"],
        "2d-640x480-psf16": ["/usr/local/share/tier3-fonts/vtium-test-8x16.psf"],
        "2d-640x480-frit": ["/usr/share/fonts/TTF/DejaVuSansMono.ttf"],
        "2d-640x480-frit-held": ["/usr/share/fonts/TTF/DejaVuSansMono.ttf"],
        "cullet-mono-16": ["/usr/share/fonts/noto/NotoColorEmoji.ttf"],
        "cullet-mono-24": ["/usr/share/fonts/noto/NotoColorEmoji.ttf"],
        "cullet-mono-40": ["/usr/share/fonts/noto/NotoColorEmoji.ttf"],
        # the built-in look reads no catalog frit, so the guest without
        # cullet-mono.vtfrit draws, and activates, the same fonts
        "cullet-mono-removed-16": ["/usr/share/fonts/noto/NotoColorEmoji.ttf"],
        "2d-1366x768-potato": ["/usr/local/share/fonts/vtium-tier3/" + f for f in (
            "DejaVuSansMono.ttf", "DejaVuSansMono-Bold.ttf", "DejaVuSansMono-Oblique.ttf",
            "DejaVuSansMono-BoldOblique.ttf", "NotoSansCJKsc-Regular.otf",
            "NotoColorEmoji.ttf")],
        "heads-two-heads": ["/usr/local/share/tier3-fonts/vtium-test-8x16.psf",
                            "/usr/local/share/tier3-fonts/vtium-test-8x8.psf"],
        "sysvinit-640x480": ["/usr/local/share/tier3-fonts/vtium-test-8x16.psf"],
    }
    # Variants that draw only fonts of the fresh-install list: the default
    # set, the built-in font, or Cullet Mono's reference set.
    NONE = ["2d-potato-min", "default-font-16", "default-font-40", "builtin-font", "power-off",
            "seat-seatd", "boot-claim", "heads-open-nodisplay"]

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        tree = os.path.join(self.dir.name, "tree")
        write_tree(tree, dict(ImplementationTest.TREE, **{
            "usr/share/vtium/palettes/zenith.palette": "p",
            "usr/share/vtium/palettes/amber.palette": "p",
            # a license beside the schemes is no scheme of the folder's own
            "usr/share/vtium/palettes/licenses/amber.txt": "l",
            "usr/share/vtium/shaders/roll.vtshader": "s",
            "usr/share/vtium/shaders/afterglow.vtshader": "s",
            # a shader's license beside the shaders is no shader
            "usr/share/vtium/shaders/licenses/roll.txt": "l",
            "usr/share/vtium/pointers.svg": "<svg/>",
            "usr/share/vtium/fonts/ter-u16n.bdf.gz": "f"}))
        self.impl = t3_impl.tree(tree, os.path.join(self.dir.name, "out", "tree.tar"))
        self.disc = os.path.join(self.dir.name, "disc")

    def batch(self, variant):
        """The batch file `variant` installs, or None."""
        v = t3_scenario.VARIANTS[variant]
        return t3_batch.batch(v, t3_heads.guest_conf(v), self.impl["tar"])

    def test_fresh_list(self):
        # The list of a fresh install as the run's tree holds it: the font
        # names of vtium-settings's FRESH_FONTS, every color scheme directly
        # in the tree's palette folder, every shader directly in its shader
        # folder, and the pointer file.
        self.assertEqual(t3_batch.fresh_list(self.impl["tar"]), self.FRESH)

    def test_a_variant_of_the_fresh_fonts_writes_no_batch(self):
        # tier 3 keeps checking how vtium starts with no batch file.
        for variant in self.NONE:
            with self.subTest(variant):
                self.assertIsNone(self.batch(variant))

    def test_a_variant_lists_its_own_fonts_after_the_fresh_list(self):
        for variant, extra in self.EXTRA.items():
            with self.subTest(variant):
                text = self.batch(variant)
                self.assertIsNotNone(text)
                lines = [line for line in text.splitlines() if not line.startswith("#")]
                self.assertEqual(lines, self.FRESH + extra)
        # the disc carries the file guest/setup installs
        with mock.patch.object(t3_scenario, "make_iso"):
            t3_scenario.build_disc("2d-640x480-frit", self.dir.name, self.impl)
        with open(os.path.join(self.disc, "batch.conf")) as f:
            self.assertEqual(f.read(), self.batch("2d-640x480-frit"))

    def test_a_frit_the_disc_carries_counts_too(self):
        # The showcase's configuration names showcase-iosevka, and its scenes
        # switch to the other frits its disc carries with OSC 50, so their
        # fonts are in its batch: JetBrains Mono and Terminus's PSF only
        # there. cullet-alone, Cullet Mono's reference set, names only a
        # fresh-install font.
        lines = self.batch("showcase-1920x1080").splitlines()
        for font in ("JetBrainsMono-Regular.ttf", "ter-v32n.psf.gz"):
            self.assertIn("/usr/local/share/fonts/vtium-showcase/" + font, lines)
        self.assertIn("cullet-alone.vtfrit",
                      t3_scenario.VARIANTS["cullet-mono-24"]["deferred_frits"])

    def test_the_default_sets_follow_the_console_that_runs(self):
        # With no font named, the minspec console draws terminus's fonts,
        # and a console built with any feature cullet-mono's, then
        # terminus's: the variant's own console ("features") decides, else
        # the tree's. A set the guest removes stays, since the built-in
        # look reads no font set file (ADR-1204 D16).
        sets = t3_batch.default_sets
        self.assertEqual(sets({}), ["terminus"])
        self.assertEqual(sets({}, ["libseat", "logind"]), ["cullet-mono", "terminus"])
        self.assertEqual(sets({"features": ""}, ["libseat"]), ["terminus"])
        self.assertEqual(sets({"features": "logind"}), ["cullet-mono", "terminus"])
        self.assertEqual(sets({"features": "gpu", "removed_frits": ["cullet-mono"]}),
                         ["cullet-mono", "terminus"])
        # on a tree built with features, a variant that names no font draws
        # Cullet Mono's layers too, so its batch lists Noto Color Emoji
        v = t3_scenario.VARIANTS["2d-potato-min"]
        text = t3_batch.batch(v, t3_heads.guest_conf(v), self.impl["tar"], ["libseat"])
        lines = [line for line in text.splitlines() if not line.startswith("#")]
        self.assertEqual(lines, self.FRESH + ["/usr/share/fonts/noto/NotoColorEmoji.ttf"])

    def test_the_disc_names_the_frits_the_guest_removes(self):
        # guest/setup removes each frit removed-frits names before vtium
        # starts, and the variant's guest gets cullet-mono-16's batch file,
        # since the built-in look draws the same fonts without the frit.
        impl = dict(self.impl, features={"bidi,gpu,images": None})
        with mock.patch.object(t3_scenario, "make_iso"):
            t3_scenario.build_disc(t3_fonts.REMOVED, self.dir.name, impl)
        with open(os.path.join(self.disc, "removed-frits")) as f:
            self.assertEqual(f.read(), "cullet-mono\n")
        with open(os.path.join(self.disc, "batch.conf")) as f:
            removed = f.read()
        self.assertIn("/usr/share/fonts/noto/NotoColorEmoji.ttf\n", removed)
        with open(os.path.join(t3_common.GUEST, "setup")) as f:
            setup = f.read()
        self.assertIn('find /etc/vtium/fonts -name "$name.vtfrit" -delete', setup)
        with mock.patch.object(t3_scenario, "make_iso"):
            t3_scenario.build_disc("cullet-mono-16", self.dir.name, impl)
        self.assertFalse(os.path.exists(os.path.join(self.disc, "removed-frits")))
        with open(os.path.join(self.disc, "batch.conf")) as f:
            self.assertEqual(f.read(), removed)

    def test_the_vconsole_guest_writes_the_font_before_vtium_starts(self):
        # The disc names the font, the guest's setup writes it to
        # vconsole.conf once it finds kbd's file, before the batch file's
        # check and before vtium is turned on, and reports it. The variant
        # needs no batch file, which would leave the font out.
        with mock.patch.object(t3_scenario, "make_iso"):
            t3_scenario.build_disc(t3_fonts.VCONSOLE, self.dir.name, self.impl)
        with open(os.path.join(self.disc, "vconsole-font")) as f:
            self.assertEqual(f.read(), "lat2-16\n")
        self.assertFalse(os.path.exists(os.path.join(self.disc, "batch.conf")))
        with mock.patch.object(t3_scenario, "make_iso"):
            t3_scenario.build_disc("default-font-24", self.dir.name, self.impl)
        self.assertFalse(os.path.exists(os.path.join(self.disc, "vconsole-font")))
        with open(os.path.join(t3_common.GUEST, "setup")) as f:
            setup = f.read()
        write = setup.index("printf 'FONT=%s\\n' \"$vconsole\" >> /etc/vconsole.conf")
        self.assertLess(setup.index('read -r vconsole < "$disc"/vconsole-font'), write)
        self.assertLess(setup.index('find /usr/share/kbd/consolefonts -name "$vconsole.*"'), write)
        self.assertLess(write, setup.index('if [ -f "$disc"/batch.conf ]; then'))
        self.assertLess(write, setup.index("vtium console enable"))
        self.assertIn('"vconsole: $vconsole;"', setup)
        # A variant that names a console font and needs a batch file stops
        # the run before it boots: the guest would refuse it.
        v = dict(t3_scenario.VARIANTS["cullet-mono-16"], vconsole_font="lat2-16")
        with self.assertRaisesRegex(SystemExit, "names the console font lat2-16 in vconsole.conf"):
            t3_batch.batch(v, t3_heads.guest_conf(v), self.impl["tar"], ())

    def test_the_variants_judged_by_potato_baselines_name_terminus(self):
        # 2d-potato-min's baselines show terminus, which only the minspec
        # console draws with no font named, so every variant judged by them
        # that runs a console built with features names terminus.
        for name, judge in t3_evaluate.BASELINES_OF.items():
            v = t3_scenario.VARIANTS.get(name)
            if judge != "2d-potato-min" or v is None:
                continue
            with self.subTest(name):
                self.assertIn("font-name=terminus", t3_heads.conf_lines(v))

    def test_every_variant_is_placed(self):
        # Each variant's fonts can be placed in the guest, so none stops the
        # run, and each batch file starts with the whole fresh-install list.
        for variant in t3_scenario.VARIANTS:
            with self.subTest(variant):
                text = self.batch(variant)
                if text is not None:
                    lines = [line for line in text.splitlines() if not line.startswith("#")]
                    self.assertEqual(lines[:len(self.FRESH)], self.FRESH)
                    self.assertGreater(len(lines), len(self.FRESH))

    def test_a_font_tier_3_cannot_place_stops_the_run(self):
        # A family the guest's table lacks, a kbd font found by name, a frit
        # nobody ships and a relative path each stop the run, so a new
        # variant cannot leave its font out of the batch.
        frits = os.path.join(self.dir.name, "frits")
        cases = {
            "family.vtfrit": ("source=font:Some Family\n", "names the family Some Family"),
            "kbd.vtfrit": ("source=kbd:ter-v16n\n", "cannot place in the guest"),
            "relative.vtfrit": ("source=outline:fonts/a.ttf\n", "cannot place in the guest"),
            "layer.vtfrit": ("layer=no-such-layer\n", "no layer no-such-layer"),
        }
        for name, (text, error) in cases.items():
            write_tree(frits, {name: text})
            with self.subTest(name), mock.patch.object(t3_batch, "GUEST", self.dir.name):
                with self.assertRaisesRegex(SystemExit, error):
                    t3_batch.variant_fonts({"frits": [name]}, "")
        with self.assertRaisesRegex(SystemExit, "no frit no-such-frit"):
            t3_batch.variant_fonts({}, "font-name=no-such-frit\n")
        # a family named under the freetype engine is looked up the same way
        with self.assertRaisesRegex(SystemExit, "names the family Monoid"):
            t3_batch.variant_fonts({}, "font-engine=freetype\nfont-name = Monoid  # mine\n")
        self.assertEqual(t3_batch.variant_fonts({}, "font-engine=unifont\nfont-name=x\n"), [])

    def test_setup_installs_the_batch(self):
        # Each guest installs the disc's batch file where vtium reads it, as
        # root's, which vtium's owner and mode check trusts, and refuses a
        # guest whose console font the batch file would leave out.
        for guest in (t3_common.GUEST, t3_common.GUEST_SYSVINIT):
            with self.subTest(guest), open(os.path.join(guest, "setup")) as f:
                setup = f.read()
                self.assertIn('if [ -f "$disc"/batch.conf ]; then', setup)
                self.assertIn('install -Dm644 -o root -g root "$disc"/batch.conf '
                              '/etc/vtium/batch.conf\n', setup)
                self.assertIn("grep -qs '^[[:space:]]*FONT=' /etc/vconsole.conf", setup)
                self.assertIn("TIER3-INSTALL-FAIL the guest names a console font", setup)

class PreflightTest(unittest.TestCase):
    """The checks a run makes before it builds or boots anything, the
    baselines in the tree, and the tree a run installs."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.root = self.dir.name
        self.copied = os.path.join(self.root, "c")

    def test_the_baselines(self):
        # Every baseline a case compares with is in the tree, and every one in
        # the tree is one a case compares with, in the one directory of
        # baselines.
        cases_of = t3_scenario.baseline_cases()
        self.assertEqual(t3_evaluate.check_baselines(cases_of, t3_common.BASELINES), [])
        # a screen whose baseline depends on the tree's build has a baseline
        # for each build (BY_FEATURE)
        builds = [()] + [[f] for f in sorted(set(t3_evaluate.BY_FEATURE.values()))]
        wanted = {t3_evaluate.baseline_for(v, c, features=b)[0] for v, cases in cases_of.items()
                  for c in cases for b in builds} - {None}
        self.assertTrue(wanted)
        self.assertEqual(sorted(t3_common.rel(p) for p in wanted if not os.path.exists(p)), [])
        self.assertEqual(os.path.basename(t3_common.BASELINES), "baselines")

    def planted(self):
        """A planted baselines directory c holding two baselines 2d-potato-min's
        cases compare with."""
        write_tree(self.root, {"c/2d-potato-min/sgr.png": "sgr",
                               "c/2d-potato-min/cjk.png": "cjk"})

    def test_preflight(self):
        # Clean on the planted baselines, judged as 2d-potato-min's two cases
        # alone; then a stray baseline no case draws, and an unapproved row
        # for a baseline that does not exist. A baseline a case compares with
        # that is missing does not refuse the run: that case is "missing".
        self.planted()
        cases = mock.patch.object(t3_scenario, "baseline_cases",
                                  lambda: {"2d-potato-min": ["sgr", "cjk"]})
        with cases, mock.patch.object(t3_evaluate, "UNAPPROVED", {}):
            self.assertEqual(t3.preflight(LOG, self.copied), [])
            os.unlink(os.path.join(self.copied, "2d-potato-min", "cjk.png"))
            self.assertEqual(t3.preflight(LOG, self.copied), [])
            write_tree(self.root, {"c/2d-potato-min/stray.png": "no case"})
            baseline = lambda name: t3_common.rel(os.path.join(self.copied, "2d-potato-min", name))
            with mock.patch.object(t3_evaluate, "UNAPPROVED", {"2d-potato-min/cjk": "why"}):
                self.assertEqual(sorted(t3.preflight(LOG, self.copied)),
                                 sorted(["%s is a baseline no case draws" % baseline("stray.png"),
                                         "unapproved.tsv lists 2d-potato-min/cjk, which has "
                                         "no baseline"]))

    def test_run_refuses_a_bad_tree(self):
        # run() makes those checks under the run lock and refuses before the
        # tree is built.
        self.planted()
        write_tree(self.root, {"c/2d-potato-min/stray.png": "no case"})
        args = argparse.Namespace(variants=["2d-potato-min"], tree=None, features="",
                                  tree_target="install-tree", jobs=1, deadline=1)
        base = os.path.join(self.root, "base.qcow2")
        write_tree(self.root, {"base.qcow2": ""})
        with mock.patch.dict(t3_scenario.GUESTS["arch"], base=base), \
                mock.patch.object(t3_runner, "raise_on_sigterm", lambda log: None), \
                mock.patch.object(t3_runner, "run_lock", contextlib.nullcontext), \
                mock.patch.object(t3_common, "BASELINES", self.copied), \
                mock.patch.object(t3, "build_tree", side_effect=AssertionError("built")):
            with self.assertRaisesRegex(SystemExit, "stray.png is a baseline no case draws"):
                t3.run(args, LOG)

    class Stop(Exception):
        """Raised where the run would start its variants."""

    def run_tree(self, **given):
        """t3.run on heads-partly-open with `given` arguments, up to the point it
        starts the variants, in a scratch target/tier3: the tree is TREE,
        make writes it, and the variants are not run. Returns the impl the
        variants would get, or raises what run raised."""
        out = os.path.join(self.root, "tier3")
        args = argparse.Namespace(variants=["heads-partly-open"], tree=None, features=None,
                                  tree_target=None, jobs=1, deadline=1)
        vars(args).update(given)
        base = os.path.join(self.root, "base.qcow2")
        write_tree(self.root, {"base.qcow2": ""})
        tree = os.path.join(out, "install")
        seen = {}

        def make(argv, cwd):
            destdir = [a for a in argv if a.startswith("DESTDIR=")][0][len("DESTDIR="):]
            features = [a for a in argv if a.startswith("FEATURES=")][0][len("FEATURES="):]
            write_tree(destdir, dict(ImplementationTest.TREE, **(
                ImplementationTest.IMAGES if "images" in features.split() else {})))
            return subprocess.CompletedProcess(argv, 0)

        def variants(names, jobs, impl, deadline, log):
            seen["impl"] = impl
            raise self.Stop

        with mock.patch.dict(t3_scenario.GUESTS["arch"], base=base), \
                mock.patch.object(t3_runner, "raise_on_sigterm", lambda log: None), \
                mock.patch.object(t3_runner, "run_lock", contextlib.nullcontext), \
                mock.patch.object(t3, "preflight", lambda log: []), \
                mock.patch.object(t3, "TREE", tree), \
                mock.patch.object(t3_common, "TREE_RECORD", os.path.join(out, "run", "tree.json")), \
                mock.patch.object(t3_impl, "RUNDIR", os.path.join(out, "run")), \
                mock.patch.object(t3.subprocess, "run", side_effect=make), \
                mock.patch.object(t3, "build_tree", wraps=t3.build_tree) as build, \
                mock.patch.object(t3, "build_features", lambda variants, tree_features, log: {}), \
                mock.patch.object(t3, "build_fonts", lambda variants, log: None), \
                mock.patch.object(t3_runner, "run_variants", side_effect=variants):
            try:
                t3.run(args, LOG)
            except self.Stop:
                pass
        self.built = [c.args[2] for c in build.call_args_list]
        return seen["impl"]

    def test_run_builds_the_tree_with_its_features(self):
        # run() hands --features to the build, and the tree the variants get
        # is described with them, so the budget does not judge it.
        impl = self.run_tree(tree_target="install-tree", features="logind,images")
        self.assertEqual(self.built, [["images", "logind"]])
        self.assertEqual(t3_impl.describe(impl)["features"], ["images", "logind"])
        self.assertIsNone(t3_impl.describe(impl)["budget"])
        # without --features the tree is the minspec tree, which it judges
        impl = self.run_tree(tree_target="install-tree")
        self.assertEqual(self.built, [[]])
        self.assertEqual(t3_impl.describe(impl)["features"], [])
        self.assertIsNotNone(t3_impl.describe(impl)["budget"])

    def test_run_on_the_last_tree_reads_its_features(self):
        # tier3-run on the last run's tree takes the features that run
        # recorded and builds nothing; a --features that differs is refused,
        # either way, and one that agrees is accepted.
        self.run_tree(tree_target="install-tree", features="images")
        for given in ({}, {"features": "images"}):
            with self.subTest(given):
                impl = self.run_tree(**given)
                self.assertEqual(self.built, [])
                self.assertEqual(t3_impl.describe(impl)["features"], ["images"])
                self.assertIsNone(t3_impl.describe(impl)["budget"])
        with self.assertRaisesRegex(SystemExit, "built with images, and FEATURES names none"):
            self.run_tree(features="")
        self.run_tree(tree_target="install-tree")
        self.assertEqual(t3_impl.describe(self.run_tree())["features"], [])
        with self.assertRaisesRegex(SystemExit, "built with no features, and FEATURES names "
                                                "images"):
            self.run_tree(features="images")
        # a tree changed since its run, or one with no record, is refused
        write_tree(os.path.join(self.root, "tier3", "install"), {"usr/share/doc/y": "new"})
        with self.assertRaisesRegex(SystemExit, "is not the one the run that built it recorded"):
            self.run_tree()
        os.unlink(os.path.join(self.root, "tier3", "run", "tree.json"))
        with self.assertRaisesRegex(SystemExit, "no record of the features the tree at"):
            self.run_tree()
        # a build that fails leaves no record of the tree it replaced
        self.run_tree(tree_target="install-tree", features="images")
        with mock.patch.object(t3.subprocess, "run",
                               return_value=subprocess.CompletedProcess([], 2)), \
                mock.patch.object(t3_common, "TREE_RECORD",
                                  os.path.join(self.root, "tier3", "run", "tree.json")):
            with self.assertRaisesRegex(SystemExit, "failed with exit code 2"):
                t3.build_tree("install-tree", os.path.join(self.root, "tier3", "install"), [],
                              LOG)
        self.assertFalse(os.path.exists(os.path.join(self.root, "tier3", "run", "tree.json")))

    def test_run_on_a_named_tree_takes_its_features_as_declared(self):
        # TREE=DIR: a tree built elsewhere carries no record; its features
        # are the ones --features declares, none by default.
        named = os.path.join(self.root, "named")
        write_tree(named, ImplementationTest.TREE)
        self.assertEqual(t3_impl.describe(self.run_tree(tree=named))["features"], [])
        write_tree(named, ImplementationTest.IMAGES)
        impl = self.run_tree(tree=named, features="images")
        self.assertEqual((self.built, t3_impl.describe(impl)["features"]), ([], ["images"]))


class VerdictTest(unittest.TestCase):
    """The statuses that pass a run."""

    def test_the_statuses_that_pass_the_run(self):
        # The run's verdict counts a near case, an unapproved case, a
        # showcase capture and a case the guest cannot run as a pass, and
        # nothing else: a difference from a baseline is a fail.
        with open(os.path.join(t3_common.HERE, "t3.py")) as f:
            self.assertIn('c["status"] in ("pass", "near", "unapproved", "capture", "skip")',
                          f.read())


class CropTest(unittest.TestCase):
    """A test case's cells cropped from a captured display and compared with
    the test case's baseline under tier 3's tolerance (t3img.compare_cells),
    on synthetic images. The display is 44x41 pixels of 5x7 cells: a grid of
    8 by 5 cells, which t3_pointer.origin centres at (2, 3)."""

    CELL = (5, 7)
    DISPLAY = (44, 41)
    GRID = (8, 5)
    CASE = (2, 1, 4, 3)

    @staticmethod
    def pixel(x, y):
        """The color of the grid's pixel (x, y). It differs from each of its
        neighbours' in every channel by at least 7 levels, so a crop a pixel
        or a cell off differs at every pixel."""
        return bytes(((x * 37 + y * 11) % 251, (x * 13 + y * 59) % 241, (x * 7 + y * 31) % 233))

    def setUp(self):
        # The grid's origin as tier 3's scenes place it, smooth scrolling
        # off; the display around the grid is a gray no cell shows.
        self.origin = t3_pointer.origin(self.DISPLAY, self.CELL)
        self.assertEqual(self.origin, (2, 3))
        (w, h), (ox, oy) = self.DISPLAY, self.origin
        gw, gh = self.GRID[0] * self.CELL[0], self.GRID[1] * self.CELL[1]
        self.capture = t3img.Image(w, h, b"".join(
            self.pixel(x - ox, y - oy) if ox <= x < ox + gw and oy <= y < oy + gh
            else b"\x80\x80\x80"
            for y in range(h) for x in range(w)))

    def baseline(self, case=CASE):
        """The test case's cells alone, as tier 2 draws them."""
        column, row, width, height = case
        cw, ch = self.CELL
        return t3img.Image(width * cw, height * ch, b"".join(
            self.pixel(column * cw + x, row * ch + y)
            for y in range(height * ch) for x in range(width * cw)))

    def status(self, origin=None, case=CASE, baseline=None, tol=None):
        stats, _, _ = t3img.compare_cells(
            self.capture, baseline or self.baseline(case), self.CELL,
            origin or self.origin, self.GRID, case, tol)
        return stats["status"]

    def test_the_box_of_a_test_cases_cells(self):
        self.assertEqual(t3img.cell_box(self.CELL, self.origin, self.GRID, self.CASE),
                         (2 + 2 * 5, 3 + 1 * 7, 2 + 6 * 5, 3 + 4 * 7))

    def test_the_cells_cropped_from_the_capture_are_the_baseline(self):
        self.assertEqual(self.status(), "pass")
        # Other test cases: one cell, one at the grid's far corner, and the
        # whole grid.
        for case in ((0, 0, 1, 1), (4, 2, 4, 3), (0, 0, 8, 5)):
            with self.subTest(case=case):
                self.assertEqual(self.status(case=case), "pass")

    def test_a_crop_one_pixel_off_fails_within_the_tolerance(self):
        tol = {"max_delta": 2, "max_pixels": 8, "masks": []}
        x, y = self.origin
        for origin in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
            with self.subTest(origin=origin):
                self.assertEqual(self.status(origin=origin, tol=tol), "fail")

    def test_a_crop_one_cell_off_fails(self):
        column, row, width, height = self.CASE
        for case in ((column + 1, row, width, height), (column, row + 1, width, height)):
            with self.subTest(case=case):
                self.assertEqual(self.status(case=case, baseline=self.baseline()), "fail")

    def test_the_tolerance_is_tier_3s(self):
        # Three pixels of the baseline's top row one level off: a fail with
        # no sidecar, near within both limits, a fail past either, and a
        # pass under a mask over them.
        moved = bytearray(self.baseline().data)
        for i in (0, 3 * 3, 3 * 10):
            moved[i] = moved[i] + 1 if moved[i] < 255 else 254
        moved = t3img.Image(self.baseline().width, self.baseline().height, bytes(moved))
        self.assertEqual(self.status(baseline=moved), "fail")
        near = {"max_delta": 1, "max_pixels": 3, "masks": []}
        self.assertEqual(self.status(baseline=moved, tol=near), "near")
        self.assertEqual(self.status(baseline=moved, tol=dict(near, max_pixels=2)), "fail")
        self.assertEqual(self.status(baseline=moved, tol=dict(near, max_delta=0)), "fail")
        masked = {"max_delta": 0, "max_pixels": 0, "masks": [[0, 0, 11, 1]]}
        self.assertEqual(self.status(baseline=moved, tol=masked), "pass")

    def test_a_baseline_of_another_size_fails(self):
        self.assertEqual(self.status(baseline=self.baseline((2, 1, 4, 2)),
                                     tol={"max_delta": 255, "max_pixels": 10 ** 6, "masks": []}),
                         "fail")

    def test_a_test_case_outside_the_grid_or_the_display_is_refused(self):
        for case in ((5, 1, 4, 3), (2, 3, 4, 3), (-1, 0, 2, 2), (0, 0, 0, 1)):
            with self.subTest(case=case), self.assertRaises(ValueError):
                self.status(case=case)
        # An origin that puts the test case's cells past the display's edge.
        with self.assertRaises(ValueError):
            self.status(origin=(40, 3), case=(0, 0, 1, 1))


class UnapprovedListTest(unittest.TestCase):
    """t3_unapproved, the Python reader of every unapproved.tsv: the same rows,
    refusals and messages as the Rust crate vtium-unapproved."""

    def list(self, text):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        path = os.path.join(d.name, t3_unapproved.FILE)
        with open(path, "w", newline="") as f:
            f.write(text)
        return path

    def test_rows_in_order_without_comments_and_blank_lines(self):
        path = self.list("# KEY\tREASON\n\nb\tnew\n  \n#c\tnot a row\r\na/x\twaits, still\r\n")
        self.assertEqual(t3_unapproved.rows(path, "x"),
                         [(3, "b", "new"), (6, "a/x", "waits, still")])
        self.assertEqual(t3_unapproved.read(path), {"b": "new", "a/x": "waits, still"})

    def test_refused_with_the_file_and_the_line(self):
        for text, why in (
                ("# head\nok\tfine\nlonely\n",
                 "x:3: this row has no tab. A row is the key, a tab and the reason."),
                ("a\tone\ttwo\n",
                 "x:1: this row has a second tab. A row is the key, a tab and the reason."),
                ("\tonly a reason\n", "x:1: this row has no key before its tab."),
                ("a\t\n", "x:1: a has no reason after its tab."),
                ("a\t  \n", "x:1: a has no reason after its tab."),
                ("a\tone\n# between\na\ttwo\n",
                 "x:3: a is listed twice. It is listed first on line 1.")):
            with self.subTest(text):
                with self.assertRaises(ValueError) as caught:
                    t3_unapproved.read(self.list(text), "x")
                self.assertEqual(str(caught.exception), why)

    def test_a_message_names_the_path_when_no_name_is_given(self):
        path = self.list("a\n")
        with self.assertRaisesRegex(ValueError, "^" + re.escape(path) + ":1: "):
            t3_unapproved.rows(path)

    def test_every_list_in_the_checkout_reads(self):
        root = os.path.join(t3_common.HERE, "..", "..")
        found = subprocess.run(["git", "-C", root, "ls-files", "*" + t3_unapproved.FILE],
                               capture_output=True, text=True, check=True).stdout.split()
        self.assertIn("tools/tier3/unapproved.tsv", found)
        for rel in found:
            with self.subTest(rel):
                t3_unapproved.read(os.path.join(root, rel), rel)


class VtiumBaselineTest(unittest.TestCase):
    """vtium's baselines: the unapproved list, and a baseline no case draws."""

    VARIANT = "2d-320x240-psf8"

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.root = os.path.join(self.dir.name, "baselines")
        os.makedirs(os.path.join(self.root, self.VARIANT))

    def baseline(self, screen):
        t3img.write_png(os.path.join(self.root, self.VARIANT, screen + ".png"),
                        t3img.Image(8, 8, bytes(8 * 8 * 3)))

    def tsv(self, text):
        path = os.path.join(self.dir.name, "unapproved.tsv")
        with open(path, "w") as f:
            f.write("# a comment\n" + text)
        return path

    def test_shipped_baselines_belong_to_cases(self):
        # Approving a picture removes its row. Check the list against the
        # pictures and cases that ship with it at every stage of review.
        self.assertEqual(t3_evaluate.check_baselines(t3_scenario.baseline_cases(),
                                                     t3_evaluate.BASELINES,
                                                     t3_evaluate.read_unapproved()), [])

    def test_refused(self):
        # the file's first line is a comment, so the first row is line 2
        for text, why in (("a/x\n", ":2: this row has no tab."),
                          ("ax\twhy\n", ":2: ax is not VARIANT/SCREEN."),
                          ("a/x\t\n", ":2: a/x has no reason after its tab."),
                          ("a/x\twhy\na/x\tagain\n",
                           ":3: a/x is listed twice. It is listed first on line 2.")):
            with self.subTest(text):
                with self.assertRaisesRegex(SystemExit, re.escape(why)):
                    t3_evaluate.read_unapproved(self.tsv(text))

    def test_stray_baseline(self):
        # A baseline or sidecar no case compares with is reported, as is a
        # unapproved row without a baseline; cjk serves vt-restore too.
        for screen in ("small-console", "cjk", "gone"):
            self.baseline(screen)
        with open(os.path.join(self.root, self.VARIANT, "gone.tol"), "w") as f:
            f.write("max_delta=1\n")
        os.makedirs(os.path.join(self.root, "no-such"))
        t3img.write_png(os.path.join(self.root, "no-such", "sgr.png"),
                        t3img.Image(8, 8, bytes(8 * 8 * 3)))
        with open(os.path.join(self.root, "README.md"), "w") as f:
            f.write("not a baseline\n")
        cases = {self.VARIANT: t3_scenario.variant_cases(self.VARIANT)}
        errors = t3_evaluate.check_baselines(
            cases, self.root,
            {"%s/small-console" % self.VARIANT: "x", "%s/sgr" % self.VARIANT: "x"})
        rels = [t3_common.rel(os.path.join(self.root, p)) for p in
                ("%s/gone.png" % self.VARIANT, "%s/gone.tol" % self.VARIANT, "no-such/sgr.png")]
        self.assertEqual(errors, sorted(["%s is a baseline no case draws" % r for r in rels] +
                                        ["unapproved.tsv lists %s/sgr, which has no baseline"
                                         % self.VARIANT]))

    def judged(self, case, differs, unapproved):
        """The entry for `case` of the variant, its baseline black and its
        capture differing in one pixel when `differs`, with `unapproved`
        as the unapproved list."""
        self.baseline("cjk")
        data = bytearray(8 * 8 * 3)
        if differs:
            data[0] = 200
        cap = os.path.join(self.dir.name, "cap.png")
        t3img.write_png(cap, t3img.Image(8, 8, bytes(data)))
        with mock.patch.object(t3_evaluate, "RUNDIR", os.path.join(self.dir.name, "run")), \
                mock.patch.object(t3_evaluate, "UNAPPROVED", unapproved):
            return t3_evaluate.evaluate(self.VARIANT, case, cap, {}, LOG, self.root)

    def test_unapproved(self):
        listed = {"%s/cjk" % self.VARIANT: "unreviewed"}
        # A drift on an unapproved baseline is noted and does not fail ...
        e = self.judged("cjk", True, listed)
        self.assertEqual(e["status"], "unapproved")
        self.assertIn("judged, it would be fail", e["note"])
        # ... nor does it for vt-restore, which compares with the same baseline.
        self.assertEqual(self.judged("vt-restore", True, listed)["status"], "unapproved")
        e = self.judged("cjk", False, listed)
        self.assertEqual((e["status"], e["note"][-16:]), ("unapproved", "it would be pass"))
        # With its row removed, the baseline judges.
        self.assertEqual(self.judged("cjk", True, {})["status"], "fail")
        self.assertEqual(self.judged("cjk", False, {})["status"], "pass")
        # The row holds for the baseline in the default directory, BASELINES, too.
        with mock.patch.object(t3_evaluate, "BASELINES", self.root):
            self.baseline("cjk")
            cap = os.path.join(self.dir.name, "cap.png")
            t3img.write_png(cap, t3img.Image(8, 8, bytes([200]) + bytes(8 * 8 * 3 - 1)))
            with mock.patch.object(t3_evaluate, "RUNDIR", os.path.join(self.dir.name, "run")), \
                    mock.patch.object(t3_evaluate, "UNAPPROVED", listed):
                e = t3_evaluate.evaluate(self.VARIANT, "cjk", cap, {}, LOG)
        self.assertEqual(e["status"], "unapproved")


class ProvisionTest(unittest.TestCase):
    """Where provisioning keeps its images: a vtium cache that
    target/tier3/vm/images links to, the pristine image fetched into its
    pristine/ and the base image built into its base/, each only when the
    cache lacks it."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.vm = os.path.join(self.dir.name, "vm")
        for name, value in (("VM", self.vm), ("BASE", os.path.join(self.vm, "base.qcow2")),
                            ("BASE_SYSVINIT", os.path.join(self.vm, "base-sysvinit.qcow2"))):
            patch = mock.patch.object(t3, name, value)
            patch.start()
            self.addCleanup(patch.stop)

    def path(self, *parts):
        return os.path.join(self.dir.name, *parts)

    def test_link_images(self):
        cache = self.path("cache", "images")
        t3.link_images(cache, LOG)
        self.assertTrue(os.path.isdir(cache))
        self.assertEqual(os.readlink(os.path.join(self.vm, "images")), cache)
        other = self.path("other")
        t3.link_images(other, LOG)
        self.assertEqual(os.readlink(os.path.join(self.vm, "images")), other)
        # images kept in a directory of their own are not replaced
        os.unlink(os.path.join(self.vm, "images"))
        os.makedirs(os.path.join(self.vm, "images"))
        with self.assertRaisesRegex(SystemExit, "is a directory; move its images to"):
            t3.link_images(cache, LOG)

    def args(self, cache, guest="arch"):
        return argparse.Namespace(guest=guest, image="img.qcow2", archive="2026/10/20", url="u",
                                  key="k" if guest == "arch" else None, sha256="0" * 64,
                                  images=cache)

    def provision(self, cache, guest="arch", base="x.qcow2"):
        """Provision `guest` into `cache`: [(what, detail)] for each fetch
        and build, which write the files they would."""
        done = []
        base = os.path.join(self.vm, "images", "base", base)

        def fetch(argv, check):
            done.append(("fetch", argv[2:]))
            write_tree(argv[2], {argv[4]: "pristine"})

        def build(args, log, path):
            done.append(("build", path))
            write_tree(os.path.dirname(path), {os.path.basename(path): "base"})

        with mock.patch.object(t3, "base_image", lambda i, a, *guest: base), \
                mock.patch.object(t3, "_provision", side_effect=build), \
                mock.patch.object(t3_runner, "run_lock", contextlib.nullcontext), \
                mock.patch.object(t3.subprocess, "run", side_effect=fetch):
            self.assertEqual(t3.provision(self.args(cache, guest), LOG), 0)
        return done

    def test_fetches_and_builds_into_the_cache(self):
        # An empty cache: the pristine image is fetched into pristine/ and
        # the base image built into base/; base.qcow2 links to it.
        cache = self.path("cache")
        pristine = os.path.join(self.vm, "images", "pristine")
        base = os.path.join(self.vm, "images", "base", "x.qcow2")
        self.assertEqual(self.provision(cache),
                         [("fetch", [pristine, "u", "img.qcow2", "0" * 64, "k"]),
                          ("build", base)])
        self.assertEqual(t3_impl.contents(cache), {"pristine/img.qcow2": 8, "base/x.qcow2": 4,
                                                   "base/x.qcow2.lock": 0})
        with open(os.path.join(self.vm, "base.qcow2")) as f:
            self.assertEqual(f.read(), "base")
        # a cache holding both: nothing is fetched or built
        self.assertEqual(self.provision(cache), [])

    def test_the_guest_without_systemd(self):
        # Its image is fetched with fetch-debian.sh, which takes no key, and
        # its base image is linked from base-sysvinit.qcow2, beside the
        # Arch guest's, which stays as it was.
        cache = self.path("cache")
        self.provision(cache)
        pristine = os.path.join(self.vm, "images", "pristine")
        done = self.provision(cache, "sysvinit", "sysvinit-y.qcow2")
        self.assertEqual(done, [("build", os.path.join(self.vm, "images", "base",
                                                       "sysvinit-y.qcow2"))])
        os.unlink(os.path.join(cache, "pristine", "img.qcow2"))
        done = self.provision(cache, "sysvinit", "sysvinit-z.qcow2")
        self.assertEqual(done[0], ("fetch", [pristine, "u", "img.qcow2", "0" * 64]))
        self.assertEqual(os.readlink(os.path.join(self.vm, "base-sysvinit.qcow2")),
                         os.path.join("images", "base", "sysvinit-z.qcow2"))
        self.assertEqual(os.readlink(os.path.join(self.vm, "base.qcow2")),
                         os.path.join("images", "base", "x.qcow2"))
        self.assertEqual(t3.guest_of("sysvinit")["fetch"], "fetch-debian.sh")
        self.assertEqual(t3.guest_of("arch")["fetch"], "fetch-image.sh")

    def test_names_outside_pristine_and_base_are_not_read(self):
        # An image under the pristine image's or the base image's name at
        # the top of the cache, such as a link an earlier harness left there,
        # is neither read nor changed: the cache's pristine/ and base/ are
        # vtium's own.
        cache = self.path("cache")
        elsewhere = self.path("elsewhere")
        write_tree(elsewhere, {"img.qcow2": "theirs", "x.qcow2": "theirs"})
        os.makedirs(cache)
        for name in ("img.qcow2", "x.qcow2"):
            os.symlink(os.path.join(elsewhere, name), os.path.join(cache, name))
        self.assertEqual([what for what, _ in self.provision(cache)], ["fetch", "build"])
        for name in ("img.qcow2", "x.qcow2"):
            self.assertEqual(os.readlink(os.path.join(cache, name)),
                             os.path.join(elsewhere, name))
        self.assertEqual(os.path.realpath(os.path.join(self.vm, "base.qcow2")),
                         os.path.realpath(os.path.join(cache, "base", "x.qcow2")))


class BaseImageTest(unittest.TestCase):
    """The provisioned base image is named by what it was built from, in the
    cache's base/, which worktrees share, so every checkout with the same
    guest files, pristine image and archive date reuses one build, and a
    change to any of them builds a new one beside the old."""

    def key(self, guest, image="img.qcow2", archive="2026/10/20"):
        saved = t3_common.GUEST
        t3_common.GUEST = guest
        try:
            return t3_common.base_image(image, archive)
        finally:
            t3_common.GUEST = saved

    def test_keyed_by_inputs(self):
        with tempfile.TemporaryDirectory() as guest:
            for name in t3_common.BASE_INPUTS:
                with open(os.path.join(guest, name), "w") as f:
                    f.write(name + "\n")
            first = self.key(guest)
            self.assertEqual(os.path.dirname(first), os.path.join(t3_common.VM, "images", "base"))
            self.assertRegex(os.path.basename(first), r"^[0-9a-f]{16}\.qcow2$")
            self.assertEqual(self.key(guest), first)
            self.assertNotEqual(self.key(guest, archive="2026/10/21"), first)
            self.assertNotEqual(self.key(guest, image="other.qcow2"), first)
            for name in t3_common.BASE_INPUTS:
                with open(os.path.join(guest, name), "a") as f:
                    f.write("changed\n")
                self.assertNotEqual(self.key(guest), first, name)
        self.assertIn("user-data.in", t3_common.BASE_INPUTS)

    def test_pinned_base(self):
        # The pinned image, archive and guest files name one base image; a
        # change to any of them provisions a new one, about 330 MiB
        # downloaded and a file of about 1.1 GiB.
        with open(os.path.join(t3_common.ROOT, "Makefile")) as f:
            make = dict(re.findall(r"^(T3_IMAGE_VER|T3_ARCHIVE)\s*:=\s*(\S+)", f.read(), re.M))
        image = "Arch-Linux-x86_64-cloudimg-%s.qcow2" % make["T3_IMAGE_VER"]
        self.assertEqual(os.path.basename(t3_common.base_image(image, make["T3_ARCHIVE"])),
                         "0c9a695b265eaeb9.qcow2")


class VariantTest(unittest.TestCase):
    def test_every_variant_sizes_its_machine(self):
        for name, v in t3_scenario.VARIANTS.items():
            with self.subTest(name):
                self.assertIsInstance(v["cpus"], int)
                self.assertIsInstance(v["memory_mb"], int)

    def test_potato(self):
        # The minspec machine, in the default run.
        v = t3_scenario.VARIANTS["2d-1366x768-potato"]
        self.assertEqual((v["cpus"], v["memory_mb"], v["renderer"]), (1, 512, "cpu"))
        self.assertIn("xres=1366,yres=768", v["device"])
        self.assertFalse(t3_scenario.uses_virgl("2d-1366x768-potato"))
        self.assertIn("2d-1366x768-potato", t3_scenario.DEFAULT_VARIANTS)

    def test_potato_minimal(self):
        # The potato machine with the minimal configuration, unifont and a
        # PSF font, which make tier3-minimal runs, out of the default run.
        for name, conf in (("2d-potato-min", "vtium-minimal.conf"),
                           ("2d-potato-min-psf", "vtium-minimal-psf.conf")):
            with self.subTest(name):
                v = t3_scenario.VARIANTS[name]
                potato = t3_scenario.VARIANTS["2d-1366x768-potato"]
                for key in ("device", "cpus", "memory_mb", "renderer"):
                    self.assertEqual(v[key], potato[key])
                self.assertEqual(v["conf"], conf)
                self.assertNotIn(name, t3_scenario.DEFAULT_VARIANTS)
                # no picture to key: the image screens' keyed cases are left out
                cases = t3_scenario.variant_cases(name)
                self.assertNotIn("photo-scrollback", cases)
                self.assertNotIn("sixel-evict-zoomed", cases)
                self.assertIn("photo-scroll", cases)
                self.assertIn("vt-restore", cases)
        # a default variant's cases are its screens' (PLAYING_SCREENS for a
        # variant that plays the test cases)
        for name in t3_scenario.DEFAULT_VARIANTS:
            self.assertEqual(t3_scenario.variant_cases(name),
                             t3_evaluate.cases(t3_scenario.screens_of(name)))
        with open(os.path.join(t3_common.GUEST, "vtium-minimal-psf.conf")) as f:
            self.assertIn("font-engine=psf\n", f.read())

    def test_small_displays(self):
        # The small displays (vtium/vtium#75) on the minspec machine: 320x240
        # in the 8x8 test font, 640x480 in the 8x16 one, each drawing the
        # small screens, judged by vtium's baselines, and in tier3-minimal.
        potato = t3_scenario.VARIANTS["2d-potato-min-psf"]
        with open(os.path.join(t3_common.ROOT, "Makefile")) as f:
            minimal = re.search(r"^tier3-minimal:.*\n\t(.*)", f.read(), re.M).group(1)
        for name, size, font in (("2d-320x240-psf8", "xres=320,yres=240", "vtium-test-8x8.psf"),
                                 ("2d-640x480-psf16", "xres=640,yres=480",
                                  "vtium-test-8x16.psf")):
            with self.subTest(name):
                v = t3_scenario.VARIANTS[name]
                for key in ("cpus", "memory_mb", "renderer", "images"):
                    self.assertEqual(v[key], potato[key])
                self.assertIn(size, v["device"])
                self.assertTrue(v["fonts"])
                self.assertIn(name, t3_scenario.baseline_cases())
                self.assertEqual(t3_scenario.screens_of(name), t3_evaluate.SMALL_SCREENS)
                self.assertNotIn(name, t3_scenario.DEFAULT_VARIANTS)
                self.assertIn(name, minimal)
                with open(os.path.join(t3_common.GUEST, v["conf"])) as f:
                    conf = f.read()
                self.assertIn("font-engine=psf\n", conf)
                self.assertIn("font-name=%s\n" % font.removesuffix(".psf"), conf)
                cases = t3_scenario.variant_cases(name)
                self.assertEqual(cases, t3_evaluate.SMALL_SCREENS + ["vt-switch", "vt-restore"])
                # every case judged by vtium's baseline, the restore by cjk's
                meta = t3_scenario.failure_meta("no boot")
                entries = t3_scenario.evaluate_variant(name, {}, meta, LOG)
                baselines = {e["name"].split("/", 1)[1]: e["baseline"] for e in entries}
                self.assertEqual(baselines["small-console"],
                                 "tools/tier3/baselines/%s/small-console.png" % name)
                self.assertEqual(baselines["vt-restore"], "tools/tier3/baselines/%s/cjk.png" % name)
                self.assertIsNone(baselines["vt-switch"])
        # no font size is set: at 320x240 the default size is the font's
        # own, 8 (vtium/vtium#118)
        with open(os.path.join(t3_common.GUEST, "vtium-small-8x8.conf")) as f:
            self.assertNotIn("font-size", f.read())
        # each PSF variant's configuration names the frit it installs from
        # guest/frits, whose first source is a PSF font file. An 8x16 set's
        # unifont layer draws what that font lacks, since GNU Unifont is a
        # file, not a font the console compiles in; an 8x8 set names no
        # layer, since Unifont's glyphs do not fit its cell, and vtium
        # built-in's 8x8 strike fills it (ADR-1204 D1, D5)
        for variant, conf in t3_scenario.VARIANTS.items():
            if "frits" not in conf:
                continue
            with open(os.path.join(t3_common.GUEST, conf["conf"])) as f:
                font = re.search(r"^font-name=(.*)$", f.read(), re.M).group(1)
            self.assertIn(font + ".vtfrit", conf["frits"], variant)
            for frit in conf["frits"]:
                with open(os.path.join(t3_common.GUEST, "frits", frit)) as f:
                    lines = [l for l in f.read().splitlines() if l and not l.startswith("#")]
                self.assertRegex(lines[0], r"^source=file:/\S+\.psfu?(\.gz)?$", frit)
                eight = re.search(r"8x8\.psf$", lines[0]) is not None
                self.assertEqual("layer=unifont" in lines, not eight, frit)
        # vt-restore compares with the last screen, cjk, as in SCREENS
        self.assertEqual(t3_evaluate.SMALL_SCREENS[-1], t3_evaluate.SCREENS[-1])
        # every case of the minimal variants is judged by its baseline in
        # baselines/
        entries = t3_scenario.evaluate_variant("2d-potato-min", {}, t3_scenario.failure_meta("x"),
                                               LOG)
        baselines = {e["name"].split("/", 1)[1]: e["baseline"] for e in entries}
        self.assertEqual(baselines["sgr"], "tools/tier3/baselines/2d-potato-min/sgr.png")
        self.assertEqual(baselines["boxdraw"], "tools/tier3/baselines/2d-potato-min/boxdraw.png")

    def test_resident_memory(self):
        # guest/t3's T3-RSS lines: the largest VmRSS of the kmscon
        # processes after each screen; a line with none is left out.
        with tempfile.NamedTemporaryFile("w", delete=False) as f:
            f.write("T3-LOGIN /dev/tty2\nT3-RSS sgr 5120 \nT3-DONE sgr\n"
                    "T3-RSS vt-x 5200 9000 \nT3-RSS empty \n")
        try:
            vm = type("Vm", (), {"events": f.name})
            self.assertEqual(t3_scenario.resident_kb(vm), {"sgr": 5120, "vt-x": 9000})
        finally:
            os.unlink(f.name)

    def test_reported_not_offered(self):
        # A screen found images not offered when it reported so after the
        # screen before it ended and before it ended itself; a refusal of an
        # earlier screen, or one after this screen ended, is not its own.
        events = ["T3-NO-SIXEL", "T3-DONE sixel", "T3-DONE photos", "T3-NO-KITTY",
                  "T3-RSS kitty 5000", "T3-DONE kitty", "T3-NO-SIXEL"]
        self.assertEqual(t3_scenario.reported_not_offered(events, "sixel"), "T3-NO-SIXEL")
        self.assertIsNone(t3_scenario.reported_not_offered(events, "photos"))
        self.assertEqual(t3_scenario.reported_not_offered(events, "kitty"), "T3-NO-KITTY")
        self.assertIsNone(t3_scenario.reported_not_offered(events, "flood"))

    def test_image_benchmarks_without_images(self):
        # A variant without images measures no picture stream: each image
        # benchmark screen must have found images not offered since the
        # screen before it ended, and must report no window.
        def figures(events, images=False):
            with tempfile.TemporaryDirectory() as d:
                vm = type("Vm", (), {"serial": os.path.join(d, "serial"),
                                     "events": os.path.join(d, "events")})
                with open(vm.serial, "w") as f:
                    f.write("")
                with open(vm.events, "w") as f:
                    f.write(events)
                caps = {"mpv-sixel": "x", "tmux-2x2": "x"}
                return t3_scenario.bench_figures(vm, caps, "", images)
        got = figures("T3-NO-SIXEL\nT3-RSS mpv-sixel 5000 \nT3-DONE mpv-sixel\n"
                      "T3-DONE tmux-2x2\n")
        self.assertEqual(got["mpv-sixel"], {"not_offered": "T3-NO-SIXEL"})
        self.assertIn("not offered", got["tmux-2x2"]["error"])
        got = figures("T3-NO-SIXEL\nT3-BENCH mpv-sixel 1.0 2.0\nT3-DONE mpv-sixel\n")
        self.assertIn("measured a picture stream", got["mpv-sixel"]["error"])
        # a variant with images measures, as before
        got = figures("T3-DONE mpv-sixel\n", images=True)
        self.assertIn("no benchmark window", got["mpv-sixel"]["error"])
        # and an image screen in it that found images not offered fails
        # with the refusal; a refusal of the screen before it is not its own
        got = figures("T3-NO-SIXEL\nT3-DONE mpv-sixel\nT3-DONE tmux-2x2\n", images=True)
        self.assertIn("found images not offered (T3-NO-SIXEL)", got["mpv-sixel"]["error"])
        self.assertIn("no benchmark window", got["tmux-2x2"]["error"])

    def test_console_cell(self):
        # The cell the console draws in is the one its last display line
        # names. A late cell answer logs the display line again with the
        # font's own cell, and a second console started later (another
        # VT's) logs lines of its own, which do not count.
        log = ("[    9.422219] vtium[759]: log: vtium Revision v0.1\n"
               "[    9.615129] vtium[759]: Display Virtual-1 with backend [drm2d] "
               "text renderer [cpu], cell size 8x19\n"
               "[    9.639941] vtium[759]: the frit terminus's own 10x18 cell came after "
               "the wait: it draws in it from the next frame\n"
               "[    9.642988] vtium[759]: Display Virtual-1 with backend [drm2d] "
               "text renderer [cpu], cell size 10x18\n"
               "[   81.007692] vtium[1397]: log: vtium Revision v0.1\n"
               "[   81.195906] vtium[1397]: Display Virtual-1 with backend [drm2d] "
               "text renderer [cpu], cell size 8x16\n")
        # Under the privilege split, the root process logs the revision and
        # names its drawing process, which logs the display lines; a second
        # console's drawing process still does not count.
        split = ("[    7.79] vtium[780]: log: vtium Revision v0.1\n"
                 "[    7.79] vtium[780]: broker: vtium runs as two processes: this root "
                 "process, and drawing process 781, which runs everything else as the "
                 "account vtium\n"
                 "[    7.80] vtium[781]: log: vtium Revision v0.1\n"
                 "[    7.87] vtium[781]: Display Virtual-1 with backend [drm2d] "
                 "text renderer [cpu], cell size 10x19\n"
                 "[  132.54] vtium[5170]: log: vtium Revision v0.1\n"
                 "[  132.54] vtium[5170]: broker: vtium runs as two processes: this root "
                 "process, and drawing process 5171, which runs everything else as the "
                 "account vtium\n"
                 "[  132.60] vtium[5171]: Display Virtual-1 with backend [drm2d] "
                 "text renderer [cpu], cell size 8x16\n")
        for text, want in [(log, [10, 18]), ("[    1.0] vtium[5]: started\n", None),
                           ("Display a, cell size 8x16\n", [8, 16]), (split, [10, 19])]:
            with tempfile.NamedTemporaryFile("w", delete=False) as f:
                f.write(text)
            try:
                self.assertEqual(t3_scenario.console_cell(f.name), want, text)
            finally:
                os.unlink(f.name)

    def test_startup(self):
        # from the console's revision line to its display line, same process
        with tempfile.NamedTemporaryFile("w", delete=False) as f:
            f.write("[    6.663227] kmscon[459]: log: kmscon Revision v10\n"
                    "[    6.700000] kmscon[460]: terminal: Display a with backend [x]\n"
                    "[    6.739898] kmscon[459]: terminal: Display pci-0000:00:01.0[Virtual-1] "
                    "with backend [drm2d] text renderer [bbulk]\n")
        try:
            self.assertEqual(t3_scenario.console_startup_ms(f.name), 76.7)
        finally:
            os.unlink(f.name)
        with tempfile.NamedTemporaryFile("w", delete=False) as f:
            f.write("[    6.663227] kmscon[459]: log: kmscon Revision v10\n")
        try:
            self.assertIsNone(t3_scenario.console_startup_ms(f.name))
        finally:
            os.unlink(f.name)
        # under the privilege split, the root process's revision line to its
        # drawing process's display line
        with tempfile.NamedTemporaryFile("w", delete=False) as f:
            f.write("[    7.797109] vtium[780]: log: vtium Revision v0.1\n"
                    "[    7.797200] vtium[780]: broker: vtium runs as two processes: this root "
                    "process, and drawing process 781, which runs everything else as the "
                    "account vtium\n"
                    "[    7.870848] vtium[781]: Display Virtual-1 with backend [drm2d] "
                    "text renderer [cpu], cell size 10x19\n")
        try:
            self.assertEqual(t3_scenario.console_startup_ms(f.name), 73.7)
        finally:
            os.unlink(f.name)

    def test_gl_draws_images(self):
        # The GPU path draws image placements, so the GL variant runs every
        # case, the image screens and their keyed cases included, as the 2D
        # variants do; the no-images check it ran while the earlier
        # gltex renderer drew none is gone with its flag. 2d-1280x800's baselines judge
        # it, so it is in the default run.
        self.assertIn("gl-1280x800", t3_scenario.DEFAULT_VARIANTS)
        self.assertNotIn("draws_images", t3_scenario.VARIANTS["gl-1280x800"])
        self.assertNotIn("no-images", t3_evaluate.CASES)
        for name in t3_evaluate.IMAGE_SCREENS:
            self.assertIn(name, t3_evaluate.CASES)
        for screen, case, _ in t3_evaluate.KEYED:
            self.assertIn(case, t3_evaluate.CASES if screen in t3_evaluate.SCREENS
                          else t3_scenario.variant_cases("images-640x480"))

    def test_failed_variant_fails_every_case(self):
        # A variant that could not run fails every case, the image ones too.
        # A variant that plays the test repository's test cases fails each
        # one it plays too, and the ones it skips stay skipped.
        meta = t3_scenario.failure_meta("no boot")
        for variant in ("gl-1280x800", "2d-1280x800"):
            cases = {c["name"].split("/", 1)[1]: c
                     for c in t3_scenario.evaluate_variant(variant, {}, meta, LOG)}
            played = [n for n in cases if n.startswith(t3_testcases.PREFIX)]
            self.assertEqual([n for n in cases if n not in played], t3_evaluate.CASES)
            self.assertEqual(bool(played), variant == "2d-1280x800")
            for name, c in cases.items():
                with self.subTest(variant=variant, case=name):
                    self.assertEqual(c["status"], "skip" if c.get("note") else "fail")
                    if c["status"] == "fail" and name in played:
                        self.assertEqual(c["error"], "no boot")

    def test_image_screens(self):
        # A screen that sends a picture sources sixel-common.inc or
        # kitty-common.inc, directly or through acceptance.inc and
        # tmux-grid.inc, or writes a sixel DCS itself (sixel-bound); each is
        # listed.
        screens = os.path.join(t3_evaluate.GUEST, "screens")

        def sends_images(path, seen=()):
            with open(path) as f:
                text = f.read()
            if re.search(r"(\$esc'|\\033|\\e)P[\d;]*q", text):
                return True
            for inc in re.findall(r"([\w-]+\.inc)", text):
                if inc in ("sixel-common.inc", "kitty-common.inc"):
                    return True
                if inc not in seen and sends_images(os.path.join(screens, inc), seen + (inc,)):
                    return True
            return False

        for name in t3_evaluate.SCREENS:
            with self.subTest(name):
                self.assertEqual(sends_images(os.path.join(screens, name + ".sh")),
                                 name in t3_evaluate.IMAGE_SCREENS)

    def test_qemu_gets_the_machine(self):
        class Started(Exception):
            pass

        def popen(args, **kwargs):
            raise Started(args)

        saved = t3_qemu.subprocess.Popen
        t3_qemu.subprocess.Popen = popen
        try:
            with tempfile.TemporaryDirectory() as d:
                with self.assertRaises(Started) as cm:
                    t3_qemu.Qemu(d, [], "virtio-vga", lambda msg: None, cpus=1, memory_mb=512)
                args = cm.exception.args[0]
                self.assertEqual(args[args.index("-smp") + 1], "1")
                self.assertEqual(args[args.index("-m") + 1], "512")
                with self.assertRaises(Started) as cm:
                    t3_qemu.Qemu(d, [], "virtio-vga", lambda msg: None)
                args = cm.exception.args[0]
                self.assertEqual(args[args.index("-smp") + 1], "4")
                self.assertEqual(args[args.index("-m") + 1], "4096")
        finally:
            t3_qemu.subprocess.Popen = saved

    def test_qemu_keeps_its_sockets_out_of_a_deep_checkout(self):
        # A checkout with a long path, run as a variant with a second head
        # and the agent's port, gets every unix socket in a directory of its
        # own with a short path, under XDG_RUNTIME_DIR when the session has
        # one and under the system's temporary directory when it has none.
        # The directory is this user's alone, and it is gone once a start
        # fails. The files QEMU writes stay in the run directory.
        class Started(Exception):
            pass

        seen = []

        def popen(args, **kwargs):
            sockets = os.path.dirname(args[args.index("-qmp") + 1][len("unix:"):].split(",")[0])
            st = os.stat(sockets)
            seen.append((args, sockets, st.st_mode & 0o777, st.st_uid))
            raise Started()

        with mock.patch.object(t3_qemu.subprocess, "Popen", popen), \
                tempfile.TemporaryDirectory() as d, tempfile.TemporaryDirectory() as runtime:
            deep = os.path.join(d, *(["a-checkout-path-far-down-a-tree"] * 6), "run", "heads")
            self.assertGreater(len(os.fsencode(deep)), t3_qemu.SUN_PATH_MAX)
            for env, parent in (({"XDG_RUNTIME_DIR": runtime}, runtime),
                                ({}, tempfile.gettempdir())):
                with self.subTest(env=env), mock.patch.dict(os.environ, env), \
                        self.assertRaises(Started):
                    if not env:
                        os.environ.pop("XDG_RUNTIME_DIR", None)
                    t3_qemu.Qemu(deep, [], "virtio-vga,id=video0,max_outputs=2",
                                 lambda msg: None, capture="vnc", agent=True,
                                 heads=[("video0", 1, (640, 480))])
                args, sockets, mode, uid = seen.pop()
                self.assertEqual(os.path.dirname(sockets), parent)
                self.assertTrue(os.path.basename(sockets).startswith(t3_qemu.SOCKET_DIR_PREFIX))
                self.assertEqual((mode, uid), (0o700, os.getuid()))
                self.assertFalse(os.path.exists(sockets))
                paths = [a[len("unix:"):].split(",")[0] for a in args if a.startswith("unix:")]
                self.assertEqual(sorted(os.path.basename(p) for p in paths),
                                 ["qmp.sock", "ttyS2", "vnc.sock", "vnc1.sock"])
                for path in paths:
                    self.assertEqual(os.path.dirname(path), sockets)
                    self.assertLessEqual(len(os.fsencode(path)), t3_qemu.SUN_PATH_MAX)
                self.assertIn("file:%s" % os.path.join(deep, "serial.log"), args)

    def test_a_left_qemu_is_killed_and_its_sockets_removed(self):
        # A QEMU its worker left running is the one that writes the
        # variant's serial log: the runner kills it and removes its socket
        # directory, and leaves alone a process that does not write that
        # log, socket directory included.
        def stand_in(serial, sockets):
            return subprocess.Popen(
                [sys.executable, "-c", "import time; time.sleep(600)",
                 "-qmp", "unix:%s,server=on,wait=off" % os.path.join(sockets, "qmp.sock"),
                 "-serial", "file:%s" % serial])

        job = t3_runner.Job.__new__(t3_runner.Job)
        job.variant, job.log, job.result = "deep", lambda msg: None, None
        job.proc = mock.Mock()
        job.conn, theirs = multiprocessing.Pipe(duplex=False)
        theirs.close()
        mine = os.path.join(t3_runner.RUNDIR, "deep", "serial.log")
        other = os.path.join(t3_runner.RUNDIR, "other", "serial.log")
        left, kept = t3_qemu.socket_dir(), t3_qemu.socket_dir()
        procs = [stand_in(mine, left), stand_in(other, kept)]
        try:
            job.qemu = {p.pid for p in procs}
            job.finish()
            self.assertEqual(procs[0].wait(30), -9)
            self.assertFalse(os.path.exists(left))
            self.assertIsNone(procs[1].poll())
            self.assertTrue(os.path.isdir(kept))
        finally:
            for p in procs:
                p.kill()
                p.wait()
            shutil.rmtree(left, ignore_errors=True)
            shutil.rmtree(kept, ignore_errors=True)


# The console after key-reboot on the guest without systemd, as sysvinit
# and its scripts left it.
REBOOT_SYSVINIT = ["[ 9.1] vtium[404]: key-reboot: vtium asks init to reboot",
                   "INIT: Switching to runlevel: 6",
                   "Will now restart.",
                   "[ 12.0] reboot: Restarting system"]


class PowerTest(unittest.TestCase):
    """The power variants (t3_power.py): their machine, their cases and the
    verdict each case takes from the console log and QEMU's SHUTDOWN
    event."""

    # A console log as each action leaves it, systemd's status lines
    # colored as on the guest's serial console.
    OK = "[\x1b[0;32m  OK  \x1b[0m] "
    POWER_OFF = ["[ 9.1] vtium[404]: key-power-off: vtium asks init to power off",
                 OK + "Reached target Unmount All Filesystems.",
                 OK + "Reached target System Power Off.",
                 "[ 12.0] reboot: Power down"]
    LOGS = {
        "reboot": ["[ 9.1] vtium[404]: key-reboot: vtium asks init to reboot",
                   OK + "Stopped target Graphical Interface.",
                   OK + "Reached target Unmount All Filesystems.",
                   OK + "Reached target System Reboot.",
                   "[ 12.0] reboot: Restarting system"],
        "reboot-hard": ["[ 9.1] vtium[404]: key-reboot: vtium restarts the kernel at once",
                        "[ 9.2] reboot: Restarting system"],
        "power-off": POWER_OFF,
        "power-off-after-s3": POWER_OFF,
        "suspend": ["[ 9.1] vtium[404]: key-suspend: vtium suspends the system",
                    OK + "Reached target Sleep.",
                    "[ 9.1] vtium[404]: key-suspend: logind took the request",
                    "         Starting System Suspend...",
                    OK + "Finished System Suspend."],
        "suspend-sysfs": ["[ 9.1] vtium[404]: key-suspend: vtium suspends the system",
                          "[ 9.1] vtium[404]: key-suspend: vtium writes mem to /sys/power/state"],
        "reboot-sysvinit": REBOOT_SYSVINIT,
        "power-off-sysvinit": ["[ 9.1] vtium[404]: key-power-off: vtium asks init to power off",
                               "INIT: Switching to runlevel: 0",
                               "Will now halt.",
                               "[ 9.9] reboot: Power down"],
        # The kernel's trace of the signal can reach the console before
        # vtium's line, which t3-console stamps and forwards.
        "power-off-busybox": ["           vtium-404     [000] d..2.     9.100500: "
                              "signal_generate: sig=38 errno=0 code=0 comm=busybox pid=1 "
                              "grp=1 res=1",
                              "[ 9.1] vtium[404]: key-power-off: vtium asks init to power off"],
    }
    # vtium's warning at its start where PID 1 neither catches nor blocks
    # SIGRTMIN+4.
    WARNING = ("[ 3.2] vtium[404]: config: the key-power-off key will not work. The init "
               "system (PID 1) neither handles nor blocks SIGRTMIN+4 (signal 38, from SigCgt "
               "and SigBlk in /proc/1/status). Unbind the key, or use an init system that "
               "powers off on that signal, such as systemd or sysvinit.")
    # The console before the key, where a case needs lines there: on the
    # busybox boot, vtium's warning at its start.
    BEFORE = {"power-off-busybox": [WARNING]}

    # What a power-off after S3 ends with in QEMU: systemd-shutdown exits
    # when reboot(2) returns, ten seconds after the kernel's last line.
    PANIC = ["[ 22.0] Kernel panic - not syncing: Attempted to kill init! exitcode=0x00000000"]
    SHUTDOWN = {"reboot": "guest-reset", "reboot-hard": "guest-reset",
                "power-off": "guest-shutdown", "power-off-after-s3": "guest-shutdown",
                "suspend": None, "suspend-sysfs": None,
                "reboot-sysvinit": "guest-reset", "power-off-sysvinit": "guest-shutdown",
                "power-off-busybox": None}

    def before(self, case):
        """The console before the key in `case`'s log: BEFORE's lines."""
        lines = self.BEFORE.get(case, [])
        return ("\r\n".join(lines) + "\r\n").encode() if lines else b""

    def log(self, case, drop=None, extra=()):
        lines = [l for l in self.LOGS[case] if drop is None or drop not in l]
        return self.before(case) + ("\r\n".join(lines + list(extra)) + "\r\n").encode()

    def judge(self, case, serial, since=None):
        """t3_power.judge, with the key pressed after BEFORE's lines unless
        `since` says where."""
        since = len(self.before(case)) if since is None else since
        return t3_power.judge(case, serial, since, self.SHUTDOWN[case])

    def test_variants(self):
        # The minspec machine, out of the default run, each with its own
        # cases, all checks without a baseline.
        potato = t3_scenario.VARIANTS["2d-potato-min"]
        seen = []
        for name in t3_scenario.POWER_VARIANTS + ["sysvinit-reboot", "sysvinit-restart",
                                                  "sysvinit-power-off", "busybox-power-off"]:
            with self.subTest(name):
                v = t3_scenario.VARIANTS[name]
                for key in ("device", "cpus", "memory_mb", "renderer"):
                    self.assertEqual(v[key], potato[key])
                self.assertEqual(v["conf"], "vtium-power.conf")
                self.assertNotIn(name, t3_scenario.DEFAULT_VARIANTS)
                cases = t3_scenario.variant_cases(name)
                self.assertEqual(cases, v["power"])
                for case in cases:
                    self.assertIn(case, t3_power.CHORDS)
                    self.assertEqual(t3_evaluate.baseline_for(name, case), (None, None))
                    self.assertEqual(t3_evaluate.describe(case),
                                     (t3_power.CHECKS[case], None))
                # Only the last case may end the VM.
                for case in cases[:-1]:
                    self.assertIn(case, t3_power.SUSPENDS)
                if set(cases) & set(t3_power.SUSPENDS):
                    self.assertIn("ICH9-LPC.disable_s3=0", v["qemu"])
                seen += cases
        self.assertEqual(sorted(set(seen)), sorted(t3_power.CHECKS))
        # The cases of the guest without systemd run on it alone, and the
        # hard reboot on both guests.
        for name in t3_scenario.POWER_VARIANTS:
            self.assertNotIn("guest", t3_scenario.VARIANTS[name])
            for case in ("reboot-sysvinit", "power-off-sysvinit"):
                self.assertNotIn(case, t3_scenario.VARIANTS[name]["power"])
        self.assertEqual(t3_scenario.VARIANTS["sysvinit-reboot"]["power"], ["reboot-sysvinit"])
        self.assertEqual(t3_scenario.VARIANTS["sysvinit-power-off"]["power"],
                         ["power-off-sysvinit"])
        self.assertEqual(t3_scenario.VARIANTS["sysvinit-restart"]["sysctl"],
                         t3_scenario.VARIANTS["power-reboot-hard"]["sysctl"])
        # power-off runs on a guest that has not slept.
        self.assertEqual(t3_scenario.VARIANTS["power-off"]["power"], ["power-off"])
        # Suspend through logind runs vtium built with it; the minspec
        # build suspends through sysfs, so power-suspend-off runs vtium
        # built with no features, whatever the tree's console was built
        # with. Each is followed by a power-off.
        self.assertEqual(t3_scenario.VARIANTS["power-suspend-logind"]["features"], "logind")
        self.assertEqual(t3_scenario.VARIANTS["power-suspend-off"]["features"], "")
        for name in ("power-suspend-off", "power-suspend-logind"):
            self.assertEqual(t3_scenario.VARIANTS[name]["power"][-1], "power-off-after-s3")

    def test_chords_match_the_configuration(self):
        # Each qcode chord the driver presses is the chord vtium-power.conf
        # binds for its key.
        keys = {"reboot": "key-reboot", "reboot-hard": "key-reboot",
                "power-off": "key-power-off", "power-off-after-s3": "key-power-off",
                "suspend": "key-suspend", "suspend-sysfs": "key-suspend",
                "reboot-sysvinit": "key-reboot",
                "power-off-sysvinit": "key-power-off",
                "power-off-busybox": "key-power-off"}
        with open(os.path.join(t3_common.GUEST, "vtium-power.conf")) as f:
            conf = dict(line.strip().split("=", 1) for line in f if line.startswith("key-"))
        for case, chord in t3_power.CHORDS.items():
            with self.subTest(case):
                mods = re.findall(r"<(\w+)>", conf[keys[case]])
                key = conf[keys[case]].rsplit(">", 1)[1]
                self.assertEqual(chord, tuple(m.lower() for m in mods) + (key.lower(),))

    def test_passes(self):
        for case in t3_power.CHECKS:
            with self.subTest(case):
                self.assertIsNone(self.judge(case, self.log(case)))

    def test_each_required_line(self):
        for case, want in t3_power.EXPECT.items():
            for marker in want["require"] + want.get("anywhere", []):
                with self.subTest(case=case, missing=marker):
                    why = self.judge(case, self.log(case, drop=marker))
                    self.assertIn(repr(marker), why or "")

    def test_a_kernel_panic_fails_every_case(self):
        # The review's run: power-off "passed" on a guest that panicked
        # once its ACPI power-off did not take.
        for case in t3_power.CHECKS:
            with self.subTest(case):
                why = self.judge(case, self.log(case, extra=self.PANIC))
                self.assertIn("'Kernel panic' on the console", why or "")

    def test_qemus_shutdown_reason(self):
        # A power-off is QEMU's guest-shutdown and a reboot its
        # guest-reset; a guest still running, or ended another way, fails.
        for case, wrong in (("power-off", "guest-reset"), ("power-off", "guest-panic"),
                            ("power-off", "none: still running"), ("power-off", None),
                            ("reboot", "guest-shutdown"), ("reboot-hard", None)):
            with self.subTest(case=case, shutdown=wrong):
                why = t3_power.judge(case, self.log(case), 0, wrong)
                self.assertIn("SHUTDOWN reason", why or "")

    def test_order(self):
        # The kernel restarting before systemd reached its target is not a
        # clean reboot.
        lines = self.LOGS["reboot"]
        serial = ("\n".join(lines[:1] + lines[-1:] + lines[1:-1]) + "\n").encode()
        self.assertIn("'reboot: Restarting system'", self.judge("reboot", serial) or "")

    def test_the_warning_before_the_key(self):
        # Under systemd, vtium's warning at its start fails the power-off:
        # the warning is for a host where the key powers nothing off.
        for case in ("power-off", "power-off-after-s3"):
            with self.subTest(case):
                serial = (self.WARNING + "\r\n").encode()
                why = self.judge(case, serial + self.log(case), since=len(serial))
                self.assertIn("%r on the console before the key"
                              % t3_power.POWER_OFF_WARNING, why or "")

    def test_no_known_failure_on_the_sysvinit_guest(self):
        # sysvinit catches SIGRTMIN+4 with a handler, so vtium gives no
        # warning and power-off-sysvinit passes with no note; a warning
        # fails it.
        case = "power-off-sysvinit"
        self.assertNotIn(case, t3_power.KNOWN)
        self.assertEqual(t3_power.verdict(case, self.log(case), 0, "guest-shutdown"),
                         (None, None))
        warned = (self.WARNING + "\r\n").encode()
        why, _ = t3_power.verdict(case, warned + self.log(case), len(warned), "guest-shutdown")
        self.assertIn("on the console before the key", why or "")

    # The kernel's trace of a signal sent to PID 1, as tracefs's
    # signal_generate event prints it: res=1 when the kernel drops the
    # signal, res=0 when it delivers it.
    TRACE = ("           vtium-404     [000] d..2.     9.100500: signal_generate: sig=%d "
             "errno=0 code=0 comm=busybox pid=%d grp=1 res=%d")

    def test_busybox_needs_the_warning_before_the_key(self):
        # busybox init neither catches nor blocks SIGRTMIN+4, so vtium
        # warns at its start that the key will not work. No warning, or
        # the warning that vtium cannot tell, fails the case.
        case = "power-off-busybox"
        unwarned = self.log(case)[len(self.before(case)):]
        why = self.judge(case, unwarned, since=0)
        self.assertIn("no 'the key-power-off key will not work' on the console before the key",
                      why or "")
        unsure = ("[ 3.2] vtium[404]: config: the key-power-off key may not work. vtium cannot "
                  "tell whether the init system (PID 1) handles SIGRTMIN+4 (signal 38), "
                  "because vtium cannot read /proc/1/status: denied\r\n").encode()
        why = self.judge(case, unsure + unwarned, since=len(unsure))
        self.assertIn("will not work' on the console before the key", why or "")
        # A warning after the key is not the warning at vtium's start.
        why = self.judge(case, self.log(case), since=0)
        self.assertIn("before the key", why or "")

    def test_busybox_needs_the_kernel_to_drop_the_signal(self):
        # The kernel's trace after the key shows PID 1 sent the signal the
        # warning names, and dropped: res=1.
        case = "power-off-busybox"
        self.assertIsNone(self.judge(case, self.log(case)))
        for name, lines, want in (
                ("no trace", [], "no trace of signal 38 sent to PID 1 after the key"),
                ("another signal", [self.TRACE % (12, 1, 0)],
                 "no trace of signal 38 sent to PID 1 after the key"),
                ("another process", [self.TRACE % (38, 404, 1)],
                 "no trace of signal 38 sent to PID 1 after the key"),
                ("delivered", [self.TRACE % (38, 1, 0)],
                 "the kernel delivered signal 38 to PID 1 (res=0), so PID 1 caught or "
                 "blocked it")):
            with self.subTest(name):
                serial = self.log(case, drop="signal_generate", extra=lines)
                self.assertEqual(self.judge(case, serial), want)
        # A trace from before the key does not count.
        trace = (self.TRACE % (38, 1, 1) + "\r\n").encode()
        serial = self.before(case) + trace + self.log(case, drop="signal_generate")[
            len(self.before(case)):]
        why = self.judge(case, serial, since=len(self.before(case)) + len(trace))
        self.assertEqual(why, "no trace of signal 38 sent to PID 1 after the key")

    def test_busybox_reads_the_signal_from_the_warning(self):
        # The signal is the number vtium's warning names, SIGRTMIN+4 as the
        # guest's libc numbers it, not a number the judge assumes.
        case = "power-off-busybox"
        warned = (self.WARNING.replace("(signal 38,", "(signal 40,") + "\r\n").encode()
        after = self.log(case)[len(self.before(case)):]
        self.assertEqual(t3_power.judge(case, warned + after, len(warned), None),
                         "no trace of signal 40 sent to PID 1 after the key")
        after = self.log(case, drop="signal_generate", extra=[self.TRACE % (40, 1, 1)])[
            len(self.before(case)):]
        self.assertIsNone(t3_power.judge(case, warned + after, len(warned), None))

    def test_busybox_fails_a_guest_that_went_down(self):
        # The guest stays up: busybox init's shutdown, the kernel's last
        # line, or QEMU's SHUTDOWN event each fail the case.
        case = "power-off-busybox"
        for extra in ("The system is going down NOW!", "Requesting system poweroff",
                      "[ 12.1] reboot: Power down", "[ 12.1] reboot: Restarting system"):
            with self.subTest(extra):
                why = self.judge(case, self.log(case, extra=[extra]))
                self.assertIn("on the console after the key", why or "")
        for shutdown in ("guest-shutdown", "guest-reset", "the guest is paused"):
            with self.subTest(shutdown):
                why = t3_power.judge(case, self.log(case), len(self.before(case)), shutdown)
                self.assertEqual(why, "QEMU's SHUTDOWN reason is %r, not None" % shutdown)
        why = self.judge(case, self.log(case, extra=self.PANIC))
        self.assertIn("'Kernel panic' on the console", why or "")
        # The tier 3 run with a vtium that sent SIGUSR2: busybox init shut
        # the guest down before t3-console forwarded vtium's line, and the
        # shutdown is the reason given.
        serial = self.log(case, drop="key-power-off: vtium asks init",
                          extra=["The system is going down NOW!", "Requesting system poweroff",
                                 "[ 7.785749] reboot: Power down"])
        self.assertEqual(t3_power.judge(case, serial, len(self.before(case)), "guest-shutdown"),
                         "'The system is going down' on the console after the key")

    def test_busybox_case_stays_up(self):
        # The driver waits for the guest's own lines after the key, then
        # logs in, where every other case that does not suspend waits for
        # the VM to end; the disc has the kernel trace the signals to PID 1.
        self.assertEqual(t3_power.STAYS_UP, {
            "power-off-busybox": ["key-power-off: vtium asks init to power off",
                                  "signal_generate: "]})
        for case in t3_power.CHECKS:
            with self.subTest(case):
                self.assertEqual(case in t3_power.STAYS_UP,
                                 t3_power.EXPECT[case]["shutdown"] is None
                                 and case not in t3_power.SUSPENDS)

    def test_forbidden_lines(self):
        for case, extra in (("reboot-hard", OK_TARGET_REBOOT),
                            ("reboot-hard", "INIT: Switching to runlevel: 6"),
                            ("reboot-sysvinit", OK_TARGET_REBOOT),
                            ("reboot-sysvinit", "[ 12.1] reboot: Power down"),
                            ("power-off-sysvinit", "[ 12.1] reboot: Restarting system"),
                            ("reboot", "[ 12.1] reboot: Power down"),
                            ("power-off", "[ 12.1] reboot: Restarting system"),
                            ("suspend", "[ 12.1] reboot: Restarting system"),
                            ("suspend", "[ 9.1] key-suspend: vtium writes mem to /sys/power/state"),
                            ("suspend-sysfs", PowerTest.OK + "Reached target Sleep.")):
            with self.subTest(case):
                why = self.judge(case, self.log(case, extra=[extra]))
                self.assertIn("on the console after the key", why or "")

    def test_only_after_the_key(self):
        # Lines from before the key do not count: a boot's own lines never
        # pass a case, and an earlier line never fails one.
        serial = self.log("reboot")
        self.assertIsNotNone(self.judge("reboot", serial, since=len(serial)))
        earlier = (OK_TARGET_REBOOT + "\r\n").encode()
        self.assertIsNone(self.judge("reboot-hard", earlier + self.log("reboot-hard"),
                                     since=len(earlier)))

    def test_a_known_failure_passes_while_it_shows(self):
        case = "power-off-after-s3"
        # The known failure: systemd shut down, the machine did not power
        # off, the kernel panicked, and QEMU went on running.
        why, note = t3_power.verdict(case, self.log(case, extra=self.PANIC), 0,
                                     "none: still running")
        self.assertIsNone(why)
        self.assertIn("known: after an S3 resume", note)
        # Gone: the entry goes with the fix.
        why, note = t3_power.verdict(case, self.log(case), 0, "guest-shutdown")
        self.assertIn("no longer fails as KNOWN says", why)
        # Failing another way: vtium's line missing.
        serial = self.log(case, drop="key-power-off", extra=self.PANIC)
        why, note = t3_power.verdict(case, serial, 0, "none: still running")
        self.assertIn("not as KNOWN says", why)
        # Only a KNOWN case passes so.
        why, note = t3_power.verdict("power-off", self.log("power-off", extra=self.PANIC), 0,
                                     "none: still running")
        self.assertIsNotNone(why)

    def test_failed_variant_fails_every_case(self):
        meta = t3_scenario.failure_meta("no boot")
        cases = t3_scenario.evaluate_variant("power-suspend-off", {}, meta, LOG)
        self.assertEqual([c["name"] for c in cases],
                         ["power-suspend-off/suspend-sysfs",
                          "power-suspend-off/power-off-after-s3"])
        self.assertEqual({c["status"] for c in cases}, {"fail"})


OK_TARGET_REBOOT = PowerTest.OK + "Reached target System Reboot."


def timer_line(t, flips, frames, interval_ms=1000.0, cpu=(1.0, 1.0, 2.0, 3.0), damage=(500, 1.5),
               pid=505, before="", skipped=(0, 0.0)):
    return ("%s[%12.6f] kmscon[%d]: terminal: render-timer: display=pci-0000:00:01.0[Virtual-1] "
            "interval_ms=%.3f presented_per_s=%.2f flips=%d frames=%d cpu_ms_mean=%.3f "
            "cpu_ms_median=%.3f cpu_ms_p95=%.3f cpu_ms_max=%.3f damage_px_mean=%d "
            "damage_pct=%.2f skipped=%d skipped_cpu_ms=%.3f"
            % (before, t, pid, interval_ms, flips * 1000 / interval_ms, flips, frames, cpu[0],
               cpu[1], cpu[2], cpu[3], damage[0], damage[1], skipped[0], skipped[1]))


class KeysAfterTest(unittest.TestCase):
    def test_keys_after_wait_for_the_new_layout(self):
        # The zoom out after sixel-evict lays the displays out again, and
        # the next command is typed only once the console has logged the
        # new layout, after the key, and the screen has settled.
        with tempfile.TemporaryDirectory() as tmp:
            serial = os.path.join(tmp, "serial.log")
            old = b"Display Virtual-1 with backend [drm2d] text renderer [cpu], cell size 20x39\r\n"
            with open(serial, "wb") as f:
                f.write(old)

            class Vm:
                did = []

                def keys(self, *qcodes):
                    self.did.append(("keys", qcodes))

                def wait_serial(self, marker, timeout, since=0):
                    with open(serial, "rb") as f:
                        found = marker.encode() in f.read()[since:]
                    self.did.append(("logged", marker, since, found))
                    if not found:
                        raise RuntimeError("no %r within %d s" % (marker, timeout))

            settled = t3img.Image(1, 1, b"\1\1\1")
            last = t3img.Image(1, 1, b"\0\0\0")

            def wait_stable(vm, path, want=None):
                vm.did.append(("settled", path))
                return settled

            vm = Vm()
            vm.serial = serial
            with mock.patch.object(t3_scenario, "wait_stable", wait_stable):
                # The layout logged before the key is not the one waited for.
                with self.assertRaisesRegex(RuntimeError, "text renderer"):
                    t3_scenario.keys_after(vm, "sixel-evict", "wait.ppm", last)
                self.assertEqual(vm.did, [("keys", ("ctrl", "minus")),
                                          ("logged", "text renderer [", len(old), False)])
                vm.did.clear()

                def keys(*qcodes):
                    # The console takes the key and logs its new layout.
                    vm.did.append(("keys", qcodes))
                    with open(serial, "ab") as f:
                        f.write(old.replace(b"20x39", b"20x38"))

                vm.keys = keys
                self.assertIs(t3_scenario.keys_after(vm, "sixel-evict", "wait.ppm", last), settled)
                self.assertEqual([d[0] for d in vm.did], ["keys", "logged", "settled"])
                vm.did.clear()
                self.assertIs(t3_scenario.keys_after(vm, "sgr", "wait.ppm", last), last)
                self.assertEqual(vm.did, [])


class SysvinitTest(unittest.TestCase):
    """The guest without systemd (guest-sysvinit/): its variants, its disc,
    its account of PID 1 and udev, and its base image."""

    LINE = ("[  12.3] TIER3-INSTALL-OK packages: ; kernel: 6.12.48+deb13-amd64; "
            "init: init /usr/sbin/init; systemd: no; udev: %s; tree: %s")

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)

    def test_variants(self):
        # The minspec machine, out of the default and minimal runs, in make
        # tier3-nosystemd's; the drawing ones at 640x480 in the 8x16 test
        # font, judged by vtium's baselines, the second without udev.
        small = t3_scenario.VARIANTS["2d-640x480-psf16"]
        with open(os.path.join(t3_common.ROOT, "Makefile")) as f:
            make = f.read()
        minimal = re.search(r"^tier3-minimal:.*\n\t(.*)", make, re.M).group(1)
        nosystemd = re.search(r"^tier3-nosystemd:.*\n(?:\t.*\n)*?\t.*--tree-target install-tree "
                              r"(.*)", make, re.M).group(1)
        self.assertEqual(nosystemd, "$(or $(VARIANTS),%s)" % " ".join(
            t3_scenario.SYSVINIT_VARIANTS))
        sysvinit = [n for n, v in t3_scenario.VARIANTS.items() if v.get("guest") == "sysvinit"]
        self.assertEqual(sorted(sysvinit), sorted(t3_scenario.SYSVINIT_VARIANTS))
        for name in sysvinit:
            with self.subTest(name):
                v = t3_scenario.VARIANTS[name]
                self.assertEqual(v["guest"], "sysvinit")
                self.assertEqual((v["cpus"], v["memory_mb"]), (1, 512))
                self.assertEqual(t3_scenario.base_of(name),
                                 (t3_common.BASE_SYSVINIT, "tier3-image-nosystemd"))
                self.assertNotIn(name, t3_scenario.DEFAULT_VARIANTS)
                self.assertNotIn(name, minimal)
        for name in ("sysvinit-640x480", "sysvinit-no-udev"):
            with self.subTest(name):
                v = t3_scenario.VARIANTS[name]
                for key in ("conf", "renderer", "images", "fonts"):
                    self.assertEqual(v[key], small[key])
        self.assertEqual(t3_scenario.VARIANTS["sysvinit-640x480"]["device"], small["device"])
        self.assertEqual(t3_scenario.variant_cases("sysvinit-640x480"),
                         ["sgr", "cjk", "vt-switch", "vt-restore"])
        # Without udev, a keyboard plugged in later must still reach vtium:
        # the variant plugs one in through QMP, which types on the display
        # by its id, into the USB hub usb-keyboards boots with.
        no_udev = t3_scenario.VARIANTS["sysvinit-no-udev"]
        self.assertEqual(no_udev["device"], "virtio-vga,id=video0,xres=640,yres=480,edid=on")
        self.assertEqual(no_udev["qemu"], t3_devices.USB)
        self.assertEqual(t3_scenario.variant_cases("sysvinit-no-udev"),
                         ["sgr", "cjk", "vt-switch", "vt-restore", "keyboard-hotplug"])
        self.assertTrue(t3_scenario.VARIANTS["sysvinit-640x480"].get("udev", True))
        self.assertFalse(t3_scenario.VARIANTS["sysvinit-no-udev"]["udev"])
        two = t3_scenario.VARIANTS["sysvinit-two-vts"]
        self.assertTrue(two["two_vts"])
        self.assertEqual(t3_scenario.variant_cases("sysvinit-two-vts"),
                         ["cjk", "vt-switch", "vt-restore"])
        for name in ("sysvinit-640x480", "sysvinit-no-udev"):
            self.assertNotIn("two_vts", t3_scenario.VARIANTS[name])
        self.assertEqual(t3_scenario.base_of("2d-potato-min"), (t3_common.BASE, "tier3-image"))
        self.assertEqual(t3_scenario.guest_of("sysvinit-reboot")["boot"],
                         ["vt: using tty /dev/tty2"])
        # What shows the switch to tty2 took: a line no boot logs. Under
        # systemd logind spawns the console at the switch; under sysvinit
        # the console logged its VT at the boot and sets its display up
        # only once the VT is shown.
        self.assertEqual(t3_scenario.GUESTS["arch"]["shown"], "vt: using tty /dev/tty2")
        self.assertEqual(t3_scenario.GUESTS["sysvinit"]["shown"], "text renderer [")
        for guest in t3_scenario.GUESTS.values():
            self.assertFalse(any(guest["shown"] in m for m in guest["boot"]))

    def test_disc(self):
        # The guest's own setup and t3-console, which its inittab runs, the
        # frit of the test font the drawing variants draw with the batch
        # file that activates the font, and the no-udev file only for the
        # variant without udev.
        tree = os.path.join(self.dir.name, "tree")
        write_tree(tree, ImplementationTest.TREE)
        impl = t3_impl.tree(tree, os.path.join(self.dir.name, "out", "tree.tar"))
        fonts = os.path.join(self.dir.name, "fonts")
        write_tree(fonts, {"vtium-test-8x16.psf": "font"})
        impl["fonts"] = fonts
        disc = os.path.join(self.dir.name, "disc")
        for variant, extra in (("sysvinit-640x480", ["fonts", "frits", "batch.conf"]),
                               ("sysvinit-no-udev", ["fonts", "frits", "no-udev", "batch.conf"]),
                               ("sysvinit-two-vts", ["fonts", "frits", "two-vts", "batch.conf"]),
                               ("sysvinit-reboot", [])):
            with self.subTest(variant), mock.patch.object(t3_scenario, "make_iso"):
                t3_scenario.build_disc(variant, self.dir.name, impl)
                self.assertEqual(sorted(os.listdir(disc)),
                                 sorted(["vtium.conf", "screens", "setup", "t3", "t3-console",
                                         "tree.tar"] + extra))
                for name in ("setup", "t3-console"):
                    with open(os.path.join(disc, name)) as f, \
                            open(os.path.join(t3_common.GUEST_SYSVINIT, name)) as g:
                        self.assertEqual(f.read(), g.read(), name)
        with mock.patch.object(t3_scenario, "make_iso"):
            t3_scenario.build_disc("2d-potato-min", self.dir.name, impl)
        self.assertNotIn("t3-console", os.listdir(disc))
        self.assertNotIn("no-udev", os.listdir(disc))
        with open(os.path.join(disc, "setup")) as f, \
                open(os.path.join(t3_common.GUEST, "setup")) as g:
            self.assertEqual(f.read(), g.read())

    def test_setup_reports_the_guest(self):
        # guest-sysvinit/setup's report line carries what check_guest reads,
        # stops udev for a variant without it, and installs t3-console.
        with open(os.path.join(t3_common.GUEST_SYSVINIT, "setup")) as f:
            text = f.read()
        for field in ('"TIER3-INSTALL-OK packages: ', '"kernel: $(uname -r);"',
                      '"init: $(cat /proc/1/comm) ',
                      '"systemd: $systemd;"', '"udev: $(pidof systemd-udevd udevd || echo none);"',
                      '"tree: $tree"', 'if [ -f "$disc"/no-udev ]; then',
                      'if [ -f "$disc"/two-vts ]; then', "telinit q",
                      "install -m755 \"$disc\"/t3-console /usr/local/sbin/t3-console"):
            self.assertIn(field, text)

    def test_install_fields(self):
        impl = {"tree_sha256": "a" * 64}
        installed = t3_scenario.check_install(self.LINE % ("none", "a" * 64), impl)
        self.assertEqual(installed, {"kernel": "6.12.48+deb13-amd64",
                                     "init": "init /usr/sbin/init", "systemd": "no",
                                     "udev": "none", "tree": "a" * 64})
        with self.assertRaisesRegex(RuntimeError, "packages installed that are not the run's"):
            t3_scenario.check_install((self.LINE % ("none", "a" * 64)).replace(
                "packages: ;", "packages: vtium 1 ;"), impl)

    def test_login_on_a_pty(self):
        # vtium's session logs in on a pty; a login on a VT's own tty is a
        # getty's, drawn by the kernel's console.
        t3_scenario.check_login("T3-LOGIN /dev/pts/0\r\n")
        for line in ("T3-LOGIN /dev/tty1", "T3-LOGIN /dev/pts/", "T3-LOGIN not a tty"):
            with self.subTest(line):
                with self.assertRaisesRegex(RuntimeError, "the login was not vtium's"):
                    t3_scenario.check_login(line)

    def test_draw_screens_refuses_a_getty_login(self):
        # The driver's own path: a login the guest reports on a VT's tty
        # stops the variant before any screen is typed.
        class Vm:
            typed = []

            def type(self, text):
                self.typed.append(text)

            def wait_event(self, marker, timeout):
                return "T3-LOGIN /dev/tty1"

        vm = Vm()
        screen = t3img.Image(1, 1, b"\0\0\0")
        with mock.patch.object(t3_scenario, "wait_stable", lambda *a, **k: screen):
            with self.assertRaisesRegex(RuntimeError, "the login was not vtium's"):
                t3_scenario.draw_screens("sysvinit-640x480", vm, self.dir.name, screen, {}, {},
                                         LOG, lambda name: None)
        self.assertEqual(vm.typed, ["tester\n", "tester\n"])

    def test_check_guest(self):
        good = {"init": "init /usr/sbin/init", "systemd": "no", "udev": "212", "tree": "x"}
        t3_scenario.check_guest("sysvinit-640x480", good)
        t3_scenario.check_guest("sysvinit-no-udev", dict(good, udev="none"))
        # Another guest is held to nothing.
        t3_scenario.check_guest("2d-potato-min", {"tree": "x"})
        for variant, account, why in (
                ("sysvinit-640x480", dict(good, init="systemd /usr/lib/systemd/systemd"),
                 "PID 1 is"),
                ("sysvinit-640x480", dict(good, systemd="yes"), "directory exists"),
                ("sysvinit-640x480", {"tree": "x"}, "PID 1 is None"),
                ("sysvinit-640x480", dict(good, udev="none"), "the variant runs one"),
                ("sysvinit-no-udev", good, "the variant runs none"),
                ("sysvinit-reboot", {k: v for k, v in good.items() if k != "udev"},
                 "udev daemon is None")):
            with self.subTest(why):
                with self.assertRaisesRegex(RuntimeError, why):
                    t3_scenario.check_guest(variant, account)

    def test_base_image(self):
        # Keyed by the guest's own files, under a name of its own in the
        # cache's base/, beside the Arch guest's.
        arch = t3_common.base_image("img.qcow2", "x")
        mine = t3_common.base_image("img.qcow2", "x", t3_common.GUEST_SYSVINIT,
                                    t3_common.SYSVINIT_INPUTS, "sysvinit-")
        self.assertEqual(os.path.dirname(mine), os.path.dirname(arch))
        self.assertRegex(os.path.basename(mine), r"^sysvinit-[0-9a-f]{16}\.qcow2$")
        for name in t3_common.SYSVINIT_INPUTS:
            self.assertTrue(os.path.isfile(os.path.join(t3_common.GUEST_SYSVINIT, name)))
        self.assertEqual(t3.guest_of("sysvinit")["inputs"], t3_common.SYSVINIT_INPUTS)

    def test_nothing_upgrades_past_the_snapshot(self):
        # The image's own apt timers and unattended-upgrades would install
        # packages newer than the snapshot: they are masked at the boot's
        # start, and unattended-upgrades purged before the first fetch.
        with open(os.path.join(t3_common.GUEST_SYSVINIT, "user-data.in")) as f:
            text = f.read()
        boot = text[text.index("\nbootcmd:"):text.index("\nwrite_files:")]
        for unit in ("apt-daily.timer", "apt-daily-upgrade.timer", "apt-daily.service",
                     "apt-daily-upgrade.service", "unattended-upgrades.service"):
            self.assertIn(unit, boot)
        self.assertIn("systemctl, mask, --now", boot)
        self.assertLess(text.index("purge unattended-upgrades"), text.index("apt update"))

    def test_pinned_base(self):
        # The pinned image, snapshot and guest files name one base image; a
        # change to any of them provisions a new one, an overlay of about
        # 165 MiB on the 416 MiB pristine image.
        with open(os.path.join(t3_common.ROOT, "Makefile")) as f:
            make = dict(re.findall(r"^(T3SV_IMAGE_VER|T3SV_SNAPSHOT)\s*:=\s*(\S+)", f.read(),
                                   re.M))
        image = "debian-13-generic-amd64-%s.qcow2" % make["T3SV_IMAGE_VER"]
        base = t3_common.base_image(image, make["T3SV_SNAPSHOT"], t3_common.GUEST_SYSVINIT,
                                    t3_common.SYSVINIT_INPUTS, "sysvinit-")
        self.assertEqual(os.path.basename(base), "sysvinit-10a794a420c61f4a.qcow2")

    def test_run_needs_its_base(self):
        # A run naming a variant of the guest without systemd refuses
        # without that guest's base image, naming the target that builds it.
        args = argparse.Namespace(variants=["sysvinit-reboot"], tree=None, tree_target=None,
                                  jobs=1, deadline=1)
        missing = os.path.join(self.dir.name, "base-sysvinit.qcow2")
        with mock.patch.dict(t3_scenario.GUESTS["sysvinit"], base=missing):
            with self.assertRaisesRegex(SystemExit, "run `make tier3-image-nosystemd`"):
                t3.run(args, LOG)


class BusyboxTest(unittest.TestCase):
    """The busybox boot of the guest without systemd: grub's second entry,
    which a variant's disc picks, busybox init's inittab, the kernel's trace
    of the signals sent to PID 1, the account of PID 1, and the driver's
    path through a case the guest stays up after."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)

    def read(self, name):
        with open(os.path.join(t3_common.GUEST_SYSVINIT, name)) as f:
            return f.read()

    def test_variant(self):
        # The power variants' machine and configuration, on the guest
        # without systemd booted with busybox init, in make
        # tier3-nosystemd's run (SysvinitTest.test_variants).
        v = t3_scenario.VARIANTS["busybox-power-off"]
        self.assertEqual(v, dict(t3_scenario.POWER, guest="sysvinit", init="busybox",
                                 power=["power-off-busybox"], tree_without=["libseat"]))
        self.assertEqual(t3_scenario.base_of("busybox-power-off"),
                         (t3_common.BASE_SYSVINIT, "tier3-image-nosystemd"))
        self.assertIn("busybox-power-off", t3_scenario.SYSVINIT_VARIANTS)

    def test_disc(self):
        # The busybox variant's disc carries the grub.cfg that picks the
        # busybox boot and the file that has the guest trace the signals
        # sent to PID 1; the sysvinit variants' discs carry neither.
        tree = os.path.join(self.dir.name, "tree")
        write_tree(tree, ImplementationTest.TREE)
        impl = t3_impl.tree(tree, os.path.join(self.dir.name, "out", "tree.tar"))
        disc = os.path.join(self.dir.name, "disc")
        with mock.patch.object(t3_scenario, "make_iso"):
            t3_scenario.build_disc("busybox-power-off", self.dir.name, impl)
            self.assertEqual(sorted(os.listdir(disc)),
                             sorted(["vtium.conf", "screens", "setup", "t3", "t3-console",
                                     "tree.tar", "grub.cfg", "trace-pid1-signals"]))
            with open(os.path.join(disc, "grub.cfg")) as f:
                self.assertEqual(f.read(), self.read("grub-busybox.cfg"))
            t3_scenario.build_disc("sysvinit-power-off", self.dir.name, impl)
            self.assertNotIn("grub.cfg", os.listdir(disc))
            self.assertNotIn("trace-pid1-signals", os.listdir(disc))
            # Only systemd's guest mutes its status lines for a serial getty.
            self.assertNotIn("no-serial-getty", os.listdir(disc))

    def test_grub_picks_the_busybox_entry(self):
        # The disc's grub.cfg names the entry provisioning writes to
        # custom.cfg, whose kernel line runs t3-busybox-init as PID 1, and
        # custom.cfg reads the disc's grub.cfg only after that entry, from
        # the disc labelled T3PKG.
        cfg = [l for l in self.read("grub-busybox.cfg").splitlines()
               if l and not l.startswith("#")]
        self.assertEqual(cfg, ["set default=t3-busybox"])
        data = self.read("user-data.in")
        custom = data[data.index("cat > /boot/grub/custom.cfg"):]
        custom = custom[:custom.index("\n      EOF\n")]
        entry = custom.index("menuentry 'Debian GNU/Linux, with busybox init' --id t3-busybox {")
        self.assertIn(" init=/usr/local/sbin/t3-busybox-init\n", custom[entry:])
        search = custom.index("search --no-floppy --label --set=t3pkg T3PKG")
        self.assertLess(entry, search)
        self.assertIn("source ($t3pkg)/grub.cfg", custom[search:].replace("\\$", "$"))
        self.assertIn("insmod iso9660", custom)

    def test_busybox_init_reads_its_own_inittab(self):
        # t3-busybox-init binds busybox init's inittab over the sysvinit
        # one, whose runlevel lines busybox would run one after another,
        # then becomes busybox init.
        script = [l for l in self.read("t3-busybox-init").splitlines()
                  if l and not l.startswith("#")]
        self.assertEqual(script[-1], "exec /bin/busybox init")
        self.assertIn("if ! /bin/busybox mount -n -o bind /etc/inittab.busybox /etc/inittab; then",
                      script)
        data = self.read("user-data.in")
        for path, placeholder in (("/etc/inittab.busybox", "@BUSYBOX_INITTAB@"),
                                  ("/usr/local/sbin/t3-busybox-init", "@BUSYBOX_INIT@")):
            with self.subTest(path):
                at = data.index("  - path: %s\n" % path)
                self.assertIn("content: %s\n" % placeholder, data[at:at + 200])
        self.assertEqual(t3.guest_of("sysvinit")["embed"],
                         {"@INSTALL_SCRIPT@": "tier3-install",
                          "@BUSYBOX_INITTAB@": "inittab-busybox",
                          "@BUSYBOX_INIT@": "t3-busybox-init"})
        for name in ("inittab-busybox", "t3-busybox-init"):
            self.assertIn(name, t3_common.SYSVINIT_INPUTS)
        install = data[data.index("apt install --no-install-recommends"):]
        self.assertIn("busybox", install[:install.index("\n      echo LANG")].split())

    def test_inittab(self):
        # Each line is one busybox init reads: four fields, an action it
        # knows (init/init.c, parse_inittab), and a command. It runs the
        # boot's scripts, then the boot hook, then the terminals: vtium on
        # tty2 with init's console as its standard input, as under
        # sysvinit, and gettys on tty1 and tty3.
        actions = {"sysinit", "wait", "once", "respawn", "askfirst", "ctrlaltdel", "shutdown",
                   "restart"}
        lines = [l for l in self.read("inittab-busybox").splitlines()
                 if l and not l.startswith("#")]
        for line in lines:
            with self.subTest(line):
                fields = line.split(":", 3)
                self.assertEqual(len(fields), 4)
                self.assertIn(fields[2], actions)
                self.assertTrue(fields[3])
        self.assertEqual(lines, ["::sysinit:/etc/init.d/rcS",
                                 "::wait:/usr/local/sbin/tier3-install",
                                 "tty1::respawn:/sbin/getty --noclear 38400 tty1",
                                 "::respawn:/usr/local/sbin/t3-console tty2",
                                 "tty3::respawn:/sbin/getty 38400 tty3"])

    def test_setup_traces_the_signals_to_pid1(self):
        # Only on a disc that asks: the kernel's signal_generate event for
        # each signal sent to PID 1 but SIGCHLD, read onto the console.
        setup = self.read("setup")
        block = setup[setup.index('if [ -f "$disc"/trace-pid1-signals ]; then'):]
        block = block[:block.index("\nfi\n")]
        for part in ("mount -t tracefs tracefs",
                     "echo 'pid == 1 && sig != 17' > \"$t\"/events/signal/signal_generate/filter",
                     "echo 1 > \"$t\"/events/signal/signal_generate/enable",
                     "cat \"$t\"/trace_pipe > /dev/ttyS0 &"):
            self.assertIn(part, block)

    def test_check_guest(self):
        # PID 1 is the init the variant boots.
        good = {"init": "busybox /usr/bin/busybox", "systemd": "no", "udev": "212", "tree": "x"}
        t3_scenario.check_guest("busybox-power-off", good)
        with self.assertRaisesRegex(RuntimeError, "the guest's PID 1 is 'init /usr/sbin/init' "
                                    "and systemd's directory is absent; the variant runs "
                                    "busybox init"):
            t3_scenario.check_guest("busybox-power-off", dict(good, init="init /usr/sbin/init"))
        with self.assertRaisesRegex(RuntimeError, "the variant runs sysvinit"):
            t3_scenario.check_guest("sysvinit-power-off", good)
        with self.assertRaisesRegex(RuntimeError, "directory exists"):
            t3_scenario.check_guest("busybox-power-off", dict(good, systemd="yes"))

    class Vm:
        """A guest the driver presses a stays-up case on: its console log
        gets `after` once the key is pressed, its event port reports
        `login`, and QEMU reports `shutdown`."""

        def __init__(self, serial, before, after, login="T3-LOGIN /dev/pts/0",
                     shutdown=None):
            self.serial, self.after, self.login, self.shutdown = serial, after, login, shutdown
            self.did = []
            with open(serial, "wb") as f:
                f.write(before)

        def keys(self, *qcodes):
            self.did.append(("keys", qcodes))
            with open(self.serial, "ab") as f:
                f.write(self.after)

        def wait_serial(self, marker, timeout, since=0):
            self.did.append(("wait", marker, since))
            with open(self.serial, "rb") as f:
                if marker not in f.read()[since:].decode():
                    raise RuntimeError("no %r within %d s" % (marker, timeout))

        def type(self, text):
            self.did.append(("type", text))

        def wait_event(self, marker, timeout):
            self.did.append(("event", marker))
            if self.login is None:
                raise RuntimeError("no %r within %d s" % (marker, timeout))
            return self.login

        def shutdown_so_far(self):
            return self.shutdown

    def press(self, vm):
        caps, errors, notes = {}, {}, {}
        screen = t3img.Image(1, 1, b"\0\0\0")
        with mock.patch.object(t3_scenario, "wait_stable", lambda *a, **k: screen):
            t3_scenario.press_power_keys(vm, ["power-off-busybox"], self.dir.name, caps, errors,
                                         notes, LOG, lambda name: None)
        return caps, errors

    def test_the_driver_logs_in_after_the_key(self):
        # It waits for vtium's line and the kernel's trace written after
        # the key, then logs in on vtium's console, and the case passes.
        before = (PowerTest.WARNING + "\r\n").encode()
        after = ("\r\n".join(PowerTest.LOGS["power-off-busybox"]) + "\r\n").encode()
        vm = self.Vm(os.path.join(self.dir.name, "serial.log"), before, after)
        caps, errors = self.press(vm)
        self.assertEqual(errors, {})
        self.assertEqual(list(caps), ["power-off-busybox"])
        self.assertEqual(vm.did, [("keys", ("ctrl", "alt", "end")),
                                  ("wait", "key-power-off: vtium asks init to power off", len(before)),
                                  ("wait", "signal_generate: ", len(before)),
                                  ("type", "tester\n"), ("type", "tester\n"),
                                  ("event", "T3-LOGIN")])

    def test_the_judges_reason_comes_first(self):
        # A guest that powered off fails with the judge's reason, not with
        # the login that could not happen.
        before = (PowerTest.WARNING + "\r\n").encode()
        after = ("\r\n".join(PowerTest.LOGS["power-off-busybox"]
                             + ["Requesting system poweroff", "[ 12.0] reboot: Power down"])
                 + "\r\n").encode()
        vm = self.Vm(os.path.join(self.dir.name, "serial.log"), before, after, login=None,
                     shutdown="guest-shutdown")
        caps, errors = self.press(vm)
        self.assertEqual(caps, {})
        self.assertEqual(errors, {"power-off-busybox":
                                  "'Requesting system' on the console after the key"})
        # A judge that passes leaves the login's failure as the reason.
        after = ("\r\n".join(PowerTest.LOGS["power-off-busybox"]) + "\r\n").encode()
        vm = self.Vm(os.path.join(self.dir.name, "serial.log"), before, after, login=None)
        caps, errors = self.press(vm)
        self.assertEqual(errors, {"power-off-busybox": "no 'T3-LOGIN' within 60 s"})
        # No trace of the signal: the wait for it fails, and the judge says why.
        after = ("\r\n".join(PowerTest.LOGS["power-off-busybox"][1:]) + "\r\n").encode()
        vm = self.Vm(os.path.join(self.dir.name, "serial.log"), before, after)
        caps, errors = self.press(vm)
        self.assertEqual(errors, {"power-off-busybox":
                                  "no trace of signal 38 sent to PID 1 after the key"})


class PointerTest(unittest.TestCase):
    """The pointer case (t3_pointer.py): where the arrow goes, the screen
    read for it, and the guest's DRM state read and judged."""

    # A DRM atomic state dump as the kernel prints it: the primary plane, a
    # cursor plane showing a framebuffer, which vtium never shows, and a
    # CRTC.
    STATE = ("plane[31]: plane-0\n\tcrtc=crtc-0\n\tfb=40\n\t\tallocated by = vtium\n"
             "\t\tsize=1366x768\n\tcrtc-pos=1366x768+0+0\n"
             "\tsrc-pos=1366.000000x768.000000+0.000000+0.000000\n\trotation=1\n"
             "plane[34]: plane-1\n\tcrtc=crtc-0\n\tfb=41\n\t\tsize=64x64\n"
             "\tcrtc-pos=64x64+342-1\n"
             "crtc[36]: crtc-0\n\tenable=1\n\tmode: \"1366x768\": 60\n")
    HIDDEN = ("plane[31]: plane-0\n\tcrtc=crtc-0\n\tfb=40\n\tcrtc-pos=1366x768+0+0\n"
              "plane[34]: plane-1\n\tcrtc=(null)\n\tfb=0\n\tcrtc-pos=0x0+0+0\n")
    DISPLAY = (1366, 768)

    def test_the_hotspot_follows_the_cell(self):
        for cell_h, hot in ((1, 1), (8, 1), (16, 1), (31, 1), (32, 2), (64, 3), (200, 3)):
            self.assertEqual(t3_pointer.hotspot(cell_h), hot, cell_h)

    def test_the_corner_is_the_hotspot_from_the_pixel_pointed_at(self):
        # 1366x768 in 8x16 cells: a grid of 1360x768 at 3,0.
        cell = (8, 16)
        self.assertEqual(t3_pointer.corner((0, 0), self.DISPLAY, cell), (2, -1))
        # the far end of the axis is the grid's last pixel
        self.assertEqual(t3_pointer.corner((t3_pointer.ABS_MAX,) * 2, self.DISPLAY, cell),
                         (3 + 1359 - 1, 767 - 1))
        # a quarter across and down, doubled by the mouse: 16384 * 1360 //
        # 65535 is 340; and 3 of 65535 is the first pixel's, 49 the second's
        self.assertEqual(t3_pointer.corner((0x2000, 0x2000), self.DISPLAY, cell),
                         (3 + 340 - 1, 192 - 1))
        self.assertEqual(t3_pointer.corner((24, 24), self.DISPLAY, cell), (3 + 0 - 1, 0 - 1))
        self.assertEqual(t3_pointer.corner((25, 49), self.DISPLAY, cell), (3 + 1 - 1, 1 - 1))
        # a 64-pixel cell: a hotspot of 3, the grid 1344x768 at 11,0
        self.assertEqual(t3_pointer.corner((0, 0), self.DISPLAY, (32, 64)), (11 - 3, -3))

    def test_the_grid_is_centred_while_smooth_scrolling_is_off(self):
        # 640x480 in 6x9 cells: a grid of 636x477, with 2 spare columns on
        # each side, and of the 3 spare lines 1 above it and 2 below, so at
        # 2,1; a hotspot of 1
        display, cell = (640, 480), (6, 9)
        self.assertEqual(t3_pointer.origin(display, cell), (2, 1))
        self.assertEqual(t3_pointer.corner((0, 0), display, cell), (2 - 1, 1 - 1))
        self.assertEqual(t3_pointer.corner((t3_pointer.ABS_MAX,) * 2, display, cell),
                         (2 + 635 - 1, 1 + 476 - 1))
        # 1280x800 in 10x19 cells: 798 lines of grid, 1 spare line above
        # and 1 below; 1366x768 in 8x19 cells: 8 spare lines, 4 above
        self.assertEqual(t3_pointer.origin((1280, 800), (10, 19)), (0, 1))
        self.assertEqual(t3_pointer.origin(self.DISPLAY, (8, 19)), (3, 4))
        # 1366x768 in 8x18 cells, as tier3-minimal's pointer case draws:
        # 12 spare lines, 6 above the grid
        self.assertEqual(t3_pointer.origin(self.DISPLAY, (8, 18)), (3, 6))
        # 1366 across in 9-pixel cells leaves 7 spare columns: 3 on the
        # left and the odd one with the other 3 on the right
        self.assertEqual(t3_pointer.origin(self.DISPLAY, (9, 16)), (3, 0))

    def test_the_grid_is_flush_to_the_bottom_while_smooth_scrolling_is_on(self):
        # the same displays with smooth scrolling on: every spare line lies
        # above the grid, and the spare columns still split
        display, cell = (640, 480), (6, 9)
        self.assertEqual(t3_pointer.origin(display, cell, smooth=True), (2, 3))
        self.assertEqual(t3_pointer.corner((0, 0), display, cell, smooth=True), (2 - 1, 3 - 1))
        self.assertEqual(t3_pointer.origin((1280, 800), (10, 19), smooth=True), (0, 2))
        self.assertEqual(t3_pointer.origin(self.DISPLAY, (8, 19), smooth=True), (3, 8))
        self.assertEqual(t3_pointer.origin(self.DISPLAY, (9, 16), smooth=True), (3, 0))

    def test_smooth_scrolling_is_read_from_the_head_its_look_and_the_top_level(self):
        on = ["smooth-scroll"]
        smooth = t3_pointer.smooth_scrolls
        # off by default, and on only in a build with the feature
        self.assertFalse(smooth("", on))
        self.assertTrue(smooth("smooth-scroll=on\n", on))
        self.assertFalse(smooth("smooth-scroll=on\n", ["images", "scroll-pan"]))
        self.assertFalse(smooth("smooth-scroll = off\n", on))
        # a look's value wins over the top level's, and a head's over its
        # look's; a head with no look uses the look default
        look = "smooth-scroll=on\n[look big]\nsmooth-scroll=off\n"
        self.assertFalse(smooth(look + "[display-group console]\nlook = big\n", on))
        self.assertTrue(smooth(look + "[display-group console]\nlook = big\nsmooth-scroll = on\n", on))
        self.assertTrue(smooth(look + "[display-group console]\n", on))
        self.assertFalse(smooth("[look default]\nsmooth-scroll=off\n[display-group a]\n"
                                "smooth-scroll=off\n", on))
        self.assertTrue(smooth("[look default]\nsmooth-scroll=on\n[display-group a]\n", on))
        # the old heading [head NAME] still reads as a display group's for
        # one release (ADR-1520 D8)
        self.assertTrue(smooth(look + "[head console]\nlook = big\nsmooth-scroll = on\n", on))
        self.assertFalse(smooth(look + "[head console]\nlook = big\n", on))
        # a comment and another section's lines set nothing
        self.assertFalse(smooth("#smooth-scroll=on\n[rules]\nsmooth-scroll=on\n", on))
        # every tier 3 variant runs with smooth scrolling off
        for name, variant in t3_scenario.VARIANTS.items():
            with self.subTest(variant=name):
                self.assertFalse(t3_pointer.variant_smooth(variant))

    def test_the_planes_are_read_from_the_dump(self):
        planes = t3_pointer.planes(self.STATE)
        self.assertEqual([(p["name"], p["crtc"], p["fb"], p["pos"]) for p in planes],
                         [("plane-0", "crtc-0", 40, (1366, 768, 0, 0)),
                          ("plane-1", "crtc-0", 41, (64, 64, 342, -1))])
        self.assertEqual([p["name"] for p in t3_pointer.shown(self.STATE, self.DISPLAY)],
                         ["plane-1"])
        self.assertEqual(t3_pointer.shown(self.HIDDEN, self.DISPLAY), [])

    @staticmethod
    def screen(white=()):
        """A 1366x768 capture in gray 100, with pure white at each (x, y)
        of `white`."""
        data = bytearray([100]) * (1366 * 768 * 3)
        for x, y in white:
            data[(y * 1366 + x) * 3:(y * 1366 + x) * 3 + 3] = b"\xff\xff\xff"
        return t3img.Image(1366, 768, bytes(data))

    def test_the_arrow_is_read_in_its_box(self):
        pixels = t3_pointer.arrow_pixels
        img = self.screen([(10, 20), (25, 35), (26, 20), (10, 36), (9, 20)])
        # the box at 10,20 a cell of 16 tall: 10 to 25 across, 20 to 35 down
        self.assertEqual(pixels(img, (10, 20), 16), 2)
        # the box is kept from 8 to 64 pixels a side, as the arrow is
        self.assertEqual(pixels(img, (10, 20), 4), 1)
        self.assertEqual(pixels(img, (10, 20), 17), 4)
        # a box off the screen's edge counts what lies on it
        self.assertEqual(pixels(self.screen([(0, 0)]), (-3, -3), 16), 1)
        # a light gray is no arrow
        self.assertEqual(pixels(self.screen(), (10, 20), 16), 0)

    def test_a_reading_is_judged(self):
        judge = t3_pointer.judge
        arrow = self.screen([(345, 2)])
        self.assertIsNone(judge(self.HIDDEN, arrow, self.DISPLAY, 16, (342, -1), []))
        self.assertIn("shows no arrow in its box at (342, 100)",
                      judge(self.HIDDEN, arrow, self.DISPLAY, 16, (342, 100), []))
        # a plane besides the primary is never vtium's arrow
        self.assertIn("plane plane-1 shows framebuffer 41",
                      judge(self.STATE, arrow, self.DISPLAY, 16, (342, -1), []))
        # hidden: no white pixel is left in a box it showed in
        self.assertIsNone(judge(self.HIDDEN, self.screen(), self.DISPLAY, 16, None, [(342, -1)]))
        self.assertIn("1 white pixels are left in its box at (342, -1)",
                      judge(self.HIDDEN, arrow, self.DISPLAY, 16, None, [(0, 0), (342, -1)]))
        self.assertIn("plane plane-1",
                      judge(self.STATE, self.screen(), self.DISPLAY, 16, None, []))

    def test_the_dump_is_read_from_the_event_port_after_its_offset(self):
        events = ("T3-PLANE-BEGIN\nold\nT3-PLANE-END\nT3-DONE pointer\n"
                  "T3-PLANE-BEGIN\n" + self.STATE + "T3-PLANE-END\nT3-DONE pointer\n")
        since = events.index("T3-DONE pointer\n") + 1
        self.assertEqual(t3_pointer.dump(events, since), (self.STATE, None))
        self.assertEqual(t3_pointer.dump(events, len(events)),
                         (None, "the guest printed no DRM state"))
        state, why = t3_pointer.dump("T3-PLANE-ERROR no state file\n")
        self.assertIsNone(state)
        self.assertIn("T3-PLANE-ERROR no state file", why)

    def test_the_tablet_moves_with_absolute_events(self):
        self.assertEqual(t3_pointer.move_events(1, 2),
                         [{"type": "abs", "data": {"axis": "x", "value": 1}},
                          {"type": "abs", "data": {"axis": "y", "value": 2}}])

    def test_aim_puts_the_pointer_on_the_middle_of_the_cell(self):
        # aim runs corner's scaling backwards: the pointer lands on the
        # cell's middle pixel, whose corner is the hotspot up and left of it
        for display, cell, target in (((1920, 1080), (16, 40), (24, 4)),
                                      ((1920, 1080), (16, 40), (119, 26)),
                                      (self.DISPLAY, (8, 16), (0, 0)),
                                      (self.DISPLAY, (8, 16), (100, 30)),
                                      ((640, 480), (6, 9), (10, 20))):
            with self.subTest(display=display, cell=cell, target=target):
                at = t3_pointer.aim(target, display, cell)
                self.assertTrue(all(0 <= v <= t3_pointer.ABS_MAX for v in at), at)
                hot = t3_pointer.hotspot(cell[1])
                # centred on both axes, and with smooth scrolling on, the
                # spare lines above the grid
                (w, h), (cw, ch) = display, cell
                for smooth, top in ((False, (h - h // ch * ch) // 2), (True, h - h // ch * ch)):
                    off = [(w - w // cw * cw) // 2, top]
                    want = tuple(o + n * c + c // 2 - hot
                                 for o, n, c in zip(off, target, cell))
                    self.assertEqual(t3_pointer.corner(at, display, cell, smooth=smooth), want)
                want = t3_pointer.corner(at, display, cell)
                # each value is the smallest that reaches the pixel
                self.assertNotEqual(t3_pointer.corner((at[0] - 1, at[1]), display, cell)[0],
                                    want[0])
        self.assertEqual(t3_pointer.aim((24, 4), (1920, 1080), (16, 40)), (6691, 5462))

    def test_a_scene_asks_for_the_pointer_on_the_event_port(self):
        events = ["T3-POINT 1 2 cell=8x16", "T3-DONE showcase-shell",
                  "T3-RSS showcase-pointer 1", "T3-POINT 24 4 cell=16x40",
                  "T3-DONE showcase-pointer", "T3-DONE showcase-other",
                  "T3-POINT 3 x cell=16x40", "T3-DONE showcase-bad"]
        self.assertEqual(t3_pointer.pointed(events, "showcase-pointer"),
                         ((24, 4), (16, 40)))
        self.assertEqual(t3_pointer.pointed(events, "showcase-shell"), ((1, 2), (8, 16)))
        # a screen that asked for none, a malformed line, a screen not drawn
        self.assertIsNone(t3_pointer.pointed(events, "showcase-other"))
        self.assertIsNone(t3_pointer.pointed(events, "showcase-bad"))
        self.assertIsNone(t3_pointer.pointed(events, "showcase-missing"))

    def test_the_showcase_captures_the_pointer_in_its_screendump(self):
        # vtium draws the arrow into the frame, so the showcase's
        # screendumps show it, and no VNC server reads a cursor plane
        v = t3_scenario.VARIANTS["showcase-1920x1080"]
        self.assertNotIn("cursor", v)
        self.assertEqual(v.get("capture", "screendump"), "screendump")
        self.assertEqual(t3_scenario.display_size("showcase-1920x1080"), (1920, 1080))
        # the pointer scene asks for the pointer on its second address
        with open(os.path.join(t3_common.GUEST, "screens", "showcase-pointer.sh")) as f:
            self.assertRegex(f.read(), r"(?m)^point_at 24 4$")

    def test_only_the_pointer_variant_has_the_case(self):
        for name in t3_scenario.VARIANTS:
            with self.subTest(name):
                cases = t3_scenario.variant_cases(name)
                if t3_scenario.VARIANTS[name].get("pointer"):
                    # after every screen's case, followed only by the
                    # variant's checks
                    checks = t3_scenario.VARIANTS[name].get("checks", [])
                    self.assertEqual(cases[len(cases) - len(checks) - 1:],
                                     [t3_pointer.CASE] + checks)
                else:
                    self.assertNotIn(t3_pointer.CASE, cases)
        self.assertEqual([n for n, v in t3_scenario.VARIANTS.items() if v.get("pointer")],
                         ["2d-potato-min"])
        self.assertIn(t3_pointer.CASE, t3_evaluate.NO_BASELINE)
        self.assertEqual(t3_evaluate.baseline_for("2d-potato-min", t3_pointer.CASE), (None, None))
        self.assertEqual(t3_evaluate.describe(t3_pointer.CASE),
                         (t3_pointer.CHECKS[t3_pointer.CASE], None))


class BenchTest(unittest.TestCase):
    EVENT = "T3-BENCH s1-scroll lines=20000 start=100.00 end=102.00"

    def test_pane_damage(self):
        # img-tmux-pane (vtium/vtium#30): the mean damage per frame over the
        # window must stay within the playing pane's pixels. Two panes'
        # worth of damage fails, as does a window in which nothing was drawn.
        event = ("T3-BENCH img-tmux-pane start=100.00 end=102.00 mpv_frames=60 "
                 "mpv_dropped=0 tmux_sixels=60 pane_px=69888")
        conf = ["render-timer=log", "display-buffers=2"]
        for damage, want in ((58101, None), (69888, None), (69889, "more than the playing pane"),
                             (139776, "139776 pixels a frame on the mean, more than the "
                                      "playing pane's 69888")):
            with self.subTest(damage):
                serial = "\n".join([timer_line(100.6, 30, 30, damage=(damage, 22.0)),
                                    timer_line(101.6, 30, 30, damage=(damage, 22.0))])
                got = t3_bench.measure(serial, event, conf)
                self.assertEqual((got["pane_px"], got["damage_px_mean"]), (69888, damage))
                if want:
                    self.assertIn(want, got["error"])
                else:
                    self.assertNotIn("error", got)
        got = t3_bench.measure(timer_line(100.6, 0, 0), event, conf)
        self.assertIn("no frame was drawn while the pane played", got["error"])
        # One second of full-screen redraws among the pane's, wholly inside
        # the window, 100.0 to 103.0 s: the window's mean stays within the
        # pane, the second's does not, and the case fails.
        wide = event.replace("end=102.00", "end=103.00")
        serial = "\n".join([timer_line(100.6, 60, 60, damage=(40000, 13.0)),
                            timer_line(102.0, 1, 1, damage=(307200, 100.0)),
                            timer_line(103.0, 60, 60, damage=(40000, 13.0))])
        got = t3_bench.measure(serial, wide, conf)
        self.assertLess(got["damage_px_mean"], 69888)
        self.assertEqual(got["damage_px_seconds"], [307200, 40000])
        self.assertEqual(got["error"], "in 1 second(s) of the window the console damaged more "
                                       "than the playing pane's 69888 pixels a frame on the "
                                       "mean, at most 307200")
        # The same second straddling the window's start (99.6 to 100.6 s) or
        # its end (102.6 to 103.6 s) also holds frames from outside it, so
        # it does not count for the rule of each second, and the case passes
        # on the window's mean.
        for edge in (100.6, 103.6):
            with self.subTest(edge=edge):
                serial = "\n".join([timer_line(edge, 1, 1, damage=(307200, 100.0)),
                                    timer_line(102.0, 60, 60, damage=(40000, 13.0))])
                got = t3_bench.measure(serial, wide, conf)
                self.assertLess(got["damage_px_mean"], 69888)
                self.assertEqual(got["damage_px_seconds"], [40000])
                self.assertNotIn("error", got)
        # the variant keeps two display buffers, so a frame's damage counts
        # two frames' changes
        with open(os.path.join(t3_common.GUEST, "vtium-images.conf")) as f:
            self.assertIn("display-buffers=2\n", f.read())
        self.assertEqual(t3_scenario.VARIANTS["images-640x480"]["conf"], "vtium-images.conf")
        self.assertIn("img-tmux-pane", t3_evaluate.BENCHMARKS)
    MPV = "T3-BENCH mpv-sixel start=100.00 end=102.00 mpv_frames=60 mpv_dropped=2 console_cpu_ms=500"
    CONF = ["font-size=16", "render-timer=log"]

    def test_timer_lines(self):
        text = "\n".join([
            "[  OK  ] Started something.",
            timer_line(99.5, 3, 3),
            # a console line after a prompt on the same line
            timer_line(100.5, 60, 60, before="tier3 login: "),
            "[  100.600000] kmscon[505]: terminal: Resized terminal to 128x42",
            # broken into by the getty's queries on the serial console at boot
            timer_line(101.5, 6, 6)[:150] + "\x1b]3008;start=568e;user=root;comm=(agetty)",
        ])
        got = t3_bench.timer_lines(text)
        self.assertEqual([x["t"] for x in got], [99.5, 100.5])
        self.assertEqual(got[1]["display"], "pci-0000:00:01.0[Virtual-1]")
        self.assertEqual((got[1]["flips"], got[1]["frames"], got[1]["pid"]), (60, 60, 505))
        self.assertEqual(got[1]["damage_pct"], 1.5)

    def test_window(self):
        self.assertEqual(t3_bench.bench_window("x " + self.EVENT),
                         ("s1-scroll", 100.0, 102.0, {"lines": 20000}))
        self.assertIsNone(t3_bench.bench_window("T3-DONE s1-scroll"))
        # A program's screen reports its own counts after the window.
        self.assertEqual(t3_bench.bench_window(self.MPV),
                         ("mpv-sixel", 100.0, 102.0,
                          {"mpv_frames": 60, "mpv_dropped": 2, "console_cpu_ms": 500}))
        self.assertIsNone(t3_bench.bench_window("T3-BENCH x start=1.0 end=2.0 frames=many"))

    def test_summarize(self):
        lines = t3_bench.timer_lines("\n".join([
            timer_line(99.9, 5, 5),                 # ends before the window: out
            timer_line(100.6, 30, 30, cpu=(2.0, 2.0, 4.0, 5.0), damage=(1000, 10.0)),
            timer_line(101.6, 60, 60, cpu=(1.0, 1.0, 3.0, 9.0), damage=(400, 4.0)),
            timer_line(102.6, 10, 10, cpu=(4.0, 4.0, 6.0, 6.0), damage=(100, 1.0),
                       skipped=(400, 500.0)),
            timer_line(103.6, 0, 0),                # starts after the window: out
        ]))
        got = t3_bench.summarize(lines, 20000, 100.0, 102.0)
        self.assertEqual(got["intervals"], 3)
        self.assertEqual((got["flips"], got["frames"]), (100, 100))
        self.assertEqual(got["presented_per_s"], 50.0)
        self.assertEqual(got["lines_per_s"], 10000)
        self.assertEqual(got["cpu_ms_mean"], 1.6)          # (60 + 60 + 40) / 100
        self.assertEqual(got["cpu_ms_median"], 2.0)        # the seconds' medians 2, 1, 4
        self.assertEqual((got["cpu_ms_p95"], got["cpu_ms_max"]), (6.0, 9.0))
        self.assertEqual(got["damage_px_mean"], 550)       # (30000 + 24000 + 1000) / 100
        self.assertEqual(got["damage_pct"], 5.5)
        # Redraws that found nothing to present still cost CPU time (#139).
        self.assertEqual((got["skipped"], got["skipped_cpu_ms"]), (400, 500.0))
        self.assertEqual(got["skipped_cpu_pct"], 25.0)     # 500 ms of the 2 s window
        self.assertEqual(got["displays"], ["pci-0000:00:01.0[Virtual-1]"])
        # only the second from 100.6 to 101.6 lies wholly inside the window
        self.assertEqual((got["intervals_inside"], got["flips_inside"]), (1, 60))
        self.assertEqual(got["skipped_per_s"], 200.0)      # 400 over the 2 s window
        # A window with no skipped redraws: a rate of zero.
        quiet = t3_bench.timer_lines("\n".join(
            timer_line(t, 0, 0) for t in (101.0, 102.0, 103.0, 104.0)))
        got = t3_bench.summarize(quiet, 20000, 100.0, 102.0)
        self.assertEqual((got["skipped"], got["skipped_per_s"]), (0, 0.0))

    FLOOD = "T3-BENCH flood lines=20 start=100.00 end=104.00"

    def flood(self, *lines):
        return t3_bench.measure("\n".join(lines), self.FLOOD, self.CONF)

    def test_flood_verdict(self):
        # Frames in every second of the stream, and a few passes that drew
        # nothing: in bounds.
        ok = [timer_line(t, 10, 10, skipped=(4, 0.0)) for t in (101.0, 102.0, 103.0, 104.0)]
        self.assertNotIn("error", self.flood(*ok))
        # The same screen as s1-scroll is not judged.
        lines = [timer_line(t, 0, 0) for t in (101.0, 102.0, 103.0, 104.0)]
        self.assertNotIn("error", t3_bench.measure("\n".join(lines), self.EVENT, self.CONF))
        # No frame while the stream flowed: only the second that ends after
        # the window presents.
        late = [timer_line(t, 0, 0) for t in (101.0, 102.0, 103.0, 104.0)] + \
            [timer_line(104.5, 30, 30)]
        self.assertIn("no frame was presented while the stream flowed",
                      self.flood(*late)["error"])
        # A pass after every read: 100 a second that drew nothing.
        busy = [timer_line(t, 10, 10, skipped=(100, 0.0)) for t in (101.0, 102.0, 103.0, 104.0)]
        self.assertIn("100.0 passes a second drew nothing, over %d"
                      % t3_bench.FLOOD_MAX_SKIPPED_PER_S, self.flood(*busy)["error"])
        # A window too short to hold a whole second cannot show the stream.
        short = "T3-BENCH flood lines=2 start=100.00 end=100.50"
        got = t3_bench.measure(timer_line(101.0, 10, 10), short, self.CONF)
        self.assertIn("no render-timer second lies wholly inside the window", got["error"])

    def test_measure(self):
        serial = timer_line(101.0, 60, 60)
        got = t3_bench.measure(serial, self.EVENT, self.CONF)
        self.assertNotIn("error", got)
        self.assertEqual(got["frames"], 60)
        # No line in the window: a fault of a build that has the timer...
        self.assertIn("error", t3_bench.measure(timer_line(50.0, 1, 1), self.EVENT, self.CONF))
        self.assertIn("error", t3_bench.measure("", self.EVENT, ["render-timer=both"]))
        # ...and none for a build without it, or a variant not configured.
        got = t3_bench.measure("[ 3.1] kmscon[9]: config: unknown config option 'render-timer'",
                               self.EVENT, self.CONF)
        self.assertEqual(got["note"], "this build has no render timer")
        self.assertNotIn("error", got)
        got = t3_bench.measure("", self.EVENT, ["render-timer=none"])
        self.assertIn("not configured", got["note"])
        self.assertNotIn("error", got)
        # A screen that reported no window.
        self.assertIn("no benchmark window", t3_bench.measure(serial, None, self.CONF)["error"])

    def test_measure_tmux_sixel(self):
        # tmux draws a "SIXEL IMAGE" placeholder for a client whose features
        # lack sixel, which looks the same to every other figure.
        serial = timer_line(101.0, 60, 60)
        # kmscon presents as many frames either way, so the screen counts
        # the sixel pictures tmux sent to kmscon.
        line = ("T3-BENCH tmux-2x2 start=100.00 end=102.00 mpv_frames=600 mpv_dropped=0 "
                "console_cpu_ms=700 panes=4 tmux_sixels=%d")
        got = t3_bench.measure(serial, line % 412, self.CONF)
        self.assertNotIn("error", got)
        self.assertEqual(got["tmux_sixels"], 412)
        got = t3_bench.measure(serial, line % 0, self.CONF)
        self.assertIn("placeholder", got["error"])

    def test_measure_tmux_reported(self):
        # A4 is compatibility through tmux: the console's CPU time per
        # picture tmux sent is reported, and no figure of it fails the grid.
        serial = timer_line(101.0, 20, 20)
        line = ("T3-BENCH tmux-3x3 start=100.00 end=102.00 mpv_frames=300 mpv_dropped=900 "
                "console_cpu_ms=%d panes=9 tmux_sixels=100")
        got = t3_bench.measure(serial, line % 1400, self.CONF)
        self.assertNotIn("error", got)
        self.assertEqual(got["console_cpu_ms_per_tmux_sixel"], 14.0)
        got = t3_bench.measure(serial, line % 3400, self.CONF)
        self.assertNotIn("error", got)
        self.assertEqual(got["console_cpu_ms_per_tmux_sixel"], 34.0)

    def test_measure_program(self):
        # mpv's counts beside the render timer's: its output rate over the
        # window, kmscon's CPU time over the window per frame mpv sent (its
        # parsing included) and its share of one CPU.
        serial = "\n".join([timer_line(101.0, 30, 30), timer_line(102.0, 30, 30)])
        got = t3_bench.measure(serial, self.MPV, self.CONF)
        self.assertNotIn("error", got)
        self.assertNotIn("lines", got)
        self.assertEqual((got["mpv_frames"], got["mpv_dropped"]), (60, 2))
        self.assertEqual(got["mpv_per_s"], 30.0)
        self.assertEqual(got["presented_per_s"], 30.0)
        self.assertEqual(got["console_cpu_ms"], 500)
        self.assertEqual(got["console_cpu_ms_per_mpv_frame"], 8.333)
        self.assertEqual(got["console_cpu_pct"], 25.0)

    def test_bench_error_fails_case(self):
        meta = {"bench": {"s1-scroll": {"error": "no render-timer line"}}}
        with tempfile.TemporaryDirectory() as d:
            ppm = os.path.join(d, "a.ppm")
            t3_qemu.write_ppm(ppm, t3img.Image(2, 1, b"\0" * 6))
            saved = t3_evaluate.BASELINES, t3_evaluate.RUNDIR
            t3_evaluate.BASELINES, t3_evaluate.RUNDIR = d, d
            try:
                os.makedirs(os.path.join(d, "v"))
                t3img.write_png(os.path.join(d, "v", "s1-scroll.png"), t3img.Image(2, 1, b"\0" * 6))
                with contextlib.redirect_stderr(io.StringIO()):
                    entry = t3_evaluate.evaluate("v", "s1-scroll", ppm, meta, LOG)
                self.assertEqual((entry["status"], entry["error"]), ("fail", "no render-timer line"))
                with contextlib.redirect_stderr(io.StringIO()):
                    entry = t3_evaluate.evaluate("v", "s1-scroll", ppm, {}, LOG)
                self.assertEqual(entry["status"], "pass")
                # an image screen a build without images found not offered
                # is judged by its capture alone, its rate unjudged
                t3img.write_png(os.path.join(d, "v", "mpv-sixel.png"), t3img.Image(2, 1, b"\0" * 6))
                meta = {"bench": {"mpv-sixel": {"not_offered": "T3-NO-SIXEL"}}}
                with contextlib.redirect_stderr(io.StringIO()):
                    entry = t3_evaluate.evaluate("v", "mpv-sixel", ppm, meta, LOG)
                self.assertEqual(entry["status"], "pass")
            finally:
                t3_evaluate.BASELINES, t3_evaluate.RUNDIR = saved


class BottleneckTest(unittest.TestCase):
    """A2's criterion: the console is not the bottleneck. Its CPU
    time per frame mpv sent stays under the clip's frame interval, and it
    presents at least as many frames as mpv sends."""
    FINE = {"mpv_frames": 150, "mpv_per_s": 29.1, "presented_per_s": 59.0,
            "console_cpu_ms_per_mpv_frame": 6.733}
    SLOW = {"mpv_frames": 69, "mpv_per_s": 2.1, "presented_per_s": 4.2,
            "console_cpu_ms_per_mpv_frame": 375.797}

    def test_bottleneck(self):
        self.assertEqual(t3_bench.bottleneck(self.FINE), [])
        self.assertEqual(len(t3_bench.bottleneck(self.SLOW)), 1)
        self.assertIn("33.3 ms", t3_bench.bottleneck(self.SLOW)[0])
        few = dict(self.FINE, presented_per_s=20.0)
        self.assertEqual(len(t3_bench.bottleneck(few)), 1)
        self.assertIn("fewer frames", t3_bench.bottleneck(few)[0])
        # No program: nothing to judge. A program that showed no frame
        # played nothing, which is no pass.
        self.assertEqual(t3_bench.bottleneck({"lines": 5}), [])
        self.assertIn("no frame", t3_bench.bottleneck(dict(self.FINE, mpv_frames=0))[0])

    def evaluate(self, variant, figures):
        meta = {"bench": {"mpv-sixel": figures}}
        with tempfile.TemporaryDirectory() as d:
            ppm = os.path.join(d, "a.ppm")
            t3_qemu.write_ppm(ppm, t3img.Image(2, 1, b"\0" * 6))
            saved = t3_evaluate.BASELINES, t3_evaluate.RUNDIR
            t3_evaluate.BASELINES, t3_evaluate.RUNDIR = d, d
            try:
                os.makedirs(os.path.join(d, variant))
                t3img.write_png(os.path.join(d, variant, "mpv-sixel.png"),
                                t3img.Image(2, 1, b"\0" * 6))
                with contextlib.redirect_stderr(io.StringIO()):
                    return t3_evaluate.evaluate(variant, "mpv-sixel", ppm, meta, LOG)
            finally:
                t3_evaluate.BASELINES, t3_evaluate.RUNDIR = saved

    def test_case(self):
        self.assertEqual(self.evaluate("v", self.FINE)["status"], "pass")
        slow = self.evaluate("v", self.SLOW)
        self.assertEqual(slow["status"], "fail")
        self.assertIn("bottleneck", slow["error"])

    def test_known(self):
        # A known bottleneck, named by its issue, passes with a note, and
        # fails once it is gone, so its entry is removed with the fix. The
        # entry is the test's own, since none is known today.
        variant, issue = "v-known", "vtium/vtium#0"
        with mock.patch.dict(t3_evaluate.KNOWN_BOTTLENECKS, {"mpv-sixel": {variant: issue}}):
            self.known(variant, issue)
        # Without the entry the same variant is judged like any other.
        self.assertEqual(self.evaluate(variant, self.SLOW)["status"], "fail")
        # #139 at both 7680x2160 variants was fixed by #152, so A2 is
        # judged at every variant.
        self.assertEqual(t3_evaluate.KNOWN_BOTTLENECKS, {})
        self.assertEqual(t3_evaluate.RATE_CHECKED, ["mpv-sixel"])

    def known(self, variant, issue):
        known = self.evaluate(variant, self.SLOW)
        self.assertEqual(known["status"], "pass")
        self.assertIn(issue, known["note"])
        gone = self.evaluate(variant, self.FINE)
        self.assertEqual(gone["status"], "fail")
        self.assertIn(issue, gone["error"])
        # Only slowness is known: a variant whose mpv showed no frame at all
        # (a broken mpv or sixel path) fails like any other.
        dead = self.evaluate(variant, dict(self.SLOW, mpv_frames=0))
        self.assertEqual(dead["status"], "fail")
        self.assertIn("no frame", dead["error"])


class SerialTest(unittest.TestCase):
    """The guest writes its console a few bytes at a time, so the driver can
    read a line before its end has arrived (#61)."""
    LINE = (b"TIER3-INSTALL-OK packages: ; tree: "
            b"2c26b46b68ffc68ff99b453c1d30413413422d706483bfa0f98a5e886266e7ae")

    class Clock:
        """Stands in for t3_qemu's time: each sleep advances the clock and
        lets the guest write its next chunk."""
        def __init__(self, path, chunks):
            self.path, self.chunks, self.now = path, list(chunks), 0.0

        def time(self):
            return self.now

        def sleep(self, seconds):
            self.now += seconds
            if self.chunks:
                with open(self.path, "ab") as f:
                    f.write(self.chunks.pop(0))

    class Proc:
        def poll(self):
            return None

    def wait(self, chunks, marker="TIER3-INSTALL-OK", timeout=180, how=None):
        """Runs `how(vm)`, by default the wait for `marker`, while the guest
        writes `chunks`, and returns its result and the stand-in clock's
        time when it returned or raised."""
        with tempfile.TemporaryDirectory() as d:
            vm = t3_qemu.Qemu.__new__(t3_qemu.Qemu)
            vm.serial, vm.proc = os.path.join(d, "serial.log"), self.Proc()
            with open(vm.serial, "wb") as f:
                f.write(b"[  OK  ] Started \x1b[0;1;39mUser Login Management\x1b[0m.\r\r\n")
            saved = t3_qemu.time
            clock = t3_qemu.time = self.Clock(vm.serial, chunks)
            try:
                if how is None:
                    return vm.wait_serial(marker, timeout)
                return how(vm)
            finally:
                t3_qemu.time = saved
                self.ended = clock.now

    def test_install_failure_ends_the_wait(self):
        # guest/setup writes TIER3-INSTALL-FAIL and stops when vtium console
        # enable --all fails. The wait for the install returns at once with
        # that line's text, where waiting for TIER3-INSTALL-OK would time out
        # after 180 s.
        fail = b"[  20.1] TIER3-INSTALL-FAIL vtium console enable --all: VT 1 is held\r\r\n"
        with self.assertRaisesRegex(RuntimeError, "the guest reported a failure: .*"
                                    "TIER3-INSTALL-FAIL vtium console enable --all: VT 1 is held"):
            self.wait([b"[  19.0] setup: installing\r\r\n", fail], how=t3_scenario.wait_install)
        self.assertLess(self.ended, 1.0)

    def test_install_ok_is_returned(self):
        self.assertEqual(self.wait([self.LINE + b"\r\r\n"], how=t3_scenario.wait_install),
                         self.LINE.decode())

    def test_two_chunks(self):
        cut = self.LINE.index(b" tree: ")
        self.assertEqual(self.wait([self.LINE[:cut], self.LINE[cut:] + b"\r\r\n"]),
                         self.LINE.decode())

    def test_many_chunks(self):
        # One byte at a time, a marker split across chunks included.
        data = self.LINE + b"\r\r\n"
        self.assertEqual(self.wait([data[i:i + 1] for i in range(len(data))]),
                         self.LINE.decode())

    def test_partial_line_times_out(self):
        # A line whose end never arrives is never read, and the wait fails
        # at its deadline.
        with self.assertRaisesRegex(RuntimeError, "no 'TIER3-INSTALL-OK' within 5 s"):
            self.wait([self.LINE[:40], self.LINE[40:]], timeout=5)

    def test_split_utf8(self):
        # A character split between chunks is read whole once the line ends.
        line = "T3-DONE cjk \u4e2d".encode()
        self.assertEqual(self.wait([line[:-1], line[-1:] + b"\n"], marker="T3-DONE"),
                         "T3-DONE cjk \u4e2d")

    def test_since(self):
        # A wait from an offset reads only what the guest wrote after it:
        # the marker the boot already logged does not end the wait, and the
        # one written later does.
        start = len(b"[  OK  ] Started \x1b[0;1;39mUser Login Management\x1b[0m.\r\r\n")
        with self.assertRaisesRegex(RuntimeError, "no 'User Login Management' within 5 s"):
            self.wait([], marker="User Login Management", timeout=5,
                      how=lambda vm: vm.wait_serial("User Login Management", 5, since=start))
        self.assertEqual(self.wait([b"[  30.0] Stopped User Login Management.\r\n"],
                                   how=lambda vm: vm.wait_serial("User Login Management", 5,
                                                                 since=start)),
                         "[  30.0] Stopped User Login Management.")


class LoggerTest(unittest.TestCase):
    def line(self, log):
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            log("hello")
        return err.getvalue()

    def test_labelled(self):
        log = Logger(t0=0)
        self.assertRegex(self.line(log), r"^\[t3 \+[0-9.]+s\] hello\n$")
        self.assertRegex(self.line(log.labelled("2d-1280x800")),
                         r"^\[t3 \+[0-9.]+s 2d-1280x800\] hello\n$")

    def test_pickles(self):
        # A worker process receives the run's logger by pickle.
        log = pickle.loads(pickle.dumps(Logger(t0=123.5).labelled("v")))
        self.assertEqual((log.t0, log.label), (123.5, "v"))


class DevicesTest(unittest.TestCase):
    """The device variants (t3_devices.py): their machines and cases, the
    outputs each captures, the second head connected over VNC, the mirror
    check, the guest's reading of the udev examples and the hotplugged
    keyboard."""

    def test_variants(self):
        # The minspec machine at 640x480 in the 8x16 test font, out of the
        # default and minimal runs, judged by vtium's baselines.
        cases = {
            "two-outputs-mirror": ["sgr", "sgr@1", "cjk", "cjk@1", "vt-switch", "vt-restore",
                                   "vt-restore@1", "mirror"],
            "two-cards-mirror": ["sgr", "sgr@card1", "cjk", "cjk@card1", "vt-switch",
                                 "vt-restore", "vt-restore@card1", "mirror"],
            "two-cards-mirror-hotplug": ["sgr", "sgr@card1", "cjk", "cjk@card1", "vt-switch",
                                         "vt-restore", "vt-restore@card1", "mirror",
                                         "display-unplug", "display-replug"],
            "usb-keyboards": ["cjk", "vt-switch", "vt-restore", "vtium-status", "identify",
                              "udev-examples", "keyboard-hotplug"],
        }
        self.assertEqual(t3_scenario.DEVICE_VARIANTS, list(cases))
        for name, want in cases.items():
            with self.subTest(name):
                v = t3_scenario.VARIANTS[name]
                self.assertEqual((v["cpus"], v["memory_mb"], v["conf"]),
                                 (1, 512, "vtium-small-8x16.conf"))
                self.assertIn("id=video0", v["device"])
                self.assertIn("xres=640,yres=480", v["device"])
                self.assertIn(name, t3_scenario.baseline_cases())
                self.assertNotIn(name, t3_scenario.DEFAULT_VARIANTS)
                self.assertEqual(t3_scenario.variant_cases(name), want)
                self.assertEqual(t3_scenario.base_of(name)[0], t3_common.BASE)
        self.assertIn("max_outputs=2", t3_scenario.VARIANTS["two-outputs-mirror"]["device"])
        self.assertEqual(t3_scenario.VARIANTS["two-cards-mirror"]["qemu"],
                         ["-device", "virtio-gpu-pci,id=video1,xres=640,yres=480,edid=on"])
        self.assertEqual(t3_scenario.VARIANTS["two-cards-mirror-hotplug"]["qemu"],
                         ["-device", "pcie-root-port,id=rp1,bus=pcie.0,addr=0x10,chassis=1",
                          "-device", "bochs-display,id=video1,bus=rp1,xres=640,yres=480,edid=on"])
        # The hotplug variant is judged by two-cards-mirror's baselines and has
        # none of its own.
        root = t3_evaluate.BASELINES
        for case in ("sgr@card1", "cjk", "vt-restore@card1"):
            self.assertEqual(t3_evaluate.baseline_for("two-cards-mirror-hotplug", case, root)[0],
                             t3_evaluate.baseline_for("two-cards-mirror", case, root)[0])
        self.assertFalse(os.path.exists(os.path.join(root, "two-cards-mirror-hotplug")))

    def test_second_card(self):
        # The card display-replug plugs back in is the card the guest boots
        # with: the same device, in the same port, as QMP device_add takes it.
        self.assertEqual(t3_devices.SECOND_CARD,
                         {"driver": "bochs-display", "id": "video1", "bus": "rp1",
                          "xres": 640, "yres": 480, "edid": True})
        self.assertEqual(t3_devices.device_option(t3_devices.SECOND_CARD),
                         "bochs-display,id=video1,bus=rp1,xres=640,yres=480,edid=on")
        self.assertEqual(t3_devices.device_option({"driver": "d", "edid": False}), "d,edid=off")
        # The port's id is the card's bus, and the card is the output the
        # variant captures after the first.
        self.assertIn("id=%s," % t3_devices.SECOND_CARD["bus"], t3_devices.SECOND_PORT)
        self.assertEqual(t3_scenario.VARIANTS["two-cards-mirror-hotplug"]["outputs"][0]
                         ["device"], t3_devices.SECOND_CARD["id"])
        self.assertEqual(set(t3_scenario.CHECK_RUNS) & set(t3_devices.CHECKS),
                         {"vtium-status", "udev-examples", "keyboard-hotplug",
                          "display-unplug", "display-replug"})

    # The guest's account of its cards (screens/display-cards.sh).
    CARDS = ["T3-CARD card0 0000:00:01.0", "T3-CARD card1 0000:01:00.0", "T3-DONE display-cards"]

    def test_display_cards(self):
        self.assertEqual(t3_devices.cards(self.CARDS),
                         {"card0": "0000:00:01.0", "card1": "0000:01:00.0"})
        self.assertEqual(t3_devices.cards(["T3-CARD card0", "T3-DONE display-cards"]), {})
        want = ["0000:01:00.0", "0000:00:01.0"]
        self.assertIsNone(t3_devices.judge_cards(t3_devices.cards(self.CARDS), want))
        # The card came back under another name, at the same address.
        self.assertIsNone(t3_devices.judge_cards({"card0": "0000:00:01.0",
                                                  "card2": "0000:01:00.0"}, want))
        self.assertEqual(t3_devices.judge_cards({"card0": "0000:00:01.0"}, want),
                         "the guest lists the cards at 0000:00:01.0, not at 0000:00:01.0, "
                         "0000:01:00.0")
        self.assertEqual(t3_devices.judge_cards({}, want),
                         "the guest lists the cards at no address, not at 0000:00:01.0, "
                         "0000:01:00.0")
        # The guest's view goes into a failed replug's error.
        self.assertEqual(t3_devices.guest_view(self.CARDS[:2] + [
            "T3-SLOT 0 0000:01:00 1 1", "T3-KMSG pcieport: Slot(0): Card present",
            "T3-RSS display-cards 6524", "T3-DONE display-cards"]),
            "card0 0000:00:01.0; card1 0000:01:00.0; 0 0000:01:00 1 1; "
            "pcieport: Slot(0): Card present")
        self.assertEqual(t3_devices.guest_view(["T3-DONE display-cards", ""]), "nothing")
        m = t3_devices.DISPLAY_LINE.search(
            "[   27.753038] vtium[765]: Display Virtual-2 with backend [drm2d] text renderer "
            "[cpu], cell size 8x16")
        self.assertEqual(m.group(1), "Virtual-2")
        self.assertIsNone(t3_devices.DISPLAY_LINE.search(
            "[   27.748585] vtium[765]: display Virtual-2 at 640x480"))

    def test_outputs(self):
        outputs = t3_scenario.VARIANTS["two-outputs-mirror"]["outputs"]
        self.assertEqual(t3_devices.heads(outputs), [("video0", 1, (640, 480))])
        self.assertEqual(t3_devices.capture(outputs[0]), {"device": "video0", "head": 1})
        cards = t3_scenario.VARIANTS["two-cards-mirror"]["outputs"]
        self.assertEqual(t3_devices.heads(cards), [])
        self.assertEqual(t3_devices.capture(cards[0]), {"device": "video1"})
        self.assertEqual(t3_devices.split("cjk@card1"), ("cjk", "@card1"))
        self.assertEqual(t3_devices.split("cjk"), ("cjk", ""))

    def test_a_case_on_another_output_has_its_own_baseline(self):
        root = t3_evaluate.BASELINES
        self.assertEqual(t3_evaluate.baseline_for("two-outputs-mirror", "cjk@1", root)[0],
                         os.path.join(root, "two-outputs-mirror", "cjk@1.png"))
        self.assertEqual(t3_evaluate.baseline_for("two-outputs-mirror", "vt-restore@1", root)[0],
                         os.path.join(root, "two-outputs-mirror", "cjk@1.png"))
        self.assertEqual(t3_evaluate.same_as("vt-restore@card1"), "cjk@card1")
        self.assertEqual(t3_evaluate.same_as("vt-restore"), "cjk")
        caption, wrong = t3_evaluate.describe("cjk@1")
        self.assertEqual(caption, t3_evaluate.describe("cjk")[0] + " Captured from the output 1.")
        self.assertEqual(wrong, t3_evaluate.describe("cjk")[1])
        self.assertEqual(t3_evaluate.screen_text("cjk@card1", LOG),
                         t3_evaluate.screen_text("cjk", LOG))
        for check in t3_devices.CHECKS:
            self.assertEqual(t3_evaluate.baseline_for("usb-keyboards", check), (None, None))
            self.assertEqual(t3_evaluate.describe(check), (t3_devices.CHECKS[check], None))

    def test_a_stray_baseline_on_another_output(self):
        # A baseline for an output the variant does not capture is refused.
        with tempfile.TemporaryDirectory() as d:
            os.makedirs(os.path.join(d, "two-outputs-mirror"))
            for name in ("cjk@1", "cjk@2"):
                t3img.write_png(os.path.join(d, "two-outputs-mirror", name + ".png"),
                                t3img.Image(1, 1, b"\0\0\0"))
            cases = {"two-outputs-mirror": t3_scenario.variant_cases("two-outputs-mirror")}
            self.assertEqual(t3_evaluate.check_baselines(cases, d),
                             ["%s is a baseline no case draws"
                              % t3_common.rel(os.path.join(d, "two-outputs-mirror", "cjk@2.png"))])

    def test_qemu_connects_the_second_head(self):
        class Started(Exception):
            pass

        def popen(args, **kwargs):
            raise Started(args)

        with mock.patch.object(t3_qemu.subprocess, "Popen", popen), \
                tempfile.TemporaryDirectory() as d:
            with self.assertRaises(Started) as cm:
                t3_qemu.Qemu(d, [], "virtio-vga,id=video0,max_outputs=2", lambda msg: None,
                             heads=[("video0", 1, (640, 480))])
            args = cm.exception.args[0]
            sockets = os.path.dirname(args[args.index("-qmp") + 1][len("unix:"):].split(",")[0])
            self.assertIn("unix:%s,id=vnc-video0-1,display=video0,head=1"
                          % os.path.join(sockets, "vnc1.sock"), args)
            with self.assertRaises(Started) as cm:
                t3_qemu.Qemu(d, [], "virtio-vga", lambda msg: None)
            self.assertNotIn("-vnc", cm.exception.args[0])

    def test_screendump_names_the_output(self):
        seen = []
        vm = t3_qemu.Qemu.__new__(t3_qemu.Qemu)
        vm.capture = "screendump"

        def cmd(name, **arguments):
            seen.append((name, {k: v for k, v in arguments.items() if k != "filename"}))
            t3_qemu.write_ppm(arguments["filename"], t3img.Image(1, 1, b"\0\0\0"))

        vm.cmd = cmd
        with tempfile.TemporaryDirectory() as d:
            vm.screendump(os.path.join(d, "a.ppm"))
            vm.screendump(os.path.join(d, "b.ppm"), {"device": "video0", "head": 1})
        self.assertEqual(seen, [("screendump", {"format": "ppm"}),
                                ("screendump", {"format": "ppm", "device": "video0",
                                                "head": 1})])

    def rfb_server(self, path, status, got):
        """A VNC server on `path` that takes one SetDesktopSize and answers
        with ExtendedDesktopSize's `status`, putting what it read in `got`."""
        srv = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        srv.bind(path)
        srv.listen(1)

        def recv(c, n):
            buf = b""
            while len(buf) < n:
                buf += c.recv(n - len(buf))
            return buf

        def serve():
            c, _ = srv.accept()
            with c:
                c.sendall(b"RFB 003.008\n")
                recv(c, 12)
                c.sendall(b"\x01\x01")
                recv(c, 1)
                c.sendall(struct.pack(">I", 0))
                recv(c, 1)
                c.sendall(struct.pack(">HH", 640, 480) + bytes(16) + struct.pack(">I", 1) + b"q")
                recv(c, 20)  # SetPixelFormat
                _, n = struct.unpack(">BxH", recv(c, 4))
                got["encodings"] = list(struct.unpack(">%di" % n, recv(c, 4 * n)))
                # a notice first, then the answer to the request
                c.sendall(b"\x00\x00" + struct.pack(">H", 2)
                          + struct.pack(">HHHHi", 0, 0, 640, 480, -308) + b"\x01" + bytes(3)
                          + bytes(16)
                          + struct.pack(">HHHHi", 1, status, 640, 480, -308) + b"\x00" + bytes(3))
                kind, w, h, screens = struct.unpack(">BxHHBx", recv(c, 8))
                got["request"] = (kind, w, h, screens, struct.unpack(">IHHHHI", recv(c, 16)))
            srv.close()

        t = threading.Thread(target=serve)
        t.start()
        return t

    def test_vnc_asks_for_the_size(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "vnc1.sock")
            got = {}
            t = self.rfb_server(path, 4, got)
            t3_qemu.vnc_set_size(path, 320, 240)
            t.join()
            self.assertEqual(got["encodings"], [0, -308])
            self.assertEqual(got["request"], (251, 320, 240, 1, (0, 0, 0, 320, 240, 0)))
            os.unlink(path)
            t = self.rfb_server(path, 3, {})
            with self.assertRaisesRegex(RuntimeError, "refused 320x240: status 3"):
                t3_qemu.vnc_set_size(path, 320, 240)
            t.join()

    def test_each_output_is_captured_from_itself(self):
        # A fake VM whose every output shows its own steady screen, recording
        # what each screendump asked for: each capture of a case on another
        # output names that output's device and head.
        class Vm:
            def __init__(self):
                self.seen = []

            def screendump(self, path, output=None):
                self.seen.append((os.path.basename(path), output))
                key = repr(sorted((output or {}).items())).encode()
                img = t3img.Image(1, 1, hashlib.sha256(key).digest()[:3])
                t3_qemu.write_ppm(path, img)
                return img

        for variant, want in (("two-outputs-mirror", {"device": "video0", "head": 1}),
                              ("two-cards-mirror", {"device": "video1"})):
            with self.subTest(variant), tempfile.TemporaryDirectory() as d, \
                    mock.patch.object(t3_qemu.time, "sleep"):
                vm, caps = Vm(), {}
                outputs = t3_scenario.VARIANTS[variant]["outputs"]
                lasts = {o["suffix"]: t3img.Image(1, 1, b"\0\0\0") for o in outputs}
                t3_scenario.capture_outputs(vm, outputs, d, "cjk", caps, lasts)
                name = "cjk" + outputs[0]["suffix"]
                self.assertEqual(caps, {name: os.path.join(d, name + ".ppm")})
                self.assertEqual(sorted({(p, repr(o)) for p, o in vm.seen}),
                                 [(name + ".ppm", repr(want))])

    def test_a_display_for_each_output(self):
        # One Display line a display: a variant whose console set up fewer
        # displays than it has outputs fails, and its captures are dropped.
        line = "Display %s with backend [drm2d] text renderer [bbulk], cell size 8x16"
        outputs = t3_scenario.VARIANTS["two-outputs-mirror"]["outputs"]
        caps, rss = {"cjk": "a"}, {"cjk": 1}
        vtium = {"name": "vtium", "revision": "0.1"}
        both = [line % "Virtual-1", line % "Virtual-2"]
        self.assertEqual(t3_scenario.variant_errors(None, both, "bbulk", caps, rss, vtium,
                                                    ["cjk"], outputs), ([], False))
        self.assertEqual(t3_scenario.variant_errors(None, both[:1], "bbulk", caps, rss, vtium,
                                                    ["cjk"], outputs),
                         (["the console set up 1 display(s) (Virtual-1), not one for each of "
                           "the 2 outputs"], True))
        # the second console on tty3 logs the same displays again
        self.assertEqual(t3_scenario.variant_errors(None, both + both, "bbulk", caps, rss,
                                                    vtium, ["cjk"], outputs), ([], False))
        # a variant with one output is not counted
        self.assertEqual(t3_scenario.variant_errors(None, both, "bbulk", caps, rss, vtium,
                                                    ["cjk"]), ([], False))

    def ppm(self, d, name, data):
        path = os.path.join(d, name + ".ppm")
        t3_qemu.write_ppm(path, t3img.Image(1, 1, data))
        return path

    def test_mirror(self):
        variant = "two-outputs-mirror"
        cases = [c for c in t3_scenario.variant_cases(variant)
                 if c not in t3_evaluate.NO_BASELINE]
        with tempfile.TemporaryDirectory() as d:
            caps = {c: self.ppm(d, c, b"\1\2\3") for c in cases}
            errors = {}
            t3_scenario.check_mirror(variant, caps, errors)
            self.assertEqual((errors, caps["mirror"]), ({}, caps["cjk@1"]))
            # one output drew one screen differently
            caps = {c: self.ppm(d, c, b"\0\0\0" if c == "sgr@1" else b"\1\2\3") for c in cases}
            t3_scenario.check_mirror(variant, caps, errors)
            self.assertEqual(errors, {"mirror": "differs from the first output's capture: sgr@1"})
            self.assertNotIn("mirror", caps)
            # a screen the other output never showed
            del caps["cjk@1"]
            errors = {}
            t3_scenario.check_mirror(variant, caps, errors)
            self.assertEqual(errors, {"mirror": "not captured on every output: cjk@1"})
            errors = {}
            t3_scenario.check_mirror(variant, {}, errors)
            self.assertEqual(errors, {"mirror": "no screen was captured"})

    # The guest's account of the state file and vtium status
    # (screens/vtium-status.sh), as a guest prints it whose one vtium sends
    # its display to the head its keyboard reaches.
    STATE = {"version": 1, "tty": "tty1", "pid": 312, "supervisor": "systemd",
             "policy": "open", "runs": "file", "line": None, "active-head": "main",
             "displays": [{"name": "Virtual-1", "keys": ["card:card0"], "by": "builtin",
                           "rule-line": None, "went": "head", "head": "main"}],
             "inputs": [{"name": "AT keyboard", "keys": ["class:keyboard"],
                         "by": "no-match", "rule-line": None, "went": "roaming",
                         "head": None}],
             "guards": [],
             "heads": [{"name": "main", "displays": ["Virtual-1"],
                        "keyboards": ["AT keyboard"]}]}

    def status_lines(self, consoles=None, files=None, exits=("0", "0"), json_text=None):
        if consoles is None:
            consoles = [{"vt": 1, "running": True, "state": self.STATE}]
        if files is None:
            files = ["/run/vtium/tty1/state 644 root root"]
        if json_text is None:
            json_text = json.dumps({"version": 1, "consoles": consoles})
        return (["T3-STATE-FILE %s" % f for f in files]
                + ["T3-STATUS-EXIT %s" % exits[0], "T3-STATUS-JSON %s" % json_text,
                   "T3-STATUS-TEXT-EXIT %s" % exits[1], "T3-DONE vtium-status"])

    def test_vtium_status(self):
        judge = t3_devices.judge_status
        self.assertIsNone(judge(self.status_lines()))
        # a stale file of a vtium that is gone beside the running one
        stale = {"vt": 2, "running": False, "state": dict(self.STATE, tty="tty2")}
        self.assertIsNone(judge(self.status_lines(
            consoles=[{"vt": 1, "running": True, "state": self.STATE}, stale])))
        # two running vtiums, as usb-keyboards' vt-switch case leaves a second
        # one on tty3, each with its own state file
        second = {"vt": 3, "running": True, "state": dict(self.STATE, tty="tty3")}
        two_files = ["/run/vtium/tty2/state 644 root root",
                     "/run/vtium/tty3/state 644 root root"]
        self.assertIsNone(judge(self.status_lines(
            consoles=[{"vt": 2, "running": True, "state": self.STATE}, second],
            files=two_files)))
        # at least one state file, each mode 644 and owned by root:root
        for files in ([], ["/run/vtium/tty1/state 600 root root"],
                      ["/run/vtium/tty1/state 644 tester root"],
                      ["/run/vtium/tty1/state 644 root tester"],
                      ["/run/vtium/tty2/state 644 root root",
                       "/run/vtium/tty3/state 600 root root"],
                      ["/run/vtium/tty2/state 644 root root",
                       "/run/vtium/tty3/state 644 tester root"]):
            with self.subTest(files=files):
                self.assertTrue(judge(self.status_lines(files=files)).startswith(
                    "state files: "))
        # both runs of vtium status exit 0
        for exits in (("1", "0"), ("0", "1")):
            with self.subTest(exits=exits):
                self.assertTrue(judge(self.status_lines(exits=exits)).startswith(
                    "vtium status exited: "))
        self.assertTrue(judge([l for l in self.status_lines()
                               if not l.startswith("T3-STATUS-TEXT-EXIT ")])
                        .startswith("vtium status exited: "))
        # the JSON holds the consoles
        for text in ("", "vtium: cannot read", "{}", "[]"):
            with self.subTest(json=text):
                self.assertTrue(judge(self.status_lines(json_text=text)).startswith(
                    "vtium status --json printed no status: "))
        # one running console for each state file
        for consoles, files in (
                ([], None), ([stale], None),
                ([{"vt": 1, "running": True, "state": self.STATE},
                  dict(stale, running=True)], None),
                ([{"vt": 2, "running": True, "state": self.STATE}], two_files),
                ([{"vt": 2, "running": True, "state": self.STATE}, second,
                  dict(second, vt=4)], two_files)):
            with self.subTest(consoles=consoles, files=files):
                self.assertTrue(judge(self.status_lines(consoles=consoles, files=files))
                                .startswith("running consoles: "))
        # a display sent to a head a keyboard reaches
        no_keyboard = dict(self.STATE, heads=[{"name": "main", "displays": ["Virtual-1"],
                                               "keyboards": []}])
        display_off = dict(self.STATE, displays=[dict(self.STATE["displays"][0], went="off",
                                                      head=None)])
        no_head = dict(self.STATE, heads=[])
        for state in (no_keyboard, display_off, no_head):
            with self.subTest(state=state):
                self.assertTrue(judge(self.status_lines(
                    consoles=[{"vt": 1, "running": True, "state": state}])).startswith(
                    "no display goes to a head that a keyboard reaches: "))
            # every running console's, not only the first one's
            with self.subTest(state=state, second=True):
                self.assertTrue(judge(self.status_lines(
                    consoles=[{"vt": 2, "running": True, "state": self.STATE},
                              dict(second, state=dict(state, tty="tty3"))],
                    files=two_files)).startswith(
                    "no display goes to a head that a keyboard reaches: "))

    def test_vtium_status_run(self):
        # The case keeps no capture, so it passes the evaluation only as a
        # check with its capture set to None.
        for lines, want_caps, want_errors in (
                (self.status_lines(), {"vtium-status": None}, {}),
                (self.status_lines(files=[]), {}, {"vtium-status": "state files: []"})):
            caps, errors = {}, {}
            with self.subTest(want_caps=want_caps), \
                    mock.patch.object(t3_devices, "run_screen", return_value=lines):
                t3_scenario.check_vtium_status("usb-keyboards", None, None, caps, errors,
                                               lambda _: None)
                self.assertEqual((caps, errors), (want_caps, want_errors))

    # The guest's account of the examples (screens/udev-examples.sh), as it
    # prints it on a guest whose udev reads them as the record writes them.
    UDEV = ["T3-RULES-VERIFY ok",
            "T3-UDEV pci-0000:15:00.0-usb-0:3.2:1.0-event-kbd VTIUM_HEAD=panel",
            "T3-UDEV platform-i8042-serio-0-event-kbd VTIUM_ROLE=token",
            "T3-HWDB-BUILD ok",
            "T3-HWDB evdev:input:b0003vBBBBp0001e0110 VTIUM_ROLE=token",
            "T3-HWDB evdev:input:b0003vAAAAp0002e0110 VTIUM_ROLE=numpad",
            "T3-HWDB evdev:input:b0003vAAAAp0003e0110",
            "T3-DONE udev-examples"]

    def judge_udev(self, lines):
        return t3_devices.judge_udev(*t3_devices.parse_udev(lines))

    def test_udev_examples(self):
        self.assertIsNone(self.judge_udev(self.UDEV))
        wrong = {
            "the panel keyboard untouched": (
                lambda l: l.replace(" VTIUM_HEAD=panel", ""),
                "udevadm test gave pci-0000:15:00.0-usb-0:3.2:1.0-event-kbd nothing, not "
                "['VTIUM_HEAD=panel']"),
            # the installed fragment read by no rule of udev's, as a prefix
            # udev never looks up leaves it
            "the PS/2 keyboard unmarked": (
                lambda l: l.replace(" VTIUM_ROLE=token", "") if "i8042" in l else l,
                "udevadm test gave platform-i8042-serio-0-event-kbd nothing, not "
                "['VTIUM_ROLE=token']"),
            "another keyboard marked": (
                lambda l: l + " VTIUM_IGNORE=1" if "i8042" in l else l,
                "udevadm test gave platform-i8042-serio-0-event-kbd ['VTIUM_ROLE=token', "
                "'VTIUM_IGNORE=1'], not ['VTIUM_ROLE=token']"),
            "no PS/2 keyboard": (
                lambda l: None if "i8042" in l else l,
                "no PS/2 keyboard for the hwdb fragment to mark"),
            "no keyboard in the port": (
                lambda l: None if "usb-0:3.2" in l else l,
                "no keyboard in the port the example rule names"),
            "the token unmarked": (
                lambda l: l.replace(" VTIUM_ROLE=token", "") if "T3-HWDB " in l else l,
                "the hwdb gave evdev:input:b0003vBBBBp0001e0110 nothing, not "
                "['VTIUM_ROLE=token']"),
            "a device it does not name marked": (
                lambda l: l + " VTIUM_ROLE=numpad" if "p0003" in l else l,
                "the hwdb gave evdev:input:b0003vAAAAp0003e0110 ['VTIUM_ROLE=numpad'], not "
                "nothing"),
            "a query missing": (
                lambda l: None if "p0002" in l else l,
                "the guest did not query the hwdb for evdev:input:b0003vAAAAp0002e0110"),
            "the build complained": (
                lambda l: "T3-HWDB-BUILD vtium.hwdb:3: Property or empty line expected"
                if l.startswith("T3-HWDB-BUILD") else l,
                "building the hwdb fragment printed: vtium.hwdb:3: Property or empty line "
                "expected"),
            "no build": (
                lambda l: None if l.startswith("T3-HWDB-BUILD") else l,
                "the guest did not build the hwdb fragment"),
            # a misspelled key in a rule udevadm test never reaches
            "a rule udev refuses": (
                lambda l: "T3-RULES-VERIFY /usr/share/doc/vtium/examples/71-vtium-local.rules:17 "
                          "Invalid key 'ATTRZ'." if l.startswith("T3-RULES-VERIFY") else l,
                "udevadm verify on the example rules printed: "
                "/usr/share/doc/vtium/examples/71-vtium-local.rules:17 Invalid key 'ATTRZ'."),
            "verify failed silently": (
                lambda l: "T3-RULES-VERIFY" if l.startswith("T3-RULES-VERIFY") else l,
                "udevadm verify on the example rules printed: nothing, and failed"),
            "no verify": (
                lambda l: None if l.startswith("T3-RULES-VERIFY") else l,
                "the guest did not verify the example rules"),
        }
        for name, (change, why) in wrong.items():
            with self.subTest(name):
                lines = [m for m in (change(l) for l in self.UDEV) if m is not None]
                got = self.judge_udev(lines)
                self.assertIsNotNone(got)
                self.assertTrue(got.startswith(why), got)

    def test_the_examples_name_the_ports_the_guest_has(self):
        # The keyboard the example rule names is the one tier 3 plugs into
        # that port, and the hotplugged one sits beside it on the same hub.
        examples = os.path.join(t3_common.ROOT, "crates", "vtium", "install", "examples")
        with open(os.path.join(examples, "71-vtium-local.rules")) as f:
            rule = next(l for l in f if "VTIUM_HEAD" in l and not l.startswith("#"))
        port = re.search(r'ENV\{ID_PATH\}=="([^"*]+)\*"', rule).group(1)
        self.assertEqual(port, "pci-0000:15:00.0-usb-0:3.2")
        self.assertIn("usb-kbd,id=kbd32,bus=%s,port=3.2" % t3_devices.USB_BUS, t3_devices.USB)
        self.assertIn("usb-hub,id=hub3,bus=%s,port=3" % t3_devices.USB_BUS, t3_devices.USB)
        self.assertIn(port + ":", "pci-0000:15:00.0" + t3_devices.PANEL_PORT)
        self.assertEqual(t3_devices.HOT_NAME, "pci-0000:15:00.0-usb-0:%s:1.0-event-kbd"
                         % t3_devices.HOT_PORT)
        # udev's own prefix, which its 60-evdev.rules looks up; the token's
        # entry is the one guest/setup changes to the PS/2 keyboard
        with open(os.path.join(examples, "vtium.hwdb")) as f:
            entries = [l.strip() for l in f if not l.startswith(("#", " ")) and l.strip()]
        self.assertEqual(entries, ["evdev:input:b0003vBBBBp0001*", "evdev:input:b0003vAAAAp0002*"])
        with open(os.path.join(t3_common.GUEST, "setup")) as f:
            setup = f.read()
        self.assertIn("s/^evdev:input:b0003vBBBBp0001\\*$/evdev:input:b0011v0001p0001*/", setup)

    def test_the_examples_are_installed_as_documentation(self):
        # make install-tree puts both under /usr/share/doc/vtium/examples;
        # that the tree holds nothing where udev reads is t3_impl.tree's
        # check, on the tree every run builds (ImplementationTest).
        r = subprocess.run(["make", "-n", "--no-print-directory", "install-tree", "DESTDIR=/D"],
                           cwd=t3_common.ROOT, capture_output=True, text=True, check=True)
        lines = [l for l in r.stdout.splitlines() if l.startswith(("install ", "tic "))]
        self.assertIn("install -Dm644 -t /D/usr/share/doc/vtium/examples "
                      "crates/vtium/install/examples/71-vtium-local.rules "
                      "crates/vtium/install/examples/vtium.hwdb", lines)

    def test_the_tree_stages_the_frits_and_the_gallery_with_images(self):
        # make install-tree stages what make install does (ADR-1500 D8): the
        # frits, which change nothing until a look names one, and with images
        # the gallery tool. It stages no head file: the heads are sections
        # of vtium.conf, whose example the tree holds (ADR-1403 D6).
        def make_n(*args):
            r = subprocess.run(["make", "-n", "--no-print-directory", "install-tree", "DESTDIR=/D", *args],
                               cwd=t3_common.ROOT, capture_output=True, text=True, check=True)
            return r.stdout.splitlines()
        lines = make_n()
        frits = "data/font-sets"
        self.assertIn(f"install -Dm644 -t /D/etc/vtium/fonts/console {frits}/console/terminus.vtfrit "
                      f"{frits}/console/cullet-mono.vtfrit && "
                      f"install -Dm644 -t /D/etc/vtium/fonts/code {frits}/code/jetbrains-mono.vtfrit && "
                      f"install -Dm644 -t /D/etc/vtium/fonts/small {frits}/small/unifont-icons.vtfrit "
                      f"{frits}/small/unscii-icons.vtfrit && "
                      f"install -Dm644 -t /D/etc/vtium/fonts/layers {frits}/layers/nerd-symbols.vtlayer "
                      f"{frits}/layers/nerd-symbols-small.vtlayer {frits}/layers/noto-emoji.vtlayer "
                      f"{frits}/layers/noto-emoji-small.vtlayer {frits}/layers/unifont.vtlayer", lines)
        self.assertFalse([l for l in lines if "heads.conf" in l], lines)
        self.assertIn("install -Dm644 crates/vtium-settings/templates/vtium.conf.example "
                      "/D/etc/vtium/vtium.conf.example", lines)
        self.assertFalse([l for l in lines if "vtium-gallery" in l], lines)
        self.assertIn("install -Dm755 tools/gallery/gallery /D/usr/bin/vtium-gallery", make_n("FEATURES=images"))

    def test_the_tree_installs_the_license_and_the_notices(self):
        # make install-tree installs LICENSE, COPYING and the three license
        # texts COPYING points to in vtium's license directory, as make
        # install does for a package. COPYING holds the notices for what
        # vtium builds in, such as Unicode's data tables, whose license asks
        # that its notice go with every copy, and Unifont, whose license, the
        # SIL Open Font License, asks that its text go with the font. The
        # font helper builds in tiny-skia, whose BSD-3-Clause license asks
        # that its text go with the binary. The license text of each color
        # scheme's family goes in its palettes folder (ADR-1205 D10).
        r = subprocess.run(["make", "-n", "--no-print-directory", "install-tree", "DESTDIR=/D"],
                           cwd=t3_common.ROOT, capture_output=True, text=True, check=True)
        lines = [l for l in r.stdout.splitlines() if "/D/usr/share/licenses" in l]
        notices = sorted(os.listdir(os.path.join(t3_common.ROOT, "tools", "cullet-mono", "notices")))
        self.assertEqual(lines, ["install -Dm644 -t /D/usr/share/licenses/vtium/cullet-mono "
                                 + " ".join(f"tools/cullet-mono/notices/{n}" for n in notices),
                                 "install -Dm644 -t /D/usr/share/licenses/vtium/palettes "
                                 + " ".join(f"crates/vtium/install/palettes/licenses/{n}-LICENSE"
                                            for n in ("catppuccin", "dracula", "gruvbox", "tokyo-night")),
                                 "install -Dm644 -t /D/usr/share/licenses/vtium LICENSE COPYING "
                                 "crates/vtium-font/data/OFL-1.1.txt "
                                 "crates/vtium-term/gen-color-names/src/rgb-license.txt "
                                 "crates/vtium-font-helper/licenses/tiny-skia-LICENSE"])

    def test_the_tree_installs_vtiums_own_units(self):
        # make install-tree generates vtium@.service and vtium-getty@.service
        # with the generator and the changes make install uses (ADR-1500
        # D3), with the console at /usr/bin/vtium, and installs no unit
        # under kmscon's names.
        def make_n(target, *args):
            r = subprocess.run(["make", "-n", "--no-print-directory", target, *args],
                               cwd=t3_common.ROOT, capture_output=True, text=True, check=True)
            return r.stdout.splitlines()
        tree = make_n("install-tree", "DESTDIR=/D")
        units = [l for l in tree if "tools/vt/units.sh" in l]
        self.assertEqual(units, ["tools/vt/units.sh --name vtium --exec /usr/bin/vtium "
                                 "--by 'make install-tree' --conflicts 'kmsconvt@%i.service' "
                                 "/D/usr/lib/systemd/system"])
        package = [l for l in make_n("install", "DESTDIR=/D", "PREFIX=/usr")
                   if "tools/vt/units.sh" in l]
        self.assertEqual([l.replace("'make install'", "'make install-tree'") for l in package],
                         units)
        self.assertFalse([l for l in tree if "kmsconvt@.service" in l
                          or "kmsconvt-getty@" in l], tree)
        self.assertEqual(t3_impl.VT_UNIT, "usr/lib/systemd/system/vtium@.service")

    def test_the_guest_gives_vtium_its_vts_with_vtium_console(self):
        # The run's setup links the template back to the getty, as Arch's
        # systemd package has it, then gives vtium every VT as a user does,
        # with vtium console enable --direct --all, or --seat --all for a
        # variant in seat mode or seat-split, and fails the install when
        # that fails. vtium console chooses the split's seat unit on a tree
        # built with split, so for seat-split setup checks that the template
        # names that unit, and for seat it links the template and each VT's
        # link back to vtium-seat@.service. No vtium unit is named for
        # kmscon.
        with open(os.path.join(t3_common.GUEST, "setup")) as f:
            setup = f.read()
        enable = 'vtium console enable --"$console_mode" --all'
        getty = ("ln -sfn /usr/lib/systemd/system/getty@.service "
                 "/etc/systemd/system/autovt@.service\n")
        self.assertIn(getty, setup)
        self.assertLess(setup.index(getty), setup.index(enable))
        self.assertIn("console_mode=${mode%-split}\n", setup)
        self.assertIn("if ! out=$(" + enable + " 2>&1); then\n"
                      "    printf 'TIER3-INSTALL-FAIL vtium console enable --%s --all: %s\\n' "
                      "\"$console_mode\" \"$out\" > /dev/ttyS0\n    exit 1\nfi\n", setup)
        chose = ('if [ "$(readlink /etc/systemd/system/autovt@.service)" != '
                 '/usr/lib/systemd/system/vtium-seat-split@.service ]; then\n')
        self.assertLess(setup.index(enable), setup.index(chose))
        back = ("ln -sfn /usr/lib/systemd/system/vtium-seat@.service "
                "/etc/systemd/system/autovt@.service\n")
        self.assertLess(setup.index(enable), setup.index(back))
        self.assertIn('if [ "$mode" = seat ] && '
                      '[ -f /usr/lib/systemd/system/vtium-seat-split@.service ]; then\n', setup)
        self.assertNotIn("ln -sfn /usr/lib/systemd/system/vtium-seat-split@.service", setup)
        self.assertIn('[ "$mode" != seat-split ] || unit=vtium-seat-split@.service\n', setup)
        self.assertLess(setup.index("tar -xpf"), setup.index(enable))
        self.assertIn("mode=direct\n", setup)
        self.assertIn('[ "$mode" != seat ] || unit=vtium-seat@.service\n', setup)
        self.assertIn("/etc/systemd/system/$unit.d/tier3.conf", setup)
        self.assertFalse([l for l in setup.splitlines()
                          if "kmsconvt" in l and not l.lstrip().startswith("#")])

    def test_keyboard_hotplug_helpers(self):
        self.assertEqual(t3_devices.key_events(["shift", "a"], True),
                         [{"type": "key", "data": {"down": True,
                                                   "key": {"type": "qcode", "data": "shift"}}},
                          {"type": "key", "data": {"down": True,
                                                   "key": {"type": "qcode", "data": "a"}}}])
        self.assertEqual(t3_devices.listed(["T3-KBD a-event-kbd /dev/input/event2",
                                            "T3-RSS x 1", "T3-KBD b /dev/input/event1"]),
                         {"a-event-kbd": "/dev/input/event2", "b": "/dev/input/event1"})
        self.assertEqual(t3_devices.i8042(["T3-KBD a /dev/input/event1", "T3-I8042 41"]), 41)
        self.assertIsNone(t3_devices.i8042(["T3-I8042 "]))
        m = t3_devices.KEYBOARD_LINE.search(
            "[ 6.4] vtium[411]: input: using /dev/input/event6 [QEMU QEMU USB Keyboard] as "
            "keyboard\n")
        self.assertEqual(m.groups(), ("/dev/input/event6", "QEMU QEMU USB Keyboard"))
        self.assertIsNone(t3_devices.KEYBOARD_LINE.search(
            "input: using /dev/input/event4 [VirtualPS/2 VMware VMMouse] as Virtual mouse"))
        # vtium names the vendor and product ids a device reports after its name.
        m = t3_devices.KEYBOARD_LINE.search(
            "[ 7.3] vtium[556]: input: using /dev/input/event2 [QEMU QEMU USB Keyboard] "
            "0627:0001 as keyboard\n")
        self.assertEqual(m.groups(), ("/dev/input/event2", "QEMU QEMU USB Keyboard"))
        self.assertIsNone(t3_devices.KEYBOARD_LINE.search(
            "input: using /dev/input/event4 [VirtualPS/2 VMware VMMouse] 0002:0013 as "
            "Virtual mouse"))

    # The guest's account of each keyboard-hotplug run (screens/keyboard-hotplug.sh).
    PS2 = "T3-KBD platform-i8042-serio-0-event-kbd /dev/input/event1"
    HOT = "T3-KBD %s /dev/input/event6" % t3_devices.HOT_NAME

    def hotplug(self, control=(40, 52), plugged=(HOT, 60), typed=(HOT, 60),
                pulled=(None, 72), took=("/dev/input/event6",)):
        run = lambda kbd, n: [self.PS2] + ([kbd] if kbd else []) + ["T3-I8042 %d" % n,
                                                                    "T3-DONE keyboard-hotplug"]
        return t3_devices.judge_hotplug([run(None, n) for n in control], run(*plugged),
                                        run(*typed), run(*pulled), list(took))

    def test_keyboard_hotplug(self):
        self.assertIsNone(self.hotplug())
        wrong = {
            # the console's keys never reached the PS/2 keyboard
            "no control": (dict(control=(40, 40)), "typing on the PS/2 keyboard did not raise "
                           "its interrupt count (40, then 40)"),
            # the keys sent to the plugged-in keyboard's console came from the PS/2 one
            "typed on the console": (dict(typed=(self.HOT, 64)), "typing on the plugged-in keyboard "
                                     "moved the PS/2 keyboard's interrupt count from 60 to 64"),
            "not listed": (dict(plugged=(None, 60)), "plugged in, the guest lists"),
            # vtium logged another keyboard after the plug, not the new one
            "another node": (dict(took=("/dev/input/event1",)), "vtium took /dev/input/event1 "
                             "after the plug, not /dev/input/event6"),
            "nothing taken": (dict(took=()), "vtium took no keyboard after the plug"),
            "still listed": (dict(pulled=(self.HOT, 72)), "pulled out, the guest still lists"),
        }
        for name, (change, why) in wrong.items():
            with self.subTest(name):
                got = self.hotplug(**change)
                self.assertIsNotNone(got)
                self.assertTrue(got.startswith(why), got)


# Jobs the guest's boot leaves queued for good, and its timers
# (guest/t3-agent).
BOOT_JOBS = ["systemd-time-wait-sync.service", "multi-user.target"]
BOOT_TIMERS = ["systemd-tmpfiles-clean.timer"]


def agent_state(vtium=("active", "success"), fallback=("inactive", "success", "no", 0),
                getty="inactive", queued=(), marker=True, tty2="", logins=0, fg=2, i8042=15,
                pid=(410, 3.0), gettys=(), timers=(), sessions=(("1", "tty1"),),
                journal=("started",), restarts=0, systemd=262):
    """The agent's answer to `state` (guest/t3-agent), as lines. `gettys`
    gives a getty unit's (left inactive at, restarts) in place of (0, 0),
    or None for no reading of it; `journal` gives the words systemd logged
    of vtium's unit and its fallback, or None for no journal line."""
    readings = dict({u: (0, 0) for u in t3_heads.GETTY_UNITS}, **dict(gettys))
    lines = (["systemd %d" % systemd] if systemd else []) + [
             "unit vtium@tty2.service %s %s yes 6418546" % vtium,
             "restarts vtium@tty2.service running %d" % restarts,
             *(["journal " + " ".join(journal)] if journal is not None else []),
             "unit vtium-getty@tty2.service %s %s %s %d" % fallback,
             "unit getty@tty2.service %s success no 0" % getty,
             *("getty %s %d %d" % (u, *r) for u, r in readings.items() if r is not None),
             *("job %s start waiting" % u for u in BOOT_JOBS + list(queued)),
             *("timer %s waiting" % t for t in BOOT_TIMERS + list(timers)),
             *("session %s %s" % s for s in sessions),
             "marker %s" % ("yes" if marker else "no"), "tty2 %s" % tty2,
             "logins %d" % logins, "fgconsole %d" % fg, "i8042 %d" % i8042]
    return lines + (["vtium %d %.1f" % pid] if pid else [])


class HeadsTest(unittest.TestCase):
    """The head-file variants (t3_heads.py): their machines and cases, the
    disc that carries the head file and the agent, the agent's answers and
    each check's verdict on them, both ways."""

    CASES = {
        "heads-two-heads": ["cjk", "vt-switch", "vt-restore", "two-heads"],
        "heads-partly-open": ["partly-notice", "cjk", "vt-switch", "vt-restore",
                              "getty-fallback", "start-limit"],
        "heads-closed-broken": ["panic", "no-login", "getty-fallback", "start-limit"],
        "heads-policy-typo": ["policy-panic", "policy-line", "no-login", "getty-fallback"],
        "heads-closed-unmatched": ["no-login", "getty-fallback"],
        "heads-off": ["no-login", "getty-fallback"],
        "heads-kiosk": ["cjk", "kiosk"],
        "heads-closed-nodisplay": ["display-held", "getty-fallback"],
        "heads-open-nodisplay": ["display-exit"],
        "heads-open-away": ["display-away"],
        "heads-survive": ["session-survives"],
    }

    def test_variants(self):
        self.assertEqual(t3_scenario.HEAD_VARIANTS, list(self.CASES))
        for name, want in self.CASES.items():
            with self.subTest(name):
                v = t3_scenario.VARIANTS[name]
                self.assertEqual(t3_scenario.variant_cases(name), want)
                self.assertEqual((v["cpus"], v["memory_mb"]), (1, 512))
                self.assertIn(name, t3_scenario.baseline_cases())
                self.assertNotIn(name, t3_scenario.DEFAULT_VARIANTS)
                self.assertTrue(os.path.isfile(t3_heads.head_file(v)), v["heads"])
                with open(t3_heads.head_file(v)) as f:
                    text = f.read()
                if "policy_line" in v:
                    # a policy line vtium cannot read, alone among the
                    # file's policy lines, makes the file closed
                    self.assertEqual(v["policy"], "closed")
                    self.assertEqual(re.findall(r"(?mi)^\s*policy.*$", text),
                                     [v["policy_line"]])
                    self.assertNotRegex(v["policy_line"], r"^policy = (open|closed)\b")
                else:
                    self.assertRegex(text, r"(?m)^policy = %s\b" % v["policy"])
                # every check that fails vtium names its failures, each known
                if "getty-fallback" in want:
                    self.assertTrue(set(v["failures"]) <= set(t3_heads.FAILURES))
                # a console that gives no login is read through the agent
                if not v.get("login", True) or "getty-fallback" in want:
                    self.assertTrue(v["agent"])
        # the no-display guests have no display device and wait 5 s
        for name in ("heads-closed-nodisplay", "heads-open-nodisplay"):
            v = t3_scenario.VARIANTS[name]
            self.assertIsNone(v["device"])
            self.assertIsNone(v["renderer"])
            self.assertEqual(t3_heads.display_wait(v), 5)
        self.assertEqual(t3_scenario.VARIANTS["heads-open-nodisplay"]["heads"],
                         "docs/heads/default.conf")
        # the display-away guest has no display device either, so vtium's
        # first frame never comes, and waits 15 s under the shipped open file
        away = t3_scenario.VARIANTS["heads-open-away"]
        self.assertIsNone(away["device"])
        self.assertIsNone(away["renderer"])
        self.assertEqual(t3_heads.display_wait(away), 15)
        self.assertEqual((away["heads"], away["policy"]), ("docs/heads/default.conf", "open"))
        self.assertEqual(t3_scenario.VARIANTS["heads-off"]["heads"], "docs/heads/off.conf")

    def test_every_check_runs(self):
        # run_checks runs each check a variant names from CHECK_RUNS, so a
        # check missing there would end the variant's run in the VM
        for name, v in t3_scenario.VARIANTS.items():
            with self.subTest(name):
                self.assertLessEqual(set(v.get("checks", [])), set(t3_scenario.CHECK_RUNS))

    def test_policy_line(self):
        # The console's log shows the vtium.conf whose policy line vtium
        # cannot read as closed and broken: that line's error with the
        # installed file's path and the line's number in the whole file the
        # guest holds, and no outcome that runs any of the file.
        v = t3_scenario.VARIANTS["heads-policy-typo"]
        lines = t3_heads.guest_conf(v).splitlines()
        # the variant's configuration comes first, so the head file's policy
        # line is line 18 of the guest's vtium.conf, not line 9 of its own,
        # below the line of a version vtium does not know
        self.assertEqual(lines[16:18], ["version = 2", "policy = opne"])
        logged = ("[    9.1] vtium[502]: /etc/vtium/vtium.conf:18: `policy` cannot be "
                  "\"opne\", so vtium cannot read this line and counts the file as closed "
                  "and broken.\n"
                  "[    9.1] vtium[502]: /etc/vtium/vtium.conf:17: vtium knows only "
                  "`version = 1`, not version \"2\".\n"
                  "[    9.2] vtium[502]: vtium.conf has errors and counts as closed: all input is off.\n")
        self.assertIsNone(t3_heads.judge_policy_line(logged, lines, v["policy_line"]))
        # the error names another line, another file, or none is logged
        for wrong in (logged.replace("vtium.conf:18:", "vtium.conf:9:"),
                      logged.replace("cannot be \"opne\"", "cannot be \"open\""),
                      logged.replace("/etc/vtium/vtium.conf:18", "/etc/vtium/heads.conf:18"),
                      logged.replace("/etc/vtium/vtium.conf:18", "vtium.conf:18")):
            with self.subTest(wrong=wrong):
                self.assertRegex(t3_heads.judge_policy_line(wrong, lines, v["policy_line"]),
                                 "logged no error '/etc/vtium/vtium.conf:18: `policy` "
                                 "cannot be \"opne\"'")
        # the file run, partly broken under either policy, or the shipped
        # default in its place
        self.assertEqual(t3_heads.RUN_LINES, ("vtium.conf contains errors. vtium is using only the valid parts of the file.",
                                              "vtium.conf not used: running the built-in configuration."))
        for line in t3_heads.RUN_LINES:
            with self.subTest(line=line):
                self.assertRegex(t3_heads.judge_policy_line(
                    logged + "[    9.3] vtium[502]: %s\n" % line, lines, v["policy_line"]),
                    "an outcome that runs some of the file or the shipped default")
        with self.assertRaisesRegex(ValueError, "holds no line"):
            t3_heads.judge_policy_line(logged, lines, "policy = maybe")

    def test_broken_closed_is_tier_2s_file(self):
        # The guest's broken closed file is tier 2's BROKEN_CLOSED, so the
        # panic screen tier 3 captures reports the errors tier 2 draws, each
        # on its line of the guest's vtium.conf, below the variant's keys.
        with open(os.path.join(t3_common.ROOT, "tools", "tier2", "src", "notices.rs")) as f:
            m = re.search(r'const BROKEN_CLOSED: &str = "(.*)";', f.read())
        with open(os.path.join(t3_heads.HEADS, "broken-closed.conf")) as f:
            self.assertEqual(f.read(), m.group(1).replace("\\n", "\n"))

    def test_unmatched_leaves_its_display_off(self):
        # A valid closed file whose one head names a connector the card
        # lacks leaves the guest's display blank (ADR-1401 D3, D9): vtium
        # sets up no display and shows no first screen, and each vtium
        # started again must log that the display stays off.
        v = t3_scenario.VARIANTS["heads-closed-unmatched"]
        self.assertEqual((v["policy"], v["renderer"], v["off"]), ("closed", None, "Virtual-1"))
        self.assertNotIn("first", v)
        self.assertNotIn("No head has a connected display.", t3_heads.LINES.values())
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        vm = mock.Mock(serial=os.path.join(d.name, "serial.log"))
        old = ("[    7.7] vtium[774]: display Virtual-1 stays off: no rule in vtium.conf "
               "matches it. Add the rule `display connector:pci-0000:00:01.0/Virtual-1 -> "
               "desk` to send the display to a display group.\n")
        new = old.replace("[    7.7] vtium[774]", "[   23.1] vtium[1043]")
        with open(vm.serial, "w") as f:
            f.write(old + new)
        t3_heads.wait_off(v, vm, 774, 0, "kill")
        # the line of the vtium that was killed, or of another display, is
        # not the new vtium's
        for serial in (old, new.replace("Virtual-1", "Virtual-2"),
                       new.replace("no rule in vtium.conf matches it",
                                   "the rule on line 4 of vtium.conf sends it to off")):
            with self.subTest(serial=serial):
                with open(vm.serial, "w") as f:
                    f.write(serial)
                with mock.patch.object(t3_heads, "STATE_TIMEOUT", 0), \
                        mock.patch.object(t3_heads.time, "sleep"):
                    with self.assertRaisesRegex(RuntimeError, "the vtium started again after the "
                                                "kill did not log 'display Virtual-1 stays off"):
                        t3_heads.wait_off(v, vm, 774, 0, "kill")

    def test_the_panic_screens_have_a_baseline_for_each_build(self):
        # The panic screen shows the maintainer's drawing of Tux as ASCII
        # art in a console built without images and as a sprite in one
        # built with images (ADR-1401 D7). The head variants run on the
        # run's tree, so each panic case has one baseline for each build, and
        # the run's tree picks the one that judges it.
        self.assertEqual(t3_evaluate.BY_FEATURE, {"panic": "images", "policy-panic": "images"})
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        root = d.name
        for variant, case in (("heads-closed-broken", "panic"),
                              ("heads-policy-typo", "policy-panic")):
            with self.subTest(case):
                for features, name in (((), case), (["libseat", "logind"], case),
                                       (["images"], case + "+images"),
                                       (["gpu", "images"], case + "+images")):
                    self.assertEqual(t3_evaluate.baseline_for(variant, case, root, features),
                                     (os.path.join(root, variant, name + ".png"),
                                      os.path.join(root, variant, name + ".tol")))
        # a screen BY_FEATURE does not name keeps its one baseline
        self.assertEqual(t3_evaluate.baseline_for("heads-partly-open", "partly-notice", root,
                                                ["images"])[0],
                         os.path.join(root, "heads-partly-open", "partly-notice.png"))
        # both baselines are ones a case compares with, and no other feature's
        cases = {"heads-closed-broken": t3_scenario.variant_cases("heads-closed-broken")}
        os.makedirs(os.path.join(root, "heads-closed-broken"))
        for name in ("panic", "panic+images", "panic+gpu"):
            t3img.write_png(os.path.join(root, "heads-closed-broken", name + ".png"),
                            t3img.Image(8, 8, bytes(8 * 8 * 3)))
        self.assertEqual(t3_evaluate.check_baselines(cases, root), [
            "%s is a baseline no case draws"
            % t3_common.rel(os.path.join(root, "heads-closed-broken", "panic+gpu.png"))])
        # a capture is judged by the baseline of its tree's build
        t3img.write_png(os.path.join(root, "heads-closed-broken", "panic+images.png"),
                        t3img.Image(8, 8, bytes([200]) + bytes(8 * 8 * 3 - 1)))
        cap = os.path.join(root, "cap.png")
        t3img.write_png(cap, t3img.Image(8, 8, bytes([200]) + bytes(8 * 8 * 3 - 1)))
        with mock.patch.object(t3_evaluate, "RUNDIR", os.path.join(root, "run")), \
                mock.patch.object(t3_evaluate, "UNAPPROVED", {}):
            sprite = t3_evaluate.evaluate("heads-closed-broken", "panic", cap, {}, LOG, root,
                                          features=["images"])
            ascii_art = t3_evaluate.evaluate("heads-closed-broken", "panic", cap, {}, LOG, root)
        self.assertEqual((sprite["status"], sprite["baseline"]),
                         ("pass", t3_common.rel(os.path.join(root, "heads-closed-broken",
                                                             "panic+images.png"))))
        self.assertEqual((ascii_art["status"], ascii_art["baseline"]),
                         ("fail", t3_common.rel(os.path.join(root, "heads-closed-broken",
                                                             "panic.png"))))
        # the run's tree reaches the evaluation, a failed variant's included
        entries = t3_scenario.failed_variant("heads-closed-broken", "x", LOG, ["images"])[0]
        self.assertEqual(entries[0]["baseline"],
                         t3_common.rel(os.path.join(t3_evaluate.BASELINES, "heads-closed-broken",
                                                    "panic+images.png")))

    def test_first_screens_and_checks_are_described(self):
        for name in t3_scenario.HEAD_VARIANTS:
            for case in t3_scenario.variant_cases(name):
                with self.subTest(case=case):
                    caption, _ = t3_evaluate.describe(case)
                    self.assertTrue(caption)
        for case in t3_heads.CHECKS:
            self.assertEqual(t3_evaluate.baseline_for("heads-off", case), (None, None))
        for case in t3_heads.FIRST:
            self.assertIn(case, t3_heads.LINES)
            self.assertEqual(t3_evaluate.baseline_for("heads-closed-broken", case,
                                                    t3_evaluate.BASELINES)[0],
                             os.path.join(t3_evaluate.BASELINES, "heads-closed-broken",
                                          case + ".png"))

    def test_disc(self):
        # The disc carries one vtium.conf, the variant's configuration with
        # its head file below it, and the agent with its unit; guest/setup
        # installs the file as root's and the agent, and no head file of its
        # own (ADR-1403 D6).
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        tree = os.path.join(d.name, "tree")
        write_tree(tree, ImplementationTest.TREE)
        impl = t3_impl.tree(tree, os.path.join(d.name, "out", "tree.tar"))
        impl["fonts"] = os.path.join(d.name, "fonts")
        os.makedirs(impl["fonts"])
        disc = os.path.join(d.name, "disc")
        with mock.patch.object(t3_scenario, "make_iso"):
            t3_scenario.build_disc("heads-closed-broken", d.name, impl)
            self.assertTrue({"vtium.conf", "t3-agent", "t3-agent.service"}
                            <= set(os.listdir(disc)))
            self.assertNotIn("heads.conf", os.listdir(disc))
            v = t3_scenario.VARIANTS["heads-closed-broken"]
            with open(os.path.join(disc, "vtium.conf")) as f, \
                    open(os.path.join(t3_common.GUEST, v["conf"])) as g, \
                    open(os.path.join(t3_heads.HEADS, "broken-closed.conf")) as h:
                self.assertEqual(f.read(), g.read() + h.read())
            # vtium's own keys stay above the first section
            with open(os.path.join(disc, "vtium.conf")) as f:
                lines = f.read().splitlines()
            first = next(i for i, l in enumerate(lines) if l.startswith("["))
            self.assertIn("font-engine=psf", lines[:first])
            self.assertEqual(lines[first - 2:first], ["version = 1", "policy = closed"])
            # a variant with no head file gets its configuration alone
            t3_scenario.build_disc("2d-640x480-psf16", d.name, impl)
            self.assertFalse({"heads.conf", "t3-agent"} & set(os.listdir(disc)))
            with open(os.path.join(disc, "vtium.conf")) as f, \
                    open(os.path.join(t3_common.GUEST, "vtium-small-8x16.conf")) as g:
                self.assertEqual(f.read(), g.read())
        with open(os.path.join(t3_common.GUEST, "setup")) as f:
            setup = f.read()
        self.assertIn('install -Dm644 -o root -g root "$disc"/vtium.conf /etc/vtium/vtium.conf\n',
                      setup)
        self.assertNotIn("heads.conf", setup)
        self.assertIn("systemctl start --no-block t3-agent.service", setup)
        # the units the agent reads are the ones the tree installs
        with open(os.path.join(t3_common.GUEST, "t3-agent")) as f:
            agent = f.read()
        # vtium's unit is the template link's: vtium@ in direct mode,
        # vtium-seat@ in seat mode.
        self.assertIn('units=("$vtium_unit" "vtium-getty@$vt.service" '
                      '"getty@$vt.service")', agent)
        self.assertIn("vtium_unit=vtium@$vt.service\n", agent)
        self.assertIn("*/vtium-seat@.service) vtium_unit=vtium-seat@$vt.service ;;\n", agent)
        self.assertIn("*/vtium-seat-split@.service) vtium_unit=vtium-seat-split@$vt.service ;;\n",
                      agent)
        self.assertEqual(t3_heads.unit({"units": {t3_heads.SEAT_UNIT: {"active": "active"}}},
                                       t3_heads.VTIUM_UNIT), {"active": "active"})
        self.assertEqual(t3_heads.unit({"units": {t3_heads.SEAT_SPLIT_UNIT: {"active": "active"}}},
                                       t3_heads.VTIUM_UNIT), {"active": "active"})
        self.assertIn("Started vtium in seat mode, split, on tty2.", t3_scenario.READY_LINES)
        self.assertEqual(t3_heads.unit({"units": {t3_heads.SEAT_UNIT: {"active": "active"}}},
                                       t3_heads.GETTY_UNIT), {})
        self.assertIn('gettys=("%s" "%s")' % tuple(u.replace("tty2", "$vt")
                                                   for u in t3_heads.GETTY_UNITS), agent)
        # the keyboard `watch` reads is the one the kiosk check plugs in
        self.assertIn("second=/dev/input/by-path/%s\n" % t3_heads.KIOSK_SECOND, agent)
        self.assertEqual((t3_heads.VTIUM_UNIT, t3_heads.FALLBACK_UNIT, t3_heads.GETTY_UNIT),
                         ("vtium@tty2.service", "vtium-getty@tty2.service",
                          "getty@tty2.service"))
        with open(os.path.join(t3_common.ROOT, "crates", "vtium", "install",
                               "vtium-getty@.service")) as f:
            self.assertIn("ConditionPathExists=!/run/vtium/%i.closed\n", f.read())

    def test_qemu_gets_the_agents_port_and_no_display(self):
        class Started(Exception):
            pass

        def popen(args, **kwargs):
            raise Started(args)

        with mock.patch.object(t3_qemu.subprocess, "Popen", popen), \
                tempfile.TemporaryDirectory() as d:
            with self.assertRaises(Started) as cm:
                t3_qemu.Qemu(d, [], None, lambda msg: None, agent=True)
            args = cm.exception.args[0]
            self.assertEqual(args[args.index("-vga") + 1], "none")
            self.assertNotIn("-device", args)
            serials = [args[i + 1] for i, a in enumerate(args) if a == "-serial"]
            sockets = os.path.dirname(args[args.index("-qmp") + 1][len("unix:"):].split(",")[0])
            self.assertEqual(serials[2],
                             "unix:%s,server=on,wait=off" % os.path.join(sockets, "ttyS2"))
            with self.assertRaises(Started) as cm:
                t3_qemu.Qemu(d, [], "virtio-vga", lambda msg: None)
            args = cm.exception.args[0]
            self.assertEqual(len([a for a in args if a == "-serial"]), 2)
            self.assertNotIn("-vga", args)

    def test_ask(self):
        # A request goes out numbered on the agent's socket, and its answer
        # is the lines of that number that come back on the socket, up to
        # its end line; another request's lines, and lines written
        # anywhere else, are not its answer.
        vm = t3_qemu.Qemu.__new__(t3_qemu.Qemu)
        vm.proc = mock.Mock(**{"poll.return_value": None})
        vm.asked, vm.agent_buf = 0, b""
        ours, theirs = socket.socketpair()
        self.addCleanup(ours.close)
        self.addCleanup(theirs.close)
        vm.agent_sock = ours
        theirs.sendall(b"T3-AGENT 9 marker no\nT3-AGENT-END 9\n")
        theirs.sendall(b"T3-AGENT 1 marker yes\nT3-AGENT 1 job x.service start running\n"
                       b"T3-AGENT-END 1\n")
        self.assertEqual(vm.ask("state"), ["marker yes", "job x.service start running"])
        self.assertEqual(theirs.recv(100), b"1 state\n")
        with self.assertRaises(RuntimeError):
            vm._ask("state", 1)

    def start_agent(self, cwd, env=None):
        """The agent on a pty in place of ttyS2, run in `cwd` with `env` added
        to the environment, and a function that sends it request N and
        returns its answer's lines."""
        import pty
        master, slave = pty.openpty()
        self.addCleanup(os.close, master)
        # held open here too, so the pty stays up until the agent opens it
        self.addCleanup(os.close, slave)
        agent = subprocess.Popen(["bash", os.path.join(t3_common.GUEST, "t3-agent")],
                                 cwd=cwd, stdin=subprocess.DEVNULL,
                                 env=dict(os.environ, T3_AGENT_PORT=os.ttyname(slave),
                                          **(env or {})))
        self.addCleanup(agent.wait)
        self.addCleanup(agent.kill)

        def ask(n, request, timeout=10):
            os.write(master, b"%d %s\n" % (n, request.encode()))
            buf = b""
            deadline = time.time() + timeout
            while ("T3-AGENT-END %d" % n).encode() not in buf:
                self.assertLess(time.time(), deadline, buf)
                buf += os.read(master, 4096)
            return [l.strip()[len("T3-AGENT %d " % n):] for l in buf.decode().splitlines()
                    if l.startswith("T3-AGENT %d " % n)]
        return ask

    def test_the_agent_prints_the_drm_state(self):
        # planes prints the kernel's DRM state from debugfs, each line kept
        # with its indent, below T3_AGENT_ROOT as in the guest; a guest with
        # no state file says so
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        dri = os.path.join(d.name, "sys", "kernel", "debug", "dri")
        os.makedirs(os.path.join(dri, "0"))
        state = "plane[31]: plane-0\n\tcrtc=crtc-0\n\tfb=40\n\t\tsize=64x64\n"
        with open(os.path.join(dri, "0", "state"), "w") as f:
            f.write(state)
        ask = self.start_agent(d.name, {"T3_AGENT_ROOT": d.name})
        self.assertEqual(ask(1, "planes"),
                         ["plane[31]: plane-0", "\tcrtc=crtc-0", "\tfb=40", "\t\tsize=64x64"])
        os.unlink(os.path.join(dri, "0", "state"))
        self.assertEqual(ask(2, "planes"),
                         ["no readable %s/*/state" % dri])

    def test_the_agent_refuses_every_other_request(self):
        # The agent on a pty in place of ttyS2: each request it does not
        # know, spelled even one character differently, is refused and runs
        # nothing.
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        ask = self.start_agent(d.name)
        requests = ["kill TERM", "kill KILL; touch pwned", "$(touch %s/pwned-sub)" % d.name,
                    "`touch %s/pwned-tick`" % d.name, "state ", "start now", "Start",
                    "hangup && touch pwned-and", "watch /dev/input/event0", "Watch",
                    "limit 99", "Limit", "reset-failed getty@tty2.service", "reset-failed;id",
                    "prelogin now", "Prelogin", "prelogin;id", "restart now", "Restart",
                    "restart;id", "ptys tty2", "Ptys", "ptys;id", "stop now", "Stop", "stop;id",
                    "vts 7", "Vts", "vts;id", "seat-wait 4", "Seat-wait", "seat-wait;id",
                    "seat-hold 8", "seat-hold;id", "Seat-hold", "seat-release",
                    "seat-stop now", "Seat-stop", "seat-stop;id", "seat-stop && touch pwned-stop",
                    "chvt", "chvt 3", "chvt 12", "Chvt 1", "chvt 1;id", "chvt 2 now",
                    "chvt 1 && touch pwned-chvt", "chvt $(touch %s/pwned-chvt)" % d.name,
                    "bare now", "Bare", "bare;id", "bare && touch pwned-bare",
                    "planes now", "Planes", "planes;id", "planes && touch pwned-planes",
                    "apply-root now", "Apply-root", "apply-root;id", "apply-root /tmp/x",
                    "apply-root && touch pwned-apply", "sessions now", "Sessions",
                    "sessions;id", "session-reach 1", "session-reach;id", "Session-reach",
                    "session-restart 9", "session-restart;id",
                    "session-restart && touch pwned-restart"]
        for n, request in enumerate(requests, 1):
            with self.subTest(request):
                self.assertEqual(ask(n, request), ["refused %s" % request.strip()])
        self.assertEqual(os.listdir(d.name), [])

    # A vtium unit of Type=notify for the agent's limit request, as a fake
    # systemctl on PATH: each vtium the unit starts has its PID from its
    # fork, and the unit turns active, as systemd counts the start, only
    # from the fourth time the agent reads MainPID. The agent's kill reaches
    # the fake as `systemctl t3-kill`, which records each PID killed and the
    # unit's state then; after the sixth kill the unit is failed on its
    # start limit, and refuses a start.
    FAKE_SYSTEMCTL = """#!/bin/bash
d=$T3_FAKE_UNIT
read -r pid state polls kills < "$d/unit"
case "$1 $2 $3" in
"show -P MainPID")
    polls=$((polls + 1))
    if [ "$state" = activating ] && [ "$polls" -gt 3 ]; then state=active; fi
    echo "$pid $state $polls $kills" > "$d/unit"
    if [ "$state" = failed ]; then echo 0; else echo "$pid"; fi ;;
"show -P ActiveState") echo "$state" ;;
"show -P SubState")
    case $state in activating) echo start ;; active) echo running ;; *) echo failed ;; esac ;;
"show -P Result")
    if [ "$state" = failed ]; then echo start-limit-hit; else echo success; fi ;;
"start "*) [ "$state" != failed ] ;;
"t3-kill -s KILL")
    echo "$4 $state" >> "$d/kills"
    kills=$((kills + 1))
    if [ "$kills" -ge 6 ]; then state=failed; else pid=$((pid + 1)); state=activating; polls=0; fi
    echo "$pid $state $polls $kills" > "$d/unit" ;;
*) echo "fake systemctl: $*" >&2; exit 1 ;;
esac
"""

    def test_the_agent_kills_each_vtium_once_its_unit_is_active(self):
        # vtium's unit is Type=notify, so systemd counts a start, and logs
        # "Started vtium on tty2.", only once vtium has sent READY=1, while
        # MainPID names vtium from its fork. A kill before the unit is
        # active fails a start systemd never logged, so the agent waits for
        # the unit to be active before each kill.
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        bin_dir, unit = os.path.join(d.name, "bin"), os.path.join(d.name, "unit")
        os.makedirs(bin_dir)
        os.makedirs(unit)
        with open(os.path.join(bin_dir, "systemctl"), "w") as f:
            f.write(self.FAKE_SYSTEMCTL)
        os.chmod(os.path.join(bin_dir, "systemctl"), 0o755)
        with open(os.path.join(unit, "unit"), "w") as f:
            f.write("1001 activating 0 0\n")
        ask = self.start_agent(d.name, {
            "PATH": bin_dir + os.pathsep + os.environ["PATH"], "T3_FAKE_UNIT": unit,
            "T3_AGENT_TEMPLATE": os.path.join(d.name, "none"),
            # bash takes an exported function before its builtin kill
            "BASH_FUNC_kill%%": '() { systemctl t3-kill "$@"; }'})
        self.assertEqual(ask(1, "limit", timeout=60),
                         ["sent KILL to %d" % pid for pid in range(1001, 1007)]
                         + ["stopped failed failed start-limit-hit after 6 kills",
                            "start refused"])
        with open(os.path.join(unit, "kills")) as f:
            self.assertEqual(f.read().splitlines(),
                             ["%d active" % pid for pid in range(1001, 1007)])

    def test_the_boot_claim_is_judged_both_ways(self):
        # The agent's answer to vts on a guest where vtium holds VTs 1 to 6
        # from each VT's own unit, and logind holds VT 6 too.
        good = []
        for n in range(1, 7):
            good += ["vt %d %d vtium 9%d00 vtium@tty%d.service" % (n, 400 + n, n, n),
                     "unit %d vtium@tty%d.service active" % (n, n),
                     "unit %d vtium-seat@tty%d.service inactive" % (n, n)]
        good += ["vt 6 300 systemd-logind 7000 systemd-logind.service", "next-available 7"]
        held, units, free = t3_seat.parse_vts(good)
        self.assertEqual(held[6], [(406, "vtium", 9600, "vtium@tty6.service"),
                                   (300, "systemd-logind", 7000, "systemd-logind.service")])
        self.assertEqual(units[3], {"vtium@tty3.service": "active",
                                    "vtium-seat@tty3.service": "inactive"})
        self.assertEqual(free, 7)
        self.assertIsNone(t3_seat.boot_claim_verdict(held, units, free))

        def judged(lines):
            return t3_seat.boot_claim_verdict(*t3_seat.parse_vts(lines))
        # VT 2 under the template link alone: nothing holds it until a
        # switch, and the kernel offers it to a display manager.
        alone = [l for l in good if not l.startswith("vt 2 ")]
        alone[-1] = "next-available 2"
        self.assertEqual(judged(alone), "no vtium of its own active unit holds VT 2 open: VT 2: nothing")
        # logind's hold of VT 6 is no vtium's.
        six = [l for l in good if not l.startswith("vt 6 406 ")]
        self.assertEqual(judged(six), "no vtium of its own active unit holds VT 6 open: "
                                      "VT 6: systemd-logind 300 in systemd-logind.service")
        # A vtium of another unit, such as one a test ran by hand, is not
        # VT 3's claim.
        other = [l.replace("vtium@tty3.service", "run-u7.service") if l.startswith("vt 3 ") else l
                 for l in good]
        self.assertEqual(judged(other), "no vtium of its own active unit holds VT 3 open: "
                                        "VT 3: vtium 403 in run-u7.service")
        # A unit still activating, as one that never sent READY=1, holds
        # nothing yet.
        activating = [l.replace("vtium@tty4.service active", "vtium@tty4.service activating")
                      for l in good]
        self.assertIn("VT 4", judged(activating))
        # One vtium holding two VTs open is no claim of each.
        shared = [l.replace("vt 5 405 vtium", "vt 5 404 vtium") for l in good]
        self.assertEqual(judged(shared), "one vtium holds several VTs open: 401 402 403 404 404 406")
        unknown = good[:-1] + ["next-available fgconsole: command not found"]
        self.assertEqual(judged(unknown), "the first free VT is None, not VT 7")
        # vtium's log line once it has set up a display, as vtium 948 logged
        # it on tier 3.
        self.assertIn(t3_seat.DISPLAY_LINE % 948,
                      "[ 10.9] vtium[948]: Display Virtual-1 with backend [drm2d] text renderer [cpu]")
        v = t3_scenario.VARIANTS["boot-claim"]
        self.assertEqual(t3_scenario.variant_cases("boot-claim"), ["boot-claim"])
        self.assertIn("boot-claim", t3_scenario.SEAT_VARIANTS)
        self.assertTrue(v["agent"] and v["soft_reboot"])
        self.assertFalse(v["first_switch"])
        self.assertNotIn("mode", v)
        self.assertIs(t3_scenario.CHECK_RUNS["boot-claim"], t3_seat.check_boot_claim)
        self.assertIn("boot-claim", t3_seat.CHECKS)

    def test_the_session_survives_judged_both_ways(self):
        prompt = "pty 701 pts/1 80x30 login"
        before = t3_heads.parse_ptys(["pty 700 pts/0 80x30 bash", prompt, "masters 410 2"])
        good = t3_heads.parse_ptys(["pty 700 pts/0 80x30 bash", prompt, "masters 512 2"])
        self.assertEqual(t3_heads.shell_of(before), 700)
        self.assertIsNone(t3_heads.judge_survived(before, good, 512, True))
        for after, vtium, took, why in (
                (good, 512, False, "did not log"),
                (t3_heads.parse_ptys([prompt, "masters 512 1"]), 512, True, "shell 700 is gone"),
                (t3_heads.parse_ptys(["pty 700 pts/0 80x30 bash", "masters 512 1"]), 512, True,
                 "login prompt 701 is gone"),
                (t3_heads.parse_ptys(["pty 700 pts/2 80x30 bash", prompt, "masters 512 1"]), 512,
                 True, "not pts/0"),
                (t3_heads.parse_ptys(["pty 700 pts/0 10x5 bash", prompt, "masters 512 1"]), 512,
                 True, "not 80x30"),
                (t3_heads.parse_ptys(["pty 700 pts/0 80x30 bash", prompt, "masters 512 0"]), 512,
                 True, "holds no pty master"),
                (good, 513, True, "holds no pty master")):
            with self.subTest(why):
                self.assertIn(why, t3_heads.judge_survived(before, after, vtium, took))
        none = t3_heads.parse_ptys(["masters 410 0"])
        self.assertIn("no one shell", t3_heads.judge_survived(none, good, 512, True))
        self.assertEqual(t3_heads.parse_ptys(["answer restart 700"])["answers"],
                         {"restart": "700"})
        self.assertIsNone(t3_heads.judge_stopped(before, t3_heads.parse_ptys([])))
        self.assertIn("still run", t3_heads.judge_stopped(before, good))
        self.assertIn("still run", t3_heads.judge_stopped(
            before, t3_heads.parse_ptys([prompt])))

    def test_every_session_survives_judged_both_ways(self):
        one, two = "pty 700 pts/0 80x30 bash", "pty 702 pts/2 80x30 bash"
        prompt = "pty 701 pts/1 80x30 login"
        before = t3_heads.parse_ptys([one, prompt, two, "pty 703 pts/3 80x30 vim",
                                      "masters 410 3"])
        good = t3_heads.parse_ptys([one, prompt, two, "masters 512 3"])
        self.assertEqual(set(t3_heads.sessions_of(before)), {700, 701, 702})
        self.assertIsNone(t3_heads.judge_all_survived(before, good, 512, []))
        for start, after, vtium, missing, why in (
                (before, good, 512, [3], "console 3"),
                (t3_heads.parse_ptys([one, prompt, "masters 410 2"]), good, 512, [],
                 "fewer than two shells"),
                (before, t3_heads.parse_ptys([one, prompt, "masters 512 2"]), 512, [],
                 "bash 702 is gone"),
                (before, t3_heads.parse_ptys([one, two, "masters 512 2"]), 512, [],
                 "login 701 is gone"),
                (before, t3_heads.parse_ptys([one, prompt, "pty 702 pts/3 80x30 bash",
                                              "masters 512 3"]), 512, [], "not pts/2"),
                (before, t3_heads.parse_ptys([one, prompt, "pty 702 pts/2 40x10 bash",
                                              "masters 512 3"]), 512, [], "not 80x30"),
                (before, t3_heads.parse_ptys([one, prompt, two, "masters 512 2"]), 512, [],
                 "does not hold the 3 pty masters"),
                (before, good, 513, [], "does not hold")):
            with self.subTest(why):
                self.assertIn(why, t3_heads.judge_all_survived(start, after, vtium, missing))

    def test_parse_state(self):
        st = t3_heads.parse_state(agent_state(tty2="agetty", fallback=("inactive", "success",
                                                                       "yes", 99)))
        self.assertEqual(st["units"]["vtium-getty@tty2.service"],
                         {"active": "inactive", "result": "success", "condition": "yes",
                          "checked": 99})
        self.assertEqual((len(st["queued"]), st["marker"], st["tty2"], st["logins"], st["fgconsole"],
                          st["i8042"], st["vtium"]), (2, True, ["agetty"], 0, 2, 15, (410, 3.0)))
        self.assertTrue(t3_heads.getty_on_tty2(st))
        self.assertEqual(st["gettys"], {u: (0, 0) for u in t3_heads.GETTY_UNITS})
        self.assertEqual((st["timers"], st["sessions"]),
                         ({"systemd-tmpfiles-clean.timer": "waiting"}, {"1": "tty1"}))
        st = t3_heads.parse_state(["xhci 7", "kbd a-event-kbd", "kbd b-event-kbd", "keys 7",
                                   "session 3", "getty getty@tty2.service 4100200 1"])
        self.assertEqual((st["xhci"], st["kbds"], st["keys"], st["sessions"], st["gettys"]),
                         (7, ["a-event-kbd", "b-event-kbd"], 7, {"3": ""},
                          {"getty@tty2.service": (4100200, 1)}))
        # the version, the unit's sub-state and restarts beside its unit
        # line, and the journal's words in the order logged
        st = t3_heads.parse_state(agent_state(restarts=3, journal=(
            "started", "failed:signal", "skipped", "restart:1", "started")))
        self.assertEqual(st["systemd"], 262)
        self.assertEqual((st["units"]["vtium@tty2.service"]["active"],
                          st["units"]["vtium@tty2.service"]["sub"],
                          st["units"]["vtium@tty2.service"]["restarts"]),
                         ("active", "running", 3))
        self.assertEqual(st["journal"], ["started", "failed:signal", "skipped", "restart:1",
                                         "started"])
        self.assertEqual(t3_heads.parse_state(["journal"])["journal"], [])
        empty = t3_heads.parse_state([])
        self.assertEqual((empty["units"], empty["gettys"], empty["marker"], empty["keys"],
                          empty["vtium"], empty["systemd"], empty["journal"]),
                         ({}, {}, None, None, None, None, None))

    def test_no_login(self):
        before = t3_heads.parse_state(agent_state())
        after = t3_heads.parse_state(agent_state(i8042=29))
        self.assertIsNone(t3_heads.judge_no_login(before, after, True, False))
        wrong = {
            "keys never came": (dict(after=agent_state(i8042=15)), "the PS/2 keyboard's"),
            "vtium gone": (dict(after=agent_state(i8042=29, vtium=("failed", "signal"),
                                                  pid=None)), "vtium does not run on tty2"),
            "another VT": (dict(after=agent_state(i8042=29, fg=1)), "the VT shown is 1"),
            "no marker": (dict(after=agent_state(i8042=29, marker=False)),
                          "the closed policy's marker"),
            "a getty": (dict(after=agent_state(i8042=29, tty2="agetty")), "a getty runs"),
            "a login reported": (dict(logged_in=True), "a login reported itself"),
            "the screen moved": (dict(same=False), "the screen changed"),
            "a login program": (dict(after=agent_state(i8042=29, logins=1)), "1 login program"),
        }
        for name, (change, why) in wrong.items():
            with self.subTest(name):
                a = t3_heads.parse_state(change.get("after", agent_state(i8042=29)))
                got = t3_heads.judge_no_login(before, a, change.get("same", True),
                                              change.get("logged_in", False))
                self.assertIsNotNone(got)
                self.assertTrue(got.startswith(why), got)

    def test_fallback_under_closed(self):
        # Under closed each failure is logged with its result, the fallback
        # skips itself once, and systemd starts vtium again.
        before = t3_heads.parse_state(agent_state(fallback=("inactive", "success", "no", 50),
                                                  restarts=1, pid=(410, 3.0)))
        boot = list(before["journal"])
        for failure, result in (("kill", "signal"), ("crash", "core-dump"), ("crash", "signal"),
                                ("hangup", "exit-code")):
            for words in (["failed:" + result, "skipped", "restart:2", "started"],
                          ["failed:" + result, "restart:2", "skipped", "started"]):
                with self.subTest(failure, result=result, words=words):
                    after = t3_heads.parse_state(agent_state(
                        fallback=("inactive", "success", "no", 90), restarts=2,
                        pid=(700, 0.2), journal=boot + words))
                    self.assertTrue(t3_heads.restart_settled(after, before))
                    self.assertIsNone(t3_heads.judge_restart(failure, before, after))
        back = dict(fallback=("inactive", "success", "no", 90), restarts=2, pid=(700, 0.2),
                    journal=boot + ["failed:signal", "skipped", "restart:2", "started"])
        wrong = {
            # a unit with no Restart= stays failed
            "no restart": (dict(back, vtium=("failed", "signal"), pid=None,
                                journal=boot + ["failed:signal", "skipped"]),
                           "after the kill systemd logged failed:signal for vtium's unit, not "
                           "failed:signal restart:2 started"),
            "another result": (dict(back, journal=boot + ["failed:exit-code", "skipped",
                                                          "restart:2", "started"]),
                               "after the kill systemd logged failed:exit-code"),
            "the count": (dict(back, journal=boot + ["failed:signal", "skipped", "restart:1",
                                                     "started"]),
                          "after the kill systemd logged failed:signal restart:1 started"),
            "a getty": (dict(back, journal=boot + ["failed:signal", "fell-back", "stopped"],
                             vtium=("inactive", "success"), pid=None),
                        "after the kill the fallback started a getty"),
            "no skip": (dict(back, journal=boot + ["failed:signal", "restart:2", "started"]),
                        "after the kill the fallback skipped itself 0 times"),
            "two skips": (dict(back, journal=boot + ["failed:signal", "skipped", "skipped",
                                                     "restart:2", "started"]),
                          "after the kill the fallback skipped itself 2 times"),
            "journal moved": (dict(back, journal=["failed:signal", "skipped", "restart:2",
                                                  "started"]),
                              "the journal before the kill is not where"),
            # a getty's start still queued reads inactive until it runs
            "a job queued": (dict(back, queued=["t3-plant@tty2.service"]),
                             "after the kill systemd still has jobs queued: "
                             "t3-plant@tty2.service start waiting"),
            "not running": (dict(back, vtium=("activating", "success"), pid=None),
                            "after the kill vtium does not run on tty2"),
            "condition held": (dict(back, fallback=("inactive", "success", "yes", 90)),
                               "after the kill the fallback's condition held"),
            "marker gone": (dict(back, marker=False), "after the kill the closed policy's marker"),
            "a getty runs": (dict(back, getty="active", tty2="agetty"),
                             "after the kill a getty runs"),
            # a getty that failed, or started and ended between two reads
            "a getty failed": (dict(back, getty="failed"), "after the kill a getty runs"),
            "a getty came and went": (dict(back, gettys=[("getty@tty2.service", (9100000, 0))]),
                                      "after the kill getty@tty2.service started under the "
                                      "closed policy: it left its inactive state at 9.1 s"),
            "a serial getty": (dict(back, gettys=[("serial-getty@tty2.service", (0, 2))]),
                               "after the kill serial-getty@tty2.service started"),
            "no reading": (dict(back, gettys=[("getty@tty2.service", None)]),
                           "after the kill the agent gave no reading of getty@tty2.service"),
            "a session": (dict(back, sessions=[("1", "tty1"), ("4", "tty2")]),
                          "after the kill login session 4 is on tty2"),
            # a getty's start delayed by a timer waits in no job
            "a timer": (dict(back, timers=["run-u12.timer"]),
                        "after the kill a timer waits to start a unit: run-u12.timer"),
        }
        for name, (change, why) in wrong.items():
            with self.subTest(name):
                got = t3_heads.judge_restart("kill", before,
                                             t3_heads.parse_state(agent_state(**change)))
                self.assertIsNotNone(got)
                self.assertTrue(got.startswith(why), got)

    def test_a_failure_settles(self):
        # The wait after a failure ends once the fallback ran after it, no
        # new job is queued, and vtium's unit runs a new vtium it logged as
        # started, or waits to restart no longer; the boot's own jobs,
        # queued throughout, are no reason to wait.
        before = t3_heads.parse_state(agent_state())
        boot = list(before["journal"])

        def settled(**change):
            return t3_heads.restart_settled(t3_heads.parse_state(agent_state(**change)), before)

        self.assertTrue(settled(pid=(700, 0.2), journal=boot + ["failed:signal", "skipped",
                                                                "restart:1", "started"]))
        # still waiting out its 100 ms, or the new vtium not yet logged
        self.assertFalse(settled(vtium=("activating", "success"), pid=None,
                                 journal=boot + ["failed:signal", "skipped", "restart:1"]))
        self.assertFalse(settled(pid=(700, 0.2), journal=boot + ["failed:signal", "skipped",
                                                                 "restart:1"]))
        # the old vtium, before systemd saw it end
        self.assertFalse(settled(journal=boot))
        # the fallback not yet run
        self.assertFalse(settled(pid=(700, 0.2), journal=boot + ["failed:signal", "restart:1",
                                                                 "started"]))
        # a job still queued
        self.assertFalse(settled(pid=(700, 0.2), queued=["getty@tty2.service"],
                                 journal=boot + ["failed:signal", "skipped", "restart:1",
                                                 "started"]))
        # stopped by the getty, or failed for good: settled, to be judged
        self.assertTrue(settled(vtium=("inactive", "success"), pid=None,
                                journal=boot + ["failed:signal", "fell-back", "stopped"]))
        self.assertTrue(settled(vtium=("failed", "signal"), pid=None,
                                journal=boot + ["failed:signal", "skipped"]))
        # a journal that moved ends the wait, so the judge says so
        self.assertTrue(settled(journal=["failed:signal"]))

    def test_fallback_under_open(self):
        # Under open the fallback starts the getty, whose Conflicts= stops
        # vtium's unit, waiting to restart or restarted.
        before = t3_heads.parse_state(agent_state(marker=False))
        boot = list(before["journal"])
        ran = dict(vtium=("inactive", "success"), fallback=("inactive", "success", "yes", 90),
                   getty="active", tty2="agetty", marker=False, pid=None,
                   journal=boot + ["failed:signal", "fell-back", "stopped"])
        for words in (["failed:signal", "fell-back", "stopped"],
                      ["failed:signal", "stopped", "fell-back"],
                      ["failed:signal", "restart:1", "stopped", "fell-back"],
                      ["failed:signal", "restart:1", "started", "fell-back", "stopped"]):
            with self.subTest(words=words):
                self.assertIsNone(t3_heads.judge_fallback("kill", before, t3_heads.parse_state(
                    agent_state(**dict(ran, journal=boot + words)))))
        wrong = {
            "skipped": (dict(ran, fallback=("inactive", "success", "no", 90),
                             journal=boot + ["failed:signal", "skipped", "restart:1",
                                             "started"]),
                        "after the kill the fallback skipped the getty"),
            "another result": (dict(ran, journal=boot + ["failed:exit-code", "fell-back",
                                                         "stopped"]),
                               "after the kill systemd logged failed:exit-code stopped for "
                               "vtium's unit, not a failure with signal"),
            # with no Restart=, the getty finds vtium's unit failed already
            "not stopped": (dict(ran, vtium=("failed", "signal"),
                                 journal=boot + ["failed:signal", "fell-back"]),
                            "after the kill the getty's start did not stop vtium's unit"),
            "a marker": (dict(ran, marker=True), "the closed policy's marker exists"),
            "no getty": (dict(ran, getty="inactive", tty2=""), "after the kill no getty runs"),
        }
        for name, (change, why) in wrong.items():
            with self.subTest(name):
                got = t3_heads.judge_fallback("kill", before,
                                              t3_heads.parse_state(agent_state(**change)))
                self.assertIsNotNone(got)
                self.assertTrue(got.startswith(why), got)

    def test_start_limit(self):
        # From a cleared count, 6 kills: systemd starts vtium 5 times,
        # refuses the sixth start and the one that follows, and the fallback
        # skips itself after each failure.
        before = t3_heads.parse_state(agent_state())
        boot = list(before["journal"])
        burst = t3_heads.START_LIMIT_BURST
        self.assertEqual(burst, 5)
        words = sum((["failed:signal", "skipped", "restart:%d" % n, "started"]
                     for n in range(1, burst + 1)), [])
        words += ["failed:signal", "skipped", "restart:6", "failed:start-limit-hit", "skipped",
                  "failed:start-limit-hit"]
        answer = ["sent KILL to %d" % (900 + n) for n in range(burst + 1)] + [
            "stopped failed failed start-limit-hit after 6 kills", "start refused"]
        hit = dict(vtium=("failed", "start-limit-hit"), pid=None, journal=boot + words,
                   fallback=("inactive", "success", "no", 90))
        self.assertIsNone(t3_heads.judge_limit(True, answer, before, t3_heads.parse_state(
            agent_state(**hit))))
        # a unit with StartLimitBurst=3 stops after 4 kills
        four = sum((["failed:signal", "skipped", "restart:%d" % n, "started"]
                    for n in range(1, 4)), []) + ["failed:signal", "skipped", "restart:4",
                                                  "failed:start-limit-hit", "skipped",
                                                  "failed:start-limit-hit"]
        wrong = {
            "fewer kills": (answer[2:], dict(hit, journal=boot + four),
                            "vtium's unit stopped restarting after 4 kills, not the 6"),
            # with no Restart=, the first kill leaves the unit failed
            "no restart": (answer[:1] + ["stopped failed failed signal after 1 kills"],
                           dict(hit, vtium=("failed", "signal"),
                                journal=boot + ["failed:signal", "skipped"]),
                           "vtium's unit stopped restarting after 1 kills"),
            "the start ran": (answer[:-1] + ["start ran"], hit,
                              "systemd did not refuse the start"),
            "another word": (answer, dict(hit, journal=boot + words[:-1]),
                             "systemd logged failed:signal restart:1"),
            "running": (answer, dict(hit, vtium=("active", "success"), pid=(990, 0.1)),
                        "past the start limit vtium's unit is active"),
            "no skip at the limit": (answer, dict(hit, journal=boot + [
                w for i, w in enumerate(words) if i != len(words) - 2]),
                "past the start limit the fallback did not skip itself"),
            "condition held": (answer, dict(hit, fallback=("inactive", "success", "yes", 90)),
                               "past the start limit the fallback's condition held"),
            "marker gone": (answer, dict(hit, marker=False),
                            "past the start limit the closed policy's marker"),
            "a getty": (answer, dict(hit, gettys=[("getty@tty2.service", (9100000, 0))]),
                        "past the start limit getty@tty2.service started"),
        }
        for name, (got_answer, change, why) in wrong.items():
            with self.subTest(name):
                got = t3_heads.judge_limit(True, got_answer, before,
                                           t3_heads.parse_state(agent_state(**change)))
                self.assertIsNotNone(got)
                self.assertTrue(got.startswith(why), got)
        # Under open the first kill hands the VT to the getty, and the
        # kills never reach the limit.
        before = t3_heads.parse_state(agent_state(marker=False))
        opened = dict(vtium=("inactive", "success"), fallback=("inactive", "success", "yes", 90),
                      getty="active", tty2="agetty", marker=False, pid=None,
                      journal=boot + ["failed:signal", "fell-back", "stopped"])
        one = ["sent KILL to 900", "stopped inactive dead success after 1 kills"]
        self.assertIsNone(t3_heads.judge_limit(False, one, before, t3_heads.parse_state(
            agent_state(**opened))))
        # a second kill, when the unit started vtium again before the
        # getty's start stopped it
        two = ["sent KILL to 900", "sent KILL to 901",
               "stopped inactive dead success after 2 kills"]
        self.assertIsNone(t3_heads.judge_limit(False, two, before, t3_heads.parse_state(
            agent_state(**dict(opened, journal=boot + [
                "failed:signal", "restart:1", "started", "failed:signal", "fell-back",
                "fell-back", "stopped"])))))
        three = ["sent KILL to %d" % n for n in (900, 901, 902)] + [
            "stopped inactive dead success after 3 kills"]
        got = t3_heads.judge_limit(False, three, before, t3_heads.parse_state(agent_state(
            **dict(opened, journal=boot + ["failed:signal", "restart:1", "started"] * 2 + [
                "failed:signal", "fell-back", "stopped"]))))
        self.assertTrue(got.startswith("under the open policy the getty did not take the VT "
                                       "at the first failure: 3 kills"), got)
        got = t3_heads.judge_limit(False, answer, before, t3_heads.parse_state(agent_state(
            **dict(opened, journal=boot + words))))
        self.assertTrue(got.startswith("under the open policy the getty did not take"), got)
        got = t3_heads.judge_limit(False, one, before, t3_heads.parse_state(agent_state(
            **dict(opened, getty="inactive", tty2=""))))
        self.assertTrue(got.startswith("after the kill no getty runs"), got)

    def test_an_older_systemd_is_refused(self):
        self.assertIsNone(t3_heads.judge_systemd(t3_heads.parse_state(agent_state())))
        self.assertIsNone(t3_heads.judge_systemd(t3_heads.parse_state(agent_state(
            systemd=254))))
        self.assertRegex(t3_heads.judge_systemd(t3_heads.parse_state(agent_state(
            systemd=253))), "systemd 253, which starts OnFailure= only once")
        self.assertRegex(t3_heads.judge_systemd(t3_heads.parse_state(agent_state(
            systemd=None))), "no version of systemd")

    def test_the_kernel_console_past_the_limit(self):
        # Blank but for the cursor in the kernel console's first cell.
        def screen(*lit):
            data = bytearray(640 * 480 * 3)
            for x, y in lit:
                data[(y * 640 + x) * 3:(y * 640 + x) * 3 + 3] = b"\xaa\xaa\xaa"
            return t3img.Image(640, 480, bytes(data))

        self.assertTrue(t3_heads.kernel_blank(screen()))
        self.assertTrue(t3_heads.kernel_blank(screen(*[(x, y) for x in range(8)
                                                         for y in (14, 15)])))
        for name, lit in {"a prompt": [(8, 15)], "below the cell": [(0, 16)],
                          "far off": [(639, 479)]}.items():
            with self.subTest(name):
                self.assertFalse(t3_heads.kernel_blank(screen(*lit)))

    def test_the_unit_keeps_systemds_restart_defaults(self):
        # vtium's unit restarts on failure with systemd's defaults
        # (ADR-1401 D9): no delay or start limit of its own.
        with open(os.path.join(t3_common.ROOT, "crates", "vtium", "install",
                               "vtium@.service")) as f:
            text = f.read()
        # systemd strips the space around each key and value, and reads a
        # line that starts with # or ; as a comment (systemd.syntax(7))
        settings = [tuple(part.strip() for part in line.split("=", 1))
                    for line in map(str.strip, text.splitlines())
                    if line and line[0] not in "#;" and "=" in line]
        self.assertEqual([v for k, v in settings if k == "Restart"], ["on-failure"])
        # No other key that changes when or how often systemd restarts it:
        # every Restart*= but Restart= itself (RestartSec=, RestartMode=,
        # RestartSteps=, RestartMaxDelaySec=, RestartPreventExitStatus=,
        # RestartForceExitStatus=), every StartLimit*= (StartLimitInterval=
        # is the older spelling of StartLimitIntervalSec=, which systemd
        # still reads), and every *ExitStatus=, as SuccessExitStatus= turns a
        # failure into a success that starts nothing. The one exception is
        # vtium's restart exit status, 100, with which a trial of a closed
        # vtium.conf under an open policy goes back (ADR-1401 D12): systemd
        # starts vtium again at once after it, and counts it no failure.
        restart = {"RestartForceExitStatus": "100", "SuccessExitStatus": "100"}
        self.assertEqual({k: v for k, v in settings if k in restart}, restart)
        for key, value in settings:
            with self.subTest(key):
                if restart.get(key) == value:
                    continue
                self.assertFalse(key.startswith("Restart") and key != "Restart", key)
                self.assertFalse(key.startswith("StartLimit"), key)
                self.assertFalse(key.endswith("ExitStatus"), key)

    def test_held_and_exit(self):
        first = t3_heads.parse_state(agent_state(pid=(400, 1.0)))
        held = t3_heads.parse_state(agent_state(pid=(400, 7.5)))
        self.assertIsNone(t3_heads.judge_held(first, held, "", 5))
        wrong = {
            "restarted": (agent_state(pid=(500, 7.5)), "", "vtium's PID changed"),
            "too soon": (agent_state(pid=(400, 6.0)), "", "vtium was read 6.0 s"),
            "gave up": (agent_state(pid=(400, 7.5)), "vtium[400]: no display appeared within 5 s",
                        "vtium logged 'no display appeared within 5 s'"),
            "exited": (agent_state(vtium=("failed", "exit-code"), pid=None), "",
                       "vtium does not run"),
            "fallback ran": (agent_state(pid=(400, 7.5), fallback=("inactive", "success", "no",
                                                                  9)), "", "the getty fallback"),
            # a fallback that ran and was unloaded since reads no timestamp
            "fallback logged": (agent_state(pid=(400, 7.5), journal=("started", "skipped")), "",
                                "the getty fallback"),
        }
        for name, (lines, serial, why) in wrong.items():
            with self.subTest(name):
                got = t3_heads.judge_held(first, t3_heads.parse_state(lines), serial, 5)
                self.assertIsNotNone(got)
                self.assertTrue(got.startswith(why), got)
        boot = t3_heads.parse_state(agent_state())
        ran = dict(vtium=("inactive", "success"), fallback=("inactive", "success", "yes", 90),
                   getty="active", tty2="agetty", marker=False, pid=None,
                   journal=boot["journal"] + ["failed:exit-code", "fell-back", "stopped"])
        self.assertIsNone(t3_heads.judge_exit(boot, t3_heads.parse_state(agent_state(**ran)),
                                              5, 5))
        self.assertTrue(t3_heads.judge_exit(boot, t3_heads.parse_state(agent_state(**ran)), 5,
                                            10).startswith("vtium gave up after 10 s"))
        self.assertTrue(t3_heads.judge_exit(boot, t3_heads.parse_state(agent_state(
            **dict(ran, getty="inactive", tty2=""))), 5, 5).startswith("no getty runs"))
        # vtium back for a moment before the getty's start stops it
        self.assertIsNone(t3_heads.judge_exit(boot, t3_heads.parse_state(agent_state(
            **dict(ran, journal=boot["journal"] + ["failed:exit-code", "restart:1", "started",
                                                   "fell-back", "stopped"]))), 5, 5))
        self.assertTrue(t3_heads.judge_exit(boot, t3_heads.parse_state(agent_state(
            **dict(ran, journal=boot["journal"] + ["failed:exit-code", "skipped", "stopped"]))),
            5, 5).startswith("the fallback did not start the getty"))
        self.assertTrue(t3_heads.judge_exit(boot, t3_heads.parse_state(agent_state(
            **dict(ran, queued=["getty@tty2.service"]))), 5, 5)
            .startswith("systemd still has jobs queued: getty@tty2.service"))
        self.assertTrue(t3_heads.judge_exit(boot, t3_heads.parse_state(agent_state(
            **dict(ran, journal=boot["journal"] + ["failed:signal", "fell-back", "stopped"]))),
            5, 5).startswith("systemd logged failed:signal stopped for vtium's unit"))
        self.assertTrue(t3_heads.judge_exit(boot, t3_heads.parse_state(agent_state(
            **dict(ran, vtium=("failed", "exit-code"), journal=boot["journal"] + [
                "failed:exit-code", "fell-back"]))), 5, 5)
            .startswith("the getty's start did not stop vtium's unit"))
        # the boot's jobs were read once vtium had already ended
        self.assertTrue(t3_heads.judge_exit(t3_heads.parse_state(agent_state(pid=None)),
                                            t3_heads.parse_state(agent_state(**ran)), 5, 5)
                        .startswith("vtium was not running when the check read"))

    def test_display_away(self):
        # The agent's answers to chvt 1 and chvt 2 on a guest whose vtium
        # 400 started 3 s before the switch away, its state before, and its
        # state once vtium is older than the 15 s wait and 2 s more.
        first = t3_heads.parse_state(agent_state(pid=(400, 1.0)))
        away = t3_heads.parse_switch(["shown 1", "vtium 400 3.0"])
        self.assertEqual(away, {"shown": 1, "vtium": (400, 3.0)})
        self.assertIsNone(t3_heads.judge_switch(first, away, 1, 15))
        refused = t3_heads.parse_switch([
            "refused: chvt 1 failed or did not return within 10 s, so VT 1 may not be shown",
            "shown 2", "vtium 400 13.0"])
        wrong = {
            "refused": (refused, "the agent could not switch to VT 1: chvt 1 failed"),
            "not shown": ({"shown": 2, "vtium": (400, 3.0)},
                          "after the switch to VT 1 the VT shown is 2"),
            "vtium gone": ({"shown": 1, "vtium": None}, "after the switch to VT 1 vtium on"),
            "another vtium": ({"shown": 1, "vtium": (500, 0.5)},
                              "after the switch to VT 1 vtium on tty2 is (500, 0.5)"),
            "too late": ({"shown": 1, "vtium": (400, 15.2)}, "VT 1 was shown 15.2 s after"),
        }
        for name, (switch, why) in wrong.items():
            with self.subTest(name):
                got = t3_heads.judge_switch(first, switch, 1, 15)
                self.assertIsNotNone(got)
                self.assertTrue(got.startswith(why), got)
        # the switch back has no wait to fall within
        self.assertIsNone(t3_heads.judge_switch(
            first, t3_heads.parse_switch(["shown 2", "vtium 400 30.0"]), 2))
        # VT 1 shown, vtium kept running past the wait
        kept = t3_heads.parse_state(agent_state(pid=(400, 17.5), fg=1))
        self.assertIsNone(t3_heads.judge_kept(first, kept, "", 15))
        wrong = {
            "exited": (agent_state(vtium=("failed", "exit-code"), pid=None, fg=1), "",
                       "vtium does not run on tty2 while VT 1 is shown"),
            "restarted": (agent_state(pid=(500, 1.2), fg=1), "", "vtium's PID changed"),
            "too soon": (agent_state(pid=(400, 16.0), fg=1), "", "vtium was read 16.0 s"),
            "back on 2": (agent_state(pid=(400, 17.5), fg=2), "", "the VT shown is 2, not 1"),
            # the defect the case covers: the wait ran out while VT 1 was shown
            "gave up": (agent_state(pid=(400, 17.5), fg=1),
                        "[   18.2] vtium[400]: no display appeared within 15 s "
                        "(display-wait). vtium exits.\n",
                        "vtium logged 'no display appeared within 15 s' while VT 1"),
        }
        for name, (lines, serial, why) in wrong.items():
            with self.subTest(name):
                got = t3_heads.judge_kept(first, t3_heads.parse_state(lines), serial, 15)
                self.assertIsNotNone(got)
                self.assertTrue(got.startswith(why), got)
        # back on VT 2: vtium waits the full 15 s from the switch, by the
        # guest's monotonic clock, which the agent reads before chvt 2 and
        # the journal stamps vtium's line with, matched to vtium's PID. The
        # journal's stamp of the agent's own line, 0.5 s late here, is not
        # the time read.
        def log(back, gone, pid=400, wait=15):
            out = ["[   20.100000] systemd[1]: Started something else."]
            if back is not None:
                out.append("[ %10.6f] t3-agent[300]: switching to VT 2 at %.6f s" % (
                    back + 0.5, back))
            if gone is not None:
                out.append("[ %10.6f] vtium[%d]: no display appeared within %d s "
                           "(display-wait). vtium exits." % (gone, pid, wait))
            return "\r\n".join(out) + "\r\n"
        self.assertEqual(t3_heads.judge_return(log(21.0, 36.004), 400, 15), (None, 15))
        wrong = {
            "no switch line": (log(None, 36.0), "the serial log has no line of the agent's"),
            "no line": (log(21.0, None), "vtium 400 logged no line that no display"),
            "another vtium": (log(21.0, 36.0, pid=500), "vtium 400 logged no line"),
            "another wait": (log(21.0, 31.0, wait=10), "vtium gave up after 10 s, not"),
            # a wait that kept the 3 s it ran before the switch away
            "not in full": (log(21.0, 33.0), "vtium gave up 12.000 s after the switch back"),
            "just short": (log(21.0, 35.999), "vtium gave up 14.999 s after"),
        }
        for name, (serial, why) in wrong.items():
            with self.subTest(name):
                got, _ = t3_heads.judge_return(serial, 400, 15)
                self.assertIsNotNone(got)
                self.assertTrue(got.startswith(why), got)
        # an earlier switch to VT 1 is not the switch back
        self.assertTrue(t3_heads.judge_return(
            "[    4.000000] t3-agent[300]: switching to VT 1 at 3.990000 s\n"
            + log(None, 19.0), 400, 15)[0]
            .startswith("the serial log has no line of the agent's switch to VT 2"))

    def test_kiosk(self):
        def st(xhci, keys=None, **kw):
            return t3_heads.parse_state(agent_state(**kw) + ["xhci %d" % xhci]
                                        + (["keys %d" % keys] if keys is not None else []))
        listed = t3_heads.parse_state(agent_state() + ["xhci 20",
                                                       "kbd " + t3_heads.KIOSK_SECOND])
        chord = (st(10), st(12))
        plugged = (listed, st(25, keys=len(t3_heads.KIOSK_LINE)))
        self.assertIsNone(t3_heads.judge_kiosk(chord, plugged, True))
        # the chord is judged alone first, before the second keyboard types
        self.assertIsNone(t3_heads.judge_kiosk(chord))
        self.assertTrue(t3_heads.judge_kiosk((st(10), st(12, fg=3)))
                        .startswith("after Ctrl+Alt+F3: the VT shown is 3"))
        wrong = {
            "chord never came": (dict(chord=(st(10), st(10))), "the USB controller's"),
            "the VT switched": (dict(chord=(st(10), st(12, fg=3))),
                                "after Ctrl+Alt+F3: the VT shown is 3"),
            # the controller, shared with the claimed keyboard, is no proof
            "keys never came": (dict(plugged=(listed, st(25, keys=0))),
                                "the second keyboard's evdev node counted 0 key presses"),
            "never watched": (dict(plugged=(listed, st(25))),
                              "the second keyboard's evdev node counted None"),
            "some keys lost": (dict(plugged=(listed, st(25, keys=5))),
                               "the second keyboard's evdev node counted 5 key presses, "
                               "not the 7"),
            "vtium gone": (dict(plugged=(listed, st(25, keys=7, pid=None,
                                                    vtium=("failed", "signal")))),
                           "after the second keyboard's line: vtium does not run"),
            "not listed": (dict(plugged=(st(20), st(25, keys=7))),
                           "plugged in, the guest lists"),
            "it typed": (dict(same=False), "the screen changed"),
        }
        for name, (change, why) in wrong.items():
            with self.subTest(name):
                got = t3_heads.judge_kiosk(change.get("chord", chord),
                                           change.get("plugged", plugged),
                                           change.get("same", True))
                self.assertIsNotNone(got)
                self.assertTrue(got.startswith(why), got)

    def test_two_heads(self):
        lines = ["Display Virtual-1 with backend [drm2d] text renderer [bbulk], cell size 8x16",
                 "Display Virtual-2 with backend [drm2d] text renderer [bbulk], cell size 8x8"]
        panel, desk = t3img.Image(1, 1, b"\0\0\0"), t3img.Image(1, 1, b"\1\1\1")
        self.assertIsNone(t3_heads.judge_two_heads(lines, panel, panel, desk))
        mirrored = [l.replace("8x8", "8x16") for l in lines]
        self.assertTrue(t3_heads.judge_two_heads(mirrored, panel, panel, desk)
                        .startswith("the displays and their cells"))
        self.assertTrue(t3_heads.judge_two_heads(lines[:1], panel, panel, desk)
                        .startswith("the displays and their cells"))
        self.assertTrue(t3_heads.judge_two_heads(lines, panel, desk, desk)
                        .startswith("the second output's screen changed"))
        self.assertTrue(t3_heads.judge_two_heads(lines, desk, desk, desk)
                        .startswith("the second output shows the first head's"))

    def test_a_check_with_no_display_passes_on_its_state(self):
        meta = {"passed": ["display-held"], "errors": {"getty-fallback": "after the kill"}}
        entries = {e["name"]: e for e in t3_scenario.evaluate_variant(
            "heads-closed-nodisplay", {}, meta, LOG)}
        self.assertEqual(entries["heads-closed-nodisplay/display-held"]["status"], "pass")
        self.assertEqual(entries["heads-closed-nodisplay/getty-fallback"]["status"], "fail")
        self.assertEqual(entries["heads-closed-nodisplay/getty-fallback"]["error"],
                         "after the kill")

    def test_no_display_variant_errors(self):
        # A guest with no display device fails when the console set one up.
        vtium = {"name": "vtium", "revision": "abc"}
        self.assertEqual(t3_scenario.variant_errors(None, [], None, {}, {}, vtium, []),
                         ([], False))
        why, drop = t3_scenario.variant_errors(
            None, ["Display Virtual-1 with backend [drm2d] text renderer [bbulk]"], None, {}, {},
            vtium, [])
        self.assertTrue(drop)
        self.assertTrue(why[0].startswith("the console set up a display on a guest with none"))
        self.assertEqual(t3_scenario.resident({}, [])["first_screen"], None)


class NovtTest(unittest.TestCase):
    """The head variants on a machine without kernel VTs (t3_heads.py): the
    stock guest, with /dev/tty0 hidden from vtium alone by guest/t3-novt.
    Their machines, cases and baselines, the disc and the guest's drop-in, and
    the no-vt and display-off checks' verdicts both ways. Tier 3's own runs
    of these variants test the script: it needs root, which makes the node
    /dev/ptmx."""

    CASES = {"novt-closed-unmatched": ["no-vt", "display-off"],
             "novt-closed-broken": ["panic", "no-vt"],
             "novt-open": ["cjk", "no-vt"]}
    # The variant on a VT whose head file, policy and configuration each
    # variant without VTs runs, by variant.
    ON_A_VT = {"novt-closed-unmatched": "heads-closed-unmatched",
               "novt-closed-broken": "heads-closed-broken",
               "novt-open": "2d-640x480-psf16"}

    def test_variants(self):
        self.assertEqual(t3_scenario.NOVT_VARIANTS, list(self.CASES))
        for name, want in self.CASES.items():
            with self.subTest(name):
                v = t3_scenario.VARIANTS[name]
                on_vt = t3_scenario.VARIANTS[self.ON_A_VT[name]]
                self.assertEqual(t3_scenario.variant_cases(name), want)
                self.assertIs(v["novt"], True)
                self.assertIs(v["agent"], True)
                self.assertIs(v["vt_switch"], False)
                self.assertEqual((v["cpus"], v["memory_mb"]), (1, 512))
                self.assertNotIn(name, t3_scenario.DEFAULT_VARIANTS)
                self.assertIn(name, t3_scenario.baseline_cases())
                # the machine and the configuration of the variant on a VT;
                # the id that names the card to QMP draws nothing
                for key in ("conf", "frits", "fonts", "images"):
                    self.assertEqual(v.get(key), on_vt.get(key), key)
                self.assertEqual(v["device"].replace("id=video0,", ""),
                                 on_vt["device"].replace("id=video0,", ""))
                with open(t3_heads.head_file(v)) as f:
                    self.assertRegex(f.read(), r"(?m)^policy = %s\b" % v["policy"])
        # the closed variants run the head files of their variants on a VT
        for name in ("novt-closed-unmatched", "novt-closed-broken"):
            v = t3_scenario.VARIANTS[name]
            on_vt = t3_scenario.VARIANTS[self.ON_A_VT[name]]
            self.assertEqual((v["heads"], v["policy"]), (on_vt["heads"], "closed"))
        unmatched = t3_scenario.VARIANTS["novt-closed-unmatched"]
        self.assertIsNone(unmatched["renderer"])
        self.assertIs(unmatched["login"], False)
        self.assertEqual(unmatched["off"], t3_scenario.VARIANTS["heads-closed-unmatched"]["off"])
        broken = t3_scenario.VARIANTS["novt-closed-broken"]
        self.assertEqual((broken["first"], broken["login"]), ("panic", False))
        opened = t3_scenario.VARIANTS["novt-open"]
        self.assertEqual((opened["heads"], opened["policy"]), ("docs/heads/default.conf", "open"))
        self.assertEqual(opened["renderer"], "cpu")

    def test_baselines(self):
        # The screens a variant without VTs draws are judged by the baselines
        # of the variant on a VT that draws the same screen, and its checks
        # by no baseline.
        self.assertEqual(t3_evaluate.baseline_for("novt-closed-broken", "panic")[0],
                         os.path.join(t3_evaluate.BASELINES, "heads-closed-broken", "panic.png"))
        self.assertEqual(t3_evaluate.baseline_for("novt-closed-broken", "panic",
                                                features=["images"])[0],
                         os.path.join(t3_evaluate.BASELINES, "heads-closed-broken",
                                      "panic+images.png"))
        self.assertEqual(t3_evaluate.baseline_for("novt-open", "cjk")[0],
                         os.path.join(t3_evaluate.BASELINES, "2d-640x480-psf16", "cjk.png"))
        for case in ("no-vt", "display-off"):
            self.assertEqual(t3_evaluate.baseline_for("novt-closed-unmatched", case), (None, None))
        self.assertFalse(os.path.exists(os.path.join(t3_evaluate.BASELINES,
                                                     "novt-closed-unmatched")))

    def test_shown(self):
        # The line the driver waits for after its switch to tty2: on a VT,
        # the VT vtium uses; without VTs, the display vtium set up, or none
        # where vtium sets up no display.
        self.assertEqual(t3_scenario.shown_of("heads-closed-broken"), "vt: using tty /dev/tty2")
        self.assertEqual(t3_scenario.shown_of("sysvinit-640x480"), "text renderer [")
        self.assertEqual(t3_scenario.shown_of("novt-closed-broken"), "text renderer [")
        self.assertEqual(t3_scenario.shown_of("novt-open"), "text renderer [")
        self.assertIsNone(t3_scenario.shown_of("novt-closed-unmatched"))

    def test_disc_and_drop_in(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        tree = os.path.join(d.name, "tree")
        write_tree(tree, ImplementationTest.TREE)
        impl = t3_impl.tree(tree, os.path.join(d.name, "out", "tree.tar"))
        impl["fonts"] = os.path.join(d.name, "fonts")
        os.makedirs(impl["fonts"])
        disc = os.path.join(d.name, "disc")
        script = os.path.join(t3_common.GUEST, "t3-novt")
        with mock.patch.object(t3_scenario, "make_iso"):
            t3_scenario.build_disc("novt-closed-unmatched", d.name, impl)
            with open(os.path.join(disc, "t3-novt"), "rb") as f, open(script, "rb") as g:
                self.assertEqual(f.read(), g.read())
            t3_scenario.build_disc("heads-closed-unmatched", d.name, impl)
            self.assertNotIn("t3-novt", os.listdir(disc))
        # The drop-in starts vtium through the script with none of the
        # unit's options: --vt=%I names the VT, and --no-switchvt waits for
        # the VT to be shown, which nothing does to a fake VT. It keeps the
        # journal's name for vtium's lines, which the driver reads them by.
        with open(os.path.join(t3_common.ROOT, "crates", "vtium", "install",
                               "vtium@.service")) as f:
            start = re.findall(r"(?m)^ExecStart=(.*)$", f.read())
        self.assertEqual(start, ["/usr/bin/vtium --vt=%I --no-switchvt"])
        with open(os.path.join(t3_common.GUEST, "setup")) as f:
            setup = f.read()
        self.assertIn("printf '[Service]\\nExecStart=\\nExecStart=/usr/local/sbin/t3-novt "
                      "/usr/bin/vtium\\nSyslogIdentifier=vtium\\n'", setup)
        self.assertIn('install -m755 "$disc"/t3-novt /usr/local/sbin/t3-novt', setup)

    def test_parse_state(self):
        st = t3_heads.parse_state(agent_state() + ["tty0 yes no"])
        self.assertEqual(st["tty0"], ("yes", "no"))
        self.assertIsNone(t3_heads.parse_state(agent_state())["tty0"])

    SERIAL = ("[   12.301] vtium[512]: log: vtium Revision abc\n"
              "[   12.302] vtium[512]: vt: no VTs: using a fake VT\n")

    def test_no_vt_is_judged_both_ways(self):
        good = t3_heads.parse_state(agent_state(pid=(512, 3.0)) + ["tty0 yes no"])
        self.assertIsNone(t3_heads.judge_no_vt(good, self.SERIAL))
        wrong = {
            "no reading": (agent_state(pid=(512, 3.0)), self.SERIAL,
                           "the agent gave no reading of /dev/tty0"),
            "no tty0 in the guest": (agent_state(pid=(512, 3.0)) + ["tty0 no no"], self.SERIAL,
                                     "the guest has no /dev/tty0"),
            "not hidden": (agent_state(pid=(512, 3.0)) + ["tty0 yes yes"], self.SERIAL,
                           "the /dev that vtium sees holds tty0"),
            "not running": (agent_state(pid=None) + ["tty0 yes none"], self.SERIAL,
                            "vtium does not run on tty2"),
            "no fake VT": (agent_state(pid=(512, 3.0)) + ["tty0 yes no"],
                           self.SERIAL.splitlines(True)[0],
                           "vtium on tty2 (PID 512) did not log"),
            "another's fake VT": (agent_state(pid=(513, 3.0)) + ["tty0 yes no"], self.SERIAL,
                                  "vtium on tty2 (PID 513) did not log"),
            "a kernel VT": (agent_state(pid=(512, 3.0)) + ["tty0 yes no"],
                            self.SERIAL + "[   14.1] vtium[530]: vt: using tty /dev/tty3\n",
                            "a vtium used a kernel VT"),
        }
        for name, (lines, serial, why) in wrong.items():
            with self.subTest(name):
                got = t3_heads.judge_no_vt(t3_heads.parse_state(lines), serial)
                self.assertIsNotNone(got)
                self.assertTrue(got.startswith(why), got)

    OFF = ("[    7.4157] vtium[769]: display Virtual-1 at 640x480\n"
           "[    7.4182] vtium[769]: display Virtual-1 stays off: no rule in vtium.conf matches "
           "it; add the rule `display connector:pci-0000:00:01.0/Virtual-1 -> desk` to give it "
           "a head\n"
           "[    7.4208] vtium[769]: setting DPMS of Virtual-1 to Off\n")

    def test_display_off_is_judged_both_ways(self):
        self.assertIsNone(t3_heads.judge_display_off(self.OFF, "Virtual-1"))
        lines = self.OFF.splitlines(True)
        wrong = {
            "no off line": (lines[0] + lines[2], "vtium did not log 'display Virtual-1 stays off"),
            "no power state": ("".join(lines[:2]), "vtium did not leave the output of Virtual-1 "
                                                   "off: it set no power state"),
            "on again": (self.OFF + "[    7.43] vtium[769]: setting DPMS of Virtual-1 to On\n",
                         "vtium did not leave the output of Virtual-1 off: Off, On"),
            "drawn": (self.OFF + "[    7.46] vtium[769]: Display Virtual-1 with backend [drm2d] "
                                 "text renderer [cpu], cell size 8x16\n",
                      "vtium set up Virtual-1 for drawing"),
        }
        for name, (serial, why) in wrong.items():
            with self.subTest(name):
                got = t3_heads.judge_display_off(serial, "Virtual-1")
                self.assertIsNotNone(got)
                self.assertTrue(got.startswith(why), got)
        # another display's lines say nothing of this one
        self.assertTrue(t3_heads.judge_display_off(self.OFF.replace("Virtual-1", "Virtual-2"),
                                                   "Virtual-1").startswith("vtium did not log"))


def sixel_pixels(data):
    """The pixels a sixel string sets, {(x, y): (r, g, b) percentages}: a
    reader of the plain forms t3_pictures.py writes, `#N;2;r;g;b` color
    definitions, `#N` selections, `!N` repeats, `$` and `-`, apart from the
    picture writer it checks."""
    body = data.decode()
    body = body[body.index("q") + 1:body.rindex("\x1b\\")]
    tokens = re.findall(r'"[\d;]+|#\d+(?:;\d+)*|!\d+.|[?-~]|\$|-', body)
    colors, out, color, x, top = {}, {}, None, 0, 0
    for t in tokens:
        if t.startswith('"'):
            continue
        if t.startswith("#"):
            parts = [int(v) for v in t[1:].split(";")]
            if len(parts) == 5:
                colors[parts[0]] = tuple(parts[2:])
            color = parts[0]
        elif t == "$":
            x = 0
        elif t == "-":
            x, top = 0, top + 6
        else:
            n, ch = (int(t[1:-1]), t[-1]) if t.startswith("!") else (1, t)
            for _ in range(n):
                bits = ord(ch) - 63
                for dy in range(6):
                    if bits >> dy & 1:
                        out[(x, top + dy)] = colors[color]
                x += 1
    return out


def gif_frames(data):
    """The frames of a GIF file, each [(r, g, b) per pixel, row by row], with
    its graphic control extension's delay and disposal method: a reader of
    the GIF89a form, its LZW codes read at any width, apart from the writer
    it checks. A frame covers the whole picture and uses the global color
    table, as t3_pictures.gif writes them."""
    assert data[:6] == b"GIF89a"
    width, height, packed = struct.unpack("<HHB", data[6:11])
    table_size = 2 << (packed & 7)
    table = [tuple(data[13 + 3 * i:16 + 3 * i]) for i in range(table_size)]
    i, frames, control = 13 + 3 * table_size, [], None
    while data[i] != 0x3B:
        if data[i] == 0x21:
            if data[i + 1] == 0xF9:
                flags, delay = struct.unpack("<BH", data[i + 3:i + 6])
                control = (delay, flags >> 2 & 7)
            i += 2
            while data[i]:
                i += data[i] + 1
            i += 1
            continue
        assert data[i] == 0x2C
        left, top, w, h, flags = struct.unpack("<HHHHB", data[i + 1:i + 10])
        assert (left, top, w, h, flags) == (0, 0, width, height, 0)
        minimum, i = data[i + 10], i + 11
        blob = bytearray()
        while data[i]:
            blob += data[i + 1:i + 1 + data[i]]
            i += data[i] + 1
        i += 1
        clear, end = 1 << minimum, (1 << minimum) + 1
        bits, pos, out, prev = minimum + 1, 0, [], None
        words = [[n] for n in range(clear)] + [None, None]
        while True:
            if pos + bits > len(blob) * 8:
                raise ValueError("a frame's codes end with no end code")
            code = int.from_bytes(blob[pos // 8:pos // 8 + 3], "little") >> pos % 8
            code &= (1 << bits) - 1
            pos += bits
            if code == clear:
                words, bits, prev = words[:end + 1], minimum + 1, None
                continue
            if code == end:
                break
            if code < len(words):
                word = words[code]
                if prev is not None:
                    words.append(prev + word[:1])
            else:
                word = prev + prev[:1]
                words.append(word)
            out += word
            prev = word
            if len(words) == 1 << bits and bits < 12:
                bits += 1
        frames.append(([table[n] for n in out], control))
    return frames


class PicturesTest(unittest.TestCase):
    """The test pictures of the images variant (t3_pictures.py): pinned, a
    whole number of cells, and each file a faithful copy of its picture."""

    def test_pinned(self):
        # The images variant's baselines hold these pixels, so a change to the
        # pictures moves them: this digest changes in the same commit as
        # the baselines.
        # the pictures of the screens before the animation, iTerm2 and
        # placeholder screens are as they were
        self.assertEqual(t3_pictures.digest(t3_pictures.FIRST_PICTURES),
                         "76eb38dd0e3d1b6dec0b7ede466c82ad2dc325704e8d732c351e8077846c1658")
        self.assertEqual(t3_pictures.digest(),
                         "052432683ed74a7f98165ab4167d64c08448770c2bbf2e81685d0a3b24833156")
        self.assertEqual(sorted(t3_pictures.files()), [
            "bands.rgba", "bands.six", "child.rgba", "disc.png", "disc.six", "parent.rgba",
            "patch-cyan.rgba", "patch-magenta.rgba", "patch-violet.rgba", "patch-yellow.rgba",
            "quad.gif", "quad.png", "quad.rgba", "quad.rgba.z", "quad.six"])

    def test_whole_cells(self):
        # Every picture is a whole number of the variant's 8x16 cells, and
        # every one sent as sixel a whole number of 6-row bands.
        sixels = {n.split(".")[0] for n in t3_pictures.files() if n.endswith(".six")}
        self.assertEqual(sixels, {"quad", "bands", "disc"})
        for name, pic in t3_pictures.PICTURES.items():
            with self.subTest(name):
                self.assertEqual((pic.width % 8, pic.height % 16), (0, 0))
                if name in sixels:
                    self.assertEqual(pic.height % 6, 0)

    def test_files(self):
        # Each file holds its picture: the sixel's set pixels in their
        # colors, the raw and inflated pixels byte for byte, the PNG's
        # colors where the picture is opaque and black where it is clear.
        files = t3_pictures.files()
        for name, data in files.items():
            pic = dict(t3_pictures.PICTURES, **t3_pictures.PATCHES)[name.split(".")[0]]
            with self.subTest(name):
                if name.endswith(".gif"):
                    # every frame whole, shown 100 ms and left in place
                    want = [([t3_pictures.eight(p) for row in t3_pictures.PICTURES[n].pixels
                              for p in row], (10, 1)) for n in t3_pictures.GIF_FRAMES]
                    self.assertEqual(gif_frames(data), want)
                    self.assertNotIn(b"NETSCAPE2.0", data)
                elif name.endswith(".six"):
                    want = {(x, y): p for y, row in enumerate(pic.pixels)
                            for x, p in enumerate(row) if p}
                    self.assertEqual(sixel_pixels(data), want)
                    self.assertIn(b'"1;1;%d;%d' % (pic.width, pic.height), data)
                elif name.endswith(".rgba"):
                    self.assertEqual(len(data), pic.width * pic.height * 4)
                    self.assertEqual(data, pic.rgba())
                elif name.endswith(".z"):
                    self.assertEqual(zlib.decompress(data), pic.rgba())
                else:
                    img = t3img.read_png(data)
                    self.assertEqual((img.width, img.height), (pic.width, pic.height))
                    rgba = pic.rgba()
                    self.assertEqual(img.data, bytes(b for i, b in enumerate(rgba) if i % 4 != 3))
        self.assertEqual(t3_pictures.eight(t3_pictures.ORANGE), (255, 128, 0))
        # a clear pixel is clear in the raw pixels and the PNG alike
        self.assertIsNone(t3_pictures.PICTURES["disc"].pixels[0][0])
        self.assertEqual(t3_pictures.PICTURES["disc"].rgba()[:4], b"\0\0\0\0")

    def test_write(self):
        with tempfile.TemporaryDirectory() as d:
            names = t3_pictures.write(os.path.join(d, "p"))
            self.assertEqual(names, sorted(t3_pictures.files()))
            for name in names:
                with open(os.path.join(d, "p", name), "rb") as f:
                    self.assertEqual(f.read(), t3_pictures.files()[name])


class ImagesVariantTest(unittest.TestCase):
    """The images variant (t3_scenario.VARIANTS["images-640x480"]): its
    cases, the tree it needs, the guest's account of the image helper, the
    pictures on its disc and the make target that runs it."""

    VARIANT = "images-640x480"
    HELPER = ("helper /usr/bin/vtium-image mode 755, account vtium-image uid 969 gid 969")

    def test_cases(self):
        self.assertEqual(t3_scenario.variant_cases(self.VARIANT), [
            "prelogin", "img-sixel", "img-kitty", "img-relative", "img-overwrite", "img-delete",
            "img-scroll", "img-scrollback", "img-scrollforward", "img-tmux-pane",
            "img-animation", "img-iterm2", "img-placeholder", "img-png",
            "vt-switch", "vt-restore"])
        v = t3_scenario.VARIANTS[self.VARIANT]
        self.assertEqual((v["device"], v["cpus"], v["memory_mb"], v["images"]),
                         ("virtio-vga,xres=640,yres=480,edid=on", 1, 512, True))
        self.assertIn(self.VARIANT, t3_scenario.baseline_cases())
        self.assertEqual(v["tree_features"], ["images"])
        for screen in t3_evaluate.PICTURE_SCREENS:
            with self.subTest(screen):
                self.assertIn(screen, t3_evaluate.DRAWS_PICTURES)
                self.assertNotIn(screen, t3_evaluate.SCREENS)
                self.assertTrue(os.path.isfile(os.path.join(t3_common.GUEST, "screens",
                                                            screen + ".sh")))
                caption, wrong = t3_evaluate.describe(screen)
                self.assertIn("Correct: ", caption)
                self.assertTrue(wrong)

    def test_restore(self):
        # vt-restore is compared with the last screen a variant draws: the
        # images variant's img-png, every other variant's cjk.
        self.assertEqual(t3_evaluate.same_as("vt-restore", self.VARIANT), "img-png")
        self.assertEqual(t3_evaluate.same_as("img-scrollforward", self.VARIANT), "img-scroll")
        self.assertEqual(t3_evaluate.baseline_for(self.VARIANT, "vt-restore",
                                                t3_evaluate.BASELINES)[0],
                         os.path.join(t3_evaluate.BASELINES, self.VARIANT, "img-png.png"))
        for variant in t3_scenario.VARIANTS:
            if "vt-restore" in t3_scenario.variant_cases(variant):
                with self.subTest(variant):
                    self.assertEqual(t3_evaluate.same_as("vt-restore", variant),
                                     t3_scenario.screens_of(variant)[-1])
        entry = t3_evaluate.evaluate(self.VARIANT, "vt-restore", None, {}, LOG,
                                     t3_evaluate.BASELINES)
        self.assertIn("the img-png screen redrawn", entry["description"])

    def test_restore_must_match_before(self):
        # vt-restore fails, whatever its baseline, when the screen after the
        # switch back is not the screen before it, as when a console draws
        # its text again and drops a picture.
        before = t3img.Image(4, 2, bytes(range(24)))
        dropped = t3img.Image(4, 2, bytes(range(21)) + b"\0\0\0")
        self.assertIsNone(t3_scenario.restore_differs(before, t3img.Image(4, 2, before.data)))
        self.assertEqual(t3_scenario.restore_differs(before, dropped),
                         "the screen after the switch back differs from the screen before "
                         "the switch in 1 pixels")
        self.assertIn("differs", t3_scenario.restore_differs(before, t3img.Image(2, 2,
                                                                                bytes(12))))
        tty3 = t3img.Image(4, 2, bytes(24))

        class VM:
            def keys(self, *chord):
                pass

            def wait_serial(self, line, timeout):
                pass

            def screendump(self, path, output=None):
                return tty3

        for after, want in ((before, None), (dropped, "in 1 pixels")):
            with self.subTest(want), tempfile.TemporaryDirectory() as d:
                shown = iter([tty3, after])
                caps, errors = {}, {}
                with mock.patch.object(t3_scenario, "wait_stable",
                                       lambda vm, path, **kw: next(shown)):
                    t3_scenario.switch_vts(self.VARIANT, VM(), d, before, caps, errors,
                                           lambda name: None)
                self.assertIn("vt-restore", caps)
                if want:
                    self.assertIn(want, errors["vt-restore"])
                else:
                    self.assertNotIn("vt-restore", errors)

    def test_scrollback_keys(self):
        self.assertIn(("img-scroll", "img-scrollback", [("shift", "pgup")]), t3_evaluate.KEYED)
        self.assertIn(("img-scroll", "img-scrollforward", [("shift", "pgdn")]),
                      t3_evaluate.KEYED)
        for case in ("img-scrollback", "img-scrollforward"):
            self.assertIn(case, t3_evaluate.CHECKS)
            self.assertNotIn(case, t3_evaluate.NO_BASELINE)

    def test_tree_features(self):
        # The variant runs only on a tree whose console is built with
        # images; the other variants run on either tree.
        for features, want in (([], ["images-640x480 needs a tree whose console is built with "
                                     "images, and the tree's was built with no features; make "
                                     "tier3 and make tier3-images build one"]),
                               (["logind"], ["images-640x480 needs a tree whose console is "
                                             "built with images, and the tree's was built with "
                                             "logind; make tier3 and make tier3-images build "
                                             "one"]),
                               (["images"], []), (["images", "logind"], [])):
            with self.subTest(features):
                impl = {"tree_features": features}
                self.assertEqual(t3_scenario.check_tree_features([self.VARIANT], impl), want)
                self.assertEqual(t3_scenario.check_tree_features(
                    ["2d-potato-min", "2d-640x480-psf16"], impl), [])

    def test_run_refuses_a_tree_without_images(self):
        with tempfile.TemporaryDirectory() as d:
            tree = os.path.join(d, "tree")
            write_tree(tree, ImplementationTest.TREE)
            args = t3.main.__globals__["argparse"].Namespace(
                variants=[self.VARIANT], tree=tree, tree_target=None, features=None, jobs=1,
                deadline=60)
            with mock.patch.object(t3_scenario, "base_of", return_value=(tree, "x")), \
                    mock.patch.object(t3_impl, "RUNDIR", d), \
                    mock.patch.object(t3, "preflight", return_value=[]), \
                    mock.patch.object(t3_runner, "run_variants") as run, \
                    mock.patch.object(t3_runner, "run_lock", contextlib.nullcontext), \
                    mock.patch.object(t3_runner, "raise_on_sigterm"):
                with self.assertRaisesRegex(SystemExit, "needs a tree whose console is built "
                                                        "with images"):
                    t3.run(args, LOG)
                run.assert_not_called()

    def test_image_files(self):
        # A tree built with images holds the helper and its sysusers file,
        # and a tree built without holds neither (ADR-1101 D1).
        base = dict(ImplementationTest.TREE)
        helper = {f: "x" for f in t3_impl.IMAGE_FILES}
        with tempfile.TemporaryDirectory() as d:
            for files, features, why in (
                    (base, ["images"], "holds no /usr/bin/vtium-image, "
                                       "/usr/lib/sysusers.d/vtium-image.conf"),
                    (dict(base, **{t3_impl.IMAGE_FILES[1]: "x"}), ["images"],
                     "holds no /usr/bin/vtium-image \\(ADR-1101"),
                    (dict(base, **helper), [], "built without images, installs "
                                               "/usr/bin/vtium-image, /usr/lib/sysusers.d"),
                    (dict(base, **{t3_impl.IMAGE_FILES[0]: "x"}), ["logind"],
                     "installs /usr/bin/vtium-image, which only")):
                with self.subTest(files=sorted(files), features=features):
                    tree = os.path.join(d, "t%d" % len(os.listdir(d)))
                    write_tree(tree, files)
                    with self.assertRaisesRegex(SystemExit, why):
                        t3_impl.tree(tree, os.path.join(d, "x.tar"), features=features)
            tree = os.path.join(d, "good")
            write_tree(tree, dict(base, **helper))
            impl = t3_impl.tree(tree, os.path.join(d, "x.tar"), features=["images"])
            self.assertEqual(impl["tree_features"], ["images"])

    def test_check_guest(self):
        t3_scenario.check_guest(self.VARIANT, {"images": self.HELPER})
        t3_scenario.check_guest("2d-640x480-psf16", {"images": "none"})
        for helper in (None, "none", self.HELPER.replace("969 gid", "0 gid"),
                       self.HELPER.replace("gid 969", "gid 0"),
                       self.HELPER.replace("755", "4755")):
            with self.subTest(helper):
                installed = {} if helper is None else {"images": helper}
                with self.assertRaisesRegex(RuntimeError, "the guest's image helper is"):
                    t3_scenario.check_guest(self.VARIANT, installed)
        # guest/setup's report line carries the field, and check_install
        # reads it
        with open(os.path.join(t3_common.GUEST, "setup")) as f:
            text = f.read()
        self.assertIn("systemd-sysusers /usr/lib/sysusers.d/vtium-image.conf", text)
        self.assertIn('"images: $images;"', text)
        impl = {"tree_sha256": "a" * 64}
        line = ("TIER3-INSTALL-OK packages: ; kernel: 7.2.11-arch1-1; images: %s; tree: %s"
                % (self.HELPER, "a" * 64))
        self.assertEqual(t3_scenario.check_install(line, impl)["images"], self.HELPER)

    def test_disc(self):
        # The disc carries the test pictures beside the screens; a variant
        # without "pictures" carries none.
        with tempfile.TemporaryDirectory() as d:
            tree = os.path.join(d, "tree")
            write_tree(tree, ImplementationTest.TREE)
            impl = t3_impl.tree(tree, os.path.join(d, "tree.tar"))
            impl["fonts"] = os.path.join(d, "fonts")
            os.makedirs(impl["fonts"])
            with mock.patch.object(t3_scenario, "make_iso"):
                t3_scenario.build_disc(self.VARIANT, d, impl)
                pictures = os.path.join(d, "disc", "screens", "pictures")
                self.assertEqual(sorted(os.listdir(pictures)), sorted(t3_pictures.files()))
                with open(os.path.join(pictures, "quad.six"), "rb") as f:
                    self.assertEqual(f.read(), t3_pictures.files()["quad.six"])
                t3_scenario.build_disc("2d-640x480-psf16", d, impl)
                self.assertFalse(os.path.exists(pictures))

    def test_screens_name_written_pictures(self):
        # Every picture a screen sends is one t3_pictures.py writes; the
        # tmux screen alone plays a clip and sends none of them.
        for screen in t3_evaluate.PICTURE_SCREENS:
            with open(os.path.join(t3_common.GUEST, "screens", screen + ".sh")) as f:
                text = f.read()
            if screen == "img-tmux-pane":
                self.assertNotIn("img-common.inc", text)
                continue
            named = set(re.findall(r'\$pics/([\w.-]+)', text)
                        + re.findall(r'(?:pic64|iterm2_send "[^"]*"|iterm2_parts "[^"]*") '
                                     r'([\w.-]+)', text))
            with self.subTest(screen):
                self.assertTrue(named)
                self.assertLessEqual(named, set(t3_pictures.files()))

    def test_missing_pictures(self):
        # A screen whose pictures are missing reports it, and its keys are
        # not pressed.
        events = ["T3-DONE img-scroll-before", "T3-NO-PICTURES", "T3-RSS img-scroll 1",
                  "T3-DONE img-scroll"]
        self.assertEqual(t3_scenario.reported_not_offered(events, "img-scroll"),
                         "T3-NO-PICTURES")
        with open(os.path.join(t3_common.GUEST, "screens", "img-common.inc")) as f:
            self.assertIn("echo T3-NO-PICTURES", f.read())

    def test_prelogin(self):
        # Before login the file's picture is refused, the inline one drawn,
        # and the helper runs as the variant's pre-login account
        # (ADR-1101 D2, D10).
        self.assertEqual(t3_scenario.variant_cases("images-640x480-nobody"), ["prelogin"])
        v = t3_scenario.VARIANTS["images-640x480-nobody"]
        self.assertEqual((v["image_account"], v["login"], v["agent"], v["prelogin"]),
                         ("nobody", False, True, True))
        self.assertIn("prelogin", t3_evaluate.NO_BASELINE)
        quad = t3_pictures.PICTURES["quad"]

        def screen(*at):
            data = bytearray(640 * 480 * 3)
            for col, row in at:
                for y, line in enumerate(quad.pixels):
                    for x, p in enumerate(line):
                        i = (((row - 1) * 16 + y) * 640 + (col - 1) * 8 + x) * 3
                        data[i:i + 3] = bytes(t3_pictures.eight(p))
            return t3img.Image(640, 480, bytes(data))

        good = ["pty /dev/pts/0 root", "helpers vtium-image"]
        right = screen(t3_images.INLINE_AT)
        self.assertIsNone(t3_images.judge(good, right, "vtium-image"))
        self.assertIsNone(t3_images.judge(["pty /dev/pts/0 root", "helpers nobody"], right,
                                          "nobody"))
        for answer, img, account, why in (
                (good, right, "nobody", "run as vtium-image; they must run as nobody"),
                (["pty /dev/pts/0 root", "helpers none"], right, "vtium-image",
                 "run as nobody at all"),
                (["pty /dev/pts/0 root", "helpers vtium-image tester"], right, "vtium-image",
                 "run as vtium-image tester"),
                (["pty /dev/pts/0 tester", "helpers vtium-image"], right, "vtium-image",
                 "not root's"),
                (["refused: no login prompt on a pty"], right, "vtium-image", "refused"),
                (good, screen(), "vtium-image", "the inline picture shows 0 of its 3072"),
                (good, screen(t3_images.INLINE_AT, t3_images.FILE_AT), "vtium-image",
                 "the picture read from a file shows 3072 pixels")):
            with self.subTest(why):
                self.assertIn(why, t3_images.judge(answer, img, account))
        # the agent writes the pictures where the judge looks, and setup
        # removes the account for a variant whose helper runs as nobody
        with open(os.path.join(t3_common.GUEST, "t3-agent")) as f:
            agent = f.read()
        self.assertIn("prelogin) prelogin ;;", agent)
        self.assertIn("\\e[%d;%dH\\033_Ga=T,i=91,q=2,C=1,f=100,t=f;" % t3_images.FILE_AT[::-1],
                      agent)
        self.assertIn("\\033[%d;%dH\\033_Ga=T,i=92,q=2,C=1,f=100;" % t3_images.INLINE_AT[::-1],
                      agent)
        with open(os.path.join(t3_common.GUEST, "setup")) as f:
            setup = f.read()
        self.assertIn('if [ -f "$disc"/no-image-account ]; then\n        userdel vtium-image',
                      setup)
        self.assertIn("mount -t rpc_pipefs rpc_pipefs /run/t3-rpc", setup)
        t3_scenario.check_guest("images-640x480-nobody", {
            "images": "helper /usr/bin/vtium-image mode 755, account vtium-image removed"})
        with self.assertRaisesRegex(RuntimeError, "account vtium-image removed"):
            t3_scenario.check_guest("images-640x480-nobody", {"images": self.HELPER})
        with self.assertRaisesRegex(RuntimeError, "image helper is"):
            t3_scenario.check_guest(self.VARIANT, {
                "images": "helper /usr/bin/vtium-image mode 755, account vtium-image removed"})
        # the discs carry the flags setup reads
        with tempfile.TemporaryDirectory() as d:
            tree = os.path.join(d, "tree")
            write_tree(tree, ImplementationTest.TREE)
            impl = t3_impl.tree(tree, os.path.join(d, "tree.tar"))
            impl["fonts"] = os.path.join(d, "fonts")
            os.makedirs(impl["fonts"])
            disc = os.path.join(d, "disc")
            with mock.patch.object(t3_scenario, "make_iso"):
                for variant, want in ((self.VARIANT, {"rpc-pipefs", "t3-agent"}),
                                      ("images-640x480-nobody",
                                       {"no-image-account", "t3-agent"})):
                    t3_scenario.build_disc(variant, d, impl)
                    names = set(os.listdir(disc)) & {"rpc-pipefs", "no-image-account",
                                                     "t3-agent"}
                    self.assertEqual(names, want, variant)

    def test_refusal_fails_a_unapproved_case(self):
        # An unapproved baseline judges nothing, but a picture screen that
        # drew no picture in a variant with images fails all the same.
        why = "drew no picture (T3-NO-PICTURES) in a variant with images"
        with tempfile.TemporaryDirectory() as d, mock.patch.object(t3_evaluate, "RUNDIR", d), \
                mock.patch.dict(t3_evaluate.UNAPPROVED, {self.VARIANT + "/img-sixel": "x"}):
            baseline = os.path.join(d, "baselines", self.VARIANT, "img-sixel.png")
            os.makedirs(os.path.dirname(baseline))
            t3img.write_png(baseline, t3img.Image(8, 8, bytes(8 * 8 * 3)))
            root = os.path.join(d, "baselines")
            entry = t3_evaluate.evaluate(self.VARIANT, "img-sixel", baseline, {}, LOG, root)
            self.assertEqual(entry["status"], "unapproved")
            entry = t3_evaluate.evaluate(self.VARIANT, "img-sixel", baseline,
                                         {"errors": {"img-sixel": why}}, LOG, root)
            self.assertEqual((entry["status"], entry["error"]), ("fail", why))
        with open(os.path.join(t3_common.HERE, "t3_scenario.py")) as f:
            self.assertIn('errors[name] = "drew no picture (%s) in a variant with images"',
                          f.read())

    def test_replies(self):
        # The replies a screen reported after the screen before it ended,
        # in order, held to REPLIES: a picture the helper did not decode,
        # a temporary file it kept, a delete that freed the wrong image,
        # or a reply missing, each fails.
        want = t3_evaluate.REPLIES["img-png"]
        events = ["T3-REPLY i=1;OK", "T3-DONE img-delete", "T3-RSS img-png 1"] + [
            "T3-REPLY " + r for r in want] + ["T3-DONE img-png"]
        self.assertEqual(t3_scenario.screen_replies(events, "img-png"), want)
        self.assertEqual(t3_scenario.screen_replies(events, "img-delete"), ["i=1;OK"])
        self.assertEqual(t3_scenario.screen_replies(events[:-1], "img-png"), [])
        self.assertIsNone(t3_scenario.judge_replies("img-png", want))
        for got in ([want[0], "i=42;EINVAL:image data could not be decoded"] + want[2:],
                    want[:3] + ["kept"] + want[4:], want[:-1], []):
            with self.subTest(got):
                self.assertRegex(t3_scenario.judge_replies("img-png", got),
                                 "^the screen reported .*; it must report i=41;OK, ")
        self.assertEqual(t3_scenario.judge_replies("img-delete", []),
                         "the screen reported no reply; it must report i=32;OK, "
                         "i=33;ENOENT:Put command refers to non-existent image with id: 33 "
                         "and number: 0")
        # the replies kitty 0.50.0 gives (ADR-1100 D15): a put of a freed
        # image in kitty's own text, a frame's reply naming the frame it
        # made, and no reply to an animation control that succeeds
        self.assertIsNone(t3_scenario.judge_replies("img-delete", [
            "i=32;OK", "i=33;ENOENT:Put command refers to non-existent image with id: 33 and "
                       "number: 0"]))
        self.assertIsNotNone(t3_scenario.judge_replies("img-delete", [
            "i=32;OK", "i=33;ENOENT:image not found"]))
        self.assertIsNone(t3_scenario.judge_replies("img-animation", [
            "i=50,r=2;OK", "i=50,r=3;OK", "i=50,r=4;OK", "i=51,r=2;OK", "i=51,r=3;OK"]))
        self.assertIsNotNone(t3_scenario.judge_replies("img-animation", [
            "i=50;OK"] * 6 + ["i=51;OK"] * 4))
        with open(os.path.join(t3_common.GUEST, "screens", "img-animation.sh")) as f:
            self.assertNotRegex(f.read(), r'(?m)^ask_event "a=a,')
        # each screen reports as many times as REPLIES lists for it, each
        # report a line of its own that calls reply_event, ask_event or
        # cursor_event (img-common.inc)
        for screen, replies in t3_evaluate.REPLIES.items():
            with self.subTest(screen), open(os.path.join(t3_common.GUEST, "screens",
                                                         screen + ".sh")) as f:
                self.assertEqual(len(re.findall(r'^(?:reply|ask|cursor)_event "', f.read(),
                                                re.M)),
                                 len(replies))

    def bash(self, script, pics=""):
        """The bytes `script` prints in bash after it sources
        img-common.inc, with the test pictures read from `pics`."""
        inc = os.path.join(t3_common.GUEST, "screens", "img-common.inc")
        return subprocess.run(["bash", "-c", '. "$1"; pics=$2; ' + script, "bash", inc, pics],
                              capture_output=True, check=True).stdout

    def test_placeholder_bytes(self):
        # A placeholder cell is U+10EEEE and a diacritic for each argument,
        # the marks the first eight of vtium-term's table (ADR-1100 D13).
        self.assertEqual(self.bash("placeholder 2 3 1"),
                         "\U0010EEEE\u030E\u0310\u030D".encode())
        self.assertEqual(self.bash("placeholder"), "\U0010EEEE".encode())
        with open(os.path.join(t3_common.ROOT, "crates", "vtium-term", "src",
                               "placeholder.rs")) as f:
            table = f.read().split("DIACRITICS: [char; 297] = [", 1)[1]
        first = [chr(int(h, 16)) for h in re.findall(r"'\\u\{([0-9A-Fa-f]+)\}'", table)[:8]]
        self.assertEqual(len(first), 8)
        for n, mark in enumerate(first):
            with self.subTest(n):
                self.assertEqual(self.bash("placeholder %d" % n),
                                 ("\U0010EEEE" + mark).encode())

    def test_iterm2_senders(self):
        # iterm2_send sends one File= string; iterm2_parts sends
        # MultipartFile=, FileParts of the length asked for, which rejoin
        # to the file byte for byte, and FileEnd (ADR-1103 D1).
        png = t3_pictures.files()["quad.png"]
        with tempfile.TemporaryDirectory() as d:
            t3_pictures.write(d)
            one = self.bash('iterm2_send "inline=1;width=32px" quad.png', d)
            parts = self.bash('iterm2_parts "inline=1;width=16;height=6" quad.png 30', d)
        self.assertEqual(one, b"\x1b]1337;File=inline=1;width=32px:"
                         + base64.b64encode(png) + b"\x07")
        strings = parts.split(b"\x07")
        self.assertEqual(strings[-1], b"")
        self.assertEqual(strings[0], b"\x1b]1337;MultipartFile=inline=1;width=16;height=6")
        self.assertEqual(strings[-2], b"\x1b]1337;FileEnd")
        pieces = [p[len(b"\x1b]1337;FilePart="):] for p in strings[1:-2]]
        self.assertTrue(all(p.startswith(b"\x1b]1337;FilePart=") for p in strings[1:-2]))
        self.assertEqual([len(p) for p in pieces[:-1]], [30] * (len(pieces) - 1))
        self.assertLessEqual(len(pieces[-1]), 30)
        self.assertGreater(len(pieces), 2)
        self.assertEqual(base64.b64decode(b"".join(pieces)), png)

    def test_shows(self):
        # Each screen SHOWS names is shown by its baseline, and not by another
        # screen's, so a capture of the wrong frame or of no picture fails.
        self.assertEqual(sorted(t3_evaluate.SHOWS),
                         ["img-animation", "img-iterm2", "img-placeholder"])
        for name in t3_evaluate.SHOWS:
            with self.subTest(name):
                baseline = t3img.read(os.path.join(t3_evaluate.BASELINES, self.VARIANT,
                                                 name + ".png"))
                self.assertIsNone(t3_evaluate.not_shown(name, baseline))
                other = t3img.read(os.path.join(t3_evaluate.BASELINES, self.VARIANT,
                                                "img-kitty.png"))
                self.assertRegex(t3_evaluate.not_shown(name, other),
                                 "^the screen settled without showing ")

    def test_capture_waits_for_the_pictures(self):
        # The driver captures a screen SHOWS names once it has settled
        # showing its pictures: a middle frame that holds still for a
        # second is not taken, a screen that never shows them fails its
        # case and the run goes on, and any other screen that never
        # settles stops the run as before.
        def paint(*pictures):
            data = bytearray(640 * 480 * 3)
            for name, col, row in pictures:
                for y, line in enumerate(t3_pictures.PICTURES[name].pixels):
                    for x, p in enumerate(line):
                        if p:
                            i = (((row - 1) * 16 + y) * 640 + (col - 1) * 8 + x) * 3
                            data[i:i + 3] = bytes(t3_pictures.eight(p))
            return t3img.Image(640, 480, bytes(data))

        before = paint(("quad", 3, 3))
        first, last = paint(("quad", 15, 3)), paint(("quad-turned-twice", 15, 3))

        class Clock:
            now = 0.0

            def time(self):
                return self.now

            def sleep(self, seconds):
                self.now += seconds

        class VM:
            def __init__(self, frames):
                self.frames = frames

            def screendump(self, path, output=None):
                img = self.frames.pop(0) if len(self.frames) > 1 else self.frames[0]
                t3_qemu.write_ppm(path, img)
                return img

        with tempfile.TemporaryDirectory() as d, \
                mock.patch.object(t3_qemu, "time", Clock()):
            path = os.path.join(d, "img-iterm2.ppm")
            img, why = t3_scenario.capture_screen(VM([first, first, last]), "img-iterm2", path,
                                                  before)
            self.assertEqual((img.data == last.data, why), (True, None))
            # the quarters show where the last frame should, all but its white frame
            img, why = t3_scenario.capture_screen(VM([first]), "img-iterm2", path, before)
            self.assertEqual(img.data, first.data)
            self.assertEqual(why, "the screen settled without showing quad-turned-twice at "
                                  "column 15, row 3 (2852 pixels differ)")
            with self.assertRaisesRegex(RuntimeError, "not in the expected state"):
                t3_scenario.capture_screen(VM([before]), "img-kitty", path, before)
        with open(os.path.join(t3_common.HERE, "t3_scenario.py")) as f:
            self.assertIn("last, why = capture_screen(vm, name, path, last)", f.read())

    def test_make_target(self):
        # make tier3-images builds the tree with images and any features
        # FEATURES adds, and runs the images variant unless VARIANTS names
        # others.
        bare = {k: v for k, v in os.environ.items() if k not in ("MAKEFLAGS", "MFLAGS")}
        both = ["images-640x480", "images-640x480-nobody"]
        for argv, features, variants in (
                ([], "images", both),
                (["FEATURES=logind"], "images logind", both),
                (["FEATURES=images,logind"], "images logind", both),
                (["VARIANTS=2d-potato-min"], "images", ["2d-potato-min"])):
            with self.subTest(argv):
                r = subprocess.run(["make", "-n", "--no-print-directory", "tier3-images"] + argv,
                                   cwd=t3_common.ROOT, capture_output=True, text=True,
                                   check=True, env=bare)
                runs = [l for l in r.stdout.replace("\\\n", " ").splitlines()
                        if "/t3.py run " in l]
                self.assertEqual(len(runs), 1)
                args = shlex.split(runs[0].split("/t3.py run ", 1)[1])
                self.assertEqual(args.count("--features"), 1)
                start = args.index("--features")
                self.assertEqual(args[start + 1:], [features, "--tree-target", "install-tree"] + variants)


class PictureBaselineTest(unittest.TestCase):
    """The images variant's baselines, read where each screen places its
    pictures: the pixels of t3_pictures.py's pictures, cell for cell, at
    the 8x16 cells of 640x480. A baseline that shows a picture a cell off, cut
    where nothing cut it, or missing fails here, whether or not the baseline
    is still unapproved."""

    VARIANT = "images-640x480"
    BLACK = (0, 0, 0)
    # The default foreground, which the text over the pictures is drawn in.
    GLYPH = (229, 229, 229)

    def baseline(self, screen):
        return t3img.read(os.path.join(t3_evaluate.BASELINES, self.VARIANT, screen + ".png"))

    @staticmethod
    def pixel(img, x, y):
        i = (y * img.width + x) * 3
        return tuple(img.data[i:i + 3])

    def placed(self, img, name, col, row, rows=None, part=None):
        """Assert picture `name` is drawn at its own size with its top left
        corner at cell (`col`, `row`), counted from 1, its opaque pixels in
        their colors: only its pixel rows `rows` (a range) when given, and
        only the pixel box `part` (x0, y0, x1, y1) of it, drawn at the cell,
        when given (t3_pictures.shows)."""
        wrong = t3_pictures.shows(img, name, col, row, rows=rows, part=part)
        self.assertEqual(wrong[:4], [], "%s at column %d, row %d: %d pixels differ"
                         % (name, col, row, len(wrong)))

    def shows_through(self, img, name, col, row):
        """Assert text drawn under picture `name`, placed at cell (`col`,
        `row`), shows where the picture is clear: some of its clear pixels
        are glyph pixels."""
        pic = t3_pictures.PICTURES[name]
        left, top = (col - 1) * 8, (row - 1) * 16
        lit = [(x, y) for y, line in enumerate(pic.pixels) for x, p in enumerate(line)
               if p is None and self.pixel(img, left + x, top + y) == self.GLYPH]
        self.assertTrue(lit, "no text shows through %s's clear pixels at column %d, row %d"
                        % (name, col, row))

    def blank(self, img, col, row, cols, rows):
        """Assert the cells from (`col`, `row`), `cols` by `rows`, are black."""
        left, top = (col - 1) * 8, (row - 1) * 16
        lit = [(x, y) for y in range(top, top + rows * 16) for x in range(left, left + cols * 8)
               if self.pixel(img, x, y) != self.BLACK]
        self.assertEqual(lit[:4], [], "cells at column %d, row %d not blank" % (col, row))

    def test_reads_every_baseline(self):
        # Each of the variant's baselines is read by a test of this class, so
        # renaming or dropping one cannot leave a baseline unchecked.
        read = set()

        class Recording(type(self)):
            def baseline(inner, screen):
                read.add(screen)
                return PictureBaselineTest.baseline(inner, screen)

        for name in dir(self):
            if name.startswith("test_") and name != "test_reads_every_baseline":
                getattr(Recording(name), name)()
        want = {t3_evaluate.same_as(c, self.VARIANT)
                for c in t3_scenario.variant_cases(self.VARIANT)
                if c not in t3_evaluate.NO_BASELINE}
        self.assertEqual(want, set(t3_evaluate.PICTURE_SCREENS) | {"img-scrollback"})
        self.assertEqual(read, want)

    def test_sixel(self):
        img = self.baseline("img-sixel")
        self.placed(img, "quad", 5, 3)
        self.placed(img, "disc", 44, 3)
        self.shows_through(img, "disc", 44, 3)

    def scaled(self, img, col, row, width, height):
        """Assert the quarters, scaled to `width` by `height` pixels with
        their top left corner at cell (`col`, `row`), show each quarter's
        color over the middle of its quarter of that box, away from the
        edges a scaler blends."""
        left, top = (col - 1) * 8, (row - 1) * 16
        w, h = width // 2, height // 2
        for (qx, qy), color in (((0, 0), t3_pictures.RED), ((1, 0), t3_pictures.GREEN),
                                ((0, 1), t3_pictures.BLUE), ((1, 1), t3_pictures.YELLOW)):
            for x in range(left + qx * w + w // 8, left + qx * w + w - w // 8, 3):
                for y in range(top + qy * h + h // 6, top + qy * h + h - h // 6, 3):
                    self.assertEqual(self.pixel(img, x, y), t3_pictures.eight(color), (x, y))

    def test_kitty(self):
        img = self.baseline("img-kitty")
        self.placed(img, "quad", 5, 3)
        self.placed(img, "quad", 30, 3)
        self.placed(img, "quad", 5, 8, part=(32, 24, 64, 48))
        self.scaled(img, 30, 8, 128, 96)

    def test_relative(self):
        img = self.baseline("img-relative")
        for col, row in ((3, 4), (49, 12)):
            with self.subTest(parent=(col, row)):
                self.placed(img, "parent", col, row)
                self.placed(img, "child", col + 8, row + 1)
                self.placed(img, "child", col + 6, row + 3)
        # the moved chain left nothing where it was first placed
        self.blank(img, 41, 4, 16, 5)

    def test_overwrite(self):
        img = self.baseline("img-overwrite")
        # the sixel: its top row whole, its middle row cut by the text, and
        # 4 cells of its bottom row cut by the erase
        self.placed(img, "quad", 3, 3, rows=range(0, 16))
        pic = [t3_pictures.eight(c) for c in (t3_pictures.RED, t3_pictures.GREEN,
                                              t3_pictures.BLUE, t3_pictures.YELLOW)]
        row4 = [self.pixel(img, x, y) for x in range(16, 80) for y in range(48, 64)]
        self.assertFalse(set(row4) & set(pic), "the text left the sixel under it")
        self.placed(img, "quad", 3, 5, rows=range(32, 48), part=(0, 32, 16, 48))
        self.blank(img, 5, 5, 4, 1)
        self.placed(img, "quad", 9, 5, rows=range(32, 48), part=(48, 32, 64, 48))
        # the kitty picture above text is whole; the one below text is whole
        # on the rows nothing was written on
        self.placed(img, "quad", 23, 3)
        self.placed(img, "quad", 43, 3, rows=list(range(0, 16)) + list(range(32, 48)))
        # on row 4 of the picture below text, columns 43 to 50, the # glyphs
        # are drawn over the picture, which shows between them
        seen = {self.pixel(img, x, y) for x in range(42 * 8, 50 * 8) for y in range(48, 64)}
        self.assertIn(self.GLYPH, seen)
        self.assertTrue({t3_pictures.eight(c) for c in (t3_pictures.RED, t3_pictures.GREEN,
                                                        t3_pictures.BLUE, t3_pictures.YELLOW)}
                        <= seen)

    def test_delete(self):
        img = self.baseline("img-delete")
        self.placed(img, "quad", 3, 3)
        self.placed(img, "quad", 13, 9)
        for col in (13, 23, 33):
            with self.subTest(col):
                self.blank(img, col, 3, 8, 3)

    def test_scroll(self):
        img = self.baseline("img-scroll")
        for col in (3, 20):
            with self.subTest(col):
                self.placed(img, "bands", col, 1, part=(0, 32, 64, 96))
        img = self.baseline("img-scrollback")
        for col in (3, 20):
            with self.subTest(scrollback=col):
                self.placed(img, "bands", col, 2)

    def test_tmux_page(self):
        # tmux has exited and the page cleared: grey text on black, no
        # colored pixel of the video left anywhere
        img = self.baseline("img-tmux-pane")
        colored = [(x, y) for y in range(img.height) for x in range(img.width)
                   if len(set(self.pixel(img, x, y))) > 1]
        self.assertEqual(colored[:4], [])
        self.assertNotEqual(img.data, bytes(len(img.data)))

    def test_animation(self):
        # the quarters on the frame the screen stopped them on, and the
        # child on the last of its frames, played once
        img = self.baseline("img-animation")
        self.placed(img, "anim-stopped", 5, 3)
        self.placed(img, "anim-ended", 20, 3)

    def test_iterm2(self):
        img = self.baseline("img-iterm2")
        self.placed(img, "quad", 3, 3)
        self.placed(img, t3_pictures.GIF_FRAMES[-1], 15, 3)
        self.scaled(img, 27, 3, 128, 96)
        self.scaled(img, 47, 3, 32, 24)

    def test_placeholder(self):
        # the picture followed its cells from column 5 to 35, and the
        # 32-bit image id drew the child
        img = self.baseline("img-placeholder")
        self.placed(img, "quad", 35, 3)
        self.blank(img, 5, 3, 8, 3)
        self.placed(img, "child", 5, 9)

    def test_png(self):
        img = self.baseline("img-png")
        self.placed(img, "quad", 3, 3)
        self.placed(img, "disc", 23, 3)
        self.shows_through(img, "disc", 23, 3)
        self.placed(img, "quad", 43, 3)
        self.placed(img, "quad", 63, 3)


class DefaultVariantsTest(unittest.TestCase):
    """The default display variants: their console built with images, the
    baselines that judge each case, and the benchmark's CPU figure."""

    VARIANT = "2d-1366x768-potato"

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.root = os.path.join(self.dir.name, "baselines")
        os.makedirs(os.path.join(self.root, self.VARIANT))

    def baseline(self, screen):
        t3img.write_png(os.path.join(self.root, self.VARIANT, screen + ".png"),
                        t3img.Image(8, 8, bytes(8 * 8 * 3)))

    def test_default_variants(self):
        # Every default variant draws the image screens, so its console is
        # built with images, and with scroll-pan and split, as the packages
        # are, and the GL one, which draws on the GPU path, with gpu too;
        # baselines judge each one. The 2D ones play the test repository's
        # test cases, which tier 2 draws with bidi, as the packages are
        # built, so they need bidi too.
        for name in t3_scenario.DEFAULT_VARIANTS:
            with self.subTest(name):
                v = t3_scenario.VARIANTS[name]
                features = (["gpu", "images", "scroll-pan", "split"] if name == "gl-1280x800"
                            else ["bidi", "images", "scroll-pan", "split"])
                self.assertEqual(v["tree_features"], features)
                self.assertIn(name, t3_scenario.baseline_cases())
                self.assertEqual(t3_scenario.check_tree_features([name], {"tree_features": []}),
                                 ["%s needs a tree whose console is built with %s, and the "
                                  "tree's was built with no features; make tier3 and make "
                                  "tier3-images build one" % (name, " ".join(features))])

    def test_density(self):
        # The default variants' configurations state the density that draws
        # the text font set's first source, DejaVu Sans Mono, at 16 points in
        # a 10x19 cell:
        # 16 x 86 / 72 = 19.1 pixels, and 32 points in a 38-pixel cell.
        for name in t3_scenario.DEFAULT_VARIANTS:
            with self.subTest(name):
                with open(os.path.join(t3_common.GUEST, t3_scenario.VARIANTS[name]["conf"])) as f:
                    conf = f.read()
                self.assertIn("\ndisplay-dpi=86\n", conf)
                size = int(re.search(r"^font-size=(\d+)$", conf, re.M).group(1))
                self.assertEqual(round(size * 86 / 72), {16: 19, 32: 38}[size])

    def test_the_report_names_each_baseline(self):
        # The report names the baseline that judged each case: its own in
        # BASELINES/VARIANT/, vt-restore cjk's, photo-scrollforward
        # photo-scroll's, and none for a check.
        with mock.patch.object(t3_evaluate, "BASELINES", self.root):
            meta = t3_scenario.failure_meta("no boot")
            baselines = {e["name"].split("/", 1)[1]: e["baseline"]
                       for e in t3_scenario.evaluate_variant(self.VARIANT, {}, meta, LOG)}
        named = lambda screen: t3_common.rel(os.path.join(self.root, self.VARIANT,
                                                          screen + ".png"))
        for case, screen in (("cjk", "cjk"), ("vt-restore", "cjk"), ("emoji", "emoji"),
                             ("photo-scrollforward", "photo-scroll")):
            with self.subTest(case):
                self.assertEqual(baselines[case], named(screen))
        self.assertIsNone(baselines["vt-switch"])

    def test_the_gpu_variant_is_judged_by_the_cpu_paths_captures(self):
        # gpu-1280x800 draws 2d-1280x800's screens with hwaccel on, on a
        # guest render node, must log the gpu renderer, and no baseline
        # judges it: each case is judged by 2d-1280x800's capture of it in
        # the same run, byte for byte (ADR-1303 D1)
        v = t3_scenario.VARIANTS["gpu-1280x800"]
        self.assertEqual((v["renderer"], v["conf"], v["verdict"]),
                         ("gpu", "vtium-hwaccel.conf", "capture"))
        self.assertEqual(t3_scenario.SAME_AS_CAPTURE["gpu-1280x800"], "2d-1280x800")
        self.assertTrue(t3_scenario.uses_virgl("gpu-1280x800"))
        self.assertIn("gpu", v["tree_features"])
        self.assertNotIn("gpu-1280x800", t3_scenario.baseline_cases())
        with open(os.path.join(t3_common.GUEST, v["conf"])) as f:
            self.assertIn("\nhwaccel\n", f.read())
        # a console that drew the variant on the CPU path fails every case
        errors, drop = t3_scenario.variant_errors(
            None, ["Display Virtual-1 with backend [drm2d] text renderer [cpu], cell size 10x19"],
            "gpu", {}, {}, None)
        self.assertTrue(drop)
        self.assertIn("did not draw with gpu", errors[0])

    def test_the_gl_variant_is_judged_by_the_cpu_paths_baselines(self):
        # gl-1280x800 draws with hwaccel on, must log the gpu renderer, and
        # each case is judged by 2d-1280x800's baseline of it, exactly, as
        # the GPU path draws the CPU path's bytes (ADR-1303 D1, D11). The
        # variant has no baselines of its own.
        v = t3_scenario.VARIANTS["gl-1280x800"]
        self.assertEqual((v["renderer"], v["conf"]), ("gpu", "vtium-gl.conf"))
        self.assertTrue(t3_scenario.uses_virgl("gl-1280x800"))
        self.assertIn("gpu", v["tree_features"])
        self.assertNotIn("verdict", v)
        self.assertIn("gl-1280x800", t3_scenario.baseline_cases())
        self.assertEqual(t3_evaluate.BASELINES_OF["gl-1280x800"], "2d-1280x800")
        self.assertFalse(os.path.exists(os.path.join(t3_evaluate.BASELINES, "gl-1280x800")))
        with open(os.path.join(t3_common.GUEST, v["conf"])) as f:
            self.assertIn("\nhwaccel\n", f.read())
        for case, screen in (("sgr", "sgr"), ("vt-restore", "cjk"),
                             ("photo-scrollforward", "photo-scroll")):
            with self.subTest(case):
                self.assertEqual(t3_evaluate.baseline_for("gl-1280x800", case),
                                 t3_evaluate.baseline_for("2d-1280x800", screen))
        # a baseline of 2d-1280x800's in this tree's baselines: a capture with
        # the same bytes passes, one pixel off fails, and an unapproved 2d
        # baseline makes the gl case unapproved too
        os.makedirs(os.path.join(self.root, "2d-1280x800"))
        black = t3img.Image(4, 4, bytes(4 * 4 * 3))
        t3img.write_png(os.path.join(self.root, "2d-1280x800", "sgr.png"), black)
        ppm = os.path.join(self.dir.name, "sgr.ppm")
        run = os.path.join(self.dir.name, "run")
        with mock.patch.object(t3_evaluate, "RUNDIR", run), \
                mock.patch.object(t3_evaluate, "UNAPPROVED", {}):
            t3_qemu.write_ppm(ppm, black)
            entry = t3_evaluate.evaluate("gl-1280x800", "sgr", ppm, {}, LOG, root=self.root)
            self.assertEqual(entry["status"], "pass")
            self.assertEqual(entry["baseline"], t3_common.rel(
                os.path.join(self.root, "2d-1280x800", "sgr.png")))
            t3_qemu.write_ppm(ppm, t3img.Image(4, 4, bytes([1]) + bytes(4 * 4 * 3 - 1)))
            entry = t3_evaluate.evaluate("gl-1280x800", "sgr", ppm, {}, LOG, root=self.root)
            self.assertEqual(entry["status"], "fail")
            with mock.patch.object(t3_evaluate, "UNAPPROVED", {"2d-1280x800/sgr": "why"}):
                entry = t3_evaluate.evaluate("gl-1280x800", "sgr", ppm, {}, LOG, root=self.root)
                self.assertEqual(entry["status"], "unapproved")
            # an unapproved row in the gl variant's own name judges nothing:
            # the case stays failed, and the preflight refuses the row
            with mock.patch.object(t3_evaluate, "UNAPPROVED", {"gl-1280x800/sgr": "why"}):
                entry = t3_evaluate.evaluate("gl-1280x800", "sgr", ppm, {}, LOG, root=self.root)
                self.assertEqual(entry["status"], "fail")
            self.assertEqual(
                t3_evaluate.check_baselines({"gl-1280x800": ["sgr"]}, self.root,
                                          {"gl-1280x800/sgr": "why"}),
                ["unapproved.tsv lists gl-1280x800/sgr, which has no baseline"])
            # a baseline of 2d-1280x800's that only gl-1280x800 compares with
            # is used
            self.assertEqual(t3_evaluate.check_baselines({"gl-1280x800": ["sgr"]}, self.root), [])
            # a baseline in a gl-1280x800 directory is one no case draws
            os.makedirs(os.path.join(self.root, "gl-1280x800"))
            t3img.write_png(os.path.join(self.root, "gl-1280x800", "sgr.png"), black)
            self.assertEqual(
                t3_evaluate.check_baselines({"gl-1280x800": ["sgr"]}, self.root),
                ["%s is a baseline no case draws" % t3_common.rel(
                    os.path.join(self.root, "gl-1280x800", "sgr.png"))])
            os.unlink(os.path.join(self.root, "gl-1280x800", "sgr.png"))
            # with sgr none of the variant's cases, its 2d baseline is a stray
            self.assertEqual(
                t3_evaluate.check_baselines({"gl-1280x800": ["cjk"]}, self.root),
                ["%s is a baseline no case draws" % t3_common.rel(
                    os.path.join(self.root, "2d-1280x800", "sgr.png"))])
        # a console that drew the variant on the CPU path fails every case
        errors, drop = t3_scenario.variant_errors(
            None, ["Display Virtual-1 with backend [drm2d] text renderer [cpu], cell size 10x19"],
            "gpu", {}, {}, None)
        self.assertTrue(drop)

    def test_judge_by_capture_passes_identical_bytes_and_refuses_a_run_without_the_cpu_variant(self):
        run = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, run)
        black = t3img.Image(2, 2, bytes(12))
        white = t3img.Image(2, 2, bytes([255]) * 12)
        for variant, case, img in (("gpu-1280x800", "same", black),
                                   ("2d-1280x800", "same", black),
                                   ("gpu-1280x800", "other", black),
                                   ("2d-1280x800", "other", white),
                                   ("gpu-1280x800", "lonely", black)):
            os.makedirs(os.path.join(run, variant), exist_ok=True)
            t3img.write_png(os.path.join(run, variant, case + ".ppm"), img)

        def entry(variant, case, status):
            return {"name": "%s/%s" % (variant, case), "status": status}

        def results():
            gpu = [entry("gpu-1280x800", c, "capture") for c in ("same", "other", "lonely")]
            gpu += [entry("gpu-1280x800", "broken", "fail"),
                    entry("gpu-1280x800", "vt-switch", "pass")]
            cpu = [entry("2d-1280x800", c, "fail") for c in ("same", "other")]
            return {"gpu-1280x800": (gpu, {}), "2d-1280x800": (cpu, {})}

        with mock.patch.object(t3_scenario, "RUNDIR", run):
            both = results()
            t3_scenario.judge_by_capture(["2d-1280x800", "gpu-1280x800"], both)
            got = {e["name"].split("/")[1]: (e["status"], e.get("error"))
                   for e in both["gpu-1280x800"][0]}
            # the CPU variant's own verdict, here a baseline's failure, does
            # not move to the GPU variant
            self.assertEqual(got["same"], ("pass", None))
            self.assertEqual(got["other"],
                             ("fail", "4 pixel(s) differ from 2d-1280x800's capture"))
            self.assertEqual(got["lonely"], ("fail", "2d-1280x800 drew no capture of lonely"))
            self.assertEqual(got["broken"], ("fail", None))
            self.assertEqual(got["vt-switch"], ("pass", None))
            self.assertEqual([e["status"] for e in both["2d-1280x800"][0]], ["fail", "fail"])
            # a run without 2d-1280x800 judges nothing as passed
            alone = results()
            t3_scenario.judge_by_capture(["gpu-1280x800"], alone)
            for e in alone["gpu-1280x800"][0][:3]:
                self.assertEqual(e["status"], "fail", e["name"])
                self.assertIn("which this run did not draw", e["error"])

    def test_baselines_are_cases(self):
        # A baseline of the variant must be one of its cases.
        self.baseline("cjk")
        self.baseline("stray")
        cases = {v: c for v, c in t3_scenario.baseline_cases().items() if v == self.VARIANT}
        self.assertEqual(t3_evaluate.check_baselines(cases, self.root),
                         ["%s is a baseline no case draws" % t3_common.rel(
                             os.path.join(self.root, self.VARIANT, "stray.png"))])

    def test_tree_features(self):
        # A tree built for a run has the features declared and those its
        # variants need, each once.
        for declared, variants, want in (
                (None, ["2d-potato-min"], []),
                (None, t3_scenario.DEFAULT_VARIANTS,
                 ["bidi", "gpu", "images", "scroll-pan", "split"]),
                (None, ["2d-1280x800", "2d-7680x2160"], ["bidi", "images", "scroll-pan", "split"]),
                (["logind"], [self.VARIANT], ["bidi", "images", "logind", "scroll-pan", "split"]),
                (["images"], [self.VARIANT, "2d-potato-min"], ["bidi", "images", "scroll-pan", "split"]),
                ([], ["images-640x480", "2d-640x480-psf16"], ["images"])):
            with self.subTest(declared=declared, variants=variants):
                self.assertEqual(t3.tree_features(declared, variants), want)

    def test_unapproved_rate(self):
        # An unapproved baseline passes the case's pixels, but not its
        # figures: mpv-sixel with an unapproved baseline is still judged on
        # its rate, so a video that showed no frame fails, and one that
        # kept up stays unapproved.
        variant = "2d-1280x800"
        baseline = t3_evaluate.baseline_for(variant, "mpv-sixel", t3_evaluate.BASELINES)[0]
        # the maintainer accepted mpv-sixel's baseline on 2026-11-05, so the
        # test lists it as unapproved itself
        listed = mock.patch.dict(t3_evaluate.UNAPPROVED,
                                 {"%s/mpv-sixel" % variant: "an unapproved baseline for this test"})
        listed.start()
        self.addCleanup(listed.stop)
        ppm = os.path.join(self.dir.name, "mpv-sixel.ppm")
        t3_qemu.write_ppm(ppm, t3img.read(baseline))
        fine = {"mpv_frames": 150, "mpv_per_s": 29.1, "presented_per_s": 59.0,
                "console_cpu_ms_per_mpv_frame": 6.733}
        for figures, status in ((dict(fine, mpv_frames=0), "fail"), (fine, "unapproved"),
                                (dict(fine, console_cpu_ms_per_mpv_frame=375.8), "fail")):
            with self.subTest(figures=figures), \
                    mock.patch.object(t3_evaluate, "RUNDIR", os.path.join(self.dir.name, "run")):
                entry = t3_evaluate.evaluate(variant, "mpv-sixel", ppm,
                                             {"bench": {"mpv-sixel": figures}}, LOG,
                                             t3_evaluate.BASELINES)
                self.assertEqual(entry["status"], status)
                self.assertIn("judged, it would be pass", entry["note"])

    def test_console_pid(self):
        # acceptance.inc's console_pid finds the console a benchmark screen
        # runs under: the nearest ancestor named vtium, or kmscon, and none
        # under any other name, so the CPU figure is never another
        # program's.
        with open(os.path.join(t3_common.GUEST, "screens", "acceptance.inc")) as f:
            func = re.search(r"^console_pid\(\) \{\n.*?^\}\n", f.read(), re.M | re.S).group(0)
        script = os.path.join(self.dir.name, "pid.sh")
        with open(script, "w") as f:
            f.write(func + "console_pid || echo none\n")
        for name, found in (("vtium", True), ("kmscon", True), ("vtium-config", False)):
            with self.subTest(name):
                console = os.path.join(self.dir.name, name)
                shutil.copy("/bin/bash", console)
                out = subprocess.run([console, "-c", "echo $$; bash %s; true" % shlex.quote(script)],
                                     capture_output=True, text=True, check=True).stdout.split()
                self.assertEqual(out[1], out[0] if found else "none")


class ShowcaseTest(unittest.TestCase):
    """The showcase (ADR-1502 D6, t3_showcase.py): its variant, whose cases
    are captures that judge nothing, its scenes, its pinned fonts and frits,
    its pictures, and the page it composes from a run."""

    VARIANT = "showcase-1920x1080"
    SCREENS = ["showcase-shell", "showcase-double-size",
               "showcase-fonts-iosevka", "showcase-fonts-terminus", "showcase-fonts-unifont",
               "showcase-fonts-jetbrains", "showcase-glyph-fit", "showcase-ligatures",
               "showcase-syllables", "showcase-emoji", "showcase-scripts",
               "showcase-text", "showcase-color", "showcase-boxes", "showcase-pictures",
               "showcase-pointer"]
    # Each scene's category and whether it is the category's hero, as
    # ADR-1502 D6 and its hero rule place them.
    PLACES = {"showcase-shell.sh": ("front page", False),
              "showcase-double-size.sh": ("text and fonts", True),
              "showcase-fonts.inc": ("text and fonts", False),
              "showcase-glyph-fit.sh": ("text and fonts", False),
              "showcase-ligatures.sh": ("text and fonts", False),
              "showcase-syllables.sh": ("scripts and emoji", True),
              "showcase-emoji.sh": ("scripts and emoji", False),
              "showcase-scripts.sh": ("scripts and emoji", False),
              "showcase-text.sh": ("styles and modes", True),
              "showcase-color.sh": ("color", True),
              "showcase-boxes.sh": ("lines and blocks", True),
              "showcase-pictures.sh": ("pictures", True),
              "showcase-pointer.sh": ("input and pointer", True)}
    FIGURES = {"showcase-osc52-copy.svg": "input and pointer",
               "showcase-rtl-paragraphs.svg": "scripts and emoji",
               "showcase-synchronized-output.svg": "styles and modes",
               "concepts-heads-parts.svg": "displays and VTs",
               "concepts-heads-mirror.svg": "displays and VTs",
               "concepts-vt-handover.svg": "displays and VTs"}

    # A grid of three panes of 4x3 pixels for the stand-in run's captures,
    # which are 32 pixels wide and 12 tall.
    PANES = [("double-size.png", 0, 0), ("emoji.png", 28, 9), ("hero.png", 5, 4)]

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)

    def test_variant(self):
        # The default machine at 1920x1080 with a build with images and bidi
        # on the CPU renderer, run only when named, its cases the scenes alone: no VT
        # switch, no baseline.
        v = t3_scenario.VARIANTS[self.VARIANT]
        self.assertIn("xres=1920,yres=1080", v["device"])
        self.assertEqual((v["cpus"], v["memory_mb"], v["renderer"], v["tree_features"]),
                         (4, 4096, "cpu", ["bidi", "images"]))
        self.assertEqual((v["verdict"], v["conf"]), ("capture", "vtium-showcase.conf"))
        self.assertEqual(t3_scenario.variant_cases(self.VARIANT), self.SCREENS)
        self.assertEqual(t3_showcase.SCREENS, self.SCREENS)
        self.assertNotIn(self.VARIANT, t3_scenario.DEFAULT_VARIANTS)
        self.assertFalse(os.path.exists(os.path.join(t3_common.BASELINES, self.VARIANT)))
        self.assertNotIn(self.VARIANT, t3_scenario.baseline_cases())

    def evaluated(self, captured=True, meta=None):
        cap = None
        if captured:
            cap = os.path.join(self.dir.name, "cap.png")
            t3img.write_png(cap, t3img.Image(8, 8, bytes(8 * 8 * 3)))
        with mock.patch.object(t3_evaluate, "RUNDIR", os.path.join(self.dir.name, "run")):
            return t3_evaluate.evaluate(self.VARIANT, "showcase-text", cap, meta or {}, LOG,
                                        verdict="capture")

    def test_capture_judges_nothing(self):
        # A capture carries the status capture, with no baseline and no
        # difference counted; a case with no capture, or one the scenario
        # found wrong, fails.
        e = self.evaluated()
        self.assertEqual((e["status"], e["baseline"], e["stats"]["pixels"]),
                         ("capture", None, 0))
        self.assertTrue(e["actual"].endswith("showcase-text.png"))
        self.assertEqual(self.evaluated(captured=False)["status"], "fail")
        e = self.evaluated(meta={"errors": {"showcase-text": "the font switch failed"}})
        self.assertEqual((e["status"], e["error"]), ("fail", "the font switch failed"))
        # a variant with no verdict of its own is judged by its baseline
        with mock.patch.object(t3_evaluate, "RUNDIR", os.path.join(self.dir.name, "run")):
            cap = os.path.join(self.dir.name, "cap.png")
            e = t3_evaluate.evaluate(self.VARIANT, "showcase-text", cap, {}, LOG,
                                     self.dir.name)
        self.assertEqual(e["status"], "missing")

    def test_scenes(self):
        # Every screen is a script in guest/screens. The showcase finds its
        # scenes by their header lines, each in its category, the shell
        # session first, and each scene's image named for its script. Every
        # scene takes a caption and alt text from its header, with the lines
        # that sort it left out, and switches the console to its own font
        # set, so the order the variant draws them in changes nothing.
        for screen in self.SCREENS:
            with self.subTest(screen):
                path = os.path.join(t3_common.GUEST, "screens", screen + ".sh")
                self.assertTrue(os.access(path, os.X_OK), path)
        found = t3_showcase.SCENES
        self.assertEqual({s.script: (s.category, s.hero) for s in found}, self.PLACES)
        self.assertEqual((found[0].script, found[0].image), ("showcase-shell.sh", "hero.png"))
        self.assertEqual([s.image for s in found],
                         ["hero.png", "double-size.png", "fonts.png", "glyph-fit.png",
                          "ligatures.png", "syllables.png", "emoji.png", "scripts.png", "text.png", "color.png",
                          "boxes.png", "pictures.png", "pointer.png"])
        self.assertEqual(t3_showcase.header_faults(), [])
        for scene in found:
            with self.subTest(scene.script):
                text, alt = t3_showcase.caption(scene.script)
                self.assertTrue(text and alt, scene.script)
                for word in ("alt:", "shellcheck", "category:", "hero:", "front page"):
                    self.assertNotIn(word, text + alt)
                with open(os.path.join(t3_common.GUEST, "screens", scene.script)) as f:
                    self.assertRegex(f.read(), r"\n\s*switch_font \S+\n")
        text, _ = t3_showcase.caption("showcase-fonts.inc")
        self.assertIn("(../fonts.md)", text)

    def test_header_keeps_the_sorting_lines_out_of_the_caption(self):
        # t3_evaluate.header puts a scene's category and hero lines in
        # fields of their own, so neither reaches the caption or the alt
        # text of the page, or the caption of a tier 3 report.
        script = os.path.join(self.dir.name, "showcase-x.sh")
        with open(script, "w") as f:
            f.write("#!/bin/bash\n# category: color\n# hero: yes\n# Colors.\n"
                    "# alt: Swatches.\n\nprintf x\n")
        head = t3_evaluate.header(None, script)
        self.assertEqual((head[""], head["alt"], head["category"], head["hero"]),
                         (["Colors."], ["Swatches."], ["color"], ["yes"]))

    def screens(self, scripts, figures=None, borrowed=None, pages=None):
        """A screens directory and a figures directory in the temporary
        directory, holding `scripts`, {name: header lines}, and `figures`,
        {name: (comment lines, whether its claim file exists)}. `borrowed`
        gives the lines of the figures' list of borrowed figures, each a
        list of fields, and `pages` {path: text} the pages beside the
        figures' directory, as docs/ holds docs/figures and the pages."""
        screens = os.path.join(self.dir.name, "screens")
        figs = os.path.join(self.dir.name, "figures")
        os.makedirs(screens, exist_ok=True)
        os.makedirs(figs, exist_ok=True)
        if borrowed is not None:
            with open(os.path.join(figs, t3_showcase.BORROWED), "w") as f:
                f.write("# borrowed figures\n" + "".join("\t".join(r) + "\n" for r in borrowed))
        for path, text in (pages or {}).items():
            os.makedirs(os.path.dirname(os.path.join(self.dir.name, path)), exist_ok=True)
            with open(os.path.join(self.dir.name, path), "w") as f:
                f.write(text)
        for name, lines in scripts.items():
            with open(os.path.join(screens, name), "w") as f:
                f.write("#!/bin/bash\n" + "".join("# %s\n" % line for line in lines) +
                        "\nprintf x\n")
        for name, (lines, claims) in (figures or {}).items():
            with open(os.path.join(figs, name), "w") as f:
                f.write("".join("<!-- %s -->\n" % line for line in lines) + "<svg/>\n")
            if claims:
                open(os.path.join(figs, name[:-4] + ".claims.tsv"), "w").close()
        return screens, figs

    def test_scenes_are_found_by_their_header(self):
        # A script showcase-NAME.sh is a scene when its header names a
        # category, and its image is NAME.png; the shell session's is
        # hero.png. The fonts scene's bands are no scenes of their own, nor
        # is a script with no category, or one that is not showcase-*.sh. The order is the
        # front page, then the categories in D6's order, the hero first and
        # the others by name.
        screens, _ = self.screens({
            "showcase-shell.sh": ["category: front page", "The shell."],
            "showcase-zebra.sh": ["category: color", "Stripes.", "alt: Stripes."],
            "showcase-blue.sh": ["category: color", "hero: yes", "Blue.", "alt: Blue."],
            "showcase-apple.sh": ["category: color", "Red.", "alt: Red."],
            "showcase-words.sh": ["category: text and fonts", "hero: yes", "Words."],
            "showcase-fonts-iosevka.sh": ["A band."],
            "showcase-draft.sh": ["A scene with no category yet."],
            "showcase-fonts.inc": ["category: text and fonts", "Fonts."],
            "sgr.sh": ["category: color", "Not a scene."]})
        found = t3_showcase.scenes(screens)
        self.assertEqual([(s.script, s.image, s.cases) for s in found], [
            ("showcase-shell.sh", "hero.png", ["showcase-shell"]),
            ("showcase-words.sh", "words.png", ["showcase-words"]),
            ("showcase-fonts.inc", "fonts.png", t3_showcase.FONT_BANDS),
            ("showcase-blue.sh", "blue.png", ["showcase-blue"]),
            ("showcase-apple.sh", "apple.png", ["showcase-apple"]),
            ("showcase-zebra.sh", "zebra.png", ["showcase-zebra"])])
        self.assertEqual(t3_showcase.caption("showcase-blue.sh", screens), ("Blue.", "Blue."))

    def test_header_faults(self):
        # Each wrong header line is named: a scene with no category, one no
        # list names, a second category line, the front page named by
        # another scene, a band with a category, a hero line that is not
        # yes, a category with no hero and one with two; and a figure with
        # no category or an unknown one, no caption, no alt text or no
        # claim file. Right headers give none, and compose refuses to write
        # while there is one.
        good = {"showcase-shell.sh": ["category: front page", "The shell."],
                "showcase-a.sh": ["category: color", "hero: yes", "A."]}
        screens, figs = self.screens(good, {
            "showcase-right.svg": (["category: pictures", "caption: It moves.",
                                    "alt: Two panels."], True)})
        self.assertEqual(t3_showcase.header_faults(screens, figs), [])
        cases = [
            ({"showcase-b.sh": ["The color b."]}, {}, "showcase-b.sh names no category"),
            ({"showcase-b.sh": ["category: colour"]}, {},
             "showcase-b.sh names the category 'colour', which is not one of"),
            ({"showcase-b.sh": ["category: pictures", "category: color", "hero: yes"]}, {},
             "showcase-b.sh names 2 categories"),
            ({"showcase-b.sh": ["category: front page"]}, {},
             "showcase-b.sh names the front page, which only showcase-shell.sh may name"),
            ({"showcase-shell.sh": ["category: color", "The shell."]}, {},
             "showcase-shell.sh names the category 'color'; the shell session is the front "
             "page's hero"),
            ({"showcase-fonts-unifont.sh": ["category: text and fonts"]}, {},
             "showcase-fonts-unifont.sh is a band of the fonts scene"),
            ({"showcase-b.sh": ["category: color", "hero: no"]}, {},
             "showcase-b.sh has the hero line `# hero: no`"),
            ({"showcase-b.sh": ["category: pictures"]}, {},
             "the category pictures has scenes and no hero"),
            ({"showcase-b.sh": ["category: color", "hero: yes"]}, {},
             "the category color has 2 heroes, showcase-a.sh, showcase-b.sh"),
            ({}, {"showcase-x.svg": (["caption: C.", "alt: A."], True)},
             "showcase-x.svg names no category"),
            ({}, {"showcase-x.svg": (["category: motion", "caption: C.", "alt: A."], True)},
             "showcase-x.svg names the category 'motion'"),
            ({}, {"showcase-x.svg": (["category: color", "alt: A."], True)},
             "showcase-x.svg has no caption"),
            ({}, {"showcase-x.svg": (["category: color", "caption: C."], True)},
             "showcase-x.svg has no alt text"),
            ({}, {"showcase-x.svg": (["category: color", "caption: C.", "alt: A."], False)},
             "showcase-x.svg has no claim file beside it, showcase-x.claims.tsv"),
        ]
        for scripts, figures, fault in cases:
            with self.subTest(fault):
                shutil.rmtree(self.dir.name)
                os.makedirs(self.dir.name)
                screens, figs = self.screens({**good, **scripts}, figures)
                faults = t3_showcase.header_faults(screens, figs)
                self.assertEqual(len(faults), 1, faults)
                self.assertIn(fault, faults[0])
                with self.assertRaisesRegex(RuntimeError, "header lines are wrong"):
                    t3_showcase.compose(os.path.join(self.dir.name, "run"),
                                        os.path.join(self.dir.name, "report.json"),
                                        os.path.join(self.dir.name, "out"), screens, figs)

    def test_borrowed_figure_faults(self):
        # A figure another page shows is used as it is: the list of borrowed
        # figures names it, its category, that page and a caption, and the
        # showcase takes its alt text from that page. It needs no claim file
        # of its own. A line with a field missing, a figure that is not
        # there, a page that does not show it and an unknown category are
        # each named, and the figure with the fault is left out.
        good = {"showcase-shell.sh": ["category: front page", "The shell."]}
        page = {"concepts/x.md": "Text.\n\n![A [bracketed] alt text.](../figures/concepts-x.svg)\n"}
        figures = {"concepts-x.svg": (["no comment lines of its own"], False)}
        row = ["concepts-x.svg", "displays and VTs", "concepts/x.md", "It switches."]
        screens, figs = self.screens(good, figures, [row], page)
        self.assertEqual(t3_showcase.header_faults(screens, figs), [])
        [fig] = t3_showcase.figures(figs)
        self.assertEqual((fig.file, fig.category, fig.caption, fig.alt, fig.page),
                         ("concepts-x.svg", "displays and VTs", "It switches.",
                          "A [bracketed] alt text.", "concepts/x.md"))
        cases = [
            (row[:3], "showcase-borrowed.tsv line 2 has 3 fields"),
            (["concepts-y.svg"] + row[1:], "names concepts-y.svg, which is not in the figures'"),
            (row[:2] + ["concepts/y.md"] + row[3:], "says concepts/y.md shows concepts-x.svg, "
                                                    "but that page has no image of it"),
            (row[:1] + ["motion"] + row[2:], "concepts-x.svg names the category 'motion'"),
        ]
        for line, fault in cases:
            with self.subTest(fault):
                shutil.rmtree(self.dir.name)
                os.makedirs(self.dir.name)
                screens, figs = self.screens(good, figures, [line], page)
                faults = t3_showcase.header_faults(screens, figs)
                self.assertEqual(len(faults), 1, faults)
                self.assertIn(fault, faults[0])

    def test_a_category_with_figures_alone(self):
        # A category with figures and no scenes shows its first figure on
        # the showcase page in place of a hero, and links its page as a page
        # of figures; that page says it holds figures, and a category of
        # screens says it holds screens.
        screens, figs = self.screens(
            {"showcase-shell.sh": ["category: front page", "The shell.", "alt: A shell."],
             "showcase-a.sh": ["category: color", "hero: yes", "Red.", "alt: Red."]},
            {"showcase-x.svg": (["category: pictures", "caption: It scrolls.",
                                 "alt: Two panels."], True),
             "showcase-y.svg": (["category: pictures", "caption: It moves.",
                                 "alt: Three panels."], True)})
        with open(self.run_dir()[1]) as f:
            report = json.load(f)
        page = t3_showcase.page(report, "2026-11-15", screens, figs)
        self.assertIn("## Pictures\n\n![Two panels.](../figures/showcase-x.svg)\n\nIt scrolls.\n\n"
                      "[Every figure of pictures](pictures.md)\n", page)
        self.assertNotIn("showcase-y.svg", page)
        self.assertIn("[Every screen of color](color.md)", page)
        shown = t3_showcase.shown(screens, figs)
        pictures = t3_showcase.category_page("pictures", *shown["pictures"])
        self.assertIn("\n\nThese figures are part of [vtium's showcase](README.md)", pictures)
        self.assertLess(pictures.index("showcase-x.svg"), pictures.index("showcase-y.svg"))
        color = t3_showcase.category_page("color", *shown["color"])
        self.assertIn("\n\nThese screens are part of [vtium's showcase](README.md)", color)
        small = t3_showcase.category_page(t3_showcase.SMALL_MACHINES,
                                          *shown[t3_showcase.SMALL_MACHINES])
        self.assertEqual(small.count("These screens"), 1, small)

    def test_small_captions_stand_alone(self):
        # The page shows the hero of the small machines without the other
        # baseline, so each caption names the build and its display itself
        # and points back at nothing.
        for src, _, alt, text in t3_showcase.SMALL:
            with self.subTest(src):
                size = re.search(r"2d-(\d+)x(\d+)-", src).groups()
                self.assertIn("vtium's minspec build draws this on a %s×%s display" % size, text)
                self.assertIn("%s×%s" % size, alt)
                self.assertNotRegex(text, r"\b(same|also)\b")

    def test_the_menu_lists_each_category_page(self):
        # zensical.toml keeps each category's page out of the menu by name,
        # so a page the menu neither lists nor names fails the site's check.
        with open(os.path.join(t3_common.ROOT, "zensical.toml")) as f:
            text = f.read()
        listed = re.findall(r"^/showcase/(\S+)$", text, re.M)
        self.assertEqual(listed, ["%s.md" % t3_showcase.slug(c) for c in t3_showcase.CATEGORIES])

    def test_captions_show_only_what_their_scenes_send(self):
        # A caption names a style only when its scene sends it, and no
        # caption describes vtium by comparison with another terminal.
        words = {"7": r"\b(reverse|reversed|inverse)\b", "9": r"\b(strike|struck)\b",
                 "53": r"\boverlined?\b"}
        for scene in t3_showcase.SCENES:
            text, _ = t3_showcase.caption(scene.script)
            with self.subTest(scene.script):
                self.assertNotRegex(text, r"(?i)\bas (the )?[\w ]*terminals? (did|do|does)\b")
                sent = set()
                for case in scene.cases:
                    data = self.scene_bytes(case) + self.fixtures(case)
                    sent |= set(re.findall(r"\x1b\[([0-9;:]*)m", data.decode(errors="replace")))
                params = {p for seq in sent for p in seq.split(";")}
                for sgr, pattern in words.items():
                    if re.search(pattern, text):
                        self.assertIn(sgr, params, "the caption names %s" % pattern)
        for fig in t3_showcase.figures():
            with self.subTest(fig.file):
                self.assertNotRegex(fig.caption,
                                    r"(?i)\bas (the )?[\w ]*terminals? (did|do|does)\b")

    def test_figures(self):
        # The showcase's figures in docs/figures, each in its category with
        # a caption, alt text and a claim file whose rows include a test that
        # drives the behaviour.
        figs = t3_showcase.figures()
        self.assertEqual({f.file: f.category for f in figs}, self.FIGURES)
        for fig in figs:
            with self.subTest(fig.file):
                self.assertTrue(fig.caption and fig.alt)
                for word in ("caption:", "alt:", "category:"):
                    self.assertNotIn(word, fig.caption + fig.alt)
                if fig.page is not None:
                    continue
                self.assertTrue(fig.claims)
                with open(os.path.join(t3_showcase.FIGURES,
                                       fig.file[:-4] + ".claims.tsv")) as f:
                    rows = [line.rstrip("\n").split("\t") for line in f
                            if not line.startswith("#")]
                self.assertTrue(any(self.drives(row) for row in rows[1:]), fig.file)

    @staticmethod
    def drives(row):
        """Whether the claim row `row` is a test that drives a behaviour: its
        element says "test:" and its symbol is a function marked #[test] in
        its file."""
        element, file, symbol = row[:3]
        if "test:" not in element:
            return False
        with open(os.path.join(t3_common.ROOT, file)) as f:
            text = f.read()
        return re.search(r"#\[test\]\s*(?:(?://[^\n]*|#\[[^\]]*\])\s*)*fn %s\("
                         % re.escape(symbol.split("::")[-1]), text) is not None

    def test_drives(self):
        # A row is a driving test only when it says "test:" and names a
        # function marked #[test]; a row whose file merely sits under tests/
        # is not one.
        rtl = "crates/vtium-term/tests/bidi_frame.rs"
        self.assertTrue(self.drives(["3: test: x", rtl, "the_cursor_is_drawn_on_its_logical_cell"]))
        self.assertTrue(self.drives(["test: x", "crates/vtium/src/head/view/tests.rs",
                                     "a_synchronized_update_that_waits_is_never_drawn_in_part"]))
        self.assertFalse(self.drives(["3: the cursor", rtl,
                                      "the_cursor_is_drawn_on_its_logical_cell"]))
        self.assertFalse(self.drives(["2: test: x", "crates/vtium-term/src/order.rs",
                                      "RowOrder::visual_at"]))

    def scene_bytes(self, screen, screens=None, env=None):
        """What scene `screen` writes on the host, in a session of its own
        with no terminal, so its queries go nowhere and get no answer. It
        runs from `screens`, the guest's screens by default, with `env` added
        to its environment."""
        screens = screens or os.path.join(t3_common.GUEST, "screens")
        return subprocess.run(["bash", os.path.join(screens, screen + ".sh")],
                              stdin=subprocess.DEVNULL, capture_output=True, timeout=60,
                              start_new_session=True,
                              env={"PATH": os.environ["PATH"], "LC_ALL": "C.UTF-8",
                                   **(env or {})}).stdout

    @staticmethod
    def fixtures(screen):
        """The fixtures of the test cases that scene `screen` shows as a
        run view, their rows' text joined, with each `\\e` written as ESC;
        empty for a scene that draws its own bytes. On the host a run view
        scene prints only that its bytes are not on the disc, so the
        checks of what a scene sends read its test cases' fixtures."""
        ids = t3_showcase.run_views().get(screen, (0, 0, []))[2]
        out = b""
        for id in ids:
            with open(os.path.join(t3_showcase.TESTCASES, id + ".testcase"), "rb") as f:
                rows = f.read().split(b"\nfixture:\n", 1)[1]
            out += rows.replace(b"\\e", b"\x1b")
        return out

    @staticmethod
    def styles(data):
        """The SGR parameters `data` sets, the colors' own parameters left
        out: 38, 48 and 58 with 5 take one more, with 2 three more."""
        out = set()
        for seq in re.findall(rb"\x1b\[([0-9;:]*)m", data):
            params = seq.decode().split(";")
            i = 0
            while i < len(params):
                p = params[i]
                if p in ("38", "48", "58"):
                    i += {"5": 3, "2": 5}.get(params[i + 1] if i + 1 < len(params) else "", 1)
                    continue
                out.add(p)
                i += 1
        return out

    def test_scenes_show_only_what_vtium_draws_right(self):
        # No scene draws bold or blinking text, which vtium draws as the
        # regular face widened and blinking. Italic is allowed: vtium slants
        # the regular face where a font has no italic one.
        self.assertEqual(self.styles(b"\x1b[1;38;2;1;3;5m\x1b[3m\x1b[4:3;58:2::1:3:5m"),
                         {"1", "3", "4:3", "58:2::1:3:5"})
        for screen in self.SCREENS:
            with self.subTest(screen):
                data = self.scene_bytes(screen) + self.fixtures(screen)
                self.assertGreater(len(data), 100)
                self.assertFalse(self.styles(data) & {"1", "5", "6"})

    def test_text_and_fonts_scenes_show_the_styles(self):
        # The outline text scene and each band of the fonts scene show
        # italic, strike, dim, a curly underline, and raised and lowered text
        # (SGR 73 and 74); the text scene also overline, and an underline and
        # a strike on small text.
        for screen in ["showcase-text"] + [s for s in self.SCREENS if "fonts-" in s]:
            with self.subTest(screen):
                styles = self.styles(self.scene_bytes(screen))
                self.assertLessEqual({"3", "9", "2", "4:3", "73", "74"}, styles)
        self.assertLessEqual({"53", "73;4", "74;9"}, set(re.findall(
            r"\x1b\[([0-9;:]*)m", self.scene_bytes("showcase-text").decode())))

    def test_syllables_scene_keeps_one_color_in_each_syllable(self):
        # A change of foreground color or style inside a syllable draws its
        # clusters apart, so the syllables scene changes only the
        # background between the clusters of a tile, and every tile's
        # syllable is Tamil, Devanagari or Kannada.
        data = self.scene_bytes("showcase-syllables").decode()
        tiles = re.findall(r"((?:\x1b\[48;2;[0-9;]+m[^\x1b ]+)+)\x1b\[0m", data)
        self.assertGreater(len(tiles), 15)
        for tile in tiles:
            with self.subTest(tile):
                self.assertNotRegex(tile, r"\x1b\[(?!48;)")
                text = re.sub(r"\x1b\[[0-9;]+m", "", tile)
                self.assertTrue(all("\u0900" <= c <= "\u097f" or "\u0b80" <= c <= "\u0bff" or
                                    "\u0c80" <= c <= "\u0cff" for c in text), text)

    def test_scripts_scene_runs_right_to_left_lines_from_the_right(self):
        # The scripts scene writes Devanagari, Bengali, Georgian and
        # Ethiopic each on one line; the danda, in the Devanagari block, ends
        # Bengali sentences too. The Arabic and Hebrew lines and the Hebrew
        # mixed line, and no other, start with SCP 2, which makes the line's
        # paragraph run right to left, and end with SCP 0 before the line
        # feed, so the lines after them and the prompt run left to right. The
        # mixed lines put Latin letters and digits inside Hebrew, and Hebrew
        # with a digit inside English.
        scripts = {"Hindi": "[\u0900-\u0963\u0966-\u097f]", "Bengali": "[\u0980-\u09ff]",
                   "Georgian": "[\u10a0-\u10ff]", "Amharic": "[\u1200-\u137f]"}
        lines = self.scene_bytes("showcase-scripts").decode().split("\n")
        for name, script in scripts.items():
            with self.subTest(name):
                held = [line for line in lines if re.search(script, line)]
                self.assertEqual(len(held), 1)
                self.assertIn(name, held[0])
        plain = [re.sub("\x1b\\[[0-9;]*[a-zA-Z ]*?[mk]", "", line).split(None, 1)
                 for line in lines]
        rtl = [p[0] for line, p in zip(lines, plain) if line.startswith("\x1b[2 k")]
        self.assertEqual(rtl, ["Arabic", "Hebrew", "Mixed"])
        mixed = [p[1] for p in plain if p and p[0] == "Mixed"]
        self.assertEqual(len(mixed), 2)
        self.assertRegex(mixed[0], "^[\u0590-\u05ff].*vtium 0\\.1")
        self.assertRegex(mixed[1], "^In Hebrew, .*[\u0590-\u05ff]+ 1 .*[\u0590-\u05ff]")
        for line in lines:
            with self.subTest(line):
                if line.startswith("\x1b[2 k"):
                    self.assertTrue(line.endswith("\x1b[0 k"))
                    self.assertEqual(line.count(" k"), 2)
                else:
                    self.assertNotRegex(line, "\x1b\\[[0-9]* k")
        self.assertIn("bidi", t3_scenario.VARIANTS[self.VARIANT]["tree_features"])

    def test_scripts_scene_shares_the_walks_sentences(self):
        # Each language the acceptance walk's language pages show and the
        # scripts scene shows has the same sentence in both, from
        # tools/vt/sections/text/udhr-article1.tsv.
        tsv = os.path.join(t3_common.ROOT, "tools", "vt", "sections", "text",
                           "udhr-article1.tsv")
        with open(tsv, encoding="utf-8") as f:
            rows = [line.rstrip("\n").split("\t") for line in f if not line.startswith("#")]
        # vietnamese-marks, the same sentence in NFD, shares its name's first
        # word with vietnamese and is left out
        walk = {row[1].split(",")[0]: row[2] for row in rows if row[0] != "vietnamese-marks"}
        with open(os.path.join(t3_common.GUEST, "screens", "showcase-scripts.sh"),
                  encoding="utf-8") as f:
            scene = dict(re.findall(r"^(?:line|rtl) (\w+) '(.*)'$", f.read(), re.M))
        shared = sorted(set(walk) & set(scene))
        self.assertEqual(shared, ["Arabic", "Chinese", "Greek", "Hebrew", "Hindi", "Japanese",
                                  "Korean", "Russian", "Thai", "Vietnamese"])
        for name in shared:
            with self.subTest(name):
                self.assertEqual(scene[name], walk[name])

    def test_faults(self):
        # A font switch vtium did not take, pictures missing from the disc,
        # or a gallery the tool did not draw, reported while a screen draws,
        # fail that screen alone.
        events = ["T3-NO-GALLERY", "T3-DONE showcase-shell",
                  "T3-FONT-REFUSED showcase-terminus unifont",
                  "T3-BAND showcase-terminus rows=8 cell=16x32",
                  "T3-DONE showcase-fonts-terminus", "T3-FONT-REFUSED showcase-unifont",
                  "T3-NO-PICTURES", "T3-DONE showcase-fonts-unifont",
                  "T3-DONE showcase-fonts-jetbrains", "T3-NO-POINT",
                  "T3-DONE showcase-pointer", "T3-RUN-VIEW-GRID 120x27 128x28",
                  "T3-DONE showcase-boxes", "T3-NO-RUN-VIEW", "T3-DONE showcase-emoji"]
        self.assertEqual(t3_showcase.faults(events, "showcase-shell"),
                         ["the gallery tool drew no gallery"])
        self.assertEqual(t3_showcase.faults(events, "showcase-fonts-terminus"),
                         ["vtium did not switch to the font showcase-terminus: OSC 50 named "
                          "unifont"])
        self.assertEqual(t3_showcase.faults(events, "showcase-fonts-unifont"),
                         ["vtium did not switch to the font showcase-unifont: OSC 50 named "
                          "none", "the showcase's pictures are not on the disc"])
        self.assertEqual(t3_showcase.faults(events, "showcase-fonts-jetbrains"), [])
        self.assertEqual(t3_showcase.faults(events, "showcase-text"), [])
        self.assertEqual(t3_showcase.faults(events, "showcase-pointer"),
                         ["the scene asked for the pointer, and the terminal did not report "
                          "its cell size, so the pointer was not moved"])
        self.assertEqual(t3_showcase.faults(events, "showcase-boxes"),
                         ["the run view is laid out for a grid of 120x27, and the terminal is "
                          "128x28"])
        self.assertEqual(t3_showcase.faults(events, "showcase-emoji"),
                         ["the scene's run view is not on the disc"])
        with open(os.path.join(t3_common.HERE, "t3_scenario.py")) as f:
            self.assertIn("why = t3_showcase.faults(events, name)", f.read())

    def test_fonts_pinned(self):
        # Every font is pinned by a URL and the SHA-256 of what it fetches
        # and of the font file, and a font the specimens or tier 2 pin is
        # pinned there alone.
        for font in t3_showcase.FONTS:
            with self.subTest(font.name):
                self.assertTrue(font.url.startswith("https://"))
                self.assertRegex(font.sha256, "^[0-9a-f]{64}$")
                self.assertRegex(font.file_sha256, "^[0-9a-f]{64}$")
                self.assertEqual(font.member is None, font.sha256 == font.file_sha256)
        shared = {f.file: (f.url, f.sha256) for f in t3_showcase.FONTS
                  if "specimens" in f.source}
        self.assertEqual(sorted(shared), ["JetBrainsMono-Regular.ttf", "NotoColorEmoji.ttf",
                                          "SymbolsNerdFontMono-Regular.ttf"])
        with open(t3_showcase.SPECIMEN_FONTS) as f:
            rs = f.read()
        for url, sha in shared.values():
            # the specimens name a downloaded font's URL as Origin::Url
            self.assertRegex(rs, r'origin: Origin::Url\(\s*"%s",?\s*\)' % re.escape(url))
            self.assertIn('sha256: "%s"' % sha, rs)
        tier2 = {f.file: (f.url, f.sha256) for f in t3_showcase.FONTS
                 if "tier2" in f.source}
        self.assertEqual(sorted(tier2), ["NotoSansArabic-Regular.ttf",
                                         "NotoSansHebrew-Regular.ttf",
                                         "NotoSansKannada-Regular.ttf",
                                         "NotoSansTamil-Regular.ttf"])
        with open(t3_showcase.TIER2_FONTS) as f:
            rs = f.read()
        for url, sha in tier2.values():
            self.assertRegex(rs, r'Origin::Url\(\s*"%s"' % re.escape(url))
            self.assertIn('sha256: "%s"' % sha, rs)
        for rs in (t3_showcase.SPECIMEN_FONTS, t3_showcase.TIER2_FONTS):
            with self.assertRaises(ValueError):
                t3_showcase.rust_pin(rs, "Missing.ttf")
        # a tier 2 font fetched from an archive names no URL of its own
        with self.assertRaises(ValueError):
            t3_showcase.rust_pin(t3_showcase.TIER2_FONTS, "DejaVuSansMono.ttf")

    def test_frits_name_the_pinned_fonts(self):
        # Each frit names only fonts the showcase pins, or GNU Unifont's
        # file, which every vtium build installs, every pinned font is named,
        # and each frit states its cell,
        # so the console never waits for the helper's answer; the
        # configuration sets no font-size, which would set the cells aside.
        files = {f.guest_path() for f in t3_showcase.FONTS}
        named = set()
        v = t3_scenario.VARIANTS[self.VARIANT]
        for frit in v["deferred_frits"]:
            with self.subTest(frit):
                with open(os.path.join(t3_common.GUEST, "frits", frit)) as f:
                    text = f.read()
                sources = re.findall(r"^source=(\w+):(.*)$", text, re.M)
                for kind, value in sources:
                    if kind == "hex":
                        self.assertEqual(value, "/usr/share/vtium/fonts/unifont_all-17.0.03.hex")
                    else:
                        self.assertIn(value, files)
                        named.add(value)
                self.assertRegex(text, r"(?m)^cell=\d+x\d+$")
        self.assertEqual(named, files)
        with open(os.path.join(t3_common.GUEST, v["conf"])) as f:
            conf = f.read()
        self.assertIn("font-name=showcase-iosevka\n", conf)
        self.assertNotRegex(conf, r"(?m)^font-size=")

    def pin(self, payload, member=None, file="F.ttf", zip_name="f.zip"):
        """A Font pinned to a file:// URL of `payload`, a zip archive holding
        it as `member` when given."""
        path = os.path.join(self.dir.name, zip_name if member else file + ".src")
        if member:
            with zipfile.ZipFile(path, "w") as z:
                z.writestr(member, payload)
        else:
            with open(path, "wb") as f:
                f.write(payload)
        return t3_showcase.Font("F", "1", "OFL", "u", "s", "file://" + path,
                                t3_showcase.sha256_file(path), file,
                                hashlib.sha256(payload).hexdigest(), member=member)

    def test_fetch(self):
        # A font is fetched, checked and taken from its archive; one that
        # is not the pinned bytes is refused and not kept.
        cache = os.path.join(self.dir.name, "cache")
        font = self.pin(b"glyphs", member="dir/F.ttf")
        t3_showcase.fetch(cache, [font])
        with open(os.path.join(cache, "F.ttf"), "rb") as f:
            self.assertEqual(f.read(), b"glyphs")
        self.assertIsNone(t3_showcase.fault(cache, font))
        bad = self.pin(b"other", file="G.ttf")
        bad.sha256 = bad.file_sha256 = "0" * 64
        with self.assertRaisesRegex(RuntimeError, "not " + "0" * 64):
            t3_showcase.fetch(cache, [bad])
        self.assertFalse(os.path.exists(os.path.join(cache, "G.ttf")))
        self.assertEqual(os.listdir(os.path.join(cache, "downloads")), ["f.zip"])
        # a download that matches holding a font file that does not
        wrong = self.pin(b"other", member="H.ttf", file="H.ttf", zip_name="h.zip")
        wrong.file_sha256 = "1" * 64
        with self.assertRaisesRegex(RuntimeError, "H.ttf has SHA-256 .*, not " + "1" * 64):
            t3_showcase.fetch(cache, [wrong])
        self.assertFalse(os.path.exists(os.path.join(cache, "H.ttf")))
        with self.assertRaisesRegex(RuntimeError, "showcase.sh fetches"):
            t3_showcase.disc_fonts(os.path.join(self.dir.name, "disc"),
                                   os.path.join(self.dir.name, "empty"))
        # a font in a tar archive compressed with bzip2, as DejaVu Sans
        # Mono's release is
        path = os.path.join(self.dir.name, "d.tar.bz2")
        with tarfile.open(path, "w:bz2") as t:
            info = tarfile.TarInfo("d/D.ttf")
            info.size = len(b"dejavu")
            t.addfile(info, io.BytesIO(b"dejavu"))
        tar = t3_showcase.Font("D", "1", "OFL", "u", "s", "file://" + path,
                               t3_showcase.sha256_file(path), "D.ttf",
                               hashlib.sha256(b"dejavu").hexdigest(), member="d/D.ttf")
        t3_showcase.fetch(cache, [tar])
        self.assertIsNone(t3_showcase.fault(cache, tar))

    def test_pictures(self):
        # The sixel picture holds the Mandelbrot set's pixels, each color
        # to sixel's percentages, in at most 256 colors; the kitty picture is
        # raw pixels compressed with zlib, its size beside it.
        rows = t3_showcase.mandelbrot(40, 30)
        self.assertEqual(rows[15][20], (0, 0, 0))  # inside the set
        self.assertNotEqual(rows[0][0], (0, 0, 0))
        got = sixel_pixels(t3_showcase.sixel(rows))
        want = {(x, y): tuple((c * 100 + 127) // 255 for c in p)
                for y, row in enumerate(rows) for x, p in enumerate(row)}
        self.assertEqual(got, want)
        with self.assertRaisesRegex(ValueError, "at most 256"):
            t3_showcase.sixel([[(r * 255 // 100, g * 255 // 100, 0)
                                for r in range(17) for g in range(17)]])
        names = t3_showcase.pictures(self.dir.name, (12, 12), (10, 8))
        self.assertEqual(names, ["mandelbrot.six", "sphere.rgba.z", "sphere.size"])
        with open(os.path.join(self.dir.name, "sphere.rgba.z"), "rb") as f:
            self.assertEqual(len(zlib.decompress(f.read())), 10 * 8 * 4)
        with open(os.path.join(self.dir.name, "sphere.size")) as f:
            self.assertEqual(f.read(), "10 8\n")

    def test_gallery(self):
        # The gallery holds the photographs as committed, each the pinned
        # file of 256x160 pixels and a few tens of KB, and the computed
        # pictures at the size asked for, every picture different; a
        # photograph that is not the pinned file is refused. The gallery
        # tool names nothing of tier 3, and the disc carries it beside the
        # pictures.
        g = t3_showcase_gallery
        self.assertEqual(sorted(os.listdir(g.PHOTO_DIR)), sorted(p.file for p in g.PHOTOS))
        for photo in g.PHOTOS:
            with self.subTest(photo.file):
                path = os.path.join(g.PHOTO_DIR, photo.file)
                self.assertEqual(t3_showcase.sha256_file(path), photo.file_sha256)
                img = t3img.read(path)
                self.assertEqual((img.width, img.height), g.GALLERY_SIZE)
                self.assertLess(os.path.getsize(path), 64 * 1024)
                self.assertRegex(photo.url, r"^https://upload\.wikimedia\.org/")
                self.assertRegex(photo.sha256, r"^[0-9a-f]{64}$")
                self.assertIn("public domain", photo.license)
        with open(g.TOOL) as f:
            self.assertNotRegex(f.read(), r"(?i)tier ?3|t3_|showcase")
        out = os.path.join(self.dir.name, "gallery")
        self.assertEqual(g.gallery(out, (16, 10)), g.GALLERY)
        self.assertEqual(sorted(os.listdir(out)), g.GALLERY)
        self.assertEqual(g.GALLERY, sorted(g.GALLERY))
        data = set()
        for name in g.GALLERY:
            img = t3img.read(os.path.join(out, name))
            if name not in {p.file for p in g.PHOTOS}:
                self.assertEqual((img.width, img.height), (16, 10), name)
            data.add(img.data)
        self.assertEqual(len(data), len(g.GALLERY))
        bad = os.path.join(self.dir.name, "photos")
        shutil.copytree(g.PHOTO_DIR, bad)
        with open(os.path.join(bad, g.PHOTOS[0].file), "ab") as f:
            f.write(b"\0")
        with mock.patch.object(g, "PHOTO_DIR", bad), \
                self.assertRaisesRegex(RuntimeError, "%s has SHA-256" % g.PHOTOS[0].file):
            g.gallery(os.path.join(self.dir.name, "refused"), (16, 10))
        with mock.patch.object(g, "gallery") as pictures:
            g.disc(os.path.join(self.dir.name, "disc"))
        pictures.assert_called_once_with(os.path.join(self.dir.name, "disc", "pictures"))
        tool = os.path.join(self.dir.name, "disc", "bin", "gallery")
        self.assertTrue(os.access(tool, os.X_OK))
        self.assertEqual(t3_showcase.sha256_file(tool), t3_showcase.sha256_file(g.TOOL))

    # The first prompt of the shell scene, the user's segment's background.
    PROMPT = b"\x1b[48;2;97;175;239m"
    GALLERY_PROMPT = b"$ gallery -s 4 -n 6 ~/pictures\n"

    def gallery_rows(self, data):
        """The shell scene's gallery in `data`, read from the row under its
        prompt to the next prompt: ({(row, column): (kitty keys, picture as
        PNG bytes)}, {(row, column): text}, the rows the gallery takes under
        its prompt). Rows count from 0 under the prompt and columns from 1;
        queries, colors and OSC sequences move nothing."""
        start = data.index(self.GALLERY_PROMPT) + len(self.GALLERY_PROMPT)
        part = data[start:data.index(self.PROMPT, start)]
        row, col, pictures, text = 0, 1, {}, {}
        sending = None
        for m in re.finditer(rb"\x1b\[(\d+)([ABG])|\x1b_G([^;\x1b]*)(?:;([^\x1b]*))?\x1b\\"
                             rb"|\x1b\[[0-9;?]*[A-Za-z]|\x1b\][^\x07]*\x07|(\n)|([^\x1b\n]+)", part):
            if m.group(1):
                n = int(m.group(1))
                row, col = {b"A": (row - n, col), b"B": (row + n, col), b"G": (row, n)}[m.group(2)]
            elif m.group(3) is not None:
                keys = dict(k.split("=") for k in m.group(3).decode().split(","))
                if keys.get("a") == "q":
                    continue
                if "a" in keys:
                    sending = (row, col)
                    pictures[sending] = (keys, b"")
                pictures[sending] = (pictures[sending][0], pictures[sending][1] + m.group(4))
                if keys["m"] == "0":
                    pictures[sending] = (pictures[sending][0], base64.b64decode(pictures[sending][1]))
            elif m.group(5):
                row, col = row + 1, 1
            elif m.group(6):
                text[(row, col)] = m.group(6).decode()
                col += len(m.group(6))
        return pictures, text, row

    @staticmethod
    def screen_rows(data):
        """(the row the cursor ends on, the lowest row it reaches) as `data`
        moves it from the top row, 0: down a row with each newline, and up
        or down with CSI A and B."""
        row = low = 0
        for m in re.finditer(rb"\n|\x1b\[(\d+)([AB])", data):
            row += 1 if m.group(0) == b"\n" else int(m.group(1)) * (-1 if m.group(2) == b"A" else 1)
            low = max(low, row)
        return row, low

    def on_terminal(self, screens, **traits):
        """What the shell scene in `screens` writes on a stand-in terminal
        of 28 rows by 128 columns in the scene's cell, which answers the
        scene's and the gallery tool's queries as vtium does, unless
        `traits` say otherwise; and the events it reports."""
        events = os.path.join(self.dir.name, "events")
        with contextlib.suppress(FileNotFoundError):
            os.unlink(events)
        status, data, _ = gallery_terminal.run(
            ["bash", os.path.join(screens, "showcase-shell.sh")],
            gallery_terminal.answers(**{"cell": t3_showcase_gallery.CELL,
                                        "font": "showcase-shell", **traits}),
            rows=28, cols=128,
            env={"PATH": os.environ["PATH"], "LC_ALL": "C.UTF-8", "T3_EVENTS": events})
        self.assertEqual(status, 0)
        with contextlib.suppress(FileNotFoundError), open(events) as f:
            return data, f.read()
        return data, ""

    def test_gallery_scene(self):
        # On a terminal that answers as vtium does, the shell scene runs the
        # gallery tool, which sends every picture of the gallery in name
        # order, each one's bytes as written, in a box of cells of the
        # picture's own shape on the four rows under its prompt, inside the
        # 128 columns and clear of each other, and centers each file's name
        # under its picture on the fifth row; the next prompt comes on the
        # sixth, and the screen stays at its 28 rows. When the tool draws
        # nothing, the scene keeps the same rows and reports it on the event
        # port.
        g = t3_showcase_gallery
        with open(os.path.join(t3_common.GUEST, "frits", "showcase-shell.vtfrit")) as f:
            self.assertIn("\ncell=%dx%d\n" % g.CELL, f.read())
        screens = os.path.join(self.dir.name, "screens")
        os.makedirs(screens)
        for name in ("showcase-shell.sh", "showcase.inc"):
            shutil.copy(os.path.join(t3_common.GUEST, "screens", name), screens)
        g.disc(os.path.join(screens, "showcase"))
        data, events = self.on_terminal(screens)
        self.assertEqual((self.screen_rows(data), events), ((27, 27), ""))
        pictures, text, rows = self.gallery_rows(data)
        self.assertEqual(rows, 5)
        files = {}
        for name in g.GALLERY:
            with open(os.path.join(screens, "showcase", "pictures", name), "rb") as f:
                files[f.read()] = name
        placed = sorted(pictures)
        self.assertEqual([files.get(pictures[at][1]) for at in placed], g.GALLERY)
        self.assertEqual({at[0] for at in text}, {4})
        end = 0
        for (row, col) in placed:
            keys, png = pictures[(row, col)]
            img = t3img.read_png(png)
            width, height = int(keys["c"]), int(keys["r"])
            with self.subTest(col=col):
                self.assertEqual((keys["f"], keys["C"], row), ("100", "1", 0))
                self.assertLessEqual(height, 4)
                # the box is the picture's shape, to within a cell
                self.assertLess(abs(width * g.CELL[0] * img.height
                                    - height * g.CELL[1] * img.width), g.CELL[0] * img.height)
                self.assertGreater(col, end)
                end = col + width - 1
                self.assertLessEqual(end, 128)
                # the label whose middle is within a cell of the picture's
                under = [label for (_, c), label in text.items()
                         if abs(2 * c + len(label) - 2 * col - width) <= 2]
                self.assertEqual(under, [files[png]])
        self.assertEqual(len(text), len(placed))
        # every chunk of a picture is at most 4096 bytes of base64, and every
        # one but a picture's last, which ends it with m=0, a multiple of 4
        chunks = [(dict(k.split("=") for k in keys.decode().split(",")), payload) for keys, payload
                  in re.findall(rb"\x1b_G([^;\x1b]*);([^\x1b]*)\x1b\\", data)]
        chunks = [(keys["m"], payload) for keys, payload in chunks if keys.get("a") != "q"]
        self.assertEqual(sum(m == "0" for m, _ in chunks), len(g.GALLERY))
        for m, payload in chunks:
            self.assertLessEqual(len(payload), 4096)
            if m == "1":
                self.assertEqual(len(payload) % 4, 0)
        data, events = self.on_terminal(screens, kitty=False)
        pictures, text, rows = self.gallery_rows(data)
        self.assertEqual((self.screen_rows(data), pictures, rows), ((27, 27), {}, 5))
        self.assertIn("gallery: the terminal did not answer", text[(0, 1)])
        self.assertEqual(events, "T3-NO-GALLERY\n")
        shutil.rmtree(os.path.join(screens, "showcase"))
        data, events = self.on_terminal(screens)
        pictures, text, rows = self.gallery_rows(data)
        self.assertEqual((self.screen_rows(data), pictures, rows), ((27, 27), {}, 5))
        self.assertEqual(events, "T3-NO-GALLERY\n")

    # The styles line's words, each with the SGR parameters that draw it,
    # and the ADR-1000 row of each parameter's feature.
    STYLES = [("underline", "4"), ("double", "4:2"), ("curly", "4:3"), ("dotted", "4:4"),
              ("dashed", "4:5"), ("red curly", "4:3;58:2::224:108:117"), ("strike", "9"),
              ("inverse", "7"), ("dim", "2")]
    FEATURES = {"4": "sgr.underline", "4:2": "sgr.underline-style", "4:3": "sgr.underline-style",
                "4:4": "sgr.underline-style", "4:5": "sgr.underline-style",
                "58:2::224:108:117": "sgr.underline-color", "9": "sgr.strike",
                "7": "sgr.inverse", "2": "sgr.dim"}

    def test_styles_line(self):
        # The shell scene's last line before the final prompt draws each
        # word in the style it names, every style one whose ADR-1000 row
        # vtium supports, and ends where the final prompt begins.
        with open(os.path.join(t3_common.ROOT, "docs", "architecture", "term",
                               "ADR-1000-features.tsv")) as f:
            status = {row["id"]: row["status"] for row in csv.DictReader(f, delimiter="\t")}
        data = self.scene_bytes("showcase-shell")
        start = data.rindex(b"$ cat greetings.txt styles.txt\n")
        lines = data[start:data.rindex(self.PROMPT)].split(b"\n")
        self.assertEqual((len(lines), lines[-1]), (6, b""))
        words = re.findall(rb"\x1b\[([0-9;:]+)m([^\x1b]+)\x1b\[0m", lines[4])
        self.assertEqual([(w.decode(), p.decode()) for p, w in words], self.STYLES)
        for _, params in self.STYLES:
            for p in params.split(";"):
                with self.subTest(p):
                    self.assertEqual(status[self.FEATURES[p]], "supported")

    def test_palettes(self):
        # vtium-term's named palettes, each with its 16 colors; a palette
        # short of a color is refused.
        names = [p[0] for p in t3_showcase.palettes()]
        self.assertEqual(names, ["legacy", "vga", "nord", "solarized", "solarized-black",
                                 "solarized-white", "soft-black", "base16-dark", "base16-light"])
        self.assertEqual(t3_showcase.palettes()[6][1][0], (0x3f, 0x3f, 0x3f))
        rs = os.path.join(self.dir.name, "palette.rs")
        with open(rs, "w") as f:
            f.write('    Named {\n        name: "short",\n        colors: [\n%s        ],\n'
                    '        fg: Rgb::new(1, 1, 1),\n        bg: Rgb::new(0, 0, 0),\n    }\n'
                    % ("            Rgb::new(1, 2, 3),\n" * 15))
        with self.assertRaisesRegex(ValueError, "short has 17 colors"):
            t3_showcase.palettes(rs)

    def run_dir(self, statuses=None):
        """A run of the variant in the temporary directory: a capture of
        each screen, 32 pixels wide and its index tall, the fonts' bands
        reported on the event port, and a report whose cases carry
        `statuses` (capture by default)."""
        run = os.path.join(self.dir.name, "run")
        os.makedirs(run)
        for n, screen in enumerate(self.SCREENS, 1):
            img = t3img.Image(32, 12, bytes([n]) * (32 * 12 * 3))
            t3img.write_png(os.path.join(run, screen + ".png"), img)
        with open(os.path.join(run, "events.log"), "w") as f:
            f.write("T3-LOGIN /dev/pts/0\nT3-BAND showcase-iosevka rows=2 cell=8x4\n"
                    "T3-BAND showcase-terminus rows=1 cell=8x3\n"
                    "T3-BAND showcase-unifont rows=3 cell=8x2\n"
                    "T3-BAND showcase-jetbrains rows=1 cell=8x5\n")
        statuses = statuses or {}
        report = os.path.join(self.dir.name, "report.json")
        with open(report, "w") as f:
            json.dump({"tools": {"vtium": "abc1234"},
                       "cases": [{"name": "%s/%s" % (self.VARIANT, s),
                                  "status": statuses.get(s, "capture")} for s in self.SCREENS],
                       "variants": {self.VARIANT: {
                           "cpus": 4, "memory_mb": 4096, "kernel": "7.2", "cell": [16, 40],
                           "console": {"name": "vtium", "revision": "v9"}}}}, f)
        return run, report

    def test_compose(self):
        # Each scene's capture as it is, the fonts' bands cropped to the
        # rows they reported and stacked in order, the small-machine baselines
        # copied, and the pages: the showcase page with the front page's
        # hero, a section for each category that shows something in D6's
        # order, with its hero or, with no scenes, its first figure, and a
        # page for each of those categories with every scene, the hero
        # first, then its figures under "How it behaves"; and the commit and
        # each font. A page an earlier run wrote that this run does not
        # write is removed, and a page no run wrote stays.
        run, report = self.run_dir()
        out = os.path.join(self.dir.name, "out")
        os.makedirs(out)
        for name, line in (("motion.md", t3_showcase.GENERATED), ("notes.md", "# Notes")):
            with open(os.path.join(out, name), "w") as f:
                f.write(line + "\n")
        wrote, removed = t3_showcase.compose(run, report, out, panes=self.PANES, size=(4, 3))
        self.assertEqual(removed, [os.path.join(out, "motion.md")])
        self.assertTrue(os.path.exists(os.path.join(out, "notes.md")))
        pages = ["README.md", "text-and-fonts.md", "scripts-and-emoji.md", "styles-and-modes.md",
                 "color.md", "lines-and-blocks.md", "pictures.md", "input-and-pointer.md",
                 "displays-and-vts.md", "small-machines.md"]
        self.assertEqual(sorted(os.path.relpath(p, out) for p in wrote),
                         sorted([s.image for s in t3_showcase.SCENES] +
                                [name for _, name, _, _ in t3_showcase.SMALL] +
                                [t3_showcase.GRID] + pages))
        hero = t3img.read(os.path.join(out, "hero.png"))
        self.assertEqual(hero.data[:3], bytes([1] * 3))
        # the grid holds the three panes in one row, each the color of its
        # screen, with a line of GRID_LINE between two panes
        grid = t3img.read(os.path.join(out, t3_showcase.GRID))
        self.assertEqual((grid.width, grid.height), (3 * 4 + 2, 3))
        line = bytes(t3_showcase.GRID_LINE)
        index = {"double-size.png": self.SCREENS.index("showcase-double-size") + 1,
                 "emoji.png": self.SCREENS.index("showcase-emoji") + 1, "hero.png": 1}
        for y in range(3):
            self.assertEqual(grid.row(y), b"".join(
                (bytes([index[name]]) * 12 + (line if i < 2 else b""))
                for i, (name, _, _) in enumerate(self.PANES)))
        fonts = t3img.read(os.path.join(out, "fonts.png"))
        self.assertEqual((fonts.width, fonts.height), (32, 8 + 3 + 6 + 5))
        self.assertEqual([fonts.data[y * 32 * 3] for y in (0, 7, 8, 10, 11, 16, 17, 21)],
                         [3, 3, 4, 4, 5, 5, 6, 6])
        for src, name, _, _ in t3_showcase.SMALL:
            with open(os.path.join(t3_common.ROOT, src), "rb") as a, \
                    open(os.path.join(out, name), "rb") as b:
                self.assertEqual(a.read(), b.read())

        def read(name):
            with open(os.path.join(out, name)) as f:
                return f.read()

        def shows(script):
            text, alt = t3_showcase.caption(script)
            image = {s.script: s.image for s in t3_showcase.SCENES}[script]
            return "![%s](%s)\n\n%s\n" % (alt, image, text)

        def figure(name):
            fig = {f.file: f for f in t3_showcase.figures()}[name]
            return "![%s](../figures/%s)\n\n%s\n" % (fig.alt, name, fig.caption)

        page = read("README.md")
        headings = re.findall(r"^## (.*)$", page, re.M)
        self.assertEqual(headings, ["Text and fonts", "Scripts and emoji", "Styles and modes",
                                    "Color", "Lines and blocks", "Pictures", "Input and pointer",
                                    "Displays and VTs", "Small machines",
                                    "How these screens are made"])
        self.assertLess(page.index(shows("showcase-shell.sh")), page.index("## Text and fonts"))
        for script in ("showcase-double-size.sh", "showcase-syllables.sh", "showcase-text.sh"):
            self.assertIn(shows(script), page)
        self.assertNotIn(shows("showcase-glyph-fit.sh"), page)
        self.assertIn("## Input and pointer\n\n" + shows("showcase-pointer.sh") +
                      "\n[Every screen and figure of input and pointer](input-and-pointer.md)\n",
                      page)
        # displays and VTs has figures alone, all borrowed from other pages
        self.assertIn("## Displays and VTs\n\n" + figure("concepts-heads-parts.svg") +
                      "\n[Every figure of displays and VTs](displays-and-vts.md)\n", page)
        displays = read("displays-and-vts.md")
        self.assertIn("These figures are part of [vtium's showcase](README.md)", displays)
        order = [displays.index(figure(f)) for f in
                 ("concepts-heads-parts.svg", "concepts-heads-mirror.svg",
                  "concepts-vt-handover.svg")]
        self.assertEqual(order, sorted(order))
        self.assertNotIn(figure("showcase-osc52-copy.svg"), page)
        self.assertIn("[Every screen of text and fonts](text-and-fonts.md)", page)
        small = read("small-machines.md")
        self.assertLess(small.index("(small/small-console.png)"), small.index("(small/sgr.png)"))
        self.assertIn("(small/small-console.png)", page)
        self.assertNotIn("(small/sgr.png)", page)
        text = read("text-and-fonts.md")
        order = [text.index(shows(s)) for s in
                 ("showcase-double-size.sh", "showcase-fonts.inc", "showcase-glyph-fit.sh")]
        self.assertEqual(order, sorted(order))
        self.assertNotIn("How it behaves", text)
        scripts = read("scripts-and-emoji.md")
        self.assertLess(scripts.index(shows("showcase-scripts.sh")),
                        scripts.index("## How it behaves\n\n" +
                                      figure("showcase-rtl-paragraphs.svg")))
        pointer = read("input-and-pointer.md")
        self.assertLess(pointer.index(shows("showcase-pointer.sh")),
                        pointer.index("## How it behaves\n\n" + figure("showcase-osc52-copy.svg")))
        self.assertIn("at commit `abc1234`", page)
        self.assertIn("starts in a character cell of 16×40 pixels. The shell scene, the hero, "
                      "switches to a font set of its own, `showcase-shell`, with a cell of 15×38 "
                      "pixels", page)
        # the features the page names are the ones the variant builds with
        features = t3_scenario.VARIANTS[self.VARIANT]["tree_features"]
        self.assertIn("built with the %s features" % " and ".join(
            "`%s`" % f for f in sorted(features, key=["images", "bidi"].index)), page)
        for font in t3_showcase.FONTS:
            self.assertIn("`%s`" % font.file_sha256, page)
        self.assertIn("| GNU Unifont |", page)
        for photo in t3_showcase_gallery.PHOTOS:
            self.assertIn("| `%s` | %s | %s | %s |" % (photo.file, photo.title, photo.author,
                                                    photo.license), page)
            self.assertIn("SHA-256 `%s`" % photo.sha256, page)
            self.assertIn("(%s)" % photo.url, page)
            self.assertIn("`%s` |" % photo.file_sha256, page)
        # a second run with the same pixels rewrites no image, only the pages
        self.assertEqual(sorted(os.path.relpath(p, out)
                                for p in t3_showcase.compose(run, report, out,
                                                             panes=self.PANES, size=(4, 3))[0]),
                         sorted(pages))

    def test_the_pages_keep_to_the_prose_limits(self):
        # The pages compose writes are pages people read, so their captions
        # and text keep to the limits docs/scripts/prose checks: no
        # sentence over 30 words and no page averaging over 20. The check
        # runs on the pages composed from a stand-in run, so a caption is
        # checked in the scene script where it is written, whether or not
        # the committed pages are current.
        run, report = self.run_dir()
        out = os.path.join(self.dir.name, "out")
        t3_showcase.compose(run, report, out, panes=self.PANES, size=(4, 3))
        with open(os.path.join(out, "README.md")) as f:
            self.assertIn("![%s](%s)" % (t3_showcase.GRID_ALT, t3_showcase.GRID), f.read())
        pages = sorted(os.path.join(out, f) for f in os.listdir(out) if f.endswith(".md"))
        self.assertIn(os.path.join(out, "README.md"), pages)
        check = subprocess.run([sys.executable, "-I", "-B",
                                os.path.join(t3_common.ROOT, "docs", "scripts", "prose"),
                                "--check"] + pages, capture_output=True, text=True, timeout=60)
        self.assertEqual(check.returncode, 0, check.stdout + check.stderr)
        self.assertIn("prose: %d pages read: 0 sentences over" % len(pages), check.stdout)

    def test_grid(self):
        # The committed grid is nine panes of 640x360 pixels, three to a
        # row, each cut out of its screen at its own size, with a line of
        # GRID_LINE between two panes. Its pixels are the ones grid() cuts
        # from the committed screens, so a change to GRID_PANES or a screen
        # that leaves the grid as it was fails here.
        shown = os.path.join(t3_common.ROOT, "docs", "showcase")
        grid = t3_showcase.grid(shown)
        self.assertEqual((grid.width, grid.height), (1922, 1082))
        committed = t3img.read(os.path.join(shown, t3_showcase.GRID))
        self.assertEqual((committed.width, committed.height, committed.data),
                         (grid.width, grid.height, grid.data))
        self.assertEqual([name for name, _, _ in t3_showcase.GRID_PANES],
                         ["double-size.png", "emoji.png", "pictures.png", "syllables.png",
                          "hero.png", "color.png", "ligatures.png", "boxes.png", "scripts.png"])
        # the middle pane, the hero's, is the hero's pixels at 1:1
        name, x, y = t3_showcase.GRID_PANES[4]
        hero = t3img.read(os.path.join(shown, name))
        for dy in (0, 1, 180, 359):
            row = grid.row(361 + dy)[641 * 3:(641 + 640) * 3]
            self.assertEqual(row, hero.row(y + dy)[x * 3:(x + 640) * 3], dy)
        line = bytes(t3_showcase.GRID_LINE)
        self.assertEqual(grid.row(360), line * 1922)
        self.assertEqual(grid.row(721), line * 1922)
        for row in (0, 500, 1081):
            for col in (640, 1281):
                self.assertEqual(grid.row(row)[col * 3:col * 3 + 3], line, (col, row))
        # writing it again leaves the file as it is
        out = os.path.join(self.dir.name, "grid")
        shutil.copytree(shown, out, ignore=shutil.ignore_patterns("*.md", "small"))
        self.assertIsNone(t3_showcase.write_grid(out))
        os.unlink(os.path.join(out, t3_showcase.GRID))
        self.assertEqual(t3_showcase.write_grid(out), os.path.join(out, t3_showcase.GRID))
        with open(os.path.join(out, t3_showcase.GRID), "rb") as a, \
                open(os.path.join(shown, t3_showcase.GRID), "rb") as b:
            self.assertEqual(a.read(), b.read())

    def test_crop(self):
        img = t3img.Image(4, 3, bytes(range(36)))
        self.assertEqual(t3_showcase.crop(img, 1, 1, 2, 2).data,
                         bytes(range(15, 21)) + bytes(range(27, 33)))
        self.assertEqual(t3_showcase.crop(img, 0, 0, 4, 3).data, img.data)
        for x, y, w, h in ((3, 0, 2, 1), (0, 2, 1, 2), (-1, 0, 1, 1)):
            with self.assertRaisesRegex(ValueError, "a crop of"):
                t3_showcase.crop(img, x, y, w, h)

    def test_compose_refuses_a_run_that_did_not_capture(self):
        run, report = self.run_dir({"showcase-emoji": "fail"})
        with self.assertRaisesRegex(RuntimeError, "showcase-emoji is fail"):
            t3_showcase.compose(run, report, os.path.join(self.dir.name, "out"))
        self.assertFalse(os.path.exists(os.path.join(self.dir.name, "out")))
        with open(os.path.join(run, "events.log"), "w") as f:
            f.write("T3-BAND showcase-iosevka rows=2 cell=8x4\n")
        with self.assertRaisesRegex(RuntimeError, "showcase-terminus reported no height"):
            t3_showcase.image_of("fonts.png", t3_showcase.FONT_BANDS, run,
                                 ["T3-BAND showcase-iosevka rows=2 cell=8x4"])

    def test_disc(self):
        # The disc carries the fonts and, beside the screens, the pictures,
        # the gallery and the palettes the scenes read.
        cache = os.path.join(self.dir.name, "cache")
        os.makedirs(cache)
        for font in t3_showcase.FONTS:
            with open(os.path.join(cache, font.file), "w") as f:
                f.write(font.name)
        fonts = {f.file: f.file_sha256 for f in t3_showcase.FONTS}
        with mock.patch.object(t3_showcase, "fault", lambda d, f: None):
            t3_showcase.disc_fonts(os.path.join(self.dir.name, "disc"), cache)
        self.assertEqual(sorted(os.listdir(os.path.join(self.dir.name, "disc",
                                                        "showcase-fonts"))), sorted(fonts))
        shutil.copy(os.path.join(t3_common.GUEST, "screens", "showcase-emoji.sh"), self.dir.name)
        asked = []

        def run_view(cols, rows, ids):
            asked.append((cols, rows, ids))
            return b"\x1b[Hbytes"
        with mock.patch.object(t3_showcase, "pictures",
                               lambda d: os.makedirs(d, exist_ok=True)), \
                mock.patch.object(t3_showcase_gallery, "disc") as gallery:
            t3_showcase.disc_screens(self.dir.name, run_view)
        gallery.assert_called_once_with(os.path.join(self.dir.name, "showcase"))
        # each scene's run view, from the test cases and grid its line names
        self.assertEqual(asked, [(120, 27, ["text/combining", "text/cjk", "emoji/emoji",
                                            "emoji/utf-8"])])
        with open(os.path.join(self.dir.name, "showcase", "run-views", "showcase-emoji"),
                  "rb") as f:
            self.assertEqual(f.read(), b"\x1b[Hbytes")
        with open(os.path.join(self.dir.name, "showcase", "palettes.txt")) as f:
            first = f.readline().split()
        self.assertEqual(first[0], "legacy")
        self.assertEqual(len(first), 17)
        self.assertEqual(first[2], "205;0;0")

    def test_run_view_scenes(self):
        # Three scenes are run views of test cases of vtium's test
        # repository (move 13 of the alpha.16 inventory): the boxes, the
        # emoji and the double-size scene. Each names a grid that the font
        # it switches to gives on the variant's display, and ids the
        # repository lists. Its requirements come from its test cases, so
        # it carries no covers line of its own.
        views = t3_showcase.run_views()
        self.assertEqual(views, {
            "showcase-boxes": (120, 27, ["sprites/boxes", "sprites/blocks", "sprites/braille",
                                         "sprites/legacy", "sprites/nerd-fonts"]),
            "showcase-double-size": (120, 27, ["screen/double-size"]),
            "showcase-emoji": (120, 27, ["text/combining", "text/cjk", "emoji/emoji",
                                         "emoji/utf-8"])})
        width, height = t3_scenario.display_size(self.VARIANT)
        with open(os.path.join(t3_showcase.TESTCASES, "cases.list")) as f:
            listed = {line.strip() for line in f if line.strip() and not line.startswith("#")}
        links = t3_showcase.run_view_links()
        for scene, (cols, rows, ids) in views.items():
            with self.subTest(scene):
                path = os.path.join(t3_common.GUEST, "screens", scene + ".sh")
                with open(path) as f:
                    frit = re.search(r"\n\s*switch_font (\S+)\n", f.read()).group(1)
                with open(os.path.join(t3_common.GUEST, "frits", frit + ".vtfrit")) as f:
                    cell = re.search(r"^cell=(\d+)x(\d+)$", f.read(), re.M)
                self.assertEqual((cols, rows), (width // int(cell.group(1)),
                                                height // int(cell.group(2))))
                self.assertLessEqual(set(ids), listed)
                self.assertEqual(t3_evaluate.header(None, path)["covers"], [])
                self.assertTrue(links[scene])
                self.assertEqual(t3_requirements.check({scene: links[scene]}), [])
        self.assertEqual(links["showcase-boxes"], "text.sprites, text.font-merge")

    def test_a_run_view_scene_draws_the_bytes_on_the_disc(self):
        # On the host, with no terminal, the scene takes the grid of 120 by
        # 27 and finds no bytes, and says so. With its bytes beside it, as
        # the disc carries them, it writes them and puts the cursor on the
        # grid's last row; on a grid other than its own it writes none.
        screens = os.path.join(self.dir.name, "screens")
        os.makedirs(os.path.join(screens, "showcase", "run-views"))
        for name in ("showcase.inc", "showcase-boxes.sh"):
            shutil.copy(os.path.join(t3_common.GUEST, "screens", name), screens)
        missing = self.scene_bytes("showcase-boxes", screens)
        self.assertIn(b"The run view %s/showcase/run-views/showcase-boxes is not on the disc."
                      % os.path.realpath(screens).encode(), missing)
        with open(os.path.join(screens, "showcase", "run-views", "showcase-boxes"), "wb") as f:
            f.write(b"\x1b[Hthe run view")
        drawn = self.scene_bytes("showcase-boxes", screens)
        self.assertTrue(drawn.endswith(b"\x1b[Hthe run view\x1b[27;1H"), drawn)
        script = os.path.join(screens, "showcase-boxes.sh")
        with open(script) as f:
            text = f.read()
        with open(script, "w") as f:
            f.write(text.replace("run_view 120x27 ", "run_view 80x25 "))
        other = self.scene_bytes("showcase-boxes", screens)
        self.assertNotIn(b"the run view", other)
        self.assertIn(b"The run view is laid out for 80x25 cells, and the terminal has 120x27.",
                      other)



class SeatTest(unittest.TestCase):
    """The seat and kernel-panic checks' verdicts (t3_seat), on console
    logs as vtium and the kernel write them."""

    OPEN = (b"seat: the seat seat0 is open\n"
            b"seat: opened /dev/input/event0 through the seat manager\n"
            b"input: using /dev/input/event0 [AT Translated Set 2 keyboard] 0001:0001 "
            b"as keyboard\n")

    def test_a_seat_with_every_keyboard_through_it_passes(self):
        self.assertIsNone(t3_seat.seat_verdict(self.OPEN))

    def test_a_keyboard_opened_directly_fails(self):
        log = self.OPEN + (b"input: using /dev/input/event4 [QEMU Virtio Keyboard] "
                           b"0627:0001 as keyboard\n")
        self.assertEqual(t3_seat.seat_verdict(log),
                         "these devices did not open through the seat manager: "
                         "/dev/input/event4")

    def test_the_kernels_vt_fails(self):
        log = (b"seat: no seat manager answered, so vtium uses the kernel's VT: "
               b"Function not implemented\n" + self.OPEN)
        self.assertEqual(t3_seat.seat_verdict(log),
                         "vtium ran on the kernel's VT: no seat manager answered")

    DIRECT = (b"seat: vtium is in no logind session of its own, so it takes the seat from "
              b"seatd alone, and never from logind\n"
              b"seat: no seat manager answered, so vtium uses the kernel's VT: No such file\n"
              b"vt: using tty /dev/tty2\n")

    def test_direct_mode_on_the_kernels_vt_passes(self):
        self.assertIsNone(t3_seat.direct_verdict(self.DIRECT))

    def test_direct_mode_that_opens_the_seat_or_says_nothing_fails(self):
        self.assertEqual(t3_seat.direct_verdict(self.DIRECT + self.OPEN),
                         "vtium opened the seat in direct mode")
        self.assertEqual(t3_seat.direct_verdict(b"vt: using tty /dev/tty2\n"),
                         "the console never logged %r" % t3_seat.SEAT_DIRECT)

    def test_no_seat_and_no_keyboard_fail(self):
        self.assertEqual(t3_seat.seat_verdict(b"vt: using tty /dev/tty2\n"),
                         "the console never logged 'seat: the seat seat0 is open'")
        self.assertEqual(t3_seat.seat_verdict(b"seat: the seat seat0 is open\n"),
                         "the console used no keyboard")

    def test_the_panic_counts_only_after_the_request(self):
        line = t3_seat.PANIC_LINE.encode()
        log = b"boot\n" + line + b"\n"
        self.assertIsNone(t3_seat.panic_verdict(log, 0))
        self.assertEqual(t3_seat.panic_verdict(log, len(log)),
                         "the console never showed %r" % t3_seat.PANIC_LINE)

    # The agent's answer to `logins` as the guest gives it after a login
    # in a scope of its own (the spike of 2026-11-10, measured): vtium leads
    # c1 on seat0, the user's shell runs in session 2, with no seat.
    LOGINS = ["vtium 431",
              "session c1 User=0 Seat=seat0 VTNr=2 Class=greeter Active=yes TTY=tty2 "
              "Leader=431",
              "session 2 User=1000 Seat= VTNr=0 Class=user Active=no TTY=pts/0 Leader=502",
              "shell 517 1000 /user.slice/user-1000.slice/session-2.scope "
              "XDG_RUNTIME_DIR=/run/user/1000 XDG_SESSION_ID=2",
              "user 1000 active"]

    def test_a_login_in_a_session_of_its_own_with_no_seat_passes(self):
        self.assertIsNone(t3_seat.login_verdict(t3_seat.parse_logins(self.LOGINS)))

    def test_two_logins_wait_until_logind_lists_each_shells_session(self):
        # As a guest answered once: the second shell already ran in
        # session-4.scope, and logind did not list session 4 yet.
        second = ["shell 732 1000 /user.slice/user-1000.slice/session-4.scope "
                  "XDG_RUNTIME_DIR=/run/user/1000 XDG_SESSION_ID=4",
                  "user 1000 active"]
        early = t3_seat.parse_logins(self.LOGINS + second)
        self.assertFalse(t3_seat.logins_settled(early, 2))
        listed = t3_seat.parse_logins(
            self.LOGINS + ["session 4 User=1000 Seat= VTNr=0 Class=user Active=no TTY=pts/1 "
                           "Leader=700"] + second)
        self.assertTrue(t3_seat.logins_settled(listed, 2))
        self.assertFalse(t3_seat.logins_settled(t3_seat.parse_logins(self.LOGINS), 2))

    def test_vtiums_own_session_must_be_a_greeters(self):
        # Without class=greeter in vtium.pam, pam_systemd gives vtium's
        # root session on tty2 the class user-early (measured in the guest).
        logins = [line.replace("Class=greeter", "Class=user-early") for line in self.LOGINS]
        self.assertEqual(t3_seat.login_verdict(t3_seat.parse_logins(logins)),
                         "vtium's own session c1 has the class user-early, not greeter")

    def test_a_login_inside_vtiums_session_fails(self):
        logins = [line.replace("/user.slice/user-1000.slice/session-2.scope",
                               "/user.slice/user-0.slice/session-c1.scope")
                  for line in self.LOGINS]
        self.assertEqual(t3_seat.login_verdict(t3_seat.parse_logins(logins)),
                         "the shell 517 of uid 1000 runs in "
                         "/user.slice/user-0.slice/session-c1.scope, which is no logind "
                         "session of its user's own")

    def test_a_login_on_vtiums_seat_or_vt_fails(self):
        on_seat = [line.replace("Seat= VTNr=0", "Seat=seat0 VTNr=2") for line in self.LOGINS]
        self.assertEqual(t3_seat.login_verdict(t3_seat.parse_logins(on_seat)),
                         "the user's session 2 is on the seat seat0, not on none")
        with_vtnr = [line + " XDG_VTNR=2" if line.startswith("shell") else line
                     for line in self.LOGINS]
        self.assertEqual(t3_seat.login_verdict(t3_seat.parse_logins(with_vtnr)),
                         "the shell 517 has XDG_VTNR=2")

    def test_vtium_losing_the_seat_fails(self):
        lost = [line.replace("Active=yes", "Active=no") for line in self.LOGINS]
        self.assertEqual(t3_seat.login_verdict(t3_seat.parse_logins(lost)),
                         "vtium's own session c1 lost the seat: {'User': '0', 'Seat': 'seat0', "
                         "'VTNr': '2', 'Class': 'greeter', 'Active': 'no', 'TTY': 'tty2', "
                         "'Leader': '431'}")

    def test_no_runtime_dir_or_user_manager_fails(self):
        bare = [line.replace("XDG_RUNTIME_DIR=/run/user/1000 ", "") for line in self.LOGINS]
        self.assertEqual(t3_seat.login_verdict(t3_seat.parse_logins(bare)),
                         "the shell 517's XDG_RUNTIME_DIR is None")
        stopped = self.LOGINS[:-1] + ["user 1000 inactive"]
        self.assertEqual(t3_seat.login_verdict(t3_seat.parse_logins(stopped)),
                         "user@1000.service is inactive")

    def test_two_logins_need_two_sessions(self):
        second = ["session 3 User=1000 Seat= VTNr=0 Class=user Active=no TTY=pts/1 Leader=530",
                  "shell 545 1000 /user.slice/user-1000.slice/session-3.scope "
                  "XDG_RUNTIME_DIR=/run/user/1000 XDG_SESSION_ID=3",
                  "user 1000 active"]
        self.assertIsNone(t3_seat.login_verdict(t3_seat.parse_logins(self.LOGINS + second),
                                                shells=2))
        shared = [line.replace("session-3.scope", "session-2.scope") for line in second]
        self.assertEqual(t3_seat.login_verdict(t3_seat.parse_logins(self.LOGINS + shared),
                                               shells=2),
                         "two shells share the session 2")
        self.assertEqual(t3_seat.login_verdict(t3_seat.parse_logins(self.LOGINS), shells=2),
                         "want 2 shell(s) logged in, the agent found 1")

    def test_a_vtium_line_is_found_by_its_message_and_pid(self):
        text = "\n".join([
            "[  4.1] vtium[311]: seat: the seat seat0 is open",
            "[  9.2] vtium[420]: seat: seatd listens: the seat opens once the VT is shown",
            "[  9.3] systemd[1]: seat: VT 4 is shown, so vtium opens the seat now",
            "[ 12.5] vtium[420]: seat: VT 4 is shown, so vtium opens the seat now",
            "[ 12.6] vtium[420]: seat: the seat seat0 is open",
        ])
        line, pid = t3_seat.vtium_line(text, t3_seat.SEAT_WAITS)
        self.assertEqual(pid, 420)
        self.assertTrue(line.endswith(t3_seat.SEAT_WAITS))
        # A line from another process, and one from another vtium, count
        # for nothing.
        self.assertEqual(t3_seat.vtium_line(text, t3_seat.SEAT_SHOWN % 4)[1], 420)
        self.assertEqual(t3_seat.vtium_line(text, t3_seat.SEAT_OPEN, 420),
                         ("[ 12.6] vtium[420]: seat: the seat seat0 is open", 420))
        self.assertEqual(t3_seat.vtium_line(text, t3_seat.SEAT_OPEN)[1], 311)
        self.assertIsNone(t3_seat.vtium_line(text, t3_seat.SEAT_BUSY))
        self.assertIsNone(t3_seat.vtium_line(text, t3_seat.SEAT_SHOWN % 4, 311))

    def test_the_seat_lines_are_the_ones_vtium_logs(self):
        # Each line the seat checks wait for, after its target, is a string
        # of seat.rs or of vtium-platform's words, so a reworded line fails
        # here and not in a VM.
        source = ""
        for name in ("seat.rs", "words.rs"):
            with open(os.path.join(t3_common.ROOT, "crates", "vtium-platform", "src",
                                   name)) as f:
                source += f.read()
        for line in (t3_seat.SEAT_OPEN.replace("seat0", "{name}"), t3_seat.SEAT_WAITS,
                     t3_seat.SEAT_BUSY, t3_seat.SEAT_SHOWN.replace("%d", "{num}"),
                     t3_seat.SEAT_LOST):
            self.assertIn(line.split(": ", 1)[1], source)

    def test_a_hold_is_judged_both_ways(self):
        good = ["held 922", "refusals 3", "vtium 928", "opened no", "released 922",
                "restarts 0"]
        hold = t3_seat.parse_hold(good)
        self.assertEqual(hold, {"held": 922, "refusals": 3, "vtium": 928, "opened": False,
                                "released": 922, "restarts": 0})
        self.assertIsNone(t3_seat.hold_verdict(hold))
        bad = {
            "refused: chvt 8 failed, so tty8 is not shown and nothing holds the seat":
                "no client held the seat: chvt 8 failed",
            "refusals 2": "seatd refused vtium 2 times",
            "opened yes": "vtium opened the seat while another client held it",
            "restarts 1": "restarted 1 times",
            "vtium 0": "runs no process",
        }
        for line, want in bad.items():
            word = line.split()[0]
            answer = [l for l in good if l.split()[0] != word.rstrip(":")] + [line]
            with self.subTest(line):
                self.assertIn(want, t3_seat.hold_verdict(t3_seat.parse_hold(answer)))
        self.assertIn("did not end", t3_seat.hold_verdict(
            t3_seat.parse_hold([l for l in good if not l.startswith("released")])))

    def test_a_stop_of_the_seat_manager_is_judged_both_ways(self):
        good = ["vtium 512", "stopped seatd",
                "exited vtium@tty2.service: Main process exited, code=exited, status=1/FAILURE",
                "getty active", "restarts 0"]
        stop = t3_seat.parse_stop(good)
        self.assertEqual(stop["vtium"], 512)
        self.assertTrue(stop["stopped"])
        self.assertEqual((stop["getty"], stop["restarts"]), ("active", 0))
        self.assertIsNone(t3_seat.stop_verdict(stop))
        # Under a closed policy systemd starts vtium again in place of the getty.
        again = [l for l in good if l.split()[0] not in ("getty", "restarts")]
        self.assertIsNone(t3_seat.stop_verdict(t3_seat.parse_stop(
            again + ["getty inactive", "restarts 1"])))
        self.assertIn("neither the getty fallback nor vtium", t3_seat.stop_verdict(
            t3_seat.parse_stop(again + ["getty inactive", "restarts 0"])))
        bad = {
            "refused: vtium@tty2.service runs no process": "stopped nothing",
            "vtium 0": "ran no process",
            "stopped nothing": "did not stop",
            "exited vtium@tty2.service: Main process exited, code=killed, status=11/SEGV":
                "did not exit with status 1",
            "exited vtium@tty2.service: Main process exited, code=exited, status=0/SUCCESS":
                "did not exit with status 1",
        }
        for line, want in bad.items():
            word = line.split()[0]
            answer = [l for l in good if l.split()[0] != word.rstrip(":")] + [line]
            with self.subTest(line):
                self.assertIn(want, t3_seat.stop_verdict(t3_seat.parse_stop(answer)))
        self.assertIn("did not exit once seatd stopped", t3_seat.stop_verdict(
            t3_seat.parse_stop([l for l in good if not l.startswith("exited")])))

    def test_the_seat_manager_stops_on_seatd(self):
        v = t3_scenario.VARIANTS["seat-seatd-stop"]
        self.assertEqual(v["seat"], "seatd")
        self.assertTrue(v["agent"])
        self.assertNotIn("mode", v)
        self.assertEqual(v["tree_features"], ["libseat", "logind"])
        self.assertEqual(t3_scenario.variant_cases("seat-seatd-stop")[-2:], ["seat", "seat-stop"])
        self.assertIn("seat-seatd-stop", t3_scenario.SEAT_VARIANTS)
        self.assertEqual(t3_evaluate.BASELINES_OF["seat-seatd-stop"], "2d-potato-min")
        self.assertIs(t3_scenario.CHECK_RUNS["seat-stop"], t3_seat.check_seat_stop)
        self.assertIn("seat-stop", t3_seat.CHECKS)
        self.assertIn("seat-stop", t3_evaluate.NO_BASELINE)

    def test_the_seat_waits_run_on_seatd(self):
        v = t3_scenario.VARIANTS["seat-seatd-wait"]
        self.assertEqual(v["seat"], "seatd")
        self.assertTrue(v["agent"])
        self.assertNotIn("mode", v)
        self.assertEqual(v["tree_features"], ["libseat", "logind"])
        self.assertEqual(t3_scenario.variant_cases("seat-seatd-wait")[-3:],
                         ["seat", "seat-shown", "seat-busy"])
        self.assertIn("seat-seatd-wait", t3_scenario.SEAT_VARIANTS)
        self.assertEqual(t3_evaluate.BASELINES_OF["seat-seatd-wait"], "2d-potato-min")
        self.assertIs(t3_scenario.CHECK_RUNS["seat-shown"], t3_seat.check_seat_shown)
        self.assertIs(t3_scenario.CHECK_RUNS["seat-busy"], t3_seat.check_seat_busy)
        for case in ("seat-shown", "seat-busy"):
            self.assertIn(case, t3_seat.CHECKS)
            self.assertIn(case, t3_evaluate.NO_BASELINE)

    def test_the_variants_run_their_checks(self):
        for name in ("seat-seatd", "seat-logind"):
            self.assertEqual(t3_scenario.VARIANTS[name]["tree_features"], ["libseat", "logind"])
            self.assertIn("seat", t3_scenario.variant_cases(name))
            self.assertEqual(t3_evaluate.BASELINES_OF[name], "2d-potato-min")
        self.assertEqual(t3_scenario.variant_cases("seat-logind")[-2:],
                         ["seat", "login-session"])
        self.assertEqual(t3_scenario.variant_cases("seat-logind-survive")[-4:],
                         ["seat", "login-session", "seat-cgroup", "session-survives"])
        self.assertEqual(t3_scenario.variant_cases("seat-logind-two")[-3:],
                         ["seat", "login-session", "two-logins"])
        self.assertTrue(t3_scenario.VARIANTS["seat-logind"]["agent"])
        self.assertEqual(t3_scenario.VARIANTS["seat-seatd"]["seat"], "seatd")
        self.assertEqual(t3_scenario.VARIANTS["seat-logind"]["seat"], "logind")
        # The logind variants turn seat mode on through vtium console; the
        # others run direct mode, as the package's install does, and
        # direct-logind proves direct mode on the same tree under logind.
        for name in ("seat-logind", "seat-logind-survive", "seat-logind-two"):
            self.assertEqual(t3_scenario.VARIANTS[name]["mode"], "seat", name)
        self.assertNotIn("mode", t3_scenario.VARIANTS["seat-seatd"])
        direct = t3_scenario.VARIANTS["direct-logind"]
        self.assertEqual(direct["tree_features"], ["libseat", "logind"])
        self.assertNotIn("mode", direct)
        self.assertNotIn("seat", direct)
        self.assertEqual(t3_scenario.variant_cases("direct-logind")[-1:], ["direct"])
        self.assertEqual(t3_evaluate.BASELINES_OF["direct-logind"], "2d-potato-min")
        self.assertIn("direct-logind", t3_scenario.SEAT_VARIANTS)
        self.assertEqual(t3_scenario.variant_cases("panic-sysrq"), ["kernel-panic"])
        self.assertTrue(t3_scenario.VARIANTS["panic-sysrq"]["agent"])
        self.assertEqual(t3_scenario.variant_cases("kmsg-notice"), ["kernel-message"])
        self.assertTrue(t3_scenario.VARIANTS["kmsg-notice"]["agent"])
        self.assertNotIn("kernel-message", t3_evaluate.NO_BASELINE)
        self.assertEqual(t3_evaluate.baseline_for("kmsg-notice", "kernel-message",
                                                t3_evaluate.BASELINES)[0],
                         os.path.join(t3_evaluate.BASELINES, "kmsg-notice", "kernel-message.png"))
        for case in t3_seat.CHECKS:
            self.assertIn(case, t3_evaluate.NO_BASELINE)
            self.assertEqual(t3_evaluate.baseline_for("seat-seatd", case), (None, None))


class BuiltinFontTest(unittest.TestCase):
    """The case of vtium's built-in font (t3_builtin, ADR-1204 D1): its
    variant, the agent's `bare` and the verdict on its answer, and the
    driver's path through both cases."""

    def test_the_variant(self):
        # The minspec machine of 2d-potato-min, in make tier3-minimal, with
        # the agent; its two cases are judged by baselines of its own.
        v = t3_scenario.VARIANTS["builtin-font"]
        potato = t3_scenario.VARIANTS["2d-potato-min"]
        for key in ("device", "cpus", "memory_mb", "renderer", "images", "conf"):
            self.assertEqual(v[key], potato[key], key)
        self.assertTrue(v["agent"])
        with open(os.path.join(t3_common.ROOT, "Makefile")) as f:
            minimal = re.search(r"^tier3-minimal:.*\n\t(.*)", f.read(), re.M).group(1)
        names = re.search(r"\$\(or \$\(VARIANTS\),([^)]*)\)", minimal).group(1).split()
        self.assertIn("builtin-font", names)
        self.assertEqual(t3_scenario.variant_cases("builtin-font"),
                         ["builtin-login", "builtin-notice"])
        self.assertIn("builtin-font", t3_scenario.baseline_cases())
        for case in t3_builtin.CASES:
            self.assertNotIn(case, t3_evaluate.NO_BASELINE)
            self.assertEqual(t3_evaluate.describe(case), (t3_builtin.CAPTIONS[case], None))
            self.assertEqual(t3_evaluate.baseline_for("builtin-font", case, t3_evaluate.BASELINES)[0],
                             os.path.join(t3_evaluate.BASELINES, "builtin-font", case + ".png"))

    GOOD = ["before 765", "stopped vtium@tty2.service"] + [
        "gone %s" % p for p in t3_builtin.BARE_PATHS] + [
        "started vtium@tty2.service", "unit vtium@tty2.service active", "vtium 832 0.0"]

    def test_the_answer_to_bare_is_judged_both_ways(self):
        self.assertIsNone(t3_builtin.bare_verdict(t3_builtin.parse_bare(self.GOOD)))
        for change, why in (
                (("gone /etc/vtium", "kept /etc/vtium"), "the agent did not remove /etc/vtium: kept"),
                (("gone /usr/bin/vtium-font-helper", "rm: cannot remove"),
                 "the agent did not remove /usr/bin/vtium-font-helper: no answer"),
                (("started vtium@tty2.service", "Job failed"),
                 "vtium's unit did not start again: its state is active"),
                (("unit vtium@tty2.service active", "unit vtium@tty2.service failed"),
                 "vtium's unit did not start again: its state is failed"),
                (("vtium 832 0.0", "none"), "vtium's unit runs no process after its start"),
                (("vtium 832 0.0", "vtium 765 9.0"),
                 "vtium's PID is 765 before and after, so the agent started no new vtium")):
            with self.subTest(change):
                lines = [change[1] if line == change[0] else line for line in self.GOOD]
                self.assertEqual(t3_builtin.bare_verdict(t3_builtin.parse_bare(lines)), why)

    # vtium's unit, as a fake systemctl on PATH: each call is logged with
    # whether /etc/vtium still exists below T3_AGENT_ROOT, and a start
    # gives the unit a new PID, T3_FAKE_PID, a process that exists, whose
    # age the agent reads from /proc.
    FAKE_SYSTEMCTL = """#!/bin/bash
d=$T3_FAKE_UNIT
there=no; [ -e "$T3_AGENT_ROOT/etc/vtium" ] && there=yes
echo "$* etc-vtium=$there" >> "$d/calls"
case "$1 $2 $3" in
"show -P MainPID") cat "$d/pid" ;;
"show -P ActiveState") echo active ;;
"stop vtium@tty2.service ") ;;
"start vtium@tty2.service ") echo "$T3_FAKE_PID" > "$d/pid" ;;
*) echo "fake systemctl: $*" >&2; exit 1 ;;
esac
"""

    def test_the_agent_removes_what_bare_names_while_vtium_is_stopped(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        bin_dir, unit, root = (os.path.join(d.name, n) for n in ("bin", "unit", "root"))
        for path in (bin_dir, unit, os.path.join(root, "etc/vtium/fonts"),
                     os.path.join(root, "usr/local/share/fonts/vtium-tier3"),
                     os.path.join(root, "usr/share/vtium/fonts"),
                     os.path.join(root, "usr/share/vtium/palettes"),
                     os.path.join(root, "usr/bin")):
            os.makedirs(path)
        for path in ("etc/vtium/vtium.conf", "etc/vtium/fonts/minspec-16.vtfrit",
                     "usr/local/share/fonts/vtium-tier3/a.otf", "usr/bin/vtium-font-helper",
                     "usr/share/vtium/fonts/ter-u16n.bdf.gz",
                     "usr/share/vtium/palettes/nord.vtpalette", "usr/bin/vtium"):
            with open(os.path.join(root, path), "w") as f:
                f.write("x\n")
        with open(os.path.join(bin_dir, "systemctl"), "w") as f:
            f.write(self.FAKE_SYSTEMCTL)
        os.chmod(os.path.join(bin_dir, "systemctl"), 0o755)
        with open(os.path.join(unit, "pid"), "w") as f:
            f.write("765\n")
        ask = HeadsTest.start_agent(self, d.name, {
            "PATH": bin_dir + os.pathsep + os.environ["PATH"], "T3_FAKE_UNIT": unit,
            "T3_AGENT_ROOT": root, "T3_AGENT_TEMPLATE": os.path.join(d.name, "none"),
            "T3_FAKE_PID": str(os.getpid())})
        answer = ask(1, "bare")
        self.assertEqual(answer[:-1], self.GOOD[:-1])
        self.assertRegex(answer[-1], r"^vtium %d [0-9.]+$" % os.getpid())
        self.assertIsNone(t3_builtin.bare_verdict(t3_builtin.parse_bare(answer)))
        # vtium is stopped before anything is removed and started after
        with open(os.path.join(unit, "calls")) as f:
            calls = [c for c in f.read().splitlines() if not c.startswith("show")]
        self.assertEqual(calls, ["stop vtium@tty2.service etc-vtium=yes",
                                 "start vtium@tty2.service etc-vtium=no"])
        # the console's own binary stays, and nothing the list leaves out goes
        self.assertEqual(sorted(os.listdir(root)), ["etc", "usr"])
        self.assertEqual(os.listdir(os.path.join(root, "etc")), [])
        self.assertEqual(os.listdir(os.path.join(root, "usr/bin")), ["vtium"])
        self.assertEqual(os.listdir(os.path.join(root, "usr/local/share/fonts")), [])
        # the package's font folder goes, so no font file of the package is
        # left, and the rest of the package's data stays
        self.assertEqual(os.listdir(os.path.join(root, "usr/share/vtium")), ["palettes"])

    class FakeVm:
        """A guest whose agent answers `bare` with `answer`."""

        def __init__(self, serial, answer):
            self.serial, self.answer, self.asked, self.waited = serial, answer, [], []

        def ask(self, request, timeout=30):
            self.asked.append(request)
            return self.answer

        def wait_serial(self, marker, timeout, since=0):
            self.waited.append((marker, since))
            return marker

    def drive(self, answer):
        """t3_builtin.run on a FakeVm answering `answer`, a screen that
        settles at once and a kernel message that is captured: (caps,
        errors, the vm, the phases)."""
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        serial = os.path.join(d.name, "serial.log")
        with open(serial, "wb") as f:
            f.write(b"0123456789")
        vm = self.FakeVm(serial, answer)
        caps, errors, phases = {}, {}, []

        def message(vm, work, caps, errors, log, case):
            caps[case] = os.path.join(work, case + ".ppm")
        with mock.patch.object(t3_builtin, "wait_stable") as stable, \
                mock.patch.object(t3_seat, "kernel_message", side_effect=message):
            t3_builtin.run(vm, d.name, caps, errors, LOG, phases.append)
        return caps, errors, vm, phases, stable, d.name

    def test_the_driver_runs_both_cases_on_the_new_vtium(self):
        caps, errors, vm, phases, stable, work = self.drive(self.GOOD)
        self.assertEqual(errors, {})
        self.assertEqual(vm.asked, ["bare"])
        # the new vtium's display line, written after the request
        self.assertEqual(vm.waited, [(t3_builtin.DISPLAY, 10)])
        self.assertEqual(stable.call_args.args[1], os.path.join(work, "builtin-login.ppm"))
        self.assertEqual(sorted(caps), ["builtin-login", "builtin-notice"])
        self.assertEqual(phases, ["builtin-login", "builtin-notice"])

    def test_a_bare_that_fails_fails_both_cases(self):
        lines = ["kept /etc/vtium" if l == "gone /etc/vtium" else l for l in self.GOOD]
        caps, errors, vm, phases, stable, _ = self.drive(lines)
        self.assertEqual(caps, {})
        self.assertEqual(errors, {case: "the agent did not remove /etc/vtium: kept"
                                  for case in t3_builtin.CASES})
        self.assertEqual((vm.waited, phases, stable.called), ([], [], False))


class ApplyRootTest(unittest.TestCase):
    """The check of vtium-config's privileged step as root (t3_apply,
    ADR-1403 D8): its variant, the agent's `apply-root` and the verdict on
    its answer, and the driver's path through the check."""

    def test_the_variant(self):
        # The minspec machine of 2d-potato-min with the agent; its two
        # cases are checks without a baseline, the trial no key answers
        # first, while /etc/vtium is as the guest set it up.
        v = t3_scenario.VARIANTS["apply-root"]
        potato = t3_scenario.VARIANTS["2d-potato-min"]
        for key in ("device", "cpus", "memory_mb", "renderer", "images", "conf"):
            self.assertEqual(v[key], potato[key], key)
        self.assertTrue(v["agent"])
        self.assertEqual(t3_scenario.variant_cases("apply-root"),
                         [t3_apply.REVERT_CASE, t3_apply.CASE])
        for case in (t3_apply.REVERT_CASE, t3_apply.CASE):
            self.assertIn(case, t3_evaluate.NO_BASELINE)
            self.assertEqual(t3_evaluate.baseline_for("apply-root", case), (None, None))
        self.assertIs(t3_scenario.CHECK_RUNS[t3_apply.CASE], t3_apply.check_apply_root)
        self.assertIs(t3_scenario.CHECK_RUNS[t3_apply.REVERT_CASE], t3_apply.check_apply_revert)
        # tier3-minimal runs it, so a card that touches the install tree and
        # runs tier3-minimal at V1 reaches the root path.
        with open(os.path.join(t3_common.ROOT, "Makefile")) as f:
            make = f.read()
        minimal = re.search(r"^tier3-minimal:(.*)\n\t(.*)", make, re.M)
        names = re.search(r"\$\(or \$\(VARIANTS\),([^)]*)\)", minimal.group(2)).group(1).split()
        self.assertIn("apply-root", names)
        self.assertIn("vtium-config apply as root", minimal.group(1))

    # The answer of a guest whose apply kept its trial, in the order the
    # agent writes it: the keyboard's lines, then apply's output.
    GOOD = ["apply keyboard made",
            "apply keyboard pressed k",
            "apply said wrote\t/etc/vtium/fonts/t3-apply.vtfrit",
            "apply said trial wait 2",
            "apply said trial shown 2",
            "apply said trial kept 2",
            "apply said wrote\t/etc/vtium/vtium.conf",
            "apply checked /run/vtium-config-apply-0123abcd/t3-apply.vtfrit root 700",
            "apply status 0", "apply frit root 644", "apply left 0", "apply conf 1",
            "apply console kept", "open was 755",
            "open said vtium-config: The install writes no font set in /etc/vtium/fonts, "
            "because vtium reads no font set there: other users can change \"/etc/vtium/fonts\" (mode "
            "777). Run `chmod go-w /etc/vtium/fonts` so that only the owner can change that path.",
            "open said vtium-config did not install anything.",
            "open status 1", "open frit none", "open left 0", "open conf 0", "open mode 755",
            "before 765", "stopped vtium@tty2.service", "started vtium@tty2.service",
            "unit vtium@tty2.service active", "vtium 832 0.0"]

    def test_the_answer_is_judged_both_ways(self):
        self.assertIsNone(t3_apply.apply_verdict(t3_apply.parse_apply(self.GOOD)))
        for change, why in (
                (("apply status 0", "apply status 1"),
                 "apply as root exited 1, the agent having pressed k 1 times (its keyboard "
                 "said made; pressed k): "),
                (("apply said trial kept 2", "apply said trial older 2"),
                 "apply as root did not say that the trial was kept: "),
                (("apply said wrote\t/etc/vtium/vtium.conf", "apply said failed"),
                 "apply as root did not write /etc/vtium/vtium.conf: "),
                (("apply frit root 644", "apply frit root 600"),
                 "the installed font set is root 600, not root's with mode 644"),
                (("apply conf 1", "apply conf 0"),
                 "the installed vtium.conf names t3-apply on 0 lines, not 1"),
                (("apply left 0", "apply left 1"), "apply as root left 1 private folders in /run"),
                (("apply console kept", "apply console changed"),
                 "the agent did not put the console back as it was after apply: changed"),
                (("apply console kept", "none"),
                 "the agent did not put the console back as it was after apply: None"),
                # a check that read no copy, so "left 0" would hold of a
                # folder never made under /run
                (("apply checked /run/vtium-config-apply-0123abcd/t3-apply.vtfrit root 700",
                  "none"),
                 "apply's check did not read one copy of t3-apply in a folder of root's "
                 "under /run with mode 700: it read none"),
                (("apply checked /run/vtium-config-apply-0123abcd/t3-apply.vtfrit root 700",
                  "apply checked /tmp/vtium-config-apply-0123abcd/t3-apply.vtfrit root 700"),
                 "apply's check did not read one copy"),
                (("apply checked /run/vtium-config-apply-0123abcd/t3-apply.vtfrit root 700",
                  "apply checked /run/vtium-config-apply-0123abcd/t3-apply.vtfrit root 755"),
                 "apply's check did not read one copy"),
                (("apply checked /run/vtium-config-apply-0123abcd/t3-apply.vtfrit root 700",
                  "apply checked /run/vtium-config-apply-0123abcd/t3-apply.vtfrit aaron 700"),
                 "apply's check did not read one copy"),
                (("apply checked /run/vtium-config-apply-0123abcd/t3-apply.vtfrit root 700",
                  "apply checked /run/vtium-config-apply-0123abcd/other.vtfrit root 700"),
                 "apply's check did not read one copy"),
                (("open status 1", "open status 0"),
                 "apply wrote into a frits' directory at mode 0777 (exit 0): "),
                (("open said vtium-config did not install anything.", "open said Something was installed."),
                 "the refused install does not say that nothing was installed: "),
                (("open frit none", "open frit root 644"),
                 "the refused install left the font set t3-open, root 644"),
                (("open conf 0", "open conf 1"),
                 "the refused install changed vtium.conf to name t3-open"),
                (("open left 0", "open left 2"), "the refused install left 2 private folders in /run"),
                (("open mode 755", "open mode 777"),
                 "the frits' directory has mode 777 afterwards, not its mode before, 755"),
                (("unit vtium@tty2.service active", "unit vtium@tty2.service failed"),
                 "vtium's unit did not start again: its state is failed"),
                (("vtium 832 0.0", "none"), "vtium's unit runs no process after its start"),
                (("vtium 832 0.0", "vtium 765 9.0"),
                 "vtium's PID is 765 before and after, so the agent started no new vtium")):
            with self.subTest(change):
                lines = [change[1] if line == change[0] else line for line in self.GOOD]
                got = t3_apply.apply_verdict(t3_apply.parse_apply(lines))
                self.assertIsNotNone(got)
                self.assertTrue(got.startswith(why), got)
        # two copies read are one too many
        lines = self.GOOD + [
            "apply checked /run/vtium-config-apply-4567cdef/t3-apply.vtfrit root 700"]
        self.assertIn("apply's check did not read one copy",
                      t3_apply.apply_verdict(t3_apply.parse_apply(lines)))
        # a refusal in other words than the walk's is not the refusal sought
        lines = [l for l in self.GOOD if "other users can change" not in l]
        self.assertIn("is not the walk's",
                      t3_apply.apply_verdict(t3_apply.parse_apply(lines)))

    # vtium-config's privileged step, as a fake below T3_AGENT_ROOT: it
    # refuses a bundle whose MANIFEST does not give the installed vtium.conf's
    # hash, or whose frits' directory others can write, in the walk's words;
    # otherwise it runs the console below T3_AGENT_ROOT as the check, on a
    # copy of the bundle's font set in a private folder in /run. Then the
    # trial: it puts the font set in place, says the trial shows, and waits
    # up to 3 s for a k on the agent's keyboard, which the fake keyboard
    # writes to dev/uinput below T3_AGENT_ROOT. With a k it installs
    # vtium.conf; without one it takes the font set back and installs
    # nothing. The folder is there while the fake works, and it removes the
    # folder.
    FAKE_APPLY = r"""#!/bin/bash
r=$T3_AGENT_ROOT
vtium=$r/usr/bin/vtium
[ "$1" = apply ] || exit 2
d=$2
run=$r/run/vtium-config-apply-fake
mkdir -m 700 "$run"
trap 'rm -r "$run"' EXIT
want=$(printf 'write\tvtium.conf\t%s' "$(sha256sum < "$r/etc/vtium/vtium.conf" | cut -d' ' -f1)")
frit=$(sed -n 's|^write\tfonts/\(.*\)\tnew$|\1|p' "$d/MANIFEST")
grep -qxF "$want" "$d/MANIFEST" || { echo "vtium-config: changed"; exit 1; }
if [ "$(stat -c %a "$r/etc/vtium/fonts")" = 777 ]; then
    echo "vtium-config: The install writes no font set in /etc/vtium/fonts, because vtium reads no font set there: other users can change it"
    echo "vtium-config did not install anything."
    exit 1
fi
cp "$d/fonts/$frit" "$run/$frit"
"$vtium" check-config --configdir "$r/etc/vtium" --with-frit "$run/$frit" "$d/vtium.conf" \
    || exit 1
: > "$r/dev/uinput"
install -m644 "$d/fonts/$frit" "$r/etc/vtium/fonts/$frit"
printf 'wrote\t/etc/vtium/fonts/%s\n' "$frit"
echo "trial wait 2"
echo "trial shown 2"
for _ in $(seq 30); do
    [ -s "$r/dev/uinput" ] && break
    sleep 0.1
done
if ! grep -qx k "$r/dev/uinput"; then
    rm "$r/etc/vtium/fonts/$frit"
    printf 'trial timed-out 2\nremoved\t/etc/vtium/fonts/%s\nvtium-config did not install anything.\n' "$frit"
    exit 1
fi
echo "trial kept 2"
install -m644 "$d/vtium.conf" "$r/etc/vtium/vtium.conf"
printf 'wrote\t/etc/vtium/vtium.conf\n'
"""

    # The agent's keyboard, as a fake python3 on PATH: run as
    # python3 -I -c PROGRAM DEVICE with the agent's keyboard program, it
    # says "made", and for each line it reads writes a k to DEVICE and says
    # "pressed k".
    FAKE_KEYBOARD = r"""#!/bin/bash
[ "$1 $2" = "-I -c" ] && [[ $3 == *UI_DEV_CREATE* ]] || exit 2
echo made
while read -r _; do
    echo k >> "$4"
    echo "pressed k"
done
"""

    def apply_guest(self):
        """A guest below a T3_AGENT_ROOT for apply-root and apply-revert: the
        fakes of vtium-config, the console, systemctl and the keyboard, and
        vtium.conf with one line. Returns (ask, root, unit, fake console)."""
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        bin_dir, unit, root = (os.path.join(d.name, n) for n in ("bin", "unit", "root"))
        for path in (bin_dir, unit, os.path.join(root, "etc/vtium/fonts"),
                     os.path.join(root, "usr/bin"), os.path.join(root, "run"),
                     os.path.join(root, "root"), os.path.join(root, "dev")):
            os.makedirs(path)
        os.chmod(os.path.join(root, "etc/vtium/fonts"), 0o755)
        with open(os.path.join(root, "etc/vtium/vtium.conf"), "w") as f:
            f.write("no-blink\n")
        # the console's check passes when it reads the copy it is given
        fake_console = "#!/bin/bash\n[ \"$1\" = check-config ] && [ -f \"$5\" ]\n"
        for path, text in ((os.path.join(bin_dir, "systemctl"), BuiltinFontTest.FAKE_SYSTEMCTL),
                           (os.path.join(bin_dir, "python3"), self.FAKE_KEYBOARD),
                           (os.path.join(root, "usr/bin/vtium-config"), self.FAKE_APPLY),
                           (os.path.join(root, "usr/bin/vtium"), fake_console)):
            with open(path, "w") as f:
                f.write(text)
            os.chmod(path, 0o755)
        with open(os.path.join(unit, "pid"), "w") as f:
            f.write("765\n")
        ask = HeadsTest.start_agent(self, d.name, {
            "PATH": bin_dir + os.pathsep + os.environ["PATH"], "T3_FAKE_UNIT": unit,
            "T3_AGENT_ROOT": root, "T3_AGENT_TEMPLATE": os.path.join(d.name, "none"),
            "T3_FAKE_PID": str(os.getpid())})
        return ask, root, unit, fake_console

    def test_the_agent_installs_one_bundle_and_has_the_other_refused(self):
        ask, root, unit, fake_console = self.apply_guest()
        answer = ask(1, "apply-root")
        got = t3_apply.parse_apply(answer)
        user = pwd.getpwuid(os.getuid()).pw_name
        # the check read the copy in the private folder, which the agent's
        # program saw there with its owner and mode 700; the agent's
        # keyboard pressed k once the trial showed, and once only, since
        # the trial was kept
        self.assertEqual(got["apply"], {
            "said": ["wrote\t/etc/vtium/fonts/t3-apply.vtfrit", "trial wait 2", "trial shown 2",
                     "trial kept 2", "wrote\t/etc/vtium/vtium.conf"],
            "checked": ["%s/run/vtium-config-apply-fake/t3-apply.vtfrit %s 700" % (root, user)],
            "keyboard": ["made", "pressed k"],
            "console": "kept", "status": 0, "frit": "%s 644" % user, "left": 0, "conf": 1},
            answer)
        # the refused install never reached a trial, and no key was pressed
        self.assertEqual((got["open"]["checked"], got["open"]["console"],
                          got["open"]["keyboard"]), ([], None, []), answer)
        # the console is back in its place, as it was, and the open run's
        # check, had it run, would have run the console itself
        with open(os.path.join(root, "usr/bin/vtium")) as f:
            self.assertEqual(f.read(), fake_console)
        self.assertEqual(got["open"]["status"], 1, answer)
        self.assertEqual((got["open"]["frit"], got["open"]["left"], got["open"]["conf"]),
                         ("none", 0, 0), answer)
        self.assertEqual((got["was"], got["mode"]), ("755", "755"))
        self.assertEqual((got["before"], got["started"], got["state"], got["after"]),
                         (765, True, "active", os.getpid()))
        # the set installed is vtium built-in's 8x8 strike, which
        # builtin:unscii-8 names, in its 8x8 cell, and
        # vtium.conf names it at its top level after what it held
        with open(os.path.join(root, "etc/vtium/fonts/t3-apply.vtfrit")) as f:
            self.assertEqual([l for l in f.read().splitlines() if not l.startswith("#")],
                             ["source=builtin:unscii-8", "cell=8x8"])
        with open(os.path.join(root, "etc/vtium/vtium.conf")) as f:
            self.assertEqual(f.read(), "no-blink\nfont-name=t3-apply\n")
        # the bundles are gone, and the agent stopped vtium before it
        # started it again
        self.assertEqual(os.listdir(os.path.join(root, "root")), [])
        with open(os.path.join(unit, "calls")) as f:
            calls = [c.split(" etc-vtium")[0] for c in f.read().splitlines()
                     if not c.startswith("show")]
        self.assertEqual(calls, ["stop vtium@tty2.service", "start vtium@tty2.service"])

    def test_the_agent_presses_no_key_on_the_trial_of_apply_revert(self):
        # the same guest, asked apply-revert first, as the variant does: no
        # key reaches the trial, which goes back, and /etc/vtium is as it
        # was, file for file; the same vtium runs before and after
        ask, root, unit, _ = self.apply_guest()
        answer = ask(1, "apply-revert")
        got = t3_apply.parse_revert(answer)
        self.assertEqual(got, {
            "said": ["wrote\t/etc/vtium/fonts/t3-revert.vtfrit", "trial wait 2", "trial shown 2",
                     "trial timed-out 2", "removed\t/etc/vtium/fonts/t3-revert.vtfrit",
                     "vtium-config did not install anything."],
            "status": 1, "frit": "none", "left": 0, "conf": 0, "etc": "same",
            "before": 765, "after": 765}, answer)
        self.assertIsNone(t3_apply.revert_verdict(got), answer)
        with open(os.path.join(root, "dev/uinput")) as f:
            self.assertEqual(f.read(), "")
        self.assertEqual(os.listdir(os.path.join(root, "root")), [])
        with open(os.path.join(root, "etc/vtium/vtium.conf")) as f:
            self.assertEqual(f.read(), "no-blink\n")
        # vtium.conf changed behind the trial's back is a change etc names
        ask2, root2, _, _ = self.apply_guest()
        fake = os.path.join(root2, "usr/bin/vtium-config")
        with open(fake) as f:
            text = f.read()
        with open(fake, "w") as f:
            f.write(text.replace('echo "trial wait 2"',
                                 'echo changed >> "$r/etc/vtium/vtium.conf"; echo "trial wait 2"'))
        got = t3_apply.parse_revert(ask2(1, "apply-revert"))
        self.assertIsInstance(got["etc"], list)
        self.assertTrue(any(line.startswith("<") and "vtium.conf" in line for line in got["etc"])
                        and any(line.startswith(">") and "vtium.conf" in line
                                for line in got["etc"]), got["etc"])
        self.assertTrue(t3_apply.revert_verdict(got).startswith(
            "the trial that went back changed /etc/vtium: "))

    REVERTED = ["revert before 765",
                "revert said wrote\t/etc/vtium/fonts/t3-revert.vtfrit",
                "revert said trial wait 2", "revert said trial shown 2",
                "revert said VT 2 runs the new configuration. Press k there before the banner's "
                "countdown ends to keep the new configuration. Any other key, or no key, puts "
                "back the configuration that VT 2 ran before.",
                "revert said trial timed-out 2",
                "revert said removed\t/etc/vtium/fonts/t3-revert.vtfrit",
                "revert said vtium-config: vtium restored the previous configuration on VT 2. "
                "The countdown ended before anyone pressed [k].",
                "revert said vtium-config did not install anything.",
                "revert status 1", "revert frit none", "revert left 0", "revert conf 0",
                "revert etc same", "revert after 765"]

    def test_the_trial_no_key_answers_is_judged_both_ways(self):
        self.assertIsNone(t3_apply.revert_verdict(t3_apply.parse_revert(self.REVERTED)))
        for change, why in (
                (("revert status 1", "revert status 0"),
                 "apply installed with no key pressed on the trial (exit 0): "),
                (("revert status 1", "none"),
                 "apply installed with no key pressed on the trial (exit None): "),
                (("revert said trial timed-out 2", "revert said trial kept 2"),
                 "apply did not say that the trial no key answered timed out: "),
                (("revert said trial timed-out 2", "revert said trial closed 2"),
                 "apply did not say that the trial no key answered timed out: "),
                (("revert said trial timed-out 2", "revert said trial reverted 2"),
                 "apply did not say that the trial no key answered timed out: "),
                (("revert said vtium-config did not install anything.", "revert said Something was installed."),
                 "the trial that went back does not say that nothing was installed: "),
                (("revert etc same", "revert etc changed > f 644 root ./fonts/t3-revert.vtfrit"),
                 "the trial that went back changed /etc/vtium: > f 644 root "
                 "./fonts/t3-revert.vtfrit"),
                (("revert etc same", "none"),
                 "the trial that went back changed /etc/vtium: no answer"),
                (("revert frit none", "revert frit root 644"),
                 "the trial that went back left the font set t3-revert, root 644"),
                (("revert conf 0", "revert conf 1"),
                 "the trial that went back left vtium.conf naming t3-revert"),
                (("revert left 0", "revert left 1"),
                 "the trial that went back left 1 private folders in /run"),
                (("revert before 765", "revert before 0"),
                 "vtium's unit ran no process before the trial"),
                (("revert after 765", "revert after 832"),
                 "vtium's PID was 765 before the trial and is 832 after"),
                (("revert after 765", "revert after 0"),
                 "vtium's PID was 765 before the trial and is None after")):
            with self.subTest(change):
                lines = [change[1] if line == change[0] else line for line in self.REVERTED]
                got = t3_apply.revert_verdict(t3_apply.parse_revert(lines))
                self.assertIsNotNone(got)
                self.assertTrue(got.startswith(why), got)
        # the apply-root run's lines are not apply-revert's
        self.assertEqual(t3_apply.parse_revert(self.GOOD)["said"], [])

    class TypingVm:
        """A guest for check_apply_revert whose agent answers `answer`, whose
        console logs `logged` while the agent works, and whose screen shows
        what was typed on the login prompt since the trial: `echo` False
        keeps the screen as it was, as a prompt the keys no longer reach."""

        def __init__(self, serial, answer, logged, echo=True):
            self.serial, self.answer, self.logged, self.echo = serial, answer, logged, echo
            self.asked, self.waited, self.pressed, self.typed = [], [], [], ""

        def ask(self, request, timeout=30):
            self.asked.append(request)
            with open(self.serial, "ab") as f:
                f.write(self.logged)
            return self.answer

        def wait_serial(self, marker, timeout, since=0, fail=None):
            self.waited.append((marker, since))
            # as the driver's does, escape sequences left out
            with open(self.serial, "rb") as f:
                f.seek(since)
                if marker not in t3_apply.ESCAPES.sub("", f.read().decode()):
                    raise RuntimeError("no %r within %d s" % (marker, timeout))
            return marker

        def type(self, text):
            self.pressed.append(text)
            if self.echo:
                self.typed += text

        def keys(self, *qcodes):
            self.pressed.append(qcodes)
            if self.echo and qcodes == ("backspace",):
                self.typed = self.typed[:-1]

    # A line the console logged before the request: an earlier trial's.
    EARLIER = (b"[    7.0] vtium[765]: vtium restored the configuration that was active "
               b"before the live trial.\n")
    # What vtium logs while the agent works: its own count ran out, and it
    # went back.
    BACK = ("[   20.1] vtium[765]: \x1b[0mvtium restored the configuration that was active "
            "before the live trial.\n")
    TIMED_OUT = "[   40.0] vtium[765]: \x1b[33m%s\x1b[0m\n" % t3_apply.TRIAL_TIMED_OUT

    def drive_revert(self, answer=None, logged=None, echo=True):
        """check_apply_revert on a TypingVm, each screen capture the login
        prompt with what was typed: (caps, errors, the vm, the work folder)."""
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        serial = os.path.join(d.name, "serial.log")
        with open(serial, "wb") as f:
            f.write(self.EARLIER)
        if logged is None:
            logged = self.TIMED_OUT + self.BACK
        vm = self.TypingVm(serial, answer or self.REVERTED, logged.encode(), echo)

        def stable(vm_, path, settle=1.0, timeout=60, want=None, output=None):
            img = types.SimpleNamespace(data=b"login: " + vm_.typed.encode())
            if want is not None and not want(img):
                raise RuntimeError("screen settled but not in the expected state")
            return img
        caps, errors = {}, {}
        with mock.patch.object(t3_apply, "wait_stable", side_effect=stable):
            t3_apply.check_apply_revert({}, vm, d.name, caps, errors, LOG)
        return caps, errors, vm, d.name

    def test_the_driver_types_on_the_prompt_once_the_trial_went_back(self):
        caps, errors, vm, work = self.drive_revert()
        self.assertEqual(errors, {})
        self.assertEqual(vm.asked, [t3_apply.REVERT_CASE])
        # the line counts from the vtium that ran before the trial, logged
        # after the request
        self.assertEqual(vm.waited, [("vtium[765]: " + t3_apply.WENT_BACK, len(self.EARLIER))])
        self.assertEqual(vm.pressed, [t3_apply.TYPED, ("backspace",)])
        self.assertEqual(caps, {t3_apply.REVERT_CASE: os.path.join(work, "apply-revert.ppm")})

    def test_a_trial_that_did_not_go_back_or_a_deaf_prompt_fails_apply_revert(self):
        # an answer that fails: nothing is typed and nothing is captured
        lines = ["revert status 0" if l == "revert status 1" else l for l in self.REVERTED]
        caps, errors, vm, _ = self.drive_revert(lines)
        self.assertEqual((caps, vm.waited, vm.pressed), ({}, [], []))
        self.assertTrue(errors[t3_apply.REVERT_CASE].startswith("apply installed with no key"))
        # a vtium that never logged that it went back, or logged it before
        # the request only
        caps, errors, vm, _ = self.drive_revert(logged="")
        self.assertEqual((caps, vm.pressed), ({}, []))
        self.assertIn(t3_apply.WENT_BACK, errors[t3_apply.REVERT_CASE])
        # another vtium's line does not count
        caps, errors, vm, _ = self.drive_revert(
            logged="[   20.1] vtium[832]: %s\n" % t3_apply.WENT_BACK)
        self.assertEqual(caps, {})
        self.assertIn("vtium[765]", errors[t3_apply.REVERT_CASE])
        # a vtium that went back with no reason logged
        caps, errors, vm, _ = self.drive_revert(logged=self.BACK)
        self.assertEqual((caps, vm.pressed), ({}, []))
        self.assertTrue(errors[t3_apply.REVERT_CASE].startswith(
            "vtium did not log that the trial's count ended"), errors)
        # a prompt the keys do not reach
        caps, errors, vm, _ = self.drive_revert(echo=False)
        self.assertEqual(caps, {})
        self.assertTrue(errors[t3_apply.REVERT_CASE].startswith(
            "the login prompt did not show 't' typed after the trial went back"),
            errors)

    class FakeVm:
        """A guest whose agent answers `apply-root` with `answer`, and whose
        console logs `logged` while the agent works."""

        def __init__(self, serial, answer, logged):
            self.serial, self.answer, self.logged = serial, answer, logged
            self.asked, self.waited = [], []

        def ask(self, request, timeout=30):
            self.asked.append(request)
            with open(self.serial, "ab") as f:
                f.write(self.logged)
            return self.answer

        def wait_serial(self, marker, timeout, since=0, fail=None):
            self.waited.append((marker, since, fail))
            return marker

    # What the console logs while the agent works: the old vtium, PID 765,
    # and the new one, PID 832, which draws the set in its 8x8 cell.
    LOGGED = ("[    7.4] vtium[765]: the font is the frit terminus, drawn in the built-in "
              "font until its glyphs are generated\n"
              "[   11.9] vtium[832]: \x1b[0mvtium Revision v0.1.0\n"
              "[   11.9] vtium[832]: The font helper runs without its socket filter, because "
              "vtium has no seccomp filter for this machine's architecture.\n"
              "[   11.9] vtium[832]: the font is the frit t3-apply, drawn in the built-in "
              "font until its glyphs are generated\n"
              "[   12.0] vtium[832]: Display Virtual-1 with backend [drm2d] text renderer "
              "[cpu], cell size 8x8\n"
              "[   12.0] vtium[832]: the font's glyphs at 8x8 are generated: asked 39 ms "
              "after vtium started, the first in 30 ms, the last in 39 ms\n")

    def drive(self, answer, logged=LOGGED):
        """check_apply_root on a FakeVm answering `answer` and a screen that
        settles at once: (caps, errors, the vm, the wait_stable mock)."""
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        serial = os.path.join(d.name, "serial.log")
        with open(serial, "wb") as f:
            f.write(b"0123456789")
        vm = self.FakeVm(serial, answer, logged.encode())
        caps, errors = {}, {}
        with mock.patch.object(t3_apply, "wait_stable") as stable:
            t3_apply.check_apply_root({}, vm, d.name, caps, errors, LOG)
        return caps, errors, vm, stable, d.name

    def test_the_driver_waits_for_the_new_vtium_s_font(self):
        caps, errors, vm, stable, work = self.drive(self.GOOD)
        self.assertEqual(errors, {})
        self.assertEqual(vm.asked, [t3_apply.CASE])
        self.assertEqual(vm.waited, [(t3_apply.FONT_LINE, 10, None),
                                     (t3_apply.GLYPHS_LINE, 10, t3_apply.HELPER_FAILED)])
        self.assertEqual(caps, {t3_apply.CASE: os.path.join(work, "apply-root.ppm")})
        self.assertEqual(stable.call_args.args[1], os.path.join(work, "apply-root.ppm"))

    def test_a_new_vtium_that_does_not_draw_the_set_fails_the_check(self):
        # the old vtium's lines and the sandbox notice count for nothing;
        # each of these lines of the new vtium fails the check
        new = "[   12.1] vtium[832]: %s\n"
        for line, why in (
                ("the frit t3-apply: line 2: the key cel is not a frit key",
                 "the new vtium does not draw with the set t3-apply: the frit t3-apply: "),
                ("vtium uses its built-in font, one character at a time and with no combined "
                 "characters, because the font helper could not draw the font (it exited)",
                 "the new vtium does not draw with the set t3-apply: vtium uses its "),
                ("vtium logs no more warnings about the font set t3-apply until the next "
                 "boot. The font helper sent more than 64 of these warnings.",
                 "the new vtium does not draw with the set t3-apply: vtium logs no more "),
                ("vtium keeps every font of the font set t3-apply and goes on with the font "
                 "helper that vtium started last. The font helper exited",
                 "the new vtium does not draw with the set t3-apply: vtium keeps every "),
                ("the font helper exited with status 1; restarting it (1 of 3 this boot)",
                 "the new vtium does not draw with the set t3-apply: the font helper "),
                ("the font t3-apply is not drawn (no cell): vtium draws its built-in font",
                 "the new vtium does not draw with the set t3-apply: the font t3-apply ")):
            with self.subTest(line):
                caps, errors, _, _, _ = self.drive(self.GOOD, self.LOGGED + new % line)
                self.assertEqual(caps, {})
                self.assertTrue(errors[t3_apply.CASE].startswith(why), errors)
        for gone, what in (("cell size 8x8", "a cell of 8x8"),
                           ("the font's glyphs at 8x8", "that the font helper generated")):
            with self.subTest(gone):
                logged = self.LOGGED.replace(gone, gone.replace("8x8", "8x16"))
                caps, errors, _, _, _ = self.drive(self.GOOD, logged)
                self.assertEqual(caps, {})
                self.assertIn(what, errors[t3_apply.CASE])
        # the same lines from the old vtium do not count
        caps, errors, _, _, _ = self.drive(
            self.GOOD, self.LOGGED + "[    9.0] vtium[765]: the frit terminus: a warning\n")
        self.assertEqual(errors, {})

    def test_an_answer_that_fails_fails_the_check_with_no_capture(self):
        lines = ["open status 0" if l == "open status 1" else l for l in self.GOOD]
        caps, errors, vm, stable, _ = self.drive(lines)
        self.assertEqual(caps, {})
        self.assertIn("apply wrote into a frits' directory at mode 0777", errors[t3_apply.CASE])
        self.assertEqual((vm.waited, stable.called), ([], False))


class TrialTest(unittest.TestCase):
    """The trial of an installed configuration end to end (t3_trial,
    ADR-1401 D12): its variant, the agent's trial requests, the verdicts
    on their answers, and the driver's path through each check."""

    def test_the_variant(self):
        # vtium as the packages build it, on heads-survive's machine under
        # an open policy, logged in, with the five trials as checks without
        # a baseline; it runs only when named
        v = t3_scenario.VARIANTS["trial"]
        survive = t3_scenario.VARIANTS["heads-survive"]
        for key in ("device", "cpus", "memory_mb", "renderer", "conf", "fonts", "frits"):
            self.assertEqual(v[key], survive[key], key)
        self.assertEqual(sorted(v["tree_features"]), ["session-processes", "split"])
        self.assertEqual((v["policy"], v["vt_switch"], v["agent"], v.get("login", True)),
                         ("open", False, True, True))
        with open(t3_heads.head_file(v)) as f:
            head = f.read().splitlines()
        self.assertIn("policy = open", head)
        self.assertIn("consoles = 2", head)
        # the closed candidate turns this line of the installed vtium.conf
        self.assertIn("policy = open", t3_heads.guest_conf(v).splitlines())
        self.assertEqual(t3_scenario.variant_cases("trial"), t3_trial.CASES)
        self.assertEqual(t3_trial.CASES, ["trial-kept", "trial-revert", "trial-killed",
                                          "trial-reload", "trial-restart", "trial-away",
                                          "trial-look", "trial-preview"])
        # the shell types the look's request, its query and the line that
        # names its session on the console's keyboard, and the request
        # carries the look whole
        for ch in t3_trial.LOOK_ASK + t3_trial.LOOK_QUERY + t3_trial.SESSION_ASK:
            t3_qemu.char_qcodes(ch)
        sent = t3_trial.LOOK_ASK.split("trial:look:")[1].split("\\")[0]
        self.assertEqual(base64.b64decode(sent).decode(), t3_trial.LOOK_TEXT)
        for case in t3_trial.CASES:
            self.assertIn(case, t3_evaluate.NO_BASELINE)
            self.assertIn(case, t3_evaluate.CHECKS)
            self.assertEqual(t3_evaluate.baseline_for("trial", case), (None, None))
            self.assertIs(t3_scenario.CHECK_RUNS[case], t3_trial.CHECK_RUNS[case])
        self.assertNotIn("trial", t3_scenario.DEFAULT_VARIANTS)
        with open(os.path.join(t3_common.ROOT, "Makefile")) as f:
            make = f.read()
        minimal = re.search(r"^tier3-minimal:(.*)\n\t(.*)", make, re.M)
        self.assertNotIn("trial", re.search(r"\$\(or \$\(VARIANTS\),([^)]*)\)",
                                            minimal.group(2)).group(1).split())
        with open(os.path.join(t3_common.HERE, "README.md")) as f:
            readme = f.read()
        self.assertIn("make tier3 VARIANTS=trial", readme)
        for case in t3_trial.CASES:
            self.assertIn("`%s`" % case, readme)

    # The answers of a guest whose trials each ended as their check wants,
    # as the agent wrote them in tier 3.
    CONF = ["%s conf palette = nord", "%s conf policy = open"]
    GOOD = {
        "kept": {
            "start": ["kept candidate > palette = nord", "kept before 798",
                      "kept keyboard made", "kept said trial wait 2",
                      "kept said trial shown 2", "kept shown"],
            "key": ["kept keyboard pressed k", "kept kept"],
            "end": ["kept said trial wait 2", "kept said trial shown 2",
                    "kept said trial kept 2",
                    "kept said vtium kept the new configuration on VT 2. Someone pressed [k] at "
                    "the console.",
                    "kept said wrote\t/etc/vtium/vtium.conf", "kept said vts reloaded 2 ok",
                    "kept status 0", "kept etc changed > f 644 root ./vtium.conf.bak",
                    "kept etc changed < 7149e55c  ./vtium.conf",
                    "kept etc changed > 261bb136  ./vtium.conf",
                    "kept etc changed > 7149e55c  ./vtium.conf.bak",
                    "kept conf palette = nord", "kept conf policy = open", "kept left 0",
                    "kept staged 0", "kept after 798"]},
        "revert": {
            "start": ["revert candidate < palette = nord", "revert candidate > palette = solarized",
                      "revert before 798", "revert keyboard made",
                      "revert said trial shown 2", "revert shown"],
            "end": ["revert said trial shown 2",
                    "revert said trial timed-out 2",
                    "revert said vtium-config: vtium restored the previous configuration on "
                    "VT 2. The countdown ended before anyone pressed [k].",
                    "revert said vtium-config did not install anything.", "revert status 1", "revert etc same",
                    "revert conf palette = nord", "revert conf policy = open", "revert left 0",
                    "revert staged 0", "revert after 798"]},
        "killed": {
            "start": ["killed candidate < palette = nord", "killed candidate > palette = solarized",
                      "killed before 798", "killed keyboard made",
                      "killed said trial shown 2", "killed shown"],
            "signal": ["killed sent KILL"],
            "end": ["killed said trial shown 2", "killed status 137", "killed etc same",
                    "killed conf palette = nord", "killed conf policy = open", "killed left 0",
                    "killed staged 2", "killed after 798"]},
        "reload": {
            "start": ["reload candidate < palette = nord", "reload candidate > palette = solarized",
                      "reload before 798", "reload keyboard made",
                      "reload said trial shown 2", "reload shown"],
            "reload": ["reload reload said vtium cannot reload on VT 2 during a live trial. "
                       "Try again when the trial ends.",
                       "reload reload status 1"],
            "signal": ["reload sent INT"],
            "end": ["reload said trial shown 2", "reload said trial stopped 2",
                    "reload said vtium-config: The live trial on VT 2 ended before you pressed "
                    "[k]. vtium on VT 2 restored the previous configuration.",
                    "reload said vtium-config did not install anything.", "reload status 1", "reload etc same",
                    "reload conf palette = nord", "reload conf policy = open", "reload left 0",
                    "reload staged 0", "reload after 798"]},
        "restart": {
            "start": ["restart candidate < policy = open", "restart candidate > policy = closed",
                      "restart before 798", "restart keyboard made",
                      "restart said trial shown 2", "restart shown"],
            "end": ["restart said trial shown 2", "restart said trial timed-out 2",
                    "restart said vtium-config did not install anything.", "restart status 1",
                    "restart etc same", "restart conf palette = nord",
                    "restart conf policy = open", "restart left 0", "restart staged 0",
                    "restart after 0"]},
    }
    CASE_OF = {"kept": "trial-kept", "revert": "trial-revert", "killed": "trial-killed",
               "reload": "trial-reload", "restart": "trial-restart"}

    def parsed(self, name, part, lines=None):
        return t3_trial.parse(self.GOOD[name][part] if lines is None else lines, name)

    def verdict(self, name, end=None, key=None, reload=None, start=None):
        """end_verdict on trial `name`'s good answers, with any part given
        in its place."""
        good = self.GOOD[name]
        return t3_trial.end_verdict(
            self.CASE_OF[name], self.parsed(name, "start", start),
            self.parsed(name, "end", end),
            key=self.parsed(name, "key", key) if "key" in good else None,
            reload=self.parsed(name, "reload", reload) if "reload" in good else None)

    @staticmethod
    def swap(lines, old, new):
        out = [new if l == old else l for l in lines]
        assert out != lines, old
        return out

    def test_the_answers_parse_into_their_parts(self):
        start = self.parsed("revert", "start")
        self.assertEqual((start["candidate"], start["before"], start["keyboard"], start["state"],
                          start["said"]),
                         (["< palette = nord", "> palette = solarized"], 798, ["made"], "shown",
                          ["trial shown 2"]))
        end = self.parsed("kept", "end")
        self.assertEqual((end["status"], end["left"], end["staged"], end["after"], end["conf"]),
                         (0, 0, 0, 798, ["palette = nord", "policy = open"]))
        self.assertEqual(end["etc"][0], "> f 644 root ./vtium.conf.bak")
        self.assertEqual(self.parsed("kept", "key")["keyboard"], ["pressed k"])
        self.assertIs(self.parsed("kept", "key")["kept"], True)
        self.assertIs(t3_trial.parse(["kept keyboard pressed k", "kept not kept"], "kept")["kept"],
                      False)
        reload = self.parsed("reload", "reload")
        self.assertEqual(reload["reload_status"], 1)
        self.assertIn(t3_trial.RELOAD_REFUSED, reload["reload"][0])
        self.assertEqual(self.parsed("killed", "signal")["sent"], ["KILL"])
        ended = t3_trial.parse(["restart said trial refused 2 error no-supervisor",
                                "restart ended 1"], "restart")
        self.assertEqual((ended["state"], ended["status"]), ("ended", 1))
        # another trial's lines, and lines of no trial, are not this one's
        self.assertEqual(t3_trial.parse(["revert status 0", "refused trial-end x"], "kept"),
                         t3_trial.parse([], "kept"))

    def test_each_good_answer_passes(self):
        for name, kind in (("kept", "nord"), ("revert", "solarized"), ("killed", "solarized"),
                           ("reload", "solarized"), ("restart", "closed")):
            with self.subTest(name):
                self.assertIsNone(t3_trial.start_verdict(self.parsed(name, "start"), kind))
                self.assertIsNone(self.verdict(name))

    def test_a_trial_that_did_not_show_or_tried_the_wrong_candidate_fails(self):
        start = self.GOOD["kept"]["start"]
        for lines, kind, want in (
                (self.swap(start, "kept candidate > palette = nord",
                           "kept candidate > palette = solarized"), "nord",
                 "the candidate does not set palette = nord alone"),
                (start + ["kept candidate > font-name=x"], "nord",
                 "the candidate does not set palette = nord alone"),
                (self.GOOD["restart"]["start"][1:], "closed",
                 "the candidate does not turn policy = open into policy = closed"),
                (self.swap(start, "kept keyboard made", "kept keyboard none"), "nord",
                 "the agent made no keyboard"),
                (self.swap(start, "kept before 798", "kept before 0"), "nord",
                 "vtium's unit ran no process before the trial"),
                (start[:-1] + ["kept said trial refused 2 error no-supervisor", "kept ended 1"],
                 "nord", "apply did not say that the trial shows (exit 1): "),
                (start[:-1] + ["kept waiting"], "nord",
                 "apply did not say that the trial shows (waiting)")):
            with self.subTest(want):
                got = t3_trial.start_verdict(t3_trial.parse(lines, "kept"), kind)
                self.assertTrue(got and got.startswith(want), got)

    def test_each_trial_that_ended_otherwise_than_its_check_wants_fails(self):
        g = self.GOOD
        cases = [
            # k was pressed, and /etc changed with the trial kept
            ("kept", {"key": ["kept not kept"]}, "the agent's keyboard pressed no k"),
            ("kept", {"key": ["kept keyboard pressed k", "kept not kept"]},
             "apply did not say the trial was kept"),
            ("kept", {"end": self.swap(g["kept"]["end"], "kept status 0", "kept status 1")},
             "apply exited 1 after the trial was kept"),
            ("kept", {"end": [l for l in g["kept"]["end"] if "trial kept" not in l]},
             "apply did not say that the trial was kept"),
            ("kept", {"end": [l for l in g["kept"]["end"] if "wrote" not in l]},
             "apply did not write /etc/vtium/vtium.conf"),
            ("kept", {"end": [l for l in g["kept"]["end"] if " etc " not in l]
                      + ["kept etc same"]},
             "the kept trial left /etc/vtium/vtium.conf as it was"),
            ("kept", {"end": [l for l in g["kept"]["end"] if "palette" not in l]},
             "the installed vtium.conf does not set palette = nord"),
            ("kept", {"end": self.swap(g["kept"]["end"], "kept after 798", "kept after 812")},
             "vtium's PID was 798 before the trial and is 812 after"),
            ("kept", {"end": self.swap(g["kept"]["end"], "kept left 0", "kept left 1")},
             "apply left 1 private folders in /run"),
            ("kept", {"end": self.swap(g["kept"]["end"], "kept staged 0", "kept staged 2")},
             "apply left 2 files staged"),
            # no key: nothing installed, /etc as it was
            ("revert", {"end": self.swap(g["revert"]["end"], "revert status 1", "revert status 0")},
             "apply installed with no k pressed on the trial (exit 0)"),
            ("revert", {"end": self.swap(g["revert"]["end"], "revert etc same",
                                         "revert etc changed > f 644 root ./vtium.conf.bak")},
             "the trial that went back changed /etc/vtium: > f 644 root ./vtium.conf.bak"),
            ("revert", {"end": [l for l in g["revert"]["end"] if "trial timed-out" not in l]},
             "apply did not say that the trial no key answered timed out"),
            ("revert", {"end": [l for l in g["revert"]["end"] if t3_trial.NOTHING_INSTALLED not in l]},
             "the trial that went back does not say that nothing was installed"),
            ("revert", {"end": self.swap(g["revert"]["end"], "revert after 798",
                                         "revert after 0")},
             "vtium's PID was 798 before the trial and is None after"),
            # apply killed: it says nothing more, and vtium goes back alone
            ("killed", {"end": self.swap(g["killed"]["end"], "killed status 137",
                                         "killed status 1")},
             "apply was not ended by SIGKILL: it exited 1"),
            ("killed", {"end": g["killed"]["end"] + ["killed said trial reverted 2"]},
             "apply, killed, still said how the trial ended"),
            ("killed", {"end": self.swap(g["killed"]["end"], "killed etc same",
                                         "killed etc changed > x  ./vtium.conf")},
             "the trial that went back changed /etc/vtium"),
            # a reload during the trial is refused; Ctrl-C ends the trial
            ("reload", {"reload": ["reload reload said vtium reloaded", "reload reload status 0"]},
             "vtium reload during the trial exited 0"),
            ("reload", {"reload": ["reload reload said no", "reload reload status 1"]},
             "vtium reload during the trial did not say that a trial runs"),
            ("reload", {"end": [l for l in g["reload"]["end"] if "trial stopped" not in l]},
             "apply did not say that Ctrl-C stopped the trial"),
            ("reload", {"end": self.swap(g["reload"]["end"], "reload etc same",
                                         "reload etc changed > x  ./vtium.conf")},
             "the trial that went back changed /etc/vtium"),
            # the closed candidate: nothing installed, policy = open kept
            ("restart", {"end": [l for l in g["restart"]["end"] if "trial timed-out" not in l]},
             "apply did not say that the trial no key answered timed out"),
            ("restart", {"end": self.swap(g["restart"]["end"], "restart conf policy = open",
                                          "restart conf policy = closed")},
             "the installed vtium.conf does not keep policy = open"),
            ("restart", {"end": self.swap(g["restart"]["end"], "restart etc same",
                                          "restart etc changed > x  ./vtium.conf")},
             "the trial that went back changed /etc/vtium"),
        ]
        for name, parts, want in cases:
            with self.subTest(want):
                got = self.verdict(name, **parts)
                self.assertTrue(got and got.startswith(want), got)

    # The agent's answer to `sessions` for vtium on tty2 as the packages
    # build it: its root process, its drawing process and a session process.
    SESSIONS = ["unit tty2 vtium@tty2.service %d", "drawer tty2 %d", "session tty2 %d parent %d"]

    def sessions(self, pid=798, drawer=True, session=True, parent=None):
        lines = ["unit tty2 vtium@tty2.service %d" % pid]
        if drawer:
            lines.append("drawer tty2 %d" % (pid + 1))
        if session:
            lines.append("session tty2 %d parent %d" % (pid + 2, pid if parent is None else parent))
        return lines

    def test_vtium_must_run_as_the_packages_build_it(self):
        judge = lambda lines: t3_trial.judge_shape(t3_sessions.parse_sessions(lines))
        self.assertIsNone(judge(self.sessions()))
        self.assertIn("no drawing process", judge(self.sessions(drawer=False)))
        self.assertIn("no session process", judge(self.sessions(session=False)))
        # another vtium's session process is not this one's
        self.assertIn("no session process", judge(self.sessions(parent=5)))
        self.assertIn("runs no process", judge(["unit tty2 vtium@tty2.service 0"]))

    # The journal's words once systemd restarted vtium's unit after the
    # trial: the boot's start, then the restart and the new start.
    RESTARTED = ("started", "restart:1", "started")

    def state(self, pid=798, restarts=0, marker=False, journal=("started",)):
        """The agent's answer to `state`, parsed; with `journal` None the
        answer has no journal line."""
        return t3_heads.parse_state([
            "unit vtium@tty2.service active success - 0",
            "restarts vtium@tty2.service running %d" % restarts,
            "vtium %d 5.0" % pid, "fgconsole 2", "marker %s" % ("yes" if marker else "no")]
            + ([] if journal is None else ["journal " + " ".join(journal)]))

    def test_the_restart_is_one_systemd_made_and_counts_no_failure(self):
        first = self.state()
        self.assertIsNone(t3_trial.judge_restart(first, self.state(812, 1, journal=self.RESTARTED)))
        self.assertIn("counted 0 restarts", t3_trial.judge_restart(first, self.state(812, 0)))
        self.assertIn("counted 2 restarts", t3_trial.judge_restart(first, self.state(812, 2)))
        self.assertIn("logged a failure of vtium's unit after the trial: failed:exit-code",
                      t3_trial.judge_restart(first, self.state(
                          812, 1, journal=("started", "failed:exit-code", "restart:1"))))

    def test_no_failure_counts_only_where_the_journal_shows_the_restart(self):
        # a journal that reads empty, or not at all, or shows nothing new
        # since the trial, names no failure because it names nothing
        for was, now in (((), ()), (None, None), (("started",), ("started",))):
            with self.subTest(was=was, now=now):
                got = t3_trial.judge_restart(self.state(journal=was),
                                             self.state(812, 1, journal=now))
                self.assertTrue(got and got.startswith(
                    "the journal of vtium's unit shows no restart or start after the trial"), got)
        # one that lost the words it read before the trial
        got = t3_trial.judge_restart(self.state(), self.state(812, 1, journal=()))
        self.assertTrue(got and got.startswith(
            "the journal of vtium's unit after the trial does not begin with its journal "
            "before"), got)
        # a restart or a start logged since the trial is enough
        for now in (("started", "restart:1"), ("started", "started")):
            with self.subTest(now=now):
                self.assertIsNone(t3_trial.judge_restart(self.state(),
                                                         self.state(812, 1, journal=now)))

    def test_the_trial_lines_are_the_ones_vtium_logs(self):
        # Each line the trial checks read in the console log is a string of
        # vtium's words, the root process's under the privilege split too,
        # so a reworded line fails here and not in a VM.
        def words(*path):
            with open(os.path.join(t3_common.ROOT, "crates", "vtium", "src", *path,
                                   "words.rs")) as f:
                return " ".join(f.read().split())
        app, broker = words("app"), words("broker")
        for line in (t3_apply.WENT_BACK, t3_apply.TRIAL_CLOSED, t3_apply.TRIAL_TIMED_OUT,
                     t3_trial.BY_RESTART):
            self.assertIn(line, app)
        for line in (t3_apply.TRIAL_CLOSED, t3_trial.BY_RESTART):
            self.assertIn(line, broker)

    def test_the_background_is_the_color_most_of_the_screen_shows(self):
        img = types.SimpleNamespace(data=bytes((46, 52, 64)) * 5 + bytes((255, 255, 255)) * 2)
        self.assertEqual(t3_trial.background(img), (46, 52, 64))

    class TrialVm:
        """A guest that runs one trial for the driver: the agent answers
        each request from `answers`, the screen's background is
        `backgrounds`[phase], "before", "trial" or "after" the trial, and a
        line typed in the shell (900) answers it. vtium's root process, 798,
        and its drawing process, 799, log `ended` once the trial ends. With
        `restart` a new vtium, 812, runs once the trial ends, which logs that
        it went back by a restart and took back the session."""

        def __init__(self, work, answers, backgrounds, restart=False, answering=True,
                     ended=""):
            self.serial = os.path.join(work, "serial.log")
            with open(self.serial, "wb") as f:
                f.write(b"[    7.0] vtium[798]: vt: using tty /dev/tty2\n")
            self.answers, self.backgrounds, self.restart = answers, backgrounds, restart
            self.answering, self.ended = answering, ended
            self.phase, self.pid, self.restarts = "before", 798, 0
            self.asked, self.typed, self.answered = [], [], {}

        def ask(self, request, timeout=30):
            self.asked.append(request)
            if request.startswith("trial-start "):
                self.phase = "trial"
            elif request.startswith("trial-end ") and self.phase == "trial":
                self.phase = "after"
                with open(self.serial, "ab") as f:
                    f.write(self.ended.encode())
                if self.restart:
                    self.pid, self.restarts = 812, 1
                    with open(self.serial, "ab") as f:
                        f.write(("[   30.0] vtium[799]: %s, and a closed policy stays closed "
                                 "while vtium runs.\n"
                                 "[   31.0] vtium[812]: display-group console: console 1 takes back the "
                                 "session\n" % t3_trial.BY_RESTART).encode())
            if request == "trial-logout 901":
                return ["logout 901 sent"]
            if request == "ptys":
                prompt = 902 if "trial-logout 901" in self.asked else 901
                rows = 29 if self.asked[-2:-1] == ["trial-logout 901"] else 30
                return (["pty 900 pts/0 80x30 bash", "pty %d pts/1 80x%d login" % (prompt, rows),
                         "masters %d 2" % self.pid]
                        + ["answer %s %d" % a for a in self.answered.items()])
            if request == "state":
                return ["unit vtium@tty2.service active success - 0",
                        "restarts vtium@tty2.service running %d" % self.restarts,
                        "vtium %d 5.0" % self.pid, "fgconsole 2",
                        "marker %s" % ("yes" if self.restart and self.phase == "trial" else "no"),
                        "journal " + " ".join(TrialTest.RESTARTED if self.restarts
                                              else ("started",))]
            if request == "sessions":
                return TrialTest.sessions(None, self.pid)
            return self.answers.get(request, [])

        def screendump(self, path, output=None):
            return types.SimpleNamespace(
                data=bytes(self.backgrounds[self.phase]) * 8 + bytes((255, 255, 255)))

        def wait_serial(self, marker, timeout, since=0, fail=None):
            # as the driver's does, escape sequences left out
            with open(self.serial, "rb") as f:
                f.seek(since)
                if marker not in t3_apply.ESCAPES.sub("", f.read().decode()):
                    raise RuntimeError("no %r within %d s" % (marker, timeout))
            return marker

        def type(self, text):
            self.typed.append(text)
            m = re.fullmatch(r"echo \$\$ > /tmp/t3-answer-(\w+)\n", text)
            if m and self.answering:
                self.answered[m.group(1)] = 900

    BLACK, NORD, SOLARIZED = (0, 0, 0), (46, 52, 64), (7, 54, 66)

    # What vtium logs as each trial ends the way its check wants: its root
    # process why the trial goes back, and its drawing process that it went
    # back, as in tier 3's console log.
    WENT_BACK = "[   20.1] vtium[799]: %s\n" % t3_apply.WENT_BACK
    ENDED = {"kept": "[   20.0] vtium[799]: vtium kept the configuration from the live trial.\n",
             "revert": "[   20.0] vtium[799]: %s\n" % t3_apply.TRIAL_TIMED_OUT + WENT_BACK,
             "killed": "[   20.0] vtium[798]: broker: %s\r\n" % t3_apply.TRIAL_CLOSED + WENT_BACK,
             "reload": "[   20.0] vtium[798]: broker: %s\r\n" % t3_apply.TRIAL_CLOSED + WENT_BACK,
             "restart": "[   20.0] vtium[799]: %s\n" % t3_apply.TRIAL_TIMED_OUT}
    # What vtium's drawing process logs when the trial's own count ends.
    TIMED_OUT = "[   41.0] vtium[799]: %s\n" % t3_apply.TRIAL_TIMED_OUT + WENT_BACK

    def drive(self, name, answers=None, backgrounds=None, answering=True, ended=None):
        """The check of trial `name` on a TrialVm with its good answers, or
        `answers` in their place, whose vtium logs `ended` in place of
        ENDED[name] once the trial ends: (caps, errors, the vm, the work
        folder)."""
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        good = self.GOOD[name]
        case = self.CASE_OF[name]
        kind = t3_trial.TRIALS[case][1]
        answers = dict({"trial-start %s %s" % (name, kind): good["start"],
                        "trial-key " + name: good.get("key", []),
                        "trial-reload " + name: good.get("reload", []),
                        "trial-signal %s KILL" % name: good.get("signal", []),
                        "trial-signal %s INT" % name: good.get("signal", []),
                        "trial-end " + name: good["end"]}, **(answers or {}))
        if backgrounds is None:
            during = {"nord": self.NORD, "solarized": self.SOLARIZED, "closed": self.BLACK}[kind]
            backgrounds = {"before": self.BLACK, "trial": during,
                           "after": during if name == "kept" else self.BLACK}
        vm = self.TrialVm(d.name, answers, backgrounds, restart=name == "restart",
                          answering=answering,
                          ended=self.ENDED[name] if ended is None else ended)

        def stable(vm_, path, settle=1.0, timeout=60, want=None, output=None):
            img = vm_.screendump(path)
            if want is not None and not want(img):
                raise RuntimeError("screen settled but not in the expected state")
            return img
        caps, errors = {}, {}
        with mock.patch.object(t3_trial, "wait_stable", side_effect=stable), \
                mock.patch.object(t3_trial, "SHOWN_TIMEOUT", 0.3), \
                mock.patch.object(t3_trial, "BACK_TIMEOUT", 0.3), \
                mock.patch.object(t3_trial, "ANSWER_TIMEOUT", 0.5), \
                mock.patch.object(t3_trial, "RESTART_TIMEOUT", 0.5), \
                mock.patch.object(t3_apply, "LOG_TIMEOUT", 0.3), \
                mock.patch.object(t3_heads, "STATE_TIMEOUT", 0.5):
            t3_trial.CHECK_RUNS[case]({}, vm, d.name, caps, errors, LOG)
        return caps, errors, vm, d.name

    def test_each_check_runs_its_trial_and_the_shell_answers_after(self):
        for name, middle in (("kept", ["trial-key kept"]), ("revert", []),
                             ("killed", ["trial-signal killed KILL"]),
                             ("reload", ["trial-reload reload", "trial-signal reload INT"]),
                             ("restart", [])):
            with self.subTest(name):
                caps, errors, vm, work = self.drive(name)
                case = self.CASE_OF[name]
                self.assertEqual(errors, {})
                self.assertEqual(caps, {case: os.path.join(work, case + ".ppm")})
                kind = t3_trial.TRIALS[case][1]
                start, end = "trial-start %s %s" % (name, kind), "trial-end " + name
                before = ["trial-logout 901"] if name == "restart" else []
                self.assertEqual([r for r in vm.asked if r.startswith("trial-")],
                                 before + [start] + middle + [end])
                # the closed policy's marker is read while the trial runs
                during = vm.asked[vm.asked.index(start) + 1:vm.asked.index(end)]
                self.assertEqual("state" in during, name == "restart")
                # the line typed after the trial reached the shell
                self.assertEqual(vm.typed, ["echo $$ > /tmp/t3-answer-%s\n" % name])
                # the packaged shape is checked before the trial, and again
                # once a new vtium runs
                self.assertEqual(vm.asked.count("sessions"), 2 if name == "restart" else 1)

    def test_a_screen_that_does_not_show_the_trials_palette_fails(self):
        # the candidate's palette never shows while the trial runs
        caps, errors, vm, _ = self.drive("kept", backgrounds={
            "before": self.BLACK, "trial": self.BLACK, "after": self.NORD})
        self.assertEqual(caps, {})
        self.assertEqual(errors["trial-kept"],
                         "the screen's background is #000000, not #2e3440, while the trial of "
                         "palette = nord shows")
        self.assertNotIn("trial-key kept", vm.asked)
        # the old palette never comes back after a trial that went back
        caps, errors, _, _ = self.drive("revert", backgrounds={
            "before": self.BLACK, "trial": self.SOLARIZED, "after": self.SOLARIZED})
        self.assertEqual(caps, {})
        self.assertIn("not #000000, the background before the trial", errors["trial-revert"])
        # a palette kept with k that does not stay
        caps, errors, _, _ = self.drive("kept", backgrounds={
            "before": self.BLACK, "trial": self.NORD, "after": self.BLACK})
        self.assertIn("not #2e3440, once the trial was kept", errors["trial-kept"])
        # a palette that a reload during the trial changed
        caps, errors, _, _ = self.drive("killed", backgrounds={
            "before": self.SOLARIZED, "trial": self.SOLARIZED, "after": self.BLACK})
        self.assertIn("before the trial, so the trial's palette cannot be told from it",
                      errors["trial-killed"])

    def test_a_trial_that_went_back_by_its_own_time_limit_fails(self):
        # vtium goes back at the end of its count whatever apply did, and
        # the screen shows the old palette again in time for the check
        for name in ("killed", "reload"):
            case = self.CASE_OF[name]
            want = "vtium did not log that the connection closed"
            with self.subTest(name):
                caps, errors, _, _ = self.drive(name, ended=self.TIMED_OUT)
                self.assertEqual(caps, {})
                self.assertTrue(errors.get(case, "").startswith(want), errors)
                # the drawing process's line is not the root process's
                drawer = self.ENDED[name].replace("vtium[798]: broker: ", "vtium[799]: ")
                caps, errors, _, _ = self.drive(name, ended=drawer)
                self.assertTrue(errors.get(case, "").startswith(want), errors)
        # the line apply's way back asks for, then the count's as well
        for name in ("kept", "killed", "reload"):
            case = self.CASE_OF[name]
            with self.subTest(name):
                caps, errors, _, _ = self.drive(name, ended=self.ENDED[name] + self.TIMED_OUT)
                self.assertEqual(caps, {})
                self.assertTrue(errors.get(case, "").startswith(
                    "vtium logged that the trial's time ran out"), errors)
        # the trial no key answers: vtium's own count ends it, and vtium
        # must log so
        case = self.CASE_OF["revert"]
        caps, errors, _, _ = self.drive("revert", ended=self.WENT_BACK)
        self.assertEqual(caps, {})
        self.assertTrue(errors.get(case, "").startswith(
            "vtium did not log that the trial's count ended"), errors)
        caps, errors, _, _ = self.drive("revert", ended=self.TIMED_OUT)
        self.assertEqual(errors, {})
        self.assertIn(case, caps)

    def test_a_check_that_fails_while_the_trial_runs_still_ends_it(self):
        # the trial's palette never shows, so the check stops before its
        # own trial-end
        caps, errors, vm, _ = self.drive("kept", backgrounds={
            "before": self.BLACK, "trial": self.BLACK, "after": self.BLACK})
        self.assertEqual(caps, {})
        self.assertIn("while the trial of palette = nord shows", errors["trial-kept"])
        self.assertEqual(vm.asked[-1], "trial-end kept")
        # the reload changed the palette while the trial runs
        backgrounds = {"before": self.BLACK, "trial": self.SOLARIZED, "after": self.BLACK}
        original = self.TrialVm.screendump

        def reloaded(self_, path, output=None):
            if os.path.basename(path) == "trial-reload-reload.ppm":
                return types.SimpleNamespace(data=bytes(TrialTest.BLACK) * 9)
            return original(self_, path, output)
        with mock.patch.object(self.TrialVm, "screendump", reloaded):
            caps, errors, vm, _ = self.drive("reload", backgrounds=backgrounds)
        self.assertIn("after a reload during the trial", errors["trial-reload"])
        self.assertEqual(vm.asked[-1], "trial-end reload")
        # the agent's port fails during the trial
        ask = self.TrialVm.ask

        def broken(self_, request, timeout=30):
            if request == "trial-key kept":
                raise OSError("the agent's port closed")
            return ask(self_, request, timeout)
        with mock.patch.object(self.TrialVm, "ask", broken):
            caps, errors, vm, _ = self.drive("kept")
        self.assertEqual(errors["trial-kept"], "the agent's port closed")
        self.assertEqual(vm.asked[-1], "trial-end kept")
        # apply that had already ended when the signal was to be sent: the
        # trial is ended once, and the check fails
        caps, errors, vm, _ = self.drive("killed", {"trial-signal killed KILL": []})
        self.assertIn("could not send apply SIGKILL", errors["trial-killed"])
        self.assertEqual(vm.asked.count("trial-end killed"), 1)

    def test_a_shell_that_does_not_answer_or_a_failed_verdict_fails(self):
        caps, errors, vm, _ = self.drive("revert", answering=False)
        self.assertEqual(caps, {})
        self.assertTrue(errors["trial-revert"].startswith(
            "the shell 900 did not answer a line typed after the trial"), errors)
        # a verdict that fails: nothing is typed, nothing captured
        end = self.swap(self.GOOD["revert"]["end"], "revert status 1", "revert status 0")
        caps, errors, vm, _ = self.drive("revert", {"trial-end revert": end})
        self.assertEqual((caps, vm.typed), ({}, []))
        self.assertTrue(errors["trial-revert"].startswith("apply installed with no k pressed"))
        # a trial that did not show is ended before the check fails, so the
        # next check finds no trial running
        refused = self.GOOD["restart"]["start"][:4] + [
            "restart said trial refused 2 error no-supervisor", "restart ended 1"]
        caps, errors, vm, _ = self.drive("restart", {"trial-start restart closed": refused})
        self.assertEqual(caps, {})
        self.assertTrue(errors["trial-restart"].startswith(
            "apply did not say that the trial shows (exit 1): trial refused 2 error "
            "no-supervisor"), errors)
        self.assertEqual(vm.asked[-1], "trial-end restart")

    def test_the_restart_must_keep_the_sessions_and_run_the_open_policy(self):
        # a vtium that never logged the restart
        name = "restart"
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        caps, errors, vm, _ = self.drive(name)
        self.assertEqual(errors, {})
        # each later step fails the check when its own condition fails
        original = self.TrialVm.ask
        for broken, want in (
                (lambda r, lines: [l.replace("marker yes", "marker no") for l in lines]
                 if r == "state" else lines,
                 "the closed policy's marker /run/vtium/tty2.closed is missing while"),
                (lambda r, lines: [l.replace("vtium 812", "vtium 798") for l in lines]
                 if r == "state" else lines,
                 "a new vtium on tty2 after the trial went back not within"),
                (lambda r, lines: [l.replace("running 1", "running 0") for l in lines]
                 if r == "state" else lines,
                 "systemd counted 0 restarts of vtium's unit after the trial"),
                (lambda r, lines: [l.replace("marker no", "marker yes") for l in lines]
                 if r == "state" and any("vtium 812" in l for l in lines) else lines,
                 "the new vtium runs the closed policy"),
                (lambda r, lines: TrialTest.sessions(None, 812, session=False)
                 if r == "sessions" and any("812" in l for l in lines) else lines,
                 "after the restart: vtium on tty2 runs no session process"),
                (lambda r, lines: [l for l in lines if not l.startswith("pty 902")]
                 if r == "ptys" and any("masters 812" in l for l in lines) else lines,
                 "after the restart: the login prompt 902 is gone"),
                (lambda r, lines: [l.replace("masters 812", "masters 798") for l in lines]
                 if r == "ptys" else lines,
                 "after the restart: the new vtium 812 holds no pty master")):
            def ask(self_, request, timeout=30, broken=broken):
                return broken(request, original(self_, request, timeout))
            with self.subTest(want), mock.patch.object(self.TrialVm, "ask", ask):
                caps, errors, _, _ = self.drive(name)
                self.assertEqual(caps, {})
                self.assertIn(want, errors.get("trial-restart", ""))

    # vtium-config apply as a fake below T3_AGENT_ROOT: it checks the
    # bundle's MANIFEST against the installed vtium.conf, stages the
    # candidate in vtium's run directory and says the trial shows. With a
    # k on the agent's keyboard within 2 s it installs vtium.conf; without
    # one it installs nothing; SIGINT stops it as Ctrl-C does. Either way
    # it takes the staged candidate away, but SIGKILL leaves it.
    FAKE_APPLY = r"""#!/bin/bash
r=$T3_AGENT_ROOT
[ "$1" = apply ] || exit 2
d=$2
want=$(printf 'write\tvtium.conf\t%s' "$(sha256sum < "$r/etc/vtium/vtium.conf" | cut -d' ' -f1)")
grep -qxF "$want" "$d/MANIFEST" || { echo "vtium-config: changed"; exit 1; }
staged=$r/run/vtium/tty2/trial
mkdir -p "$staged" && cp "$d/vtium.conf" "$staged/vtium.conf"
trap 'rm -r "$staged"; printf "trial stopped 2\nvtium-config did not install anything.\n"; exit 1' INT
echo "trial wait 2"
echo "trial shown 2"
for _ in $(seq 20); do
    grep -qsx k "$r/dev/uinput" && break
    sleep 0.1
done
rm -r "$staged"
if ! grep -qsx k "$r/dev/uinput"; then
    printf 'trial timed-out 2\nvtium-config did not install anything.\n'
    exit 1
fi
echo "trial kept 2"
cp "$r/etc/vtium/vtium.conf" "$r/etc/vtium/vtium.conf.bak"
cp "$d/vtium.conf" "$r/etc/vtium/vtium.conf"
printf 'wrote\t/etc/vtium/vtium.conf\n'
"""

    # vtium reload during a trial, as a fake console below T3_AGENT_ROOT.
    FAKE_RELOAD = """#!/bin/bash
[ "$1 $2" = "reload --vt=tty2" ] || exit 2
echo "vtium cannot reload on VT 2 during a live trial. Try again when the trial ends."
exit 1
"""

    def trial_guest(self):
        """A guest below a T3_AGENT_ROOT for the trial requests: the fakes
        of vtium-config, the console, systemctl and the keyboard, and a
        vtium.conf with a head file's lines. Returns (ask, root)."""
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        bin_dir, unit, root = (os.path.join(d.name, n) for n in ("bin", "unit", "root"))
        for path in (bin_dir, unit, os.path.join(root, "etc/vtium/fonts"),
                     os.path.join(root, "usr/bin"), os.path.join(root, "run"),
                     os.path.join(root, "root"), os.path.join(root, "dev")):
            os.makedirs(path)
        with open(os.path.join(root, "etc/vtium/vtium.conf"), "w") as f:
            f.write("no-blink\npalette = vga\nversion = 1\npolicy = open\n[display-group console]\n")
        for path, text in ((os.path.join(bin_dir, "systemctl"), BuiltinFontTest.FAKE_SYSTEMCTL),
                           (os.path.join(bin_dir, "python3"), ApplyRootTest.FAKE_KEYBOARD),
                           (os.path.join(root, "usr/bin/vtium-config"), self.FAKE_APPLY),
                           (os.path.join(root, "usr/bin/vtium"), self.FAKE_RELOAD)):
            with open(path, "w") as f:
                f.write(text)
            os.chmod(path, 0o755)
        with open(os.path.join(unit, "pid"), "w") as f:
            f.write("765\n")
        ask = HeadsTest.start_agent(self, d.name, {
            "PATH": bin_dir + os.pathsep + os.environ["PATH"], "T3_FAKE_UNIT": unit,
            "T3_AGENT_ROOT": root, "T3_AGENT_TEMPLATE": os.path.join(d.name, "none")})

        def stop_keyboards():
            # a keyboard whose trial-end never came, as when a test fails
            for pid in glob.glob(os.path.join(root, "root", "t3-trial-*", "keyboard.pid")):
                with open(pid) as f:
                    try:
                        os.kill(int(f.read()), signal.SIGTERM)
                    except (OSError, ValueError):
                        pass
        self.addCleanup(stop_keyboards)
        return ask, root

    def conf(self, root):
        with open(os.path.join(root, "etc/vtium/vtium.conf")) as f:
            return f.read()

    def test_the_agent_keeps_a_trial_with_k_from_its_keyboard(self):
        ask, root = self.trial_guest()
        start = t3_trial.parse(ask(1, "trial-start kept nord"), "kept")
        # the candidate drops the installed palette and puts its own at the
        # top, above the head file's sections
        self.assertEqual(start["candidate"], ["> palette = nord", "< palette = vga"])
        self.assertEqual((start["before"], start["keyboard"], start["state"], start["said"]),
                         (765, ["made"], "shown", ["trial wait 2", "trial shown 2"]))
        self.assertIsNone(t3_trial.start_verdict(start, "nord"))
        key = t3_trial.parse(ask(2, "trial-key kept"), "kept")
        self.assertEqual((key["keyboard"], key["kept"]), (["pressed k"], True))
        end = t3_trial.parse(ask(3, "trial-end kept"), "kept")
        self.assertEqual((end["status"], end["conf"], end["left"], end["staged"], end["after"]),
                         (0, ["palette = nord", "policy = open"], 0, 0, 765))
        self.assertTrue(any("./vtium.conf.bak" in l for l in end["etc"]), end["etc"])
        self.assertIsNone(t3_trial.end_verdict(t3_trial.KEPT, start, end, key=key))
        self.assertEqual(self.conf(root), "palette = nord\nno-blink\nversion = 1\n"
                                          "policy = open\n[display-group console]\n")
        # the trial's folder is gone
        self.assertEqual(os.listdir(os.path.join(root, "root")), [])

    def test_the_agent_lets_a_trial_run_out_kills_it_or_stops_it_after_a_reload(self):
        ask, root = self.trial_guest()
        conf = self.conf(root)
        # no key: the trial goes back and /etc/vtium is as it was
        start = t3_trial.parse(ask(1, "trial-start revert solarized"), "revert")
        end = t3_trial.parse(ask(2, "trial-end revert", timeout=20), "revert")
        self.assertEqual((end["status"], end["etc"], end["staged"]), (1, "same", 0))
        self.assertIsNone(t3_trial.end_verdict(t3_trial.REVERT, start, end))
        # SIGKILL: apply says nothing more, and leaves the candidate staged
        start = t3_trial.parse(ask(3, "trial-start killed solarized"), "killed")
        self.assertEqual(t3_trial.parse(ask(4, "trial-signal killed KILL"), "killed")["sent"],
                         ["KILL"])
        end = t3_trial.parse(ask(5, "trial-end killed"), "killed")
        self.assertEqual((end["status"], end["etc"], end["staged"]), (137, "same", 1))
        self.assertIsNone(t3_trial.end_verdict(t3_trial.KILLED, start, end))
        # a signal once apply has ended is refused
        self.assertEqual(ask(6, "trial-signal killed KILL"), ["killed refused: apply does not run"])
        # a reload during the trial, then Ctrl-C
        start = t3_trial.parse(ask(7, "trial-start reload solarized"), "reload")
        reload = t3_trial.parse(ask(8, "trial-reload reload"), "reload")
        self.assertEqual(reload["reload_status"], 1)
        self.assertEqual(t3_trial.parse(ask(9, "trial-signal reload INT"), "reload")["sent"],
                         ["INT"])
        end = t3_trial.parse(ask(10, "trial-end reload"), "reload")
        self.assertEqual(end["said"][-2:], ["trial stopped 2", "vtium-config did not install anything."])
        self.assertIsNone(t3_trial.end_verdict(t3_trial.RELOAD, start, end, reload=reload))
        self.assertEqual(self.conf(root), conf)
        # the closed candidate turns the policy line alone
        start = t3_trial.parse(ask(11, "trial-start restart closed"), "restart")
        self.assertEqual(start["candidate"], ["< policy = open", "> policy = closed"])
        self.assertIsNone(t3_trial.start_verdict(start, "closed"))
        ask(12, "trial-end restart", timeout=20)

    def test_the_agent_refuses_a_trial_request_it_does_not_know(self):
        ask, _ = self.trial_guest()
        for n, request in enumerate(("trial-start other nord", "trial-start kept red",
                                     "trial-start kept nord extra", "trial-key ../kept",
                                     "trial-end", "trial-signal kept TERM",
                                     "trial-reload kept; reboot"), 1):
            with self.subTest(request):
                self.assertEqual(ask(n, request), ["refused " + request])


class HandOverTest(unittest.TestCase):
    """The display hand-over's check (t3_handover.py), without a guest."""

    PROBE = ["ROOTCHECK hand-over open /dev/dri/card0: ok",
             "ROOTCHECK hand-over master: yes, after 300 ms",
             "ROOTCHECK hand-over drew: connector 36 crtc 35 mode 1366x768",
             "ROOTCHECK hand-over flip: ok",
             "ROOTCHECK hand-over drop master: ok",
             "shown 2"]

    def test_a_probe_that_took_and_drew_on_the_card_passes(self):
        self.assertIsNone(t3_handover.probe_verdict(self.PROBE))

    def test_a_probe_that_never_took_the_card_fails(self):
        answer = ["ROOTCHECK hand-over open /dev/dri/card0: ok",
                  "ROOTCHECK hand-over master: no, vtium still held the card after 10 s",
                  "shown 2"]
        self.assertIn("never became", t3_handover.probe_verdict(answer))

    def test_a_probe_that_could_not_draw_fails(self):
        answer = [line for line in self.PROBE if "drew" not in line]
        self.assertIn("could not draw", t3_handover.probe_verdict(answer))

    def test_a_vt_switch_during_the_hand_over_fails(self):
        answer = self.PROBE[:-1] + ["shown 3"]
        self.assertIn("VT shown changed", t3_handover.probe_verdict(answer))

    def test_a_focus_out_then_a_focus_in_passes(self):
        self.assertIsNone(t3_handover.focus_verdict("T3-FOCUS 1b5b4f 1b5b49"))

    def test_other_reports_fail(self):
        for line in ("T3-FOCUS 1b5b49 1b5b4f", "T3-FOCUS none none", "T3-FOCUS 1b5b4f none",
                     "T3-FOCUS"):
            self.assertIsNotNone(t3_handover.focus_verdict(line), line)

    def test_the_variant_runs_the_agent_and_carries_the_probe(self):
        v = t3_scenario.VARIANTS["hand-over"]
        self.assertTrue(v["agent"] and v["probe"])
        self.assertEqual(v["checks"], [t3_handover.CASE])
        self.assertIn(t3_handover.CASE, t3_scenario.CHECK_RUNS)
        self.assertEqual(t3_evaluate.describe(t3_handover.CASE),
                         (t3_handover.CHECKS[t3_handover.CASE], None))

    def test_the_agent_answers_hand_over(self):
        with open(os.path.join(t3_common.GUEST, "t3-agent")) as f:
            agent = f.read()
        self.assertIn("        hand-over)\n", agent)
        self.assertIn("t3-probe take-master --check hand-over", agent)


class SplitTest(unittest.TestCase):
    """The privilege split's checks (t3_split.py) and the tree's accounts,
    without a guest."""

    # The agent's answer to `drawer` for a drawing process set up as
    # ADR-1400 D4 says.
    DRAWER = ["root 780 0 0 0 0",
              "drawer 781 parent 780",
              "status Uid: 969 969 969 969",
              "status Gid: 969 969 969 969",
              "status Groups: 969",
              "status CapInh: 0000000000000000",
              "status CapPrm: 0000000000000000",
              "status CapEff: 0000000000000000",
              "status CapBnd: 0000000000000000",
              "status CapAmb: 0000000000000000",
              "status NoNewPrivs: 1",
              "status Seccomp: 0",
              "proc-owner 0:0",
              "account vtium 969 969"]
    ACCOUNTS = "account vtium uid 969 gid 969 groups 969, account vtium-session uid 968 gid 968"

    def judge(self, lines):
        return t3_split.judge_drawer(t3_split.parse_drawer(lines))

    def test_a_drawing_process_set_up_as_the_record_says_passes(self):
        self.assertIsNone(self.judge(self.DRAWER))

    def test_each_departure_from_the_setup_fails(self):
        for old, new, why in (
                ("root 780 0 0 0 0", "root 780 0 0 0 969", "does not run as root"),
                ("drawer 781 parent 780", "drawer 781 parent 1", "not of the root process"),
                ("status Uid: 969 969 969 969", "status Uid: 969 969 0 969", "user ids"),
                ("status Gid: 969 969 969 969", "status Gid: 969 0 969 969", "group ids"),
                ("status Groups: 969", "status Groups: 969 5", "supplementary groups"),
                ("status CapEff: 0000000000000000", "status CapEff: 0000000000200000",
                 "CapEff 0000000000200000"),
                ("status CapBnd: 0000000000000000", "status CapBnd: 000001ffffffffff",
                 "CapBnd"),
                ("status CapAmb: 0000000000000000", "status CapAmb: 0000000000000001",
                 "CapAmb"),
                ("status NoNewPrivs: 1", "status NoNewPrivs: 0", "NoNewPrivs is"),
                ("proc-owner 0:0", "proc-owner 969:969", "dumpable"),
                ("account vtium 969 969", "account vtium 0 0", "no account vtium")):
            with self.subTest(new):
                lines = [new if line == old else line for line in self.DRAWER]
                self.assertIn(why, self.judge(lines) or "")
        self.assertIn("runs no drawing process",
                      self.judge([line for line in self.DRAWER if not line.startswith("drawer")]))

    def test_the_vt_while_vtium_runs_and_after_the_kill(self):
        running = t3_split.parse_vt(["ROOTCHECK vt tty2: owner=0:5 perm=0620 kd=KD_GRAPHICS "
                                     "kb=K_OFF switch=VT_PROCESS relsig=10 acqsig=12 "
                                     "shown=tty2"])
        self.assertIsNone(t3_split.judge_vt_running(running))
        self.assertIn("not KD_GRAPHICS", t3_split.judge_vt_running(
            t3_split.parse_vt(["ROOTCHECK vt tty2: kd=KD_TEXT kb=K_UNICODE switch=VT_AUTO"])))
        unit = "unit failed exit-code status 1 1"
        back = "ROOTCHECK vt tty2: owner=0:5 perm=0620 kd=KD_TEXT kb=K_UNICODE switch=VT_AUTO " \
               "shown=tty2"
        self.assertIsNone(t3_split.judge_vt_after(t3_split.parse_vt([unit, back])))
        for lines, why in (
                (["unit failed signal status 2 9", back], "must exit with a failure"),
                (["unit inactive success status 1 0", back], "must exit with a failure"),
                ([back], "not reported"),
                ([unit, back.replace("KD_TEXT", "KD_GRAPHICS")], "not KD_TEXT"),
                ([unit, back.replace("switch=VT_AUTO", "switch=VT_PROCESS relsig=10")],
                 "not VT_AUTO"),
                ([unit, back.replace("K_UNICODE", "K_OFF")], "keyboard mode is K_OFF")):
            with self.subTest(lines):
                self.assertIn(why, t3_split.judge_vt_after(t3_split.parse_vt(lines)) or "")

    def test_the_graphical_program_must_take_the_card_on_vt_1(self):
        answer = ["ROOTCHECK split-switch open /dev/dri/card0: ok",
                  "ROOTCHECK split-switch master: yes, after 0 ms", "shown 1"]
        self.assertIsNone(t3_split.judge_master(answer))
        self.assertIn("never became", t3_split.judge_master(
            ["ROOTCHECK split-switch master: no, vtium still held the card after 10 s",
             "shown 1"]))
        self.assertIn("VT shown changed", t3_split.judge_master(answer[:-1] + ["shown 2"]))

    def test_the_variants(self):
        v = t3_scenario.VARIANTS["split-direct"]
        self.assertTrue(v["agent"] and v["probe"])
        self.assertEqual(v["tree_features"], ["split"])
        self.assertEqual(v["checks"], [t3_split.STATUS, t3_split.SWITCH, t3_split.RELOAD,
                                       t3_split.KILL])
        for check in v["checks"]:
            self.assertIn(check, t3_scenario.CHECK_RUNS)
            self.assertEqual(t3_evaluate.describe(check), (t3_split.CHECKS[check], None))
        survive = t3_scenario.VARIANTS["split-survive"]
        self.assertEqual(survive["tree_features"], ["split"])
        self.assertEqual(survive["checks"], ["opened-survives"])
        self.assertEqual(survive["policy"], "open")
        with open(t3_heads.head_file(survive)) as f:
            self.assertRegex(f.read(), r"(?m)^policy = open$")
        self.assertIn("opened-survives", t3_scenario.CHECK_RUNS)
        self.assertEqual(t3_evaluate.describe("opened-survives"),
                         (t3_heads.CHECKS["opened-survives"], None))
        fallback = t3_scenario.VARIANTS["split-fallback"]
        self.assertEqual(fallback["failures"], ["kill", "drawer-kill"])
        self.assertEqual(t3_heads.FAILURES["drawer-kill"], ("kill-drawer KILL", ("exit-code",)))
        self.assertEqual(t3_evaluate.BASELINES_OF["split-direct"], "2d-potato-min")
        self.assertEqual(t3_evaluate.BASELINES_OF["split-fallback"], "heads-partly-open")

    def test_under_seatd_the_drawing_process_keeps_seatds_group(self):
        # The guest's seatd socket has group 952, and the drawing process
        # keeps it beside its own.
        seated = [line.replace("Groups: 969", "Groups: 969 952") for line in self.DRAWER]
        seated.append("seatd-socket 952")
        self.assertIsNone(t3_split.judge_drawer(t3_split.parse_drawer(seated), seatd=True))
        self.assertIn("supplementary groups",
                      t3_split.judge_drawer(t3_split.parse_drawer(seated)) or "")
        self.assertIn("not in the group 952", t3_split.judge_drawer(
            t3_split.parse_drawer(self.DRAWER + ["seatd-socket 952"]), seatd=True) or "")
        self.assertIn("no socket of seatd", t3_split.judge_drawer(
            t3_split.parse_drawer(seated[:-1]), seatd=True) or "")
        other = [line.replace("Groups: 969", "Groups: 969 952 5") for line in seated]
        self.assertIn("supplementary groups", t3_split.judge_drawer(
            t3_split.parse_drawer(other), seatd=True) or "")

    def test_under_seatd_the_vt_after_the_kill_is_seatds(self):
        unit = "unit failed exit-code status 1 1"
        back = "ROOTCHECK vt tty2: owner=0:5 perm=0620 kd=KD_TEXT kb=K_UNICODE " \
               "switch=VT_PROCESS relsig=10 acqsig=12 shown=tty2"
        self.assertIsNone(t3_split.judge_vt_after(t3_split.parse_vt([unit, back]), seatd=True))
        self.assertIsNone(t3_split.judge_vt_after(
            t3_split.parse_vt([unit, back.replace("VT_PROCESS", "VT_AUTO")]), seatd=True))
        for lines, why in (
                ([unit, back.replace("K_UNICODE", "K_XLATE")], "not the K_UNICODE"),
                ([unit, back.replace("KD_TEXT", "KD_GRAPHICS")], "not KD_TEXT"),
                (["unit failed signal status 2 9", back], "must exit with a failure")):
            with self.subTest(lines):
                self.assertIn(why, t3_split.judge_vt_after(t3_split.parse_vt(lines),
                                                           seatd=True) or "")

    def test_under_seatd_only_the_drawing_process_holds_devices(self):
        answer = ["drawer /dev/dri/card0", "drawer /dev/input/event0", "drawer /dev/input/event3",
                  "seatd active 412"]
        self.assertIsNone(t3_split.judge_devices(t3_split.parse_devices(answer)))
        for lines, why in (
                (answer + ["root /dev/dri/card0"], "root process holds /dev/dri/card0"),
                (answer[1:], "no card"),
                (answer[:1] + answer[3:], "no input device"),
                (answer[:3] + ["seatd inactive 0"], "does not run"),
                (answer[:3], "does not run")):
            with self.subTest(lines):
                self.assertIn(why, t3_split.judge_devices(t3_split.parse_devices(lines)) or "")

    def test_the_seatd_variant(self):
        v = t3_scenario.VARIANTS["split-seatd"]
        self.assertTrue(v["agent"] and v["probe"] and v["seat_group"])
        self.assertEqual(v["seat"], "seatd")
        self.assertNotIn("mode", v)
        self.assertEqual(v["tree_features"], ["libseat", "logind", "split"])
        self.assertEqual(v["checks"], ["seat", t3_split.STATUS, t3_split.DEVICES,
                                       t3_split.SWITCH, t3_split.RELOAD, t3_split.KILL])
        for check in v["checks"]:
            self.assertIn(check, t3_scenario.CHECK_RUNS)
        self.assertEqual(t3_evaluate.describe(t3_split.DEVICES),
                         (t3_split.CHECKS[t3_split.DEVICES], None))
        self.assertEqual(t3_evaluate.BASELINES_OF["split-seatd"], "2d-potato-min")
        self.assertTrue(t3_split.seatd(v))
        self.assertFalse(t3_split.seatd(t3_scenario.VARIANTS["split-direct"]))
        with open(os.path.join(t3_common.GUEST, "setup")) as f:
            setup = f.read()
        self.assertIn('if [ -f "$disc"/seat-group ]; then', setup)
        self.assertIn("printf 'm vtium seat\\n' > /usr/lib/sysusers.d/vtium-seatd.conf", setup)

    def test_a_reload_keeps_both_processes_and_leaves_the_unit_active(self):
        said = "said vtium on VT 2 reloaded vtium.conf."
        sent = ["conf palette = nord", said, "reloaded vtium@tty2.service"]
        before = t3_split.parse_drawer(self.DRAWER)
        state = ["unit active running"]
        self.assertIsNone(t3_split.judge_reload(sent, before, before, state))
        other_root = t3_split.parse_drawer(["root 790 0 0 0 0", *self.DRAWER[1:]])
        other_drawer = t3_split.parse_drawer([self.DRAWER[0], "drawer 791 parent 780",
                                              *self.DRAWER[2:]])
        failed = ["conf palette = nord", "said vtium on VT 2 closed the connection without "
                  "an answer.", "reload failed with status 1"]
        for args, why in (
                ((failed, before, before, state), "vtium reload did not exit 0"),
                ((sent[1:], before, before, state), "did not take the line palette = nord"),
                ((sent[:1] + sent[2:], before, before, state), "did not say that vtium reloaded"),
                ((sent, before, other_root, state), "root process changed from 780 to 790"),
                ((sent, before, other_drawer, state), "drawer process changed from 781 to 791"),
                ((sent, t3_split.parse_drawer(self.DRAWER[:1]), before, state),
                 "did not run as two processes"),
                ((sent, before, before, ["unit reloading reload-notify"]), "not active")):
            with self.subTest(why):
                self.assertIn(why, t3_split.judge_reload(*args) or "")
        with open(os.path.join(t3_common.GUEST, "t3-agent")) as f:
            agent = f.read()
        self.assertIn("        reload-look)\n", agent)
        self.assertIn("        reload-mode)\n", agent)
        self.assertIn("sed -i '1i %s' /etc/vtium/vtium.conf" % t3_split.MODE, agent)
        moded = ["conf mode = 1024x768", *sent[1:]]
        self.assertIsNone(t3_split.judge_reload(moded, before, before, state,
                                                conf=t3_split.MODE))
        self.assertIn("did not take the line mode",
                      t3_split.judge_reload(sent, before, before, state, conf=t3_split.MODE)
                      or "")
        self.assertIn("said=$(/usr/bin/vtium reload --vt=tty2 2>&1)", agent)
        self.assertNotIn("--signal=SIGHUP", agent)
        # systemctl reload sends SIGHUP under Type=notify-reload (ADR-1406
        # D1, the note of 2026-12-03); reload-next runs it after a line that
        # waits for the next session
        self.assertIn("        reload-next)\n", agent)
        self.assertIn("printf '\\n%s\\n' >> /etc/vtium/vtium.conf" % t3_split.NEXT, agent)
        self.assertIn('timeout 60 systemctl reload "${units[0]}"', agent)
        nexted = ["conf no-backspace-delete", "systemctl-reloaded vtium@tty2.service"]
        self.assertIsNone(t3_split.judge_systemctl_reload(nexted, before, before, state))
        for args, why in (
                ((["conf no-backspace-delete", "said Job failed.", "systemctl reload failed"],
                  before, before, state), "systemctl reload did not exit 0"),
                ((nexted[1:], before, before, state), "did not take the line no-backspace-delete"),
                ((nexted, before, other_drawer, state), "drawer process changed from 781 to 791"),
                ((nexted, before, before, ["unit reloading reload-notify"]), "not active")):
            with self.subTest(why):
                self.assertIn(why, t3_split.judge_systemctl_reload(*args) or "")
        self.assertEqual((t3_split.BACKSPACE_RUNNING, t3_split.BACKSPACE_NEXT), ("7f", "08"))
        for check in (t3_split.RELOAD, t3_split.RELOAD_ONE):
            self.assertIn(check, t3_scenario.CHECK_RUNS)
            self.assertIn(check, t3_evaluate.NO_BASELINE)

    def test_a_reload_in_one_process_keeps_its_process_and_runs_on_the_minspec_tree(self):
        said = "said vtium on VT 2 reloaded vtium.conf."
        sent = ["conf palette = nord", said, "reloaded vtium@tty2.service"]
        one = t3_split.parse_drawer(["root 780 0 0 0 0", "no drawer"])
        state = ["unit active running"]
        self.assertIsNone(t3_split.judge_reload(sent, one, one, state, split=False))
        restarted = t3_split.parse_drawer(["root 790 0 0 0 0", "no drawer"])
        two = t3_split.parse_drawer(self.DRAWER)
        for args, why in (
                ((sent, one, restarted, state), "process changed from 780 to 790"),
                ((sent, two, two, state), "ran as two processes"),
                ((sent[::2], one, one, state), "did not say that vtium reloaded"),
                ((sent, one, one, ["unit failed failed"]), "not active")):
            with self.subTest(why):
                self.assertIn(why, t3_split.judge_reload(*args, split=False) or "")
        v = t3_scenario.VARIANTS["reload-direct"]
        self.assertEqual(v["tree_features"], [])
        self.assertEqual(v["checks"], [t3_split.RELOAD_ONE])
        self.assertTrue(v["agent"])
        self.assertEqual(t3_evaluate.BASELINES_OF["reload-direct"], "2d-potato-min")
        self.assertEqual(t3_split.RELOADED_ONE, "vtium reloaded vtium.conf.")

    def test_under_logind_only_the_drawing_process_holds_devices(self):
        # Under logind no seatd runs, and the greeter-session check judges
        # where the devices came from.
        answer = ["drawer /dev/dri/card0", "drawer /dev/input/event0", "seatd inactive 0"]
        self.assertIsNone(t3_split.judge_devices(t3_split.parse_devices(answer), "logind"))
        self.assertIn("root process holds /dev/dri/card0", t3_split.judge_devices(
            t3_split.parse_devices(answer + ["root /dev/dri/card0"]), "logind") or "")
        self.assertIn("does not run", t3_split.judge_devices(t3_split.parse_devices(answer)) or "")

    # The agent's answer to `greeter` as the split's seat unit should give
    # it: the root process in its unit, the worker in the greeter session's
    # scope, and the drawing process held to that session.
    GREETER = ["unit vtium-seat-split@tty2.service",
               "root 401 /system.slice/system-vtium\\x2dseat\\x2dsplit.slice/"
               "vtium-seat-split@tty2.service",
               "worker 405 0 /user.slice/user-969.slice/session-c2.scope",
               "drawer 406 /system.slice/system-vtium\\x2dseat\\x2dsplit.slice/"
               "vtium-seat-split@tty2.service LIBSEAT_BACKEND=logind XDG_SESSION_ID=c2",
               "session c2 Name=vtium Class=greeter Seat=seat0 VTNr=2 Active=yes Leader=405",
               "session 3 Name=tester Class=user Seat= VTNr=0 Active=no Leader=520"]

    def test_the_greeter_session_is_the_workers_and_the_drawers(self):
        self.assertIsNone(t3_split.judge_greeter(t3_split.parse_greeter(self.GREETER)))
        g = self.GREETER
        for lines, why in (
                ([g[0], g[1].replace("vtium-seat-split@tty2.service",
                                     "session-c2.scope"), *g[2:]], "opened a session itself"),
                ([*g[:2], g[2].replace("405 0", "405 969"), *g[3:]], "not a root child"),
                ([*g[:2], g[2].replace("405", "401"), *g[3:]], "not a root child"),
                ([*g[:3], g[3].replace("LIBSEAT_BACKEND=logind", "LIBSEAT_BACKEND=seatd"),
                  *g[4:]], "not held to a logind session"),
                ([*g[:3], g[3].replace("c2", "c9"), *g[4:]], "lists no session c9"),
                ([*g[:4], g[4].replace("Class=greeter", "Class=user"), g[5]], "'Class': 'user'"),
                ([*g[:4], g[4].replace("Active=yes", "Active=no"), g[5]], "'Active': 'no'"),
                ([*g[:4], g[4].replace("Leader=405", "Leader=401"), g[5]], "'Leader': '401'"),
                ([*g[:2], g[2].replace("session-c2.scope", "session-c3.scope"), *g[3:]],
                 "not in its scope"),
                (g[:2], "no root process, worker or drawing process")):
            with self.subTest(why):
                self.assertIn(why, t3_split.judge_greeter(t3_split.parse_greeter(lines)) or "")

    def test_the_line_back_on_vt_2_is_typed_once_after_the_input_is_open(self):
        class Vm:
            def __init__(self):
                self.calls = []

            def wait_serial(self, marker, timeout, since=0):
                self.calls.append(("serial", marker, since))

            def type(self, text):
                self.calls.append(("type", text))

            def wait_event(self, marker, timeout):
                self.calls.append(("event", marker))

        vm = Vm()
        t3_split.type_back(vm, 1234)
        self.assertEqual(vm.calls, [
            ("serial", t3_split.INPUT_OPEN, 1234),
            ("type", "echo T3-BACK > /dev/ttyS1\n"),
            ("event", "T3-BACK"),
        ])

    def test_the_logind_variants(self):
        v = t3_scenario.VARIANTS["split-logind"]
        self.assertTrue(v["agent"] and v["probe"])
        self.assertEqual((v["seat"], v["mode"]), ("logind", "seat-split"))
        self.assertEqual(v["tree_features"], ["libseat", "logind", "split"])
        self.assertEqual(v["checks"], ["seat", t3_split.GREETER, t3_split.STATUS, t3_split.DEVICES,
                                       "login-session", t3_split.SWITCH, t3_split.RELOAD,
                                       t3_split.KILL])
        survive = t3_scenario.VARIANTS["split-logind-survive"]
        self.assertEqual(survive["mode"], "seat-split")
        self.assertEqual(survive["checks"], ["seat", t3_split.GREETER, "login-session",
                                             "session-survives"])
        for check in v["checks"] + survive["checks"]:
            self.assertIn(check, t3_scenario.CHECK_RUNS)
        self.assertIn(t3_split.GREETER, t3_evaluate.NO_BASELINE)
        self.assertEqual(t3_evaluate.BASELINES_OF["split-logind"], "2d-potato-min")
        # logind gives the VT back as the root process does in direct mode.
        self.assertFalse(t3_split.seatd(v))

    def test_a_login_under_the_split_is_checked_against_the_workers_session(self):
        # Under the split the worker, not the unit's main process, leads
        # the greeter session.
        logins = ["vtium 401", "greeter 405",
                  "session c2 User=969 Seat=seat0 VTNr=2 Class=greeter Active=yes TTY=tty2 "
                  "Leader=405", *SeatTest.LOGINS[2:]]
        self.assertIsNone(t3_seat.login_verdict(t3_seat.parse_logins(logins)))
        self.assertIn("leads 0 logind sessions", t3_seat.login_verdict(
            t3_seat.parse_logins([logins[0], "greeter 406", *logins[2:]])) or "")

    def test_the_agent_answers_the_split_requests(self):
        with open(os.path.join(t3_common.GUEST, "t3-agent")) as f:
            agent = f.read()
        for request in ("drawer)", '"kill-drawer KILL")', "hold-vt)", "vt-after)", "vt-now)",
                        "unhold-vt)", "take-master)", "seat-devices)", "greeter)"):
            self.assertIn("\n        %s" % request, agent)
        self.assertIn("Restart=no\\nTTYReset=no\\nTTYVHangup=no\\nTTYVTDisallocate=no", agent)

    def test_split_files(self):
        # A tree built with split holds the sysusers file of its accounts,
        # and a tree built without holds none (ADR-1400 D4).
        base = dict(ImplementationTest.TREE)
        accounts = {t3_impl.SPLIT_FILES[0]: "x"}
        with tempfile.TemporaryDirectory() as d:
            for files, features, why in (
                    (base, ["split"], "built with split, holds no "
                                      "/usr/lib/sysusers.d/vtium-split.conf"),
                    (dict(base, **accounts), [], "built without split, installs "
                                                 "/usr/lib/sysusers.d/vtium-split.conf")):
                with self.subTest(features=features):
                    tree = os.path.join(d, "t%d" % len(os.listdir(d)))
                    write_tree(tree, files)
                    with self.assertRaisesRegex(SystemExit, why):
                        t3_impl.tree(tree, os.path.join(d, "x.tar"), features=features)
            tree = os.path.join(d, "good")
            write_tree(tree, dict(base, **accounts))
            impl = t3_impl.tree(tree, os.path.join(d, "x.tar"), features=["split"])
            self.assertEqual(impl["tree_features"], ["split"])

    def test_check_guest(self):
        t3_scenario.check_guest("split-direct", {"split": self.ACCOUNTS})
        t3_scenario.check_guest("2d-potato-min", {"split": "none"})
        for accounts in (None, "none", self.ACCOUNTS.replace("uid 969", "uid 0"),
                         self.ACCOUNTS.replace("vtium-session uid 968 gid 968",
                                               "vtium-session uid 968 gid 0")):
            with self.subTest(accounts):
                installed = {} if accounts is None else {"split": accounts}
                with self.assertRaisesRegex(RuntimeError, "accounts of the privilege split"):
                    t3_scenario.check_guest("split-direct", installed)
        with open(os.path.join(t3_common.GUEST, "setup")) as f:
            text = f.read()
        self.assertIn("systemd-sysusers /usr/lib/sysusers.d/vtium-split.conf", text)
        self.assertIn('"split: $split;"', text)
        line = ("TIER3-INSTALL-OK packages: ; kernel: 7.2.11-arch1-1; images: none; split: %s; "
                "tree: %s" % (self.ACCOUNTS, "a" * 64))
        self.assertEqual(t3_scenario.check_install(line, {"tree_sha256": "a" * 64})["split"],
                         self.ACCOUNTS)


def figures_line(t, frames, echoes=None, head="Virtual-1", pid=505, before=""):
    """A head's frame-times line on the serial log, as vtium logs it at debug
    level under the render target (Head::figures_line), with its
    key-to-present times when `echoes` is (count, mean, max)."""
    line = ("%s[%12.6f] vtium[%d]: render: display-group %s: %d frames, compose mean 1200 max 3400 us"
            % (before, t, pid, head, frames))
    if echoes:
        line += ", %d key echoes, key to present mean %d max %d us" % echoes
    return line


class SessionsTest(unittest.TestCase):
    """The checks of the session processes (t3_sessions.py), without a guest,
    on the answers of a run of split-sessions."""

    # The agent's answer to `sessions` for two consoles whose session
    # processes are set up as ADR-1400 D4 says.
    SESSIONS = ["unit tty2 vtium@tty2.service 776",
                "console tty2 783 /dev/pts/0",
                "session tty2 784 parent 776",
                "status 784 Uid: 967 967 967 967",
                "status 784 Gid: 967 967 967 967",
                "status 784 Groups: 967",
                *["status 784 %s: 0000000000000000" % c for c in t3_sessions.CAP_SETS],
                "status 784 NoNewPrivs: 1",
                "status 784 Seccomp: 2",
                "proc-owner 784 0:0",
                "pty 784 0",
                "drawer tty2 785",
                "unit tty3 vtium@tty3.service 852",
                "console tty3 859 /dev/pts/1",
                "session tty3 860 parent 852",
                "status 860 Uid: 967 967 967 967",
                "status 860 Gid: 967 967 967 967",
                "status 860 Groups: 967",
                *["status 860 %s: 0000000000000000" % c for c in t3_sessions.CAP_SETS],
                "status 860 NoNewPrivs: 1",
                "status 860 Seccomp: 2",
                "proc-owner 860 0:0",
                "pty 860 1",
                "drawer tty3 861",
                "account vtium-session 967 967"]
    ENOSYS = "errno 38 (Function not implemented (os error 38))"
    REACH = ["ROOTCHECK session-reach yama ptrace_scope: 1",
             "ROOTCHECK session-reach target: pid 784",
             "ROOTCHECK session-reach other: runs, pid 860",
             "ROOTCHECK session-reach the probe's socket: listens on @t3-probe-reach-1036",
             "ROOTCHECK session-reach attach: ok",
             "ROOTCHECK session-reach getpid: returned 784",
             "ROOTCHECK session-reach kill 860 0: " + ENOSYS,
             "ROOTCHECK session-reach socket AF_UNIX SOCK_STREAM: " + ENOSYS,
             "ROOTCHECK session-reach connect @t3-probe-reach-1036: " + ENOSYS,
             "ROOTCHECK session-reach the probe's socket saw: no connection",
             "ROOTCHECK session-reach other after: runs, pid 860"]
    RESTART = ["ROOTCHECK session-restart root process: pid 776",
               "ROOTCHECK session-restart start: pid 784 pty 0",
               "ROOTCHECK session-restart other at the start: runs, pid 860",
               "ROOTCHECK session-restart held master: pty 0"]
    for n, pid in enumerate([784, 1057, 1058, 1059, 1060, 1061, 1062], 1):
        RESTART += ["ROOTCHECK session-restart kill %d: pid %d 1 ms after it was seen" % (n, pid),
                    "ROOTCHECK session-restart replacement %d: %s" % (
                        n, "pid %d pty 0 after 5 ms" % (pid + 1 if n > 1 else 1057)
                        if n < 7 else "none within 5 s"),
                    "ROOTCHECK session-restart other after kill %d: runs, pid 860" % n]
    del n, pid
    JOURNAL = "".join(
        ["[   24.84] vtium[776]: broker: display-group console: console 1: %s. The session runs on.\n"
         % t3_sessions.RESTARTED] * 6
        + ["[   24.88] vtium[776]: broker: display-group console: console 1: %s\n" % t3_sessions.TOO_QUICK,
           "[   24.89] vtium[777]: broker: display-group console console 1: the session process ended "
           "for good: Signal(9)\n"])

    def judge(self, lines):
        return t3_sessions.judge_sessions(t3_sessions.parse_sessions(lines))

    def test_session_processes_set_up_as_the_record_says_pass(self):
        self.assertIsNone(self.judge(self.SESSIONS))

    def test_each_departure_from_the_setup_fails(self):
        for old, new, why in (
                ("session tty2 784 parent 776", "session tty2 784 parent 1",
                 "not of the root process 776"),
                ("status 784 Uid: 967 967 967 967", "status 784 Uid: 967 0 967 967", "user ids"),
                ("status 860 Gid: 967 967 967 967", "status 860 Gid: 967 967 967 5",
                 "group ids"),
                ("status 784 Groups: 967", "status 784 Groups: 967 5", "supplementary groups"),
                ("status 784 CapEff: 0000000000000000", "status 784 CapEff: 0000000000200000",
                 "CapEff 0000000000200000"),
                ("status 860 CapBnd: 0000000000000000", "status 860 CapBnd: 000001ffffffffff",
                 "CapBnd"),
                ("status 784 NoNewPrivs: 1", "status 784 NoNewPrivs: 0", "NoNewPrivs is"),
                ("status 784 Seccomp: 2", "status 784 Seccomp: 0", "Seccomp is ['0']"),
                ("proc-owner 860 0:0", "proc-owner 860 967:967", "is dumpable"),
                ("pty 784 0", "pty 784 1", "holds the master of /dev/pts/1"),
                ("console tty3 859 /dev/pts/1", "console tty3 859 /dev/pts/0", "on tty3 runs on"),
                ("unit tty3 vtium@tty3.service 852", "unit tty3 vtium@tty3.service 0",
                 "does not run on tty3"),
                ("account vtium-session 967 967", "account vtium-session 0 0",
                 "no account vtium-session")):
            with self.subTest(new):
                self.assertIn(new, "\n".join(self.SESSIONS + [new]))
                lines = [new if line == old else line for line in self.SESSIONS]
                self.assertIn(why, self.judge(lines) or "")
        for drop, why in (("session tty2", "runs 0 session processes"),
                          ("pty 860", "holds the pty masters []"),
                          ("drawer tty3", "runs 0 drawing processes")):
            with self.subTest(drop):
                self.assertIn(why, self.judge(
                    [line for line in self.SESSIONS if not line.startswith(drop)]) or "")
        # two session processes on one console, and the same pty on both
        two = self.SESSIONS + ["session tty3 870 parent 852"]
        self.assertIn("runs 2 session processes", self.judge(two))
        same = [line.replace("pts/1", "pts/0").replace("pty 860 1", "pty 860 0")
                for line in self.SESSIONS]
        self.assertIn("hold the same pty", self.judge(same))
        # a drawing process that holds a pty, the master or a slave
        for held in ("/dev/ptmx", "/dev/pts/0"):
            with self.subTest(held):
                lines = self.SESSIONS + ["drawer-pty 785 %s" % held]
                self.assertIn("drawing process 785 on tty2 holds the ptys %s" % held,
                              self.judge(lines) or "")

    def test_the_screen_checks_judges(self):
        img = t3img.Image(4, 4, bytes([0, 0, 0] * 16))
        self.assertEqual(t3_sessions.drawn_below(img, 2), 0)
        self.assertEqual(t3_sessions.pixels_of(img, t3_sessions.SIXEL_RGB), 0)
        # a red pixel in the third row, and one near red in the first
        data = bytearray(img.data)
        data[(2 * 4 + 1) * 3:(2 * 4 + 2) * 3] = bytes([255, 0, 0])
        data[0:3] = bytes([230, 20, 10])
        img = t3img.Image(4, 4, bytes(data))
        self.assertEqual(t3_sessions.drawn_below(img, 2), 1)
        self.assertEqual(t3_sessions.drawn_below(img, 3), 0)
        self.assertEqual(t3_sessions.pixels_of(img, t3_sessions.SIXEL_RGB), 2)
        self.assertIsNone(t3_sessions.judge_kill(["killed 784", "replaced 1057"]))
        for answer, why in ((["killed 784", "replaced none"], "started no session process"),
                            (["killed 784", "replaced 784"], "still runs"),
                            (["refused: vtium on tty2 runs no session process"],
                             "killed no session process")):
            with self.subTest(answer):
                self.assertIn(why, t3_sessions.judge_kill(answer) or "")

    def test_each_call_must_get_the_filters_enosys(self):
        self.assertIsNone(t3_sessions.judge_reach(self.REACH))
        for key, value, why in (
                ("kill 860 0", "returned 0", "kill returned 0; it must fail"),
                ("kill 860 0", "errno 1 (Operation not permitted (os error 1))",
                 "kill failed with errno 1 (Operation not permitted (os error 1)), not ENOSYS"),
                ("socket AF_UNIX SOCK_STREAM", "returned 5", "socket returned 5"),
                ("connect @t3-probe-reach-1036", "errno 111 (Connection refused (os error 111))",
                 "connect failed with errno 111"),
                ("getpid", "returned 1", "did not run in it"),
                ("the probe's socket saw", "a connection", "socket saw a connection"),
                ("other after", "gone, pid 860", "after the calls: gone"),
                ("attach", "no", "did not attach")):
            with self.subTest(value):
                prefix = "ROOTCHECK session-reach %s: " % key
                lines = [prefix + value if line.startswith(prefix) else line
                         for line in self.REACH]
                self.assertNotEqual(lines, self.REACH)
                self.assertIn(why, t3_sessions.judge_reach(lines) or "")
        refused = self.REACH[:4] + ["ROOTCHECK session-reach ptrace: PTRACE_SEIZE refused: "
                                    "Operation not permitted (os error 1)"]
        self.assertIn("PTRACE_SEIZE refused", t3_sessions.judge_reach(refused))
        self.assertIn("stops at session-status's facts", t3_sessions.judge_reach(refused))
        self.assertIn("did not inject kill", t3_sessions.judge_reach(
            [line for line in self.REACH if " kill " not in line]))

    def test_the_restarts_stop_after_the_sixth_quick_death(self):
        self.assertIsNone(t3_sessions.judge_restart(self.RESTART, self.JOURNAL))
        for key, value, why in (
                ("replacement 6", "none within 5 s", "kill 6 was not started again"),
                ("replacement 3", "pid 1059 pty 2 after 5 ms", "holds pty 2, not 0"),
                ("replacement 7", "pid 1063 pty 0 after 5 ms", "was started again"),
                ("kill 4", "pid 1059 2300 ms after it was seen", "not within 2000 ms"),
                ("other after kill 5", "gone, pid 860", "after kill 5: gone"),
                ("start", "pid 784 pty none", "found no session process")):
            with self.subTest(value):
                prefix = "ROOTCHECK session-restart %s: " % key
                lines = [prefix + value if line.startswith(prefix) else line
                         for line in self.RESTART]
                self.assertNotEqual(lines, self.RESTART)
                self.assertIn(why, t3_sessions.judge_restart(lines, self.JOURNAL) or "")
        # the first kill, of the process that ran since vtium started, may
        # come any time after it was seen
        late = [line.replace("kill 1: pid 784 1 ms", "kill 1: pid 784 9000 ms")
                for line in self.RESTART]
        self.assertIsNone(t3_sessions.judge_restart(late, self.JOURNAL))
        # after the last death the console's session ends and its login
        # starts again on a new pty, which is no restart of the old one
        login = [line.replace("replacement 7: none within 5 s",
                              "replacement 7: pid 1222 pty 2 after 15 ms")
                 for line in self.RESTART]
        self.assertNotEqual(login, self.RESTART)
        self.assertIsNone(t3_sessions.judge_restart(login, self.JOURNAL))
        # a probe that kept no copy of the master cannot tell a login from a
        # restart on a reused index, which a run under load showed
        for held in ("error: pidfd_getfd: Operation not permitted", "pty 1", None):
            with self.subTest(held):
                lines = [line for line in self.RESTART if "held master" not in line]
                if held:
                    lines.insert(3, "ROOTCHECK session-restart held master: " + held)
                self.assertIn("did not keep the pty master",
                              t3_sessions.judge_restart(lines, self.JOURNAL) or "")
        one_less = self.JOURNAL.replace(t3_sessions.RESTARTED, "x", 1)
        self.assertIn("logged 5 restarts", t3_sessions.judge_restart(self.RESTART, one_less))
        other_root = self.JOURNAL.replace("vtium[776]", "vtium[852]")
        self.assertIn("logged 0 restarts", t3_sessions.judge_restart(self.RESTART, other_root))
        no_end = self.JOURNAL.replace(t3_sessions.TOO_QUICK, "x")
        self.assertIn("did not log", t3_sessions.judge_restart(self.RESTART, no_end))

    def test_the_variant(self):
        v = t3_scenario.VARIANTS["split-sessions"]
        self.assertTrue(v["agent"] and v["probe"])
        self.assertEqual(v["tree_features"], ["split"])
        self.assertEqual(t3.feature_list(v["features"]),
                         ["images", "session-processes", "split"])
        self.assertEqual(v["checks"], [t3_sessions.STATUS, t3_sessions.SCREEN,
                                       t3_sessions.REACH, t3_sessions.RESTART])
        self.assertEqual(t3_evaluate.BASELINES_OF["split-sessions"], "2d-potato-min")
        for check in v["checks"]:
            self.assertIn(check, t3_scenario.CHECK_RUNS)
            self.assertEqual(t3_evaluate.describe(check), (t3_sessions.CHECKS[check], None))
        # the variant runs only when named
        self.assertNotIn("split-sessions", t3_scenario.DEFAULT_VARIANTS)

    def test_the_agent_answers_the_session_requests(self):
        with open(os.path.join(t3_common.GUEST, "t3-agent")) as f:
            agent = f.read()
        for request in ("sessions)", "sixel-file)", "anim-file)", "kill-session)",
                        "session-reach)", "session-restart)"):
            self.assertIn("\n        %s" % request, agent)
        self.assertIn("--kills %d" % t3_sessions.KILLS, agent)


class KeyEchoTest(unittest.TestCase):
    """The key-echo check (t3_keyecho.py) and its parser of the frame-times
    line (t3_bench.figure_lines), without a guest."""

    EVENT = "T3-BENCH key-echo start=100.00 end=104.00 keys=54 read=54"
    CONF = ["no-blink", "render-timer=log", "debug"]

    def test_figure_lines(self):
        text = "\n".join([
            "[  99.000000] vtium[505]: render: display-group Virtual-1: 3 frames",  # cut short
            figures_line(99.5, 3),
            # a console line after a prompt on the same line, from a head
            # whose name has a space
            figures_line(100.5, 20, (18, 2100, 5300), head="left desk", before="$ "),
            timer_line(100.6, 3, 3),
        ])
        got = t3_bench.figure_lines(text)
        self.assertEqual(got, [
            {"t": 99.5, "pid": 505, "head": "Virtual-1", "frames": 3, "compose_us_mean": 1200,
             "compose_us_max": 3400, "echoes": 0, "echo_us_mean": 0, "echo_us_max": 0},
            {"t": 100.5, "pid": 505, "head": "left desk", "frames": 20, "compose_us_mean": 1200,
             "compose_us_max": 3400, "echoes": 18, "echo_us_mean": 2100, "echo_us_max": 5300},
        ])

    def test_lines_another_writer_broke_are_counted(self):
        # The serial console also carries the getty's and the kernel's
        # output, which can break into a frame-times line. figure_lines
        # leaves such a line out, and unread_figure_lines gives the stamp of
        # each one.
        text = "\n".join([
            "[  99.000000] vtium[505]: render: display-group Virtual-1: 3 frames",  # cut short
            figures_line(100.5, 20, (18, 2100, 5300)),
            # cut inside its echo part
            figures_line(101.5, 20) + ", 18 key ech",
            # a kernel message glued after it
            figures_line(102.5, 20, (18, 2100, 5300)) + "[  102.600000] random: crng init",
            # cut right after its compose times: its start reads as a line
            # with no echo, and its echo part follows another writer's line
            figures_line(103.5, 20),
            "[  103.600000] getty[400]: login: ",
            ", 18 key echoes, key to present mean 2100 max 5300 us",
            timer_line(103.7, 3, 3),
        ])
        self.assertEqual([x["t"] for x in t3_bench.figure_lines(text)], [100.5, 103.5])
        self.assertEqual(t3_bench.unread_figure_lines(text), [99.0, 101.5, 102.5, 103.5])
        self.assertEqual(t3_bench.unread_figure_lines(self.serial()), [])

    def test_key_echoes_in_the_window(self):
        # Only the lines stamped inside the window count. The mean is each
        # line's mean weighted by its echoes, and the max the largest.
        lines = t3_bench.figure_lines("\n".join([
            figures_line(99.9, 4, (12, 900, 1000)),      # before the window: out
            figures_line(100.8, 20, (20, 2000, 4000)),
            figures_line(101.8, 21, (20, 3000, 9000)),
            figures_line(102.8, 14, (14, 1000, 2000)),
            figures_line(103.2, 2),                       # no key echoed
            figures_line(104.6, 3, (3, 500, 600)),       # after the window: out
        ]))
        self.assertEqual(t3_bench.key_echoes(lines, 100.0, 104.0),
                         {"figure_lines": 4, "frames": 57, "key_echoes": 54,
                          "key_to_present_us_mean": 2111, "key_to_present_us_max": 9000})
        self.assertEqual(t3_bench.key_echoes(lines, 105.0, 106.0),
                         {"figure_lines": 0, "frames": 0, "key_echoes": 0})

    def serial(self):
        return "\n".join([figures_line(100.8, 20, (20, 2000, 4000)),
                          figures_line(101.8, 21, (20, 3000, 9000)),
                          figures_line(102.8, 14, (14, 1000, 2000))])

    def test_measure(self):
        got = t3_bench.measure(self.serial(), self.EVENT, self.CONF)
        self.assertEqual(got, {"seconds": 4.0, "keys": 54, "keys_read": 54, "figure_lines": 3,
                               "figure_lines_unread": 0, "frames": 55, "key_echoes": 54,
                               "key_to_present_us_mean": 2111, "key_to_present_us_max": 9000})

    def test_verdicts(self):
        serial = self.serial()
        # the echoing program read fewer keys than the driver typed
        got = t3_bench.measure(serial, self.EVENT.replace("read=54", "read=50"), self.CONF)
        self.assertEqual(got["error"], "the echoing program read 50 of the 54 keys typed")
        # more echoes than keys: the window holds keys typed outside the program
        got = t3_bench.measure(serial, self.EVENT.replace("keys=54 read=54", "keys=40 read=40"),
                               self.CONF)
        self.assertEqual(got["error"], "vtium measured 54 key echoes in the window, more than "
                                       "the 40 keys typed")
        # no echo measured, with debug logging on, fails
        got = t3_bench.measure(figures_line(101.0, 3), self.EVENT, self.CONF)
        self.assertEqual(got["error"], "no frame-times line stamped in the window 100.00 to "
                                       "104.00 s gives a key echo")
        # a frame-times line in the window that another writer broke into
        # fails the case, since its key echoes go uncounted
        broken = figures_line(103.5, 20, (18, 2100, 5300))
        for cut in (broken[:-20], broken + "[  103.600000] random: crng init"):
            with self.subTest(cut=cut):
                got = t3_bench.measure(serial + "\n" + cut, self.EVENT, self.CONF)
                self.assertEqual(got["figure_lines_unread"], 1)
                self.assertEqual(got["error"], "1 frame-times line stamped in the window 100.00 "
                                               "to 104.00 s cannot be read, because another "
                                               "writer broke into it on the serial console")
        # one broken outside the window is not needed, and fails nothing
        got = t3_bench.measure(serial + "\n" + broken.replace("103.5", "99.5")[:-20],
                               self.EVENT, self.CONF)
        self.assertEqual(got["figure_lines_unread"], 0)
        self.assertNotIn("error", got)
        # with debug logging off, vtium logs no frame-times line: a note
        got = t3_bench.measure("", self.EVENT, ["no-blink", "render-timer=log"])
        self.assertNotIn("error", got)
        self.assertEqual(got["note"], "debug is off for this variant, so vtium logs no "
                                      "frame-times line")

    def test_a_window_without_keys_fails(self):
        # The screen's name chooses the key-echo figures, so a window that
        # leaves out keys= fails instead of reading as another benchmark's.
        got = t3_bench.measure(self.serial(), self.EVENT.replace(" keys=54", ""), self.CONF)
        self.assertEqual(got["error"], "the key-echo screen reported no keys= count, so the "
                                       "check cannot tell how many keys were typed")
        self.assertEqual(t3_keyecho.CASE, t3_bench.KEY_ECHO)

    def test_the_minspec_variant_runs_the_check_with_debug_logging(self):
        v = t3_scenario.VARIANTS["2d-potato-min"]
        self.assertEqual(v["checks"], [t3_keyecho.CASE])
        self.assertEqual(v["conf_extra"], ["debug"])
        self.assertEqual(t3_heads.conf_lines(v), ["no-blink", "render-timer=log", "debug"])
        self.assertTrue(t3_heads.guest_conf(v).endswith("render-timer=log\ndebug\n"))
        self.assertIn(t3_keyecho.CASE, t3_scenario.CHECK_RUNS)
        self.assertIn(t3_keyecho.CASE, t3_evaluate.NO_BASELINE)
        self.assertEqual(t3_scenario.variant_cases("2d-potato-min")[-1], t3_keyecho.CASE)
        self.assertEqual(t3_evaluate.describe(t3_keyecho.CASE),
                         (t3_keyecho.CHECKS[t3_keyecho.CASE], None))
        # the other variants of the minimal configuration keep it as it is
        self.assertNotIn("debug", t3_heads.conf_lines(t3_scenario.VARIANTS["builtin-font"]))
        # make tier3-minimal runs the variant
        with open(os.path.join(t3_common.ROOT, "Makefile")) as f:
            minimal = re.search(r"^tier3-minimal:.*\n\t(.*)", f.read(), re.M).group(1)
        self.assertIn("2d-potato-min", re.split(r"[\s,()]+", minimal))

    def test_the_keys_are_typable_and_the_script_reads_that_many(self):
        for ch in t3_keyecho.KEYS:
            t3_qemu.char_qcodes(ch)
        self.assertNotIn("\n", t3_keyecho.KEYS)
        with open(os.path.join(t3_common.GUEST, "screens", t3_keyecho.CASE + ".sh")) as f:
            script = f.read()
        self.assertIn("keys=%d\n" % len(t3_keyecho.KEYS), script)
        self.assertIn("stty raw -echo\n", script)
        self.assertIn('echo "T3-KEYS key-echo" > "$out"', script)

    def test_the_check_types_the_keys_and_judges_the_figures(self):
        # A stand-in VM: it answers the events the script reports and keeps
        # what the driver typed; the serial log holds the figures.
        with tempfile.TemporaryDirectory() as d:
            serial = os.path.join(d, "serial.log")
            with open(serial, "w") as f:
                f.write(self.serial() + "\n")
            events = os.path.join(d, "events.log")
            with open(events, "w") as f:
                f.write("T3-KEYS key-echo\n" + self.EVENT + "\nT3-DONE key-echo\n")
            typed = []
            vm = mock.Mock(serial=serial, events=events)
            vm.type.side_effect = typed.append
            img = t3img.Image(2, 1, b"\1" * 6)
            v = dict(t3_scenario.VARIANTS["2d-potato-min"])
            for figures, want in ((self.serial(), None),
                                  (figures_line(101.0, 3), "gives a key echo")):
                with self.subTest(want=want):
                    with open(serial, "w") as f:
                        f.write(figures + "\n")
                    typed.clear()
                    caps, errors = {}, {}
                    with mock.patch.object(t3_keyecho, "wait_stable", return_value=img):
                        t3_keyecho.check_key_echo(v, vm, d, caps, errors, LOG)
                    self.assertEqual(typed, ["t3 key-echo\n", t3_keyecho.KEYS])
                    if want:
                        self.assertIn(want, errors[t3_keyecho.CASE])
                        self.assertNotIn(t3_keyecho.CASE, caps)
                    else:
                        self.assertEqual(errors, {})
                        self.assertEqual(caps, {t3_keyecho.CASE: os.path.join(d, "key-echo.ppm")})
            # the figures go into the variant's records with the benchmarks'
            with open(serial, "w") as f:
                f.write(self.serial() + "\n")
            got = t3_scenario.bench_figures(vm, {t3_keyecho.CASE: "x"}, self.CONF, images=False)
            self.assertEqual(got[t3_keyecho.CASE]["key_to_present_us_max"], 9000)


class SandboxOffTest(unittest.TestCase):
    """The sandbox-off check (t3_images.py) and its variant,
    sandbox-off-640x480, without a guest."""

    VARIANT = "sandbox-off-640x480"
    # Each helper's line as vtium logs it on the serial console, with the
    # kernel's stamp before it and the rest of the line after its first
    # sentence.
    FONT = ("[   9.120000] vtium[505]: The font helper runs without its seccomp filters and "
            "its landlock domain, because the setting helper-sandbox=off turns them off. "
            "A font that took over the font helper could open network connections and change "
            "any file that the font helper's account may change.")
    IMAGE = ("[  11.480000] vtium[505]: The image helper runs without its seccomp filter, and "
             "its workers without their landlock domains, because the setting "
             "helper-sandbox=off turns them off. An image that took over the image helper could "
             "open network connections and change any file that the image helper's account may "
             "change.")

    def test_the_verdict_wants_each_helpers_line_once(self):
        other = "[  10.000000] getty[400]: login: "
        self.assertIsNone(t3_images.sandbox_off_verdict("\n".join([self.FONT, other, self.IMAGE])))
        for serial, want in (
                ("\n".join([self.FONT, other]), "the image helper's line is in the log 0 times"),
                ("\n".join([self.FONT, self.IMAGE, self.FONT]),
                 "the font helper's line is in the log 2 times"),
                (other, "the font helper's line is in the log 0 times; "
                        "the image helper's line is in the log 0 times")):
            with self.subTest(want=want):
                self.assertEqual(t3_images.sandbox_off_verdict(serial), want)

    def test_the_variant_runs_img_png_then_the_check_with_the_sandbox_off(self):
        v = t3_scenario.VARIANTS[self.VARIANT]
        self.assertEqual(t3_scenario.variant_cases(self.VARIANT),
                         ["img-png", t3_images.SANDBOX_OFF])
        self.assertIn("helper-sandbox = off", t3_heads.conf_lines(v))
        self.assertIn("font-name=dejavu-mono", t3_heads.conf_lines(v))
        self.assertIn("\nhelper-sandbox = off\n", t3_heads.guest_conf(v))
        self.assertEqual(v["deferred_frits"], ["dejavu-mono.vtfrit"])
        self.assertEqual(v["tree_features"], ["images"])
        self.assertEqual(v["verdict"], "capture")
        self.assertIn(t3_images.SANDBOX_OFF, t3_scenario.CHECK_RUNS)
        self.assertIn(t3_images.SANDBOX_OFF, t3_evaluate.NO_BASELINE)
        self.assertEqual(t3_evaluate.describe(t3_images.SANDBOX_OFF),
                         (t3_images.CHECKS[t3_images.SANDBOX_OFF], None))
        # the variant runs only when named
        self.assertNotIn(self.VARIANT, t3_scenario.DEFAULT_VARIANTS)

    def test_the_check_waits_for_each_line_and_judges_the_log(self):
        # A stand-in VM whose serial log the test writes; the check waits
        # for each helper's line, then reads the whole log.
        with tempfile.TemporaryDirectory() as d:
            serial = os.path.join(d, "serial.log")
            vm = mock.Mock(serial=serial)
            img = t3img.Image(2, 1, b"\1" * 6)
            v = t3_scenario.VARIANTS[self.VARIANT]
            for text, want in (("\n".join([self.FONT, self.IMAGE]), None),
                               ("\n".join([self.FONT, self.IMAGE, self.IMAGE]),
                                "the image helper's line is in the log 2 times")):
                with self.subTest(want=want):
                    with open(serial, "w") as f:
                        f.write(text + "\n")
                    vm.wait_serial.reset_mock()
                    caps, errors = {}, {}
                    with mock.patch.object(t3_images, "wait_stable", return_value=img):
                        t3_images.check_sandbox_off(v, vm, d, caps, errors, LOG)
                    self.assertEqual([c.args[0] for c in vm.wait_serial.call_args_list],
                                     list(t3_images.SANDBOX_OFF_LINES.values()))
                    if want:
                        self.assertEqual(errors, {t3_images.SANDBOX_OFF: want})
                        self.assertEqual(caps, {})
                    else:
                        self.assertEqual(errors, {})
                        self.assertEqual(caps, {t3_images.SANDBOX_OFF:
                                                os.path.join(d, "sandbox-off.ppm")})
            # a helper whose line never comes fails the case with the wait's error
            vm.wait_serial.side_effect = RuntimeError("timed out waiting for the line")
            caps, errors = {}, {}
            t3_images.check_sandbox_off(v, vm, d, caps, errors, LOG)
            self.assertEqual(errors, {t3_images.SANDBOX_OFF: "timed out waiting for the line"})
            self.assertEqual(caps, {})


class RootChecksTest(unittest.TestCase):
    """The driver of ADR-1400 D4's checks (t3_rootchecks.py), without a
    guest."""

    def test_answers_are_taken_after_libseat_log(self):
        # libseat writes its log line to the event port with no newline
        # before the probe's answer, so an answer can start mid-line.
        with tempfile.TemporaryDirectory() as d:
            events = os.path.join(d, "events.log")
            with open(events, "w") as f:
                f.write("ROOTCHECKS-BEGIN\n"
                        "ROOTCHECK 0 kernel: 7.2.11\n"
                        "00:00:00.085 \x1b[1;34m ROOTCHECK 3-built VT after the seat closed: kd=KD_TEXT\n"
                        "a line of libseat's alone\n")
            self.assertEqual(t3_rootchecks.answers(events),
                             ["ROOTCHECK 0 kernel: 7.2.11",
                              "ROOTCHECK 3-built VT after the seat closed: kd=KD_TEXT"])

    def test_disc_holds_the_script_the_probe_and_vtium_pam(self):
        with tempfile.TemporaryDirectory() as d:
            probe = os.path.join(d, "t3-probe")
            with open(probe, "w") as f:
                f.write("probe")
            disc = os.path.join(d, "disc")
            t3_rootchecks.stage(probe, disc)
            self.assertEqual(sorted(os.listdir(disc)), ["setup", "t3-probe", "vtium.pam"])
            with open(os.path.join(disc, "setup")) as f:
                self.assertIn("ROOTCHECKS-END", f.read())
            with open(os.path.join(disc, "vtium.pam")) as f:
                self.assertIn("pam_systemd.so class=greeter", f.read())

    def test_disc_carries_a_libseat_with_builtin_when_given(self):
        with tempfile.TemporaryDirectory() as d:
            probe = os.path.join(d, "t3-probe")
            lib = os.path.join(d, "libseat.so.1")
            for path in (probe, lib):
                with open(path, "w") as f:
                    f.write("x")
            disc = os.path.join(d, "disc")
            t3_rootchecks.stage(probe, disc, (lib, "seatd 0.9.3"))
            self.assertEqual(sorted(os.listdir(os.path.join(disc, "builtin"))),
                             ["VERSION", "libseat.so.1"])
            with open(os.path.join(disc, "builtin", "VERSION")) as f:
                self.assertEqual(f.read(), "seatd 0.9.3\n")


class ScrollTimingTest(unittest.TestCase):
    """The driver of the scroll timing tool's run (t3_scrolltiming.py),
    without a guest."""

    def test_rows_are_taken_after_their_prefix(self):
        with tempfile.TemporaryDirectory() as d:
            events = os.path.join(d, "events.log")
            with open(events, "w") as f:
                f.write("SCROLLTIMING-BEGIN\n"
                        "SCROLLTIMING-ROW # kernel\t7.2.11\r\n"
                        "a line of the kernel's SCROLLTIMING-ROW way\tsize\n"
                        "SCROLLTIMING-EXIT 0\n")
            self.assertEqual(t3_scrolltiming.rows(events, "SCROLLTIMING-ROW "),
                             ["# kernel\t7.2.11", "way\tsize"])
            self.assertEqual(t3_scrolltiming.rows(events, "SCROLLTIMING-EXIT "), ["0"])

    def test_disc_holds_the_script_the_tool_and_its_arguments(self):
        with tempfile.TemporaryDirectory() as d:
            tool = os.path.join(d, "scroll-timing")
            with open(tool, "w") as f:
                f.write("tool")
            disc = os.path.join(d, "disc")
            t3_scrolltiming.stage(tool, disc, ["--sizes", "1366x768", "--frames", "60"])
            self.assertEqual(sorted(os.listdir(disc)), ["args", "scroll-timing", "setup"])
            with open(os.path.join(disc, "args")) as f:
                self.assertEqual(f.read(), "--sizes\n1366x768\n--frames\n60\n")
            with open(os.path.join(disc, "setup")) as f:
                self.assertIn("SCROLLTIMING-END", f.read())

    def test_the_guest_is_the_minspec_machine_with_the_size_as_its_edid(self):
        self.assertEqual((t3_scrolltiming.CPUS, t3_scrolltiming.MEMORY_MB), (1, 512))
        self.assertEqual(t3_scrolltiming.device((1366, 768)),
                         "virtio-vga,xres=1366,yres=768,edid=on,max_hostmem=1G")

    def test_each_size_boots_the_minspec_machine(self):
        # run_size hands the machine's vCPUs, memory and device to Qemu. The
        # stand-in for Qemu records what it was given and stops the run
        # there, before any guest would boot.
        given = []

        class Stop(Exception):
            pass

        def qemu(workdir, disks, device, log, **kw):
            given.append((device, kw.get("cpus"), kw.get("memory_mb")))
            raise Stop()

        with tempfile.TemporaryDirectory() as d, \
                mock.patch.object(t3_scrolltiming, "WORK", d), \
                mock.patch.object(t3_scrolltiming, "Qemu", qemu), \
                mock.patch.object(t3_scrolltiming, "make_iso"), \
                mock.patch.object(t3_scrolltiming.subprocess, "run"):
            tool = os.path.join(d, "scroll-timing")
            with open(tool, "w") as f:
                f.write("tool")
            with self.assertRaises(Stop):
                t3_scrolltiming.run_size(tool, (1366, 768), [], lambda *a: None)
        self.assertEqual(given, [("virtio-vga,xres=1366,yres=768,edid=on,max_hostmem=1G",
                                  1, 512)])


class FontSourcesTest(unittest.TestCase):
    """The case of the built-in look default (t3_fonts, ADR-1204 D16): its
    variants, the sources' glyphs it reads, and its verdict on which font
    drew each probe."""

    def test_the_variants(self):
        # One variant for each console and height, and the variant without
        # the catalog's cullet-mono set, on the minspec machine, each with
        # no font named, logging in and running the check alone, which no
        # baseline judges, in make tier3-minimal. The minspec console draws
        # Terminus; vtium built with features chooses Cullet Mono, draws it
        # from 24 pixels, and at 16 misses its min-cell and draws Terminus,
        # with or without the catalog's set.
        potato = t3_scenario.VARIANTS["2d-potato-min"]
        with open(os.path.join(t3_common.ROOT, "Makefile")) as f:
            minimal = re.search(r"^tier3-minimal:.*\n\t(.*)", f.read(), re.M).group(1)
        terminus, cullet = t3_fonts.TERMINUS, t3_fonts.CULLET_MONO
        named = [("default-font-%d" % size, terminus, terminus, size) for size in t3_fonts.SIZES]
        named += [("cullet-mono-16", cullet, terminus, 16), ("cullet-mono-24", cullet, cullet, 24),
                  ("cullet-mono-40", cullet, cullet, 40), (t3_fonts.REMOVED, cullet, terminus, 16)]
        self.assertEqual(sorted(n for n, *_ in named), sorted(t3_fonts.variants()))
        for name, chose, frit, size in named:
            with self.subTest(name):
                v = t3_scenario.VARIANTS[name]
                for key in ("device", "cpus", "memory_mb", "renderer", "images"):
                    self.assertEqual(v[key], potato[key], (name, key))
                self.assertEqual(t3_scenario.variant_cases(name), [t3_fonts.CASE])
                self.assertIn(name, minimal.split())
                with open(os.path.join(t3_common.GUEST, v["conf"])) as f:
                    conf = [line.strip() for line in f if not line.startswith("#")]
                # the top level names no font; a variant whose probes Cullet
                # Mono draws has the look that names the reference set, which
                # no display group draws at the start
                top = conf[:next((i for i, line in enumerate(conf) if line.startswith("[")),
                                 len(conf))]
                self.assertIn("display-dpi=72", top)
                self.assertIn("font-size=%d" % size, top)
                self.assertEqual([line for line in top if line.startswith("font-name")], [])
                sections = [line for line in conf[len(top):] if line]
                looks = sections[sections.index("[look %s]" % t3_fonts.REFERENCE_LOOK):] \
                    if frit == cullet else sections
                self.assertEqual(looks, ["[look %s]" % t3_fonts.REFERENCE_LOOK,
                                         "font-name=%s" % t3_fonts.REFERENCE]
                                 if frit == cullet else [])
                # vtium and vtium-config read a file's sections only after
                # its version line, and vtium lays a look a program tries
                # into the file's own display group: vtium's built-in flow,
                # written out
                self.assertEqual("version = 1" in top, bool(looks))
                if looks:
                    with open(os.path.join(t3_common.ROOT, "crates", "vtium-settings",
                                           "templates", "heads.conf")) as f:
                        flow = [line.strip() for line in f
                                if line.strip() and not line.startswith("#")]
                    self.assertEqual(sections[:-len(looks)], flow[flow.index("[display-group console]"):])
                self.assertNotIn("conf_extra", v)
                self.assertEqual((v["chose"], v["frit"], v["size"]), (chose, frit, size))
                # the full console misses Cullet Mono's min-cell at 16
                self.assertEqual(v.get("min_cell_miss", False),
                                 name in ("cullet-mono-16", t3_fonts.REMOVED))
                # one guest names a kbd font in vconsole.conf, which vtium
                # does not read
                self.assertEqual(v.get("vconsole_font"),
                                 t3_fonts.VCONSOLE_FONT if name == t3_fonts.VCONSOLE else None)
                if name.startswith("default-font-"):
                    self.assertNotIn("features", v)
                    self.assertFalse(v.get("color_emoji", False))
                    self.assertEqual(t3_batch.default_sets(v), ["terminus"])
                    continue
                self.assertEqual(v["features"], "bidi,gpu,images")
                self.assertTrue(v["color_emoji"])
                self.assertEqual(t3_batch.default_sets(v), ["cullet-mono", "terminus"])
                self.assertEqual(v.get("removed_frits"),
                                 ["cullet-mono"] if name == t3_fonts.REMOVED else None)
                # the reference set only where Cullet Mono draws the text
                if frit == cullet:
                    self.assertEqual(v["deferred_frits"], ["cullet-alone.vtfrit"])
                    self.assertTrue(os.path.isfile(os.path.join(
                        t3_common.GUEST, "frits", "cullet-alone.vtfrit")))
                else:
                    self.assertNotIn("deferred_frits", v)
        self.assertIn(t3_fonts.CASE, t3_evaluate.NO_BASELINE)
        self.assertEqual(t3_evaluate.describe(t3_fonts.CASE),
                         (t3_fonts.CHECKS[t3_fonts.CASE], None))
        self.assertIs(t3_scenario.CHECK_RUNS[t3_fonts.CASE], t3_fonts.run)

    def test_the_probe_screen_prints_each_probe_at_its_column(self):
        out = subprocess.run(["bash", os.path.join(t3_common.GUEST, "screens", "font-probe.sh")],
                             capture_output=True, check=True).stdout.decode()
        row = out.split("\n")[t3_fonts.PROBE_ROW]
        found, column = {}, 0
        for c in row:
            if c != " ":
                found[c] = column
            column += 2 if c in t3_fonts.WIDE else 1
        self.assertEqual(found, t3_fonts.COLUMNS)

    BDF = ("STARTFONT 2.1\nCHARS 2\nSTARTCHAR a\nENCODING 103\nBBX 3 2 0 0\nBITMAP\n"
           "A0\n40\nENDCHAR\nSTARTCHAR b\nENCODING 104\nBBX 10 1 0 0\nBITMAP\n8040\n"
           "ENDCHAR\nENDFONT\n")

    def test_bdf_and_hex_glyphs_are_read(self):
        self.assertEqual(t3_fonts.parse_bdf(self.BDF, {103, 104}),
                         {103: (3, 2, {(0, 0), (2, 0), (1, 1)}), 104: (10, 1, {(0, 0), (9, 0)})})
        self.assertEqual(t3_fonts.parse_bdf(self.BDF, {104}), {104: (10, 1, {(0, 0), (9, 0)})})
        narrow = "0067:" + "80" + "00" * 14 + "01"
        wide = "020000:" + "8001" + "0000" * 15
        got = t3_fonts.parse_hex([narrow, wide, "0041:" + "00" * 16], {0x67, 0x20000})
        self.assertEqual(got, {0x67: (8, 16, {(0, 0), (7, 15)}),
                               0x20000: (16, 16, {(0, 0), (15, 0)})})

    def test_a_hollow_box_is_told_from_a_filled_one(self):
        frame = {(x, y) for x in range(2, 8) for y in range(3, 12)
                 if x in (2, 7) or y in (3, 11)}
        thick = {(x, y) for x in range(10) for y in range(14)
                 if x < 2 or x > 7 or y < 2 or y > 11}
        self.assertTrue(t3_fonts.hollow_box(frame))
        self.assertTrue(t3_fonts.hollow_box(thick))
        self.assertFalse(t3_fonts.hollow_box({(x, y) for x in range(4) for y in range(4)}))
        self.assertFalse(t3_fonts.hollow_box(frame - {(2, 5)}))
        # a box open at the top has no hollow inside
        self.assertFalse(t3_fonts.hollow_box({(x, y) for x, y in thick if y > 1}))
        self.assertFalse(t3_fonts.hollow_box(set()))

    # Glyphs of made-up sources, each a different shape: a probe's ink is
    # told apart by its shape alone.
    @staticmethod
    def glyph(width, height, seed):
        return (width, height, {(x, y) for x in range(width) for y in range(height)
                                if (x * 7 + y * 3 + seed) % 5 == 0})

    def sources(self):
        out = {}
        for char in t3_fonts.COLUMNS:
            code = ord(char)
            entry = {"Terminus %d px" % s: self.glyph(s // 2, s, code + s)
                     for s in t3_fonts.TERMINUS_STRIKES}
            entry["Unifont"] = self.glyph(16 if char in t3_fonts.WIDE else 8, 16, code)
            if char in t3_fonts.WIDE:
                entry = {"Unifont": entry["Unifont"]}
            out[code] = entry
        return out

    @staticmethod
    def screen(cell):
        width, height = 30 * cell[0], 3 * cell[1]
        return t3img.Image(width, height, bytearray(b"\x10\x10\x10" * width * height))

    @staticmethod
    def paint(img, char, cell, on, color=b"\xe8\xe8\xe8", k=1, at=(0, 0)):
        x0, y0, _, _ = t3_fonts.probe_box(char, cell)
        for x, y in on:
            for i in range(k):
                for j in range(k):
                    p = ((y0 + at[1] + y * k + j) * img.width + x0 + at[0] + x * k + i) * 3
                    img.data[p:p + 3] = color

    def terminus_screen(self, size, cell, glyphs, strike=None, grid=(0, 0),
                        color_emoji=False):
        """The probes as the look default draws them with Terminus, in a
        grid that starts `grid` pixels right of and below the display's top
        left corner: the emoji in color where `color_emoji` holds, else
        from Unifont, the Nerd Fonts icon from Cullet Mono in 1 bit, and the
        Font Logos icon as a hollow box."""
        img = self.screen(cell)
        strike = strike or max(s for s in t3_fonts.TERMINUS_STRIKES if s <= size)
        for char in (t3_fonts.LETTER, t3_fonts.POWERLINE):
            self.paint(img, char, cell, glyphs[ord(char)]["Terminus %d px" % strike][2],
                       at=(grid[0], grid[1] + (size - strike) // 2))
        for char in (t3_fonts.HAN, t3_fonts.PLANE2, t3_fonts.EMOJI):
            if char == t3_fonts.EMOJI and color_emoji:
                self.paint(img, char, cell, {(x, 3) for x in range(10)}, color=b"\xf0\xc0\x10",
                           at=grid)
                continue
            self.paint(img, char, cell, glyphs[ord(char)]["Unifont"][2], k=size // 16, at=grid)
        self.paint(img, t3_fonts.ICON, cell, self.icon(cell), at=grid)
        self.paint(img, t3_fonts.LOGO, cell, self.box(cell), at=grid)
        return img

    @staticmethod
    def icon(cell):
        """An icon of Cullet Mono's in a cell of `cell`, as the helper draws
        it in 1 bit: a shape no bitmap source of `sources` has."""
        return {(x, y) for x in range(1, cell[0] - 1) for y in range(2, cell[1] - 2)
                if (x + 2 * y) % 3 == 0}

    @staticmethod
    def box(cell):
        """A hollow box in a cell of `cell`, its sides two pixels thick and
        its top and bottom one."""
        return {(x, y) for x in range(1, cell[0] - 1) for y in range(2, cell[1] - 2)
                if x < 3 or x > cell[0] - 4 or y in (2, cell[1] - 3)}

    def test_terminus_is_judged_by_the_sources_glyphs(self):
        glyphs = self.sources()
        for size, cell in ((16, (8, 16)), (24, (12, 24)), (40, (20, 40))):
            img = self.terminus_screen(size, cell, glyphs)
            found, faults = t3_fonts.judge_terminus(img, cell, size, glyphs)
            self.assertEqual(faults, [], size)
            strike = "Terminus %d px" % min(size, 32)
            unifont = "Unifont x2" if size == 40 else "Unifont"
            self.assertEqual(found, {t3_fonts.LETTER: [strike], t3_fonts.POWERLINE: [strike],
                                     t3_fonts.HAN: [unifont], t3_fonts.PLANE2: [unifont],
                                     t3_fonts.EMOJI: [unifont], t3_fonts.ICON: ["Cullet Mono"],
                                     t3_fonts.LOGO: ["a hollow box"]})
        # a grid that vtium centres on the display, as 1366 pixels hold 170
        # cells of 8 with 6 left over, and 768 pixels 19 rows of 40 with 8
        for size, cell, grid in ((16, (8, 16), (3, 0)), (40, (20, 40), (3, 4))):
            img = self.terminus_screen(size, cell, glyphs, grid=grid)
            self.assertEqual(t3_fonts.judge_terminus(img, cell, size, glyphs, grid)[1], [], size)
        # the next smaller strike in a 24-pixel cell
        img = self.terminus_screen(24, (12, 24), glyphs, strike=22)
        _, faults = t3_fonts.judge_terminus(img, (12, 24), 24, glyphs)
        self.assertEqual(len(faults), 2)
        self.assertIn("the letter g matches Terminus 22 px, not Terminus 24 px alone", faults)
        # a letter whose shape two sources share names no one source
        same = self.sources()
        same[ord(t3_fonts.LETTER)]["Unifont"] = same[ord(t3_fonts.LETTER)]["Terminus 16 px"]
        img = self.terminus_screen(16, (8, 16), same)
        _, faults = t3_fonts.judge_terminus(img, (8, 16), 16, same)
        self.assertEqual(faults, ["the letter g matches Terminus 16 px and Unifont, not "
                                  "Terminus 16 px alone"])
        # Unifont at 1x where 2x fits
        img = self.terminus_screen(40, (20, 40), glyphs)
        x0, y0, w, h = t3_fonts.probe_box(t3_fonts.HAN, (20, 40))
        for y in range(y0, y0 + h):
            img.data[(y * img.width + x0) * 3:(y * img.width + x0 + w) * 3] = b"\x10" * 3 * w
        self.paint(img, t3_fonts.HAN, (20, 40), glyphs[ord(t3_fonts.HAN)]["Unifont"][2])
        _, faults = t3_fonts.judge_terminus(img, (20, 40), 40, glyphs)
        self.assertEqual(faults, ["the Han character U+4E2D matches Unifont, not Unifont x2 "
                                  "alone"])
        # an emoji in two colors is not drawn in 1 bit, and a Font Logos
        # icon drawn from a font is no hollow box
        img = self.terminus_screen(16, (8, 16), glyphs)
        on = sorted(glyphs[ord(t3_fonts.EMOJI)]["Unifont"][2])
        self.paint(img, t3_fonts.EMOJI, (8, 16), on[:1], color=b"\xff\x00\x00")
        self.paint(img, t3_fonts.LOGO, (8, 16), {(4, 8)})
        _, faults = t3_fonts.judge_terminus(img, (8, 16), 16, glyphs)
        self.assertEqual(faults, ["the emoji U+1F600 is drawn in 2 colors, not in 1 bit",
                                  "the Font Logos icon U+F303 is not a hollow box"])

    def icon_screen(self, glyphs, shape, color=b"\xe8\xe8\xe8"):
        """terminus_screen at 16 pixels with the Nerd Fonts icon drawn as
        `shape` in `color` in place of Cullet Mono's."""
        img = self.terminus_screen(16, (8, 16), glyphs)
        self.paint(img, t3_fonts.ICON, (8, 16), {(x, y) for x in range(8) for y in range(16)},
                   color=b"\x10\x10\x10")
        self.paint(img, t3_fonts.ICON, (8, 16), shape, color=color)
        return img

    def test_the_nerd_fonts_icon_behind_terminus_is_cullet_mono_s_in_one_bit(self):
        # Where Terminus draws the text, the look's Cullet Mono icons draw
        # the Nerd Fonts icon in 1 bit (ADR-1204 D16).
        glyphs = self.sources()
        cell = (8, 16)
        judge = t3_fonts.judge_terminus
        # the old expectation, the set terminus with no icon source, drew a
        # hollow box, which now fails
        img = self.icon_screen(glyphs, self.box(cell))
        found, faults = judge(img, cell, 16, glyphs)
        self.assertEqual(found[t3_fonts.ICON], [])
        self.assertEqual(faults, ["the Nerd Fonts icon U+F121 is a hollow box, not Cullet "
                                  "Mono's icon"])
        img = self.icon_screen(glyphs, set())
        self.assertEqual(judge(img, cell, 16, glyphs)[1],
                         ["the Nerd Fonts icon U+F121 is blank, not Cullet Mono's icon"])
        # a bitmap source's glyph is not Cullet Mono's
        img = self.icon_screen(glyphs, glyphs[ord(t3_fonts.ICON)]["Unifont"][2])
        self.assertEqual(judge(img, cell, 16, glyphs)[1],
                         ["the Nerd Fonts icon U+F121 matches Unifont, not Cullet Mono's icon"])
        # an icon drawn with shades of its color, as an outline font is
        # drawn behind an outline text font, is not in 1 bit
        img = self.icon_screen(glyphs, self.icon(cell))
        self.paint(img, t3_fonts.ICON, cell, {(1, 2)}, color=b"\x80\x80\x80")
        self.assertEqual(judge(img, cell, 16, glyphs)[1],
                         ["the Nerd Fonts icon U+F121 is drawn in 2 colors, not in 1 bit"])

    def test_the_emoji_behind_terminus_is_in_color_where_noto_is_active(self):
        # The full console's guests list Noto Color Emoji in their batch,
        # so the look's emoji layer draws it in color behind Terminus.
        glyphs = self.sources()
        cell = (8, 16)
        img = self.terminus_screen(16, cell, glyphs, color_emoji=True)
        found, faults = t3_fonts.judge_terminus(img, cell, 16, glyphs, color_emoji=True)
        self.assertEqual(faults, [])
        self.assertEqual(found[t3_fonts.EMOJI], ["Noto Color Emoji"])
        # Unifont's emoji in 1 bit, as the set terminus drew it, fails there
        img = self.terminus_screen(16, cell, glyphs)
        found, faults = t3_fonts.judge_terminus(img, cell, 16, glyphs, color_emoji=True)
        self.assertEqual(found[t3_fonts.EMOJI], ["Unifont"])
        self.assertEqual(faults, ["the emoji U+1F600 holds no color, so Noto Color Emoji did "
                                  "not draw it"])

    def test_the_probes_are_judged_from_the_grid_s_origin(self):
        glyphs = self.sources()
        # 1366x768 in 8x18 cells leaves 6 spare columns and 12 spare lines:
        # with smooth scrolling off, the grid starts at 3,6
        cell, origin = (8, 18), (3, 6)
        img = self.terminus_screen(16, cell, glyphs, grid=origin)
        img = t3img.Image(img.width, img.height + 18, img.data + b"\x10\x10\x10" * img.width * 18)
        self.assertEqual(t3_fonts.judge_terminus(img, cell, 16, glyphs, origin)[1], [])
        # the same probes drawn with the spare lines all above the grid, as
        # with smooth scrolling on, stand 6 lines below their cells
        img = self.terminus_screen(16, cell, glyphs, grid=(3, 12))
        img = t3img.Image(img.width, img.height + 18, img.data + b"\x10\x10\x10" * img.width * 18)
        _, faults = t3_fonts.judge_terminus(img, cell, 16, glyphs, origin)
        self.assertIn("the letter g has ink outside its cells", faults)
        # the origin comes from the variant's display and configuration
        variant = t3_fonts.variants()["default-font-40"]
        self.assertEqual(t3_fonts.grid_origin(variant, (20, 40)), (3, 4))
        self.assertEqual(t3_fonts.grid_origin(variant, (12, 24)), (5, 0))

    def cullet_screens(self, cell, glyphs):
        """A capture of cullet-mono and the reference's, as Cullet Mono,
        Noto Color Emoji and Unifont would draw them."""
        img, reference = self.screen(cell), self.screen(cell)
        for char in (t3_fonts.LETTER, t3_fonts.ICON):
            shape = {(x, y) for x in range(1, cell[0] - 1) for y in range(2, cell[1] - 2)
                     if (x + y + ord(char)) % 3 == 0}
            for shot in (img, reference):
                self.paint(shot, char, cell, shape, color=b"\x80\x80\x80")
        self.paint(img, t3_fonts.EMOJI, cell, {(x, 3) for x in range(10)}, color=b"\xf0\xc0\x10")
        self.paint(img, t3_fonts.HAN, cell, glyphs[ord(t3_fonts.HAN)]["Unifont"][2],
                   k=cell[1] // 16)
        for shot in (img, reference):
            self.paint(shot, t3_fonts.LOGO, cell, self.box(cell))
        return img, reference

    def test_cullet_mono_is_judged_against_cullet_mono_alone(self):
        glyphs = self.sources()
        cell = (8, 16)
        img, reference = self.cullet_screens(cell, glyphs)
        found, faults = t3_fonts.judge_cullet(img, reference, cell, 16, glyphs)
        self.assertEqual(faults, [])
        self.assertEqual(found, {t3_fonts.LETTER: ["Cullet Mono"], t3_fonts.ICON: ["Cullet Mono"],
                                 t3_fonts.EMOJI: ["Noto Color Emoji"],
                                 t3_fonts.HAN: ["Unifont"], t3_fonts.LOGO: ["a hollow box"]})
        # a letter that the reference draws otherwise
        img, reference = self.cullet_screens(cell, glyphs)
        self.paint(reference, t3_fonts.LETTER, cell, {(0, 0)})
        _, faults = t3_fonts.judge_cullet(img, reference, cell, 16, glyphs)
        self.assertEqual(faults, ["the letter g differs from Cullet Mono's own glyph in "
                                  "cullet-alone"])
        # a letter that both captures draw from a bitmap source, as when
        # the console cannot read Cullet Mono and both draw from the
        # built-in font, whose 8x16 strike is Terminus's: the two captures
        # are the same, and the letter has the bitmap source's shape
        for source in ("Terminus 16 px", "Unifont"):
            img, reference = self.cullet_screens(cell, glyphs)
            x0, y0, w, h = t3_fonts.probe_box(t3_fonts.LETTER, cell)
            for shot in (img, reference):
                for y in range(y0, y0 + h):
                    shot.data[(y * shot.width + x0) * 3:(y * shot.width + x0 + w) * 3] = b"\x10" * 3 * w
                self.paint(shot, t3_fonts.LETTER, cell, glyphs[ord(t3_fonts.LETTER)][source][2])
            _, faults = t3_fonts.judge_cullet(img, reference, cell, 16, glyphs)
            self.assertEqual(faults, ["the letter g matches %s, not Cullet Mono's glyph" % source])
        # an icon drawn as a hollow box, an emoji in grey and a Font Logos
        # icon drawn as a glyph
        img, reference = self.cullet_screens(cell, glyphs)
        for shot in (img, reference):
            self.paint(shot, t3_fonts.ICON, cell, {(x, y) for x in range(8) for y in range(16)},
                       color=b"\x10\x10\x10")
            self.paint(shot, t3_fonts.ICON, cell, {(x, y) for x in (1, 6) for y in range(2, 14)}
                       | {(x, y) for x in range(1, 7) for y in (2, 13)})
        self.paint(img, t3_fonts.EMOJI, cell, {(x, 3) for x in range(10)}, color=b"\xa0\xa0\xa0")
        self.paint(img, t3_fonts.LOGO, cell, {(4, 8)})
        _, faults = t3_fonts.judge_cullet(img, reference, cell, 16, glyphs)
        self.assertEqual(faults, ["the Nerd Fonts icon U+F121 is a hollow box, not Cullet "
                                  "Mono's glyph",
                                  "the emoji U+1F600 holds no color, so Noto Color Emoji did "
                                  "not draw it",
                                  "the Font Logos icon U+F303 is not a hollow box"])

    def test_cullet_mono_in_a_cell_under_its_min_cell_fails(self):
        # The look draws Cullet Mono only in a cell of at least 8x16, where
        # Unifont's 8-pixel glyphs fit (ADR-1204 D16). The old expectation,
        # Cullet Mono in its 7x16 cell at 16 pixels with Han as a hollow
        # box, fails now.
        glyphs = self.sources()
        cell = (7, 16)
        img, reference = self.cullet_screens(cell, glyphs)
        wide = (2 * cell[0], cell[1])
        # clear the probe and the columns Unifont's 16-pixel glyph spilled
        # past it, then draw the box
        x0, y0, w, h = t3_fonts.probe_box(t3_fonts.HAN, cell)
        w += cell[0]
        for y in range(y0, y0 + h):
            img.data[(y * img.width + x0) * 3:(y * img.width + x0 + w) * 3] = b"\x10" * 3 * w
        self.paint(img, t3_fonts.HAN, cell, self.box(wide))
        found, faults = t3_fonts.judge_cullet(img, reference, cell, 16, glyphs)
        self.assertEqual(found[t3_fonts.HAN], [])
        self.assertEqual(faults, ["Cullet Mono draws in a 7x16 cell, under its min-cell 8x16",
                                  "the Han character U+4E2D matches no source's glyph, not "
                                  "Unifont alone"])

    class FakeVm:
        """The parts of a VM the check reads: the console log, the event
        port, and the keys typed. vtium logs the countdown of a live trial
        when `shown`, which the check waits for in the serial log."""

        def __init__(self, d, cell, events=(), logged="", shown=True):
            self.serial = os.path.join(d, "serial.log")
            self.events = os.path.join(d, "events.log")
            self.typed, self.waited, self.shown = [], [], shown
            with open(self.serial, "w") as f:
                f.write(logged)
                f.write("vtium[7]: Display Virtual-1 with backend [drm2d] text renderer [cpu], "
                        "cell size %dx%d\n" % cell)
            with open(self.events, "w") as f:
                f.write("".join(e + "\n" for e in events))

        def type(self, text):
            self.typed.append(text)

        def wait_event(self, marker, timeout):
            return marker

        def wait_serial(self, marker, timeout, since=0):
            self.waited.append(marker)
            if not self.shown:
                raise RuntimeError("no %r within %d s" % (marker, timeout))
            return marker

    def check(self, variant, shots, cell, events=(), logged="", shown=True):
        """(caps, errors, the keys typed) of the check on a console whose
        screens are `shots`, the screen before the probes first, and whose
        log holds `logged` before its display line, and that logs the
        countdown of a live trial when `shown`."""
        glyphs = self.sources()
        with tempfile.TemporaryDirectory() as d:
            vm = self.FakeVm(d, cell, events, logged, shown)
            caps, errors = {}, {}
            with mock.patch.object(t3_fonts, "wait_stable", side_effect=shots), \
                    mock.patch.object(t3_fonts, "source_glyphs", return_value=glyphs):
                t3_fonts.run(t3_scenario.VARIANTS[variant], vm, d, caps, errors, LOG)
            return caps, errors, vm.typed

    # guest/setup's report on a guest whose vconsole.conf names a console
    # font, and vtium's line naming the font it chose for the console
    # (crates/vtium/src/app/fonts.rs), as the serial log holds them.
    REPORT = ("[    5.10] TIER3-INSTALL-OK packages: ; kernel: 7.2.11-arch1-1; images: none; "
              "split: none; vconsole: %s; tree: 622dba99\n")
    CHOSE = ("[    9.67] vtium[760]: the font is the frit %s, drawn in the built-in font until "
             "its glyphs are generated\n")

    def ignored(self, font):
        """The log of the vconsole variant's guest, which names the kbd font,
        and of a vtium that chose `font`."""
        return self.REPORT % t3_fonts.VCONSOLE_FONT + self.CHOSE % font

    # font-probe-alone.sh's report once the console kept the look alone.
    KEPT = "T3-LOOK-TRIAL kept:alone"

    # vtium's line when the look default's Cullet Mono misses its min-cell
    # at 16 pixels, as the serial log holds it.
    MISS = "[   10.15] vtium[765]: %s\n" % t3_fonts.MIN_CELL_MISS

    def test_the_check_keeps_its_capture_only_when_it_passes(self):
        # A check without a baseline passes whenever its capture is kept, so
        # a fault must leave the capture out.
        glyphs = self.sources()
        cell = (8, 16)
        terminus, cullet = t3_fonts.TERMINUS, t3_fonts.CULLET_MONO
        # the variants' 1366 pixels hold 170 cells of 8, and vtium centres
        # them, so the grid starts 3 pixels right of the display's edge
        good = self.terminus_screen(16, cell, glyphs, grid=(3, 0))
        caps, errors, typed = self.check("default-font-16", [self.screen(cell), good], cell,
                                         logged=self.ignored(terminus))
        self.assertEqual((list(caps), errors, typed), ([t3_fonts.CASE], {}, ["t3 font-probe\n"]))
        wrong = self.terminus_screen(16, cell, glyphs, strike=14, grid=(3, 0))
        caps, errors, _ = self.check("default-font-16", [self.screen(cell), wrong], cell,
                                     logged=self.ignored(terminus))
        self.assertEqual(caps, {})
        self.assertRegex(errors[t3_fonts.CASE], r"^in a 8x16 cell, the letter g matches "
                                                r"Terminus 14 px, not Terminus 16 px alone; ")
        # the full console at 16 pixels chooses Cullet Mono, logs its miss
        # of min-cell, and draws Terminus, the emoji in color; so does the
        # guest without the catalog's cullet-mono set
        full = self.terminus_screen(16, cell, glyphs, grid=(3, 0), color_emoji=True)
        for variant in ("cullet-mono-16", t3_fonts.REMOVED):
            with self.subTest(variant):
                caps, errors, typed = self.check(variant, [self.screen(cell), full], cell,
                                                 logged=self.CHOSE % cullet + self.MISS)
                self.assertEqual((list(caps), errors, typed),
                                 ([t3_fonts.CASE], {}, ["t3 font-probe\n"]))
                caps, errors, _ = self.check(variant, [self.screen(cell), full], cell,
                                             logged=self.CHOSE % cullet)
                self.assertEqual((caps, errors), ({}, {
                    t3_fonts.CASE: "RuntimeError: vtium did not log that Cullet Mono's cell "
                                   "misses its min-cell: " + t3_fonts.MIN_CELL_MISS}))
        # the old expectation of the guest without the set: vtium fell back
        # to the catalog's set terminus, with no icon and Unifont's emoji
        old = self.terminus_screen(16, cell, glyphs, grid=(3, 0))
        self.paint(old, t3_fonts.ICON, cell, {(x, y) for x in range(8) for y in range(16)},
                   color=b"\x10\x10\x10", at=(3, 0))
        self.paint(old, t3_fonts.ICON, cell, self.box(cell), at=(3, 0))
        fallback = ("vtium[7]: No font is named, and the default font set cullet-mono is not "
                    "installed. vtium uses the font set terminus instead.\n")
        caps, errors, _ = self.check(t3_fonts.REMOVED, [self.screen(cell), old], cell,
                                     logged=fallback + self.CHOSE % "terminus")
        self.assertEqual((caps, errors), ({}, {
            t3_fonts.CASE: "RuntimeError: vtium chose terminus, not the built-in look "
                           "default's default.cullet-mono"}))
        caps, errors, _ = self.check(t3_fonts.REMOVED, [self.screen(cell), old], cell,
                                     logged=self.CHOSE % cullet + self.MISS)
        self.assertEqual(caps, {})
        self.assertRegex(errors[t3_fonts.CASE],
                         "the emoji U\\+1F600 holds no color, so Noto Color Emoji did not draw "
                         "it; the Nerd Fonts icon U\\+F121 is a hollow box, not Cullet Mono's "
                         "icon; ")
        # a cell of another height than the variant's
        caps, errors, _ = self.check("default-font-24", [self.screen(cell), good], cell)
        self.assertEqual((caps, errors), ({}, {t3_fonts.CASE: "RuntimeError: the console's cell "
                                                              "is 8x16, not 24 pixels high"}))
        # Cullet Mono from 24 pixels, with and without the look that names
        # the reference set kept on the console: k goes once vtium logs the
        # trial's countdown, and only then
        cell = (11, 24)
        img, reference = self.cullet_screens(cell, glyphs)
        shots = [self.screen(cell), img, reference]
        caps, errors, typed = self.check("cullet-mono-24", shots, cell, [self.KEPT],
                                         logged=self.CHOSE % cullet)
        self.assertEqual((list(caps), errors), ([t3_fonts.CASE], {}))
        self.assertEqual(typed, ["t3 font-probe\n", "t3 font-probe-alone\n", "k"])
        # the console went back, kept another look, or never said
        for events, said in ((["T3-LOOK-TRIAL timed-out:alone"], "T3-LOOK-TRIAL timed-out:alone"),
                             (["T3-LOOK-TRIAL kept:other"], "T3-LOOK-TRIAL kept:other"),
                             (["T3-LOOK-TRIAL no answer"], "T3-LOOK-TRIAL no answer"),
                             ([], "no report")):
            with self.subTest(said):
                caps, errors, _ = self.check("cullet-mono-24", shots, cell, events,
                                             logged=self.CHOSE % cullet)
                self.assertEqual(caps, {})
                self.assertEqual(errors, {t3_fonts.CASE: "RuntimeError: the console did not keep "
                                                         "the look alone after its trial: "
                                                         + said})
        # vtium refused the look, so no countdown came and no k went
        refused = "T3-LOOK-TRIAL inactive:alone"
        caps, errors, typed = self.check("cullet-mono-24", shots, cell, [refused],
                                         logged=self.CHOSE % cullet, shown=False)
        self.assertEqual(caps, {})
        self.assertEqual(typed, ["t3 font-probe\n", "t3 font-probe-alone\n"])
        self.assertEqual(errors, {t3_fonts.CASE: "RuntimeError: the console did not keep the "
                                                 "look alone after its trial: " + refused})
        # a console that read the catalog's set cullet-mono, as before the
        # built-in looks, names that set
        caps, errors, _ = self.check("cullet-mono-24", shots, cell, [self.KEPT],
                                     logged=self.CHOSE % "cullet-mono")
        self.assertEqual(errors, {t3_fonts.CASE: "RuntimeError: vtium chose cullet-mono, not "
                                                 "the built-in look default's "
                                                 "default.cullet-mono"})

    def try_look(self, size, answers):
        """(the vtium.conf text of the look that font-probe-alone.sh asks a
        console to try, its line on the event port, what it draws after the
        trial): the script run on a pty with the variant's vtium.conf. The
        pty stands in for vtium and gives `answers`, one to each question
        how the trial goes."""
        import fcntl
        import pty
        import select
        import termios
        master, slave = pty.openpty()
        self.addCleanup(os.close, master)
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        events = os.path.join(d.name, "events")
        env = dict(os.environ, TERM="xterm", T3_EVENTS=events,
                   T3_CONF=os.path.join(t3_common.GUEST, "vtium-cullet-mono-%d.conf" % size))
        script = os.path.join(t3_common.GUEST, "screens", "font-probe-alone.sh")
        before = termios.tcgetattr(slave)
        run = subprocess.Popen(["bash", script], stdin=slave, stdout=slave, stderr=slave, env=env,
                               start_new_session=True,
                               preexec_fn=lambda: fcntl.ioctl(0, termios.TIOCSCTTY, 0))
        self.addCleanup(run.wait)
        self.addCleanup(run.kill)
        query, answers, seen, output = b"\x1b]50;trial:?\x1b\\", list(answers), 0, b""
        while run.poll() is None or select.select([master], [], [], 0)[0]:
            if not select.select([master], [], [], 0.05)[0]:
                continue
            output += os.read(master, 4096)
            while output.count(query) > seen:
                seen += 1
                if answers:
                    os.write(master, b"\x1b]50;trial:%s\x1b\\" % answers.pop(0).encode())
        self.assertEqual(answers, [], "the script stopped asking before the trial ended")
        self.assertEqual(termios.tcgetattr(slave), before)
        os.close(slave)
        asked, _, rest = output.partition(b"\x1b]50;trial:look:")[2].partition(b"\x1b\\")
        with open(events) as f:
            return base64.b64decode(asked, validate=True).decode(), f.read(), rest

    def test_the_script_asks_vtium_itself_to_try_the_look(self):
        # The request carries what vtium needs to draw the look alone in the
        # cell the console draws in: a look laid without display-dpi draws
        # at the display's own density. The script waits while the trial
        # runs, and draws the probes once it has ended.
        for size in (24, 40):
            with self.subTest(size):
                asked, said, rest = self.try_look(size, ["running:alone", "running:alone",
                                                         "kept:alone"])
                self.assertEqual(asked, "version = 1\n[look alone]\nfont-name=cullet-alone\n"
                                        "font-size = %d\ndisplay-dpi = 72\n" % size)
                self.assertEqual(said, self.KEPT + "\n")
                self.assertIn(t3_fonts.HAN.encode(), rest.rpartition(b"\x1b]50;trial:?")[2])

    def test_the_script_reports_a_look_the_console_did_not_keep(self):
        for answers, said in ((["running:alone", "timed-out:alone"], "timed-out:alone"),
                              (["inactive:alone"], "inactive:alone"),
                              # a console that knows no trial answers nothing
                              ([], "no answer")):
            with self.subTest(said):
                self.assertEqual(self.try_look(24, answers)[1], "T3-LOOK-TRIAL %s\n" % said)

    def test_a_guest_naming_a_console_font_still_draws_the_default_look(self):
        # The guest of default-font-16 names a kbd font in vconsole.conf.
        # vtium does not read it (ADR-1204 D2, amended 2026-12-02), so the
        # case passes only when the guest reported the font and vtium chose
        # the look default's Terminus and named the kbd font nowhere.
        ignored = t3_fonts.vconsole_ignored
        kbd = t3_fonts.VCONSOLE_FONT
        terminus = t3_fonts.TERMINUS
        ignored(self.ignored(terminus), terminus, kbd)
        for log, why in (
                (self.CHOSE % terminus, "the guest's setup did not report vconsole.conf "
                                        "naming FONT=lat2-16: no report"),
                (self.REPORT % "none" + self.CHOSE % terminus,
                 "the guest's setup did not report vconsole.conf naming FONT=lat2-16: "
                 "vconsole: none"),
                (self.REPORT % kbd, "with vconsole.conf naming FONT=lat2-16, vtium chose no "
                                    "font it logged, not the built-in look default's "
                                    "default.terminus"),
                # vtium before 2026-12-02 drew vconsole's font as a set made
                # on the fly, named as vconsole.conf names it
                (self.ignored(kbd), "with vconsole.conf naming FONT=lat2-16, vtium chose "
                                    "lat2-16, not the built-in look default's default.terminus"),
                (self.ignored(terminus) + self.CHOSE % kbd,
                 "with vconsole.conf naming FONT=lat2-16, vtium chose default.terminus and "
                 "lat2-16, not the built-in look default's default.terminus"),
                # vtium before the built-in looks named the catalog's set
                (self.ignored("terminus"), "with vconsole.conf naming FONT=lat2-16, vtium "
                                           "chose terminus, not the built-in look default's "
                                           "default.terminus"),
                (self.ignored(terminus) + "[    9.70] vtium[760]: the console font lat2-16 "
                                          "is read\n",
                 "vtium's log names the console font lat2-16 that vconsole.conf names: "
                 "[    9.70] vtium[760]: the console font lat2-16 is read")):
            with self.subTest(why):
                with self.assertRaises(RuntimeError) as e:
                    ignored(log, terminus, kbd)
                self.assertEqual(str(e.exception), why)
        # The report itself names the font, and is no line of vtium's.
        self.assertIn(kbd, self.REPORT % kbd)
        # The check runs on the variant's capture: a console that draws
        # Terminus fails it when vtium logged the kbd font as its choice.
        glyphs = self.sources()
        cell = (8, 16)
        good = self.terminus_screen(16, cell, glyphs, grid=(3, 0))
        caps, errors, _ = self.check(t3_fonts.VCONSOLE, [self.screen(cell), good], cell,
                                     logged=self.ignored(kbd))
        self.assertEqual((caps, errors), ({}, {t3_fonts.CASE: "RuntimeError: with vconsole.conf "
                                                              "naming FONT=lat2-16, vtium chose "
                                                              "lat2-16, not the built-in look "
                                                              "default's default.terminus"}))

    # vtium's log lines about the cell, as the serial log holds them
    # (crates/vtium/src/app/drawing.rs, fonts.rs, words.rs and
    # glyph_asks.rs). vtium names a frit a font set where it warns that
    # the cell is not known.
    DISPLAY = ("[    7.81] vtium[769]: Display Virtual-1 with backend [drm2d] text renderer "
               "[cpu], cell size %dx%d\n")
    OUTLINE = ("[    7.80] vtium[769]: the frit %s draws in its outline font's %dx%d cell "
               "at %d pixels\n")
    WAITED = ("[    7.79] vtium[769]: the font set %s's cell at %d pixels is not known (the font "
              "helper gave no answer in 100 ms). The font set draws as wide as the built-in "
              "font.\n")
    LATE = ("[    8.20] vtium[769]: the frit %s's %dx%d cell at %d pixels came after the "
            "wait: it draws in it from the next frame\n")

    def test_the_cell_is_the_one_the_console_draws_in_at_the_capture(self):
        cell = t3_fonts.console_cell
        cullet = t3_fonts.CULLET_MONO
        # an answer in time names the cell, as the display line does
        log = self.OUTLINE % (cullet, 18, 40, 40) + self.DISPLAY % (18, 40)
        self.assertEqual(cell(log, cullet, "font-probe"), (18, 40))
        # a late answer moves the console from the fallback cell to the
        # frit's own, and logs no display line
        log = (self.WAITED % (cullet, 40) + self.DISPLAY % (16, 40)
               + self.LATE % (cullet, 18, 40, 40))
        self.assertEqual(cell(log, cullet, "font-probe"), (18, 40))
        # until the late answer comes, the capture shows the fallback cell,
        # whether vtium calls the frit a font set or a frit
        log = self.WAITED % (cullet, 40) + self.DISPLAY % (16, 40)
        with self.assertRaisesRegex(RuntimeError, "^the console drew font-probe before vtium "
                                    "knew the frit default.cullet-mono's cell, so the capture "
                                    "shows a fallback cell. vtium logged: \\[    7.79\\] "
                                    "vtium\\[769\\]: the font set default.cullet-mono's cell "
                                    "at 40 pixels is not known"):
            cell(log, cullet, "font-probe")
        log = log.replace("the font set", "the frit")
        with self.assertRaisesRegex(RuntimeError, "^the console drew font-probe before vtium "
                                    "knew the frit default.cullet-mono's cell"):
            cell(log, cullet, "font-probe")
        # another frit's warning and cell lines are not the frit's
        log = (self.OUTLINE % (cullet, 18, 40, 40) + self.DISPLAY % (18, 40)
               + self.WAITED % ("cullet-alone", 40) + self.LATE % ("cullet-alone", 20, 40, 40))
        self.assertEqual(cell(log, cullet, "font-probe"), (18, 40))
        self.assertEqual(cell(log, "cullet-alone", "font-probe-alone"), (20, 40))
        # the reference set's cell comes from its own line after the switch
        log = self.DISPLAY % (18, 40) + self.OUTLINE % ("cullet-alone", 17, 40, 40)
        self.assertEqual(cell(log, "cullet-alone", "font-probe-alone"), (17, 40))
        # the look's chain moves on from Cullet Mono's cell at 16 pixels to
        # Terminus's, as the full console logs it: Cullet Mono's lines do
        # not name Terminus's cell
        terminus = t3_fonts.TERMINUS
        own_late = ("vtium[7]: the frit default.terminus's own 8x16 cell came after the wait: "
                    "it draws in it from the next frame\n")
        log = (self.WAITED % (cullet, 16) + self.LATE % (cullet, 7, 16, 16) + self.MISS
               + self.WAITED % (terminus, 16) + self.DISPLAY % (8, 16) + own_late
               + self.DISPLAY % (8, 16))
        self.assertEqual(cell(log, terminus, "font-probe"), (8, 16))
        # a late strike names the strike, not the cell: Terminus's 16x32
        # strike draws in the 16x40 cell at 40 pixels, which the display
        # line after it names, as after a strike that came in time
        late_strike = ("vtium[7]: the font set terminus's 16x32 strike at 40 pixels came after "
                       "the wait: it draws it from the next frame\n")
        log = self.WAITED % ("terminus", 40) + self.DISPLAY % (8, 40) + late_strike
        self.assertEqual(cell(log + self.DISPLAY % (16, 40), "terminus", "font-probe"), (16, 40))
        with self.assertRaisesRegex(RuntimeError, "^the console drew font-probe after the frit "
                                    "terminus's cell changed, and no line names the cell it "
                                    "draws in now. vtium logged: vtium\\[7\\]: the font set "
                                    "terminus's 16x32 strike at 40 pixels came after the wait"):
            cell(log, "terminus", "font-probe")
        # a bitmap frit's own cell that comes late names no display cell
        # either, until a display line does
        late_own = ("vtium[7]: the frit cp437's own 8x16 cell came after the wait: it draws in "
                    "it from the next frame\n")
        log = self.WAITED % ("cp437", 16) + self.DISPLAY % (8, 8) + late_own
        with self.assertRaisesRegex(RuntimeError, "^the console drew font-probe after the frit "
                                    "cp437's cell changed, and no line names the cell it "
                                    "draws in now. vtium logged: vtium\\[7\\]: the frit cp437's "
                                    "own 8x16 cell came after the wait"):
            cell(log, "cp437", "font-probe")
        self.assertEqual(cell(log + self.DISPLAY % (8, 16), "cp437", "font-probe"), (8, 16))
        strike = "vtium[7]: the font set terminus draws its 16x32 strike at 40 pixels\n"
        self.assertEqual(cell(strike + self.DISPLAY % (16, 40), "terminus", "font-probe"),
                         (16, 40))
        with self.assertRaisesRegex(RuntimeError, "^the console logged no cell size$"):
            cell("", "terminus", "font-probe")

    def late_check(self, variant, cell, captures, events=()):
        """(caps, errors) of the check on a console whose serial log starts
        with vtium's choice of the variant's frit, its warning that the
        frit's cell is not known and a display line in the fallback cell
        `cell`. `captures` is each screen the check captures, the screen
        before the probes first, with the lines vtium logs before that
        capture."""
        glyphs = self.sources()
        v = t3_scenario.VARIANTS[variant]
        with tempfile.TemporaryDirectory() as d:
            vm = self.FakeVm(d, cell, events)
            with open(vm.serial, "w") as f:
                f.write(self.CHOSE % v["chose"] + self.WAITED % (v["frit"], cell[1])
                        + self.DISPLAY % cell)
            shots = iter(captures)

            def capture(*_, **__):
                shot, lines = next(shots)
                with open(vm.serial, "a") as f:
                    f.write(lines)
                return shot
            caps, errors = {}, {}
            with mock.patch.object(t3_fonts, "wait_stable", side_effect=capture), \
                    mock.patch.object(t3_fonts, "source_glyphs", return_value=glyphs):
                t3_fonts.run(v, vm, d, caps, errors, LOG)
            return caps, errors

    def test_a_late_cell_is_the_cell_the_capture_is_judged_in(self):
        # The font helper's answer came after vtium stopped waiting: the
        # console opened the display in the built-in font's 12x24 cell and
        # moved to Cullet Mono's 13x24 cell before the capture.
        glyphs = self.sources()
        fallback, own = (12, 24), (13, 24)
        img, reference = self.cullet_screens(own, glyphs)
        switch = [self.KEPT]
        late = self.LATE % (t3_fonts.CULLET_MONO, 13, 24, 24)
        alone = self.OUTLINE % ("cullet-alone", 13, 24, 24)
        caps, errors = self.late_check("cullet-mono-24", fallback, [
            (self.screen(fallback), ""), (img, late), (reference, alone)], switch)
        self.assertEqual((list(caps), errors), ([t3_fonts.CASE], {}))

    def test_a_capture_in_a_fallback_cell_fails(self):
        # The late answer comes after the capture: the probes were drawn
        # in the fallback cell, and the case fails naming vtium's warning,
        # though the capture would pass in the fallback cell.
        glyphs = self.sources()
        fallback, own = (12, 24), (13, 24)
        switch = [self.KEPT]
        late = self.LATE % (t3_fonts.CULLET_MONO, 13, 24, 24)
        alone = self.OUTLINE % ("cullet-alone", 13, 24, 24)
        img, reference = self.cullet_screens(fallback, glyphs)
        caps, errors = self.late_check("cullet-mono-24", fallback, [
            (self.screen(fallback), ""), (img, ""), (reference, late + alone)], switch)
        self.assertEqual(caps, {})
        self.assertEqual(errors, {t3_fonts.CASE: "RuntimeError: the console drew font-probe "
                                  "before vtium knew the frit default.cullet-mono's cell, so the "
                                  "capture shows a fallback cell. vtium logged: "
                                  + (self.WAITED % (t3_fonts.CULLET_MONO, 24)).strip()})
        # the reference set's cell must be the probes' cell
        img, reference = self.cullet_screens(own, glyphs)
        caps, errors = self.late_check("cullet-mono-24", fallback, [
            (self.screen(fallback), ""), (img, late),
            (reference, self.WAITED % ("cullet-alone", 24))], switch)
        self.assertEqual(caps, {})
        self.assertRegex(errors[t3_fonts.CASE], "^RuntimeError: the console drew "
                         "font-probe-alone before vtium knew the frit cullet-alone's cell")
        caps, errors = self.late_check("cullet-mono-24", fallback, [
            (self.screen(fallback), ""), (img, late),
            (reference, self.OUTLINE % ("cullet-alone", 14, 24, 24))], switch)
        self.assertEqual(errors, {t3_fonts.CASE: "RuntimeError: the console drew font-probe "
                                  "in a 13x24 cell and font-probe-alone in a 14x24 cell"})

    def test_a_line_vtium_is_still_writing_is_left_out(self):
        # the cell a half-written line names is not read
        with tempfile.TemporaryDirectory() as d:
            vm = self.FakeVm(d, (18, 40))
            with open(vm.serial, "a") as f:
                f.write("vtium[7]: Display Virtual-2 with backend [drm2d] text renderer [cpu], "
                        "cell size 18x4")
            with mock.patch.object(t3_fonts, "wait_stable", return_value=self.screen((8, 16))):
                _, _, text = t3_fonts.draw(vm, d, "font-probe", self.screen((8, 8)), LOG)
            self.assertEqual(t3_fonts.console_cell(text, t3_fonts.CULLET_MONO, "font-probe"),
                             (18, 40))

    def test_the_sources_are_read_from_the_install_tree(self):
        glyph = "0067:" + "80" + "00" * 15 + "\n"
        with tempfile.TemporaryDirectory() as d:
            tree = os.path.join(d, "tree.tar")
            with tarfile.open(tree, "w") as tar:
                def add(name, data):
                    info = tarfile.TarInfo("./" + t3_fonts.FONTS + name)
                    info.size = len(data)
                    tar.addfile(info, io.BytesIO(data))
                for strike in t3_fonts.TERMINUS_STRIKES:
                    add("ter-u%dn.bdf.gz" % strike, gzip.compress(self.BDF.encode()))
                add("unifont_all-17.0.03.hex", glyph.encode())
            got = t3_fonts.source_glyphs(tree, "gh")
            self.assertEqual(sorted(got), [0x67, 0x68])
            self.assertEqual(got[0x67]["Unifont"], (8, 16, {(0, 0)}))
            self.assertEqual(got[0x67]["Terminus 32 px"], (3, 2, {(0, 0), (2, 0), (1, 1)}))
            self.assertEqual(sorted(got[0x68]), ["Terminus %d px" % s
                                                 for s in t3_fonts.TERMINUS_STRIKES])
            os.unlink(tree)
            with tarfile.open(tree, "w"):
                pass
            with self.assertRaisesRegex(RuntimeError, "the install tree holds no "
                                        "usr/share/vtium/fonts/ter-u12n.bdf.gz"):
                t3_fonts.source_glyphs(tree, "g")


class LegacyComputingTest(unittest.TestCase):
    """The proof of the Symbols for Legacy Computing (t3_legacy,
    vtium/vtium#521): its variant, the generator of its two screens, and
    the check's verdict on which source drew each character."""

    def test_the_variant(self):
        # The look default with no font named, in a console built with the
        # full package's features, at 24 pixels: Cullet Mono's 11x24 cell.
        # It draws the two screens, judged by their baselines, then the check,
        # which no baseline judges.
        v = t3_scenario.VARIANTS[t3_legacy.VARIANT]
        self.assertEqual(t3_scenario.variant_cases(t3_legacy.VARIANT),
                         t3_legacy.SCREENS + [t3_legacy.CASE])
        self.assertEqual((v["renderer"], v["features"]), ("cpu", t3_fonts.FEATURES))
        self.assertIn("xres=%d,yres=%d" % t3_legacy.DISPLAY, v["device"])
        with open(os.path.join(t3_common.GUEST, v["conf"])) as f:
            conf = [line.strip() for line in f if not line.startswith("#")]
        self.assertIn("display-dpi=72", conf)
        self.assertIn("font-size=%d" % t3_legacy.SIZE, conf)
        self.assertEqual([line for line in conf if line.startswith("font-name")], [])
        self.assertNotEqual(t3_legacy.CELL, (8, 16))
        self.assertEqual(t3_legacy.CELL[1], t3_legacy.SIZE)
        self.assertIn(t3_legacy.CASE, t3_evaluate.NO_BASELINE)
        self.assertEqual(t3_evaluate.describe(t3_legacy.CASE),
                         (t3_legacy.CHECKS[t3_legacy.CASE], None))
        self.assertIs(t3_scenario.CHECK_RUNS[t3_legacy.CASE], t3_legacy.run)
        for screen in t3_legacy.SCREENS:
            caption, wrong = t3_evaluate.describe(screen)
            self.assertIn("Correct: ", caption)
            self.assertTrue(wrong)

    UCD = ["0041;LATIN CAPITAL LETTER A;Lu;0;L;;;;;N;;;;0061;",
           "1CC00;UP-POINTING GO-KART;So;0;ON;;;;;N;;;;;",
           "1CC01;RIGHT-POINTING GO-KART;So;0;ON;;;;;N;;;;;",
           "1CE90;<Test, First>;So;0;ON;;;;;N;;;;;",
           "1CE93;<Test, Last>;So;0;ON;;;;;N;;;;;",
           "1FB00;BLOCK SEXTANT-1;So;0;ON;;;;;N;;;;;",
           "1FB94;LEFT HALF INVERSE MEDIUM SHADE AND RIGHT HALF BLOCK;So;0;ON;;;;;N;;;;;",
           "1FC00;OUTSIDE;So;0;ON;;;;;N;;;;;"]

    def test_assigned_reads_both_blocks_and_ranges(self):
        self.assertEqual(t3_legacy.assigned(self.UCD),
                         [0x1CC00, 0x1CC01, 0x1CE90, 0x1CE91, 0x1CE92, 0x1CE93, 0x1FB00,
                          0x1FB94])
        self.assertEqual(t3_legacy.assigned([]), [])

    def test_only_the_pinned_ucd_is_read(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "UnicodeData.txt")
            with open(path, "w") as f:
                f.write("\n".join(self.UCD) + "\n")
            with self.assertRaisesRegex(SystemExit, "not Unicode 18.0.0's UnicodeData.txt"):
                t3_legacy.read_ucd(path)

    def committed_chart(self):
        lines = t3_legacy.script_lines(t3_legacy.SCRIPTS[t3_legacy.CHART])
        places = t3_legacy.positions(lines)
        return lines, sorted(c for c in places if t3_legacy.in_blocks(c)
                             and c != t3_legacy.SITE_UNASSIGNED)

    def test_the_chart_is_the_generators(self):
        # The committed script is what the generator writes for the
        # characters it shows: Unicode 18.0 assigns 945, and with U+1FB93
        # the chart shows the site's 946.
        lines, shown = self.committed_chart()
        with open(t3_legacy.SCRIPTS[t3_legacy.CHART], encoding="utf-8") as f:
            self.assertEqual(f.read(), t3_legacy.chart_script(shown))
        self.assertEqual(len(shown), t3_legacy.SITE_COUNT - 1)
        places = t3_legacy.positions(lines)
        self.assertIn(t3_legacy.SITE_UNASSIGNED, places)
        self.assertIn(t3_legacy.MISSING, places)
        self.assertEqual(len(places), t3_legacy.SITE_COUNT + 1)
        self.assertTrue(all(len(line) <= t3_legacy.COLUMNS for line in lines))
        self.assertLess(len(lines), t3_legacy.DISPLAY[1] // t3_legacy.CELL[1])

    def test_each_row_holds_the_codepoints_its_label_names(self):
        lines, shown = self.committed_chart()
        n = t3_legacy.per_row(t3_legacy.COLUMNS)
        self.assertEqual(n, 64)
        seen = []
        for line in lines:
            m = re.match(r"([0-9A-F]{5})-([0-9A-F]{5}) ", line)
            if not m:
                continue
            base, last = int(m.group(1), 16), int(m.group(2), 16)
            self.assertEqual(last, base + n - 1)
            for col, c in enumerate(line):
                if t3_legacy.in_blocks(ord(c)):
                    self.assertEqual(col, t3_legacy.slot_column(ord(c) - base), hex(ord(c)))
                    seen.append(ord(c))
        # U+1FB93 has a line of its own, under the rows.
        self.assertEqual(sorted(seen), shown)

    def test_a_row_fits_its_columns(self):
        self.assertEqual(t3_legacy.per_row(80), 64)
        self.assertEqual(t3_legacy.per_row(60), 32)
        self.assertEqual(t3_legacy.per_row(28), 16)
        with self.assertRaises(ValueError):
            t3_legacy.per_row(20)

    def test_the_rectangles_are_the_generators(self):
        with open(t3_legacy.SCRIPTS[t3_legacy.RECTANGLE], encoding="utf-8") as f:
            self.assertEqual(f.read(), t3_legacy.rectangle_script())
        out = subprocess.run(["bash", t3_legacy.SCRIPTS[t3_legacy.RECTANGLE]],
                             capture_output=True, check=True).stdout.decode()
        self.assertEqual(out.split("\n")[:-1], t3_legacy.rectangle_lines())

    # The pictures that ADR-1209 D6's Pictures slice shows whole, each as
    # {codepoint: (column, row)} of the part in the picture, from the cell
    # its name in Unicode 18.0's UnicodeData.txt gives it.
    PICTURES = {
        "robot": {0x1CC5B: (0, 0),    # TOP HALF FORWARD-FACING ROBOT
                  0x1CC5E: (0, 1)},   # BOTTOM HALF FORWARD-FACING ROBOT
        "running man": {0x1FBB2: (0, 0),    # LEFT HALF RUNNING MAN
                        0x1FBB3: (1, 0)},   # RIGHT HALF RUNNING MAN
        "face": {0x1CCA6: (0, 0),   # UPPER LEFT QUADRANT FACE WITH OPEN EYES
                 0x1CCA7: (1, 0),   # UPPER RIGHT QUADRANT FACE WITH OPEN EYES
                 0x1CCAA: (0, 1),   # LOWER LEFT QUADRANT SMILING FACE
                 0x1CCAB: (1, 1)},  # LOWER RIGHT QUADRANT SMILING FACE
    }

    def test_the_rectangles_show_the_pictures_whole(self):
        # Each part sits in the cell its name gives it, beside or under its
        # neighbour with no cell between, and each is a part the font draws
        # stretched to its cell (ADR-1209 D5), so the picture joins.
        lines = t3_legacy.rectangle_lines()
        places = t3_legacy.positions(lines)
        with open(t3_legacy.SPACING) as f:
            stretch = t3_legacy.stretch_spans(f.read())
        for name, parts in self.PICTURES.items():
            first = min(parts, key=lambda c: parts[c][::-1])
            self.assertIn(first, places, name)
            x0, y0 = places[first]
            for cp, (dx, dy) in parts.items():
                self.assertEqual(places.get(cp), (x0 + dx, y0 + dy), "%s U+%X" % (name, cp))
                self.assertTrue(any(a <= cp <= b for a, b in stretch), "U+%X" % cp)
        # The panel moves no other: every other character keeps its cell.
        pictures = {cp for parts in self.PICTURES.values() for cp in parts}
        without = [[(label, panel) for label, panel in band if label != "pictures"]
                   for band in t3_legacy.rectangle_panels()]
        before = t3_legacy.positions(t3_legacy.rectangle_lines(without))
        self.assertEqual({cp: at for cp, at in places.items() if cp not in pictures}, before)
        self.assertTrue(all(len(line) <= t3_legacy.COLUMNS for line in lines))
        self.assertLess(len(lines), t3_legacy.DISPLAY[1] // t3_legacy.CELL[1])

    # ADR-1209 D6's slice B panels, each as its rows, the pieces named as
    # Unicode 18.0's UnicodeData.txt names them.
    SLICE_B = {
        # V, T, I, U and M, each three rows tall, a blank column apart
        "large type": [
            "\U0001CE1C \U0001CE1C \U0001CE1E\U0001CE20\U0001CE25 \U0001CE1C"
            " \U0001CE1C\U0001CE1C \U0001CE1D\U0001CE21\U0001CE26",
            "\U0001CE29 \U0001CE29  \U0001CE29  \U0001CE29 \U0001CE29\U0001CE29"
            " \U0001CE29\U0001CE30\U0001CE29",
            "\U0001CE2B\U0001CE41\U0001CE3B  \U0001CE3C  \U0001CE3C"
            " \U0001CE3E\U0001CE43 \U0001CE3C \U0001CE3C",
        ],
        # a loop of box drawing with two horizontal resistor segments in its
        # top, a vertical one in its right side, and the inductor's three
        # thirds in its bottom
        "schematic": [
            "\u250c\u2500\U0001CC09\U0001CC09\u2500\u2510",
            "\u2502    \U0001CC0A",
            "\u2514\U0001CC0B\U0001CC0C\U0001CC0D\u2500\u2518",
        ],
        # two U+2500 wires that step to the cell's top and bottom edges
        # through U+1CC1B-U+1CC1E and join U+2502 through U+1CE18 and
        # U+1CE19
        "U+1CC1B-1E": [
            "\u2500\u2500\U0001CC1B\U0001CC1D\U0001CE18",
            "    \u2502",
            "\u2500\u2500\U0001CC1C\U0001CC1E\U0001CE19",
        ],
    }

    def test_the_rectangles_show_slice_b_joins(self):
        # The third band shows a word in large type pieces, a resistor and
        # an inductor wired with box drawing, and the Supplement's box
        # drawings on the cell's edges meeting U+2500 and U+2502, each a
        # panel before the pictures, and each of their Legacy Computing
        # characters is one that vtium's sprites draw.
        bands = t3_legacy.rectangle_panels()
        third = dict(bands[2])
        with open(t3_legacy.SPANS) as f:
            spans = t3_legacy.sprite_spans(f.read())
        for label, rows in self.SLICE_B.items():
            self.assertEqual(third.get(label), rows, label)
            for c in "".join(rows):
                if t3_legacy.in_blocks(ord(c)):
                    self.assertTrue(any(a <= ord(c) <= b for a, b in spans), "U+%X" % ord(c))
        labels = [label for label, _ in bands[2]]
        self.assertLess(labels.index("U+1CC1B-1E"), labels.index("pictures"))
        # The panels move no character of the bands before them, or of the
        # panel before them in their own.
        lines = t3_legacy.rectangle_lines()
        without = [[(label, panel) for label, panel in band if label not in self.SLICE_B]
                   for band in bands]
        before = t3_legacy.rectangle_lines(without)
        first = 2 + sum(max(len(p) for _, p in band) + 2 for band in bands[:2])
        self.assertEqual(lines[:first], before[:first])
        digits = len(t3_legacy.digits()) + 3
        self.assertEqual([line[:digits] for line in lines[first:first + 2]],
                         [line[:digits] for line in before[first:first + 2]])
        self.assertTrue(all(len(line) <= t3_legacy.COLUMNS for line in lines))
        self.assertLess(len(lines), t3_legacy.DISPLAY[1] // t3_legacy.CELL[1])

    # ADR-1209 D6's slice C panel, as its rows, the pieces named as Unicode
    # 18.0's UnicodeData.txt names them: down its first column U+1FBE2
    # BOTTOM JUSTIFIED UPPER HALF WHITE CIRCLE, two U+1CE01 LOWER HALF AND
    # UPPER HALF WHITE CIRCLE and U+1FBE0 TOP JUSTIFIED LOWER HALF WHITE
    # CIRCLE, three circles one over another; across its first row U+1FBE1
    # RIGHT JUSTIFIED LEFT HALF WHITE CIRCLE, two U+1CE00 RIGHT HALF AND
    # LEFT HALF WHITE CIRCLE and U+1FBE3 LEFT JUSTIFIED RIGHT HALF WHITE
    # CIRCLE, three circles side by side; and in its third row U+1CE0B
    # LEFT HALF WHITE ELLIPSE beside U+1CE0C RIGHT HALF WHITE ELLIPSE.
    HALVES = [
        "\U0001FBE2 \U0001FBE1\U0001CE00\U0001CE00\U0001FBE3",
        "\U0001CE01",
        "\U0001CE01 \U0001CE0B\U0001CE0C",
        "\U0001FBE0",
    ]

    def test_the_rectangles_show_slice_c_circles(self):
        # The second band ends in a panel of the half circles and the half
        # ellipses completed across cells, and every character of it and
        # of the twelfths panel is one that vtium's sprites draw, so
        # Unifont draws no piece of the circles any more, as the caption
        # says.
        bands = t3_legacy.rectangle_panels()
        second = dict(bands[1])
        self.assertEqual(bands[1][-1], ("halves", self.HALVES))
        self.assertEqual(second["twelfths"],
                         ["".join(chr(0x1CC30 + 4 * r + c) for c in range(4)) for r in range(4)])
        with open(t3_legacy.SPANS) as f:
            spans = t3_legacy.sprite_spans(f.read())
        drawn = [c for c in "".join(self.HALVES + second["twelfths"]) if c != " "]
        self.assertEqual(len(drawn), 16 + 10)
        for c in drawn:
            self.assertTrue(any(a <= ord(c) <= b for a, b in spans), "U+%X" % ord(c))
        self.assertNotIn("Unifont draws the twelfths", t3_legacy.RECTANGLE_HEAD)
        self.assertNotIn("not draw itself yet", t3_legacy.RECTANGLE_HEAD)
        # The panel moves no character of the panels before it.
        lines = t3_legacy.rectangle_lines()
        without = [[(label, panel) for label, panel in band if label != "halves"]
                   for band in bands]
        halves = {ord(c) for c in "".join(self.HALVES)}
        self.assertEqual({cp: at for cp, at in t3_legacy.positions(lines).items()
                          if cp not in halves},
                         t3_legacy.positions(t3_legacy.rectangle_lines(without)))
        self.assertTrue(all(len(line) <= t3_legacy.COLUMNS for line in lines))
        self.assertLess(len(lines), t3_legacy.DISPLAY[1] // t3_legacy.CELL[1])

    def test_mosaic_pieces(self):
        # Sextants skip the three Block Elements holds; separated pieces
        # count up from their block's start.
        self.assertEqual([t3_legacy.sextant(b) for b in (1, 20, 21, 22, 42, 62, 63)],
                         [0x1FB00, 0x1FB13, 0x258C, 0x1FB14, 0x2590, 0x1FB3B, 0x2588])
        frame = ((4, 4), [(1, 1, 3, 3)])
        self.assertEqual(t3_legacy.mosaic(frame, 2, 2, t3_legacy.QUADRANTS.get),
                         ["▛▜", "▙▟"])
        self.assertEqual(t3_legacy.mosaic(frame, 2, 2, lambda b: 0x1CC20 + b),
                         [chr(0x1CC27) + chr(0x1CC2B), chr(0x1CC2D) + chr(0x1CC2E)])
        self.assertEqual(t3_legacy.mosaic(((2, 2), [(0, 0, 2, 2)]), 2, 2, chr), [" "])

    def test_the_sprites_spans_in_the_blocks(self):
        with open(t3_legacy.SPANS) as f:
            spans = t3_legacy.sprite_spans(f.read())
        self.assertIn((0x1FB00, 0x1FB3B), spans)
        self.assertIn((0x1CD00, 0x1CDE5), spans)
        self.assertNotIn((0x2500, 0x257F), spans)
        self.assertTrue(all(t3_legacy.in_blocks(a) and t3_legacy.in_blocks(b) for a, b in spans))

    # A chart of five cells of 11x24: U+10FFFD's hollow box, then a sprite
    # character, a Unifont character, and two cells to vary.
    CELL = (11, 24)
    SPRITE, UNI, OTHER, LAST = 0x1FB00, 0x1CC00, 0x1CC01, 0x1CC02
    GLYPH = (8, 16, {(x, y) for x in range(8) for y in range(16) if (x + y) % 3 == 0})

    def chart(self, cells):
        w, h = self.CELL[0] * len(cells), self.CELL[1]
        data = bytearray(w * h * 3)
        for i, on in enumerate(cells):
            for x, y in on:
                p = (y * w + i * self.CELL[0] + x) * 3
                data[p:p + 3] = b"\xff\xff\xff"
        return t3img.Image(w, h, bytes(data))

    def box(self):
        return {(x, y) for x in range(1, 10) for y in range(3, 21)
                if x in (1, 9) or y in (3, 20)}

    def judge(self, cells):
        places = {t3_legacy.MISSING: (0, 0), self.SPRITE: (1, 0), self.UNI: (2, 0),
                  self.OTHER: (3, 0), self.LAST: (4, 0)}
        unifont = {cp: self.GLYPH for cp in (self.SPRITE, self.UNI, self.OTHER, self.LAST)}
        return t3_legacy.judge(self.chart(cells), places, self.CELL, (0, 0), unifont,
                               [(0x1FB00, 0x1FB3B)])

    def glyph(self, dx=2, dy=4):
        return {(x + dx, y + dy) for x, y in self.GLYPH[2]}

    def test_each_character_from_its_source_passes(self):
        full = {(x, y) for x in range(11) for y in range(24)}
        sources, faults = self.judge([self.box(), full, self.glyph(), self.glyph(1, 6),
                                      self.glyph()])
        self.assertEqual(faults, [])
        self.assertEqual(sources, {self.SPRITE: "sprite", self.UNI: "Unifont",
                                   self.OTHER: "Unifont", self.LAST: "Unifont"})
        self.assertEqual(t3_legacy.tally(sources), {"sprite": 1, "Unifont": 3})

    def test_a_missing_blank_or_misdrawn_character_fails(self):
        full = {(x, y) for x in range(11) for y in range(24)}
        sources, faults = self.judge([self.box(), self.glyph(), self.box(), set(), full])
        self.assertEqual(sources, {self.SPRITE: "Unifont", self.UNI: "the missing glyph",
                                   self.OTHER: "blank", self.LAST: "another font"})
        self.assertEqual(faults, ["U+1CC00 draws as the missing glyph",
                                  "U+1CC01 draws as blank",
                                  "U+1CC02 draws from another font, not Unifont",
                                  "U+1FB00 draws from Unifont, not vtium's sprites"])

    def test_a_chart_without_its_missing_glyph_is_refused(self):
        full = {(x, y) for x in range(11) for y in range(24)}
        sources, faults = self.judge([full, full, self.glyph(), self.glyph(), self.glyph()])
        self.assertEqual(sources, {})
        self.assertIn("is not a hollow box", faults[0])

    def test_the_stretch_spans_are_the_font_s(self):
        with open(t3_legacy.SPACING) as f:
            stretch = t3_legacy.stretch_spans(f.read())
        cps = [c for a, b in stretch for c in range(a, b + 1)]
        # ADR-1209 D2's three stretched rows: 23, 9 and 48 characters.
        self.assertEqual(len(cps), 80)
        self.assertIn((0x1CCA4, 0x1CCD5), stretch)
        self.assertTrue(all(t3_legacy.in_blocks(c) for c in cps))
        with open(t3_legacy.SPANS) as f:
            spans = t3_legacy.sprite_spans(f.read())
        self.assertFalse([c for c in cps if any(a <= c <= b for a, b in spans)])
        with self.assertRaises(ValueError):
            t3_legacy.stretch_spans("const FILL_DEFAULT: &[(u32, u32)] = &[(0x1, 0x2)];")

    def test_stretched_takes_the_pixel_under_each_centre(self):
        glyph = (8, 16, {(0, 0), (1, 0), (7, 15)})
        # At a whole factor of the glyph, the stretch is that factor.
        self.assertEqual(t3_legacy.stretched(glyph, (16, 32)),
                         {(x, y) for x in range(4) for y in range(2)}
                         | {(x, y) for x in (14, 15) for y in (30, 31)})
        # At 11x24, the cell's columns take the glyph's columns 0, 1, 1, 2,
        # 3, 4, 4, 5, 6, 6, 7, and its rows each glyph row once or twice,
        # the last twice.
        self.assertEqual(t3_legacy.stretched(glyph, self.CELL),
                         {(0, 0), (1, 0), (2, 0), (10, 22), (10, 23)})

    # A chart of four cells of 11x24: U+10FFFD's hollow box, two parts of a
    # split picture, and a character the unifont layer draws as it is.
    PART, PARTNER = 0x1CC5A, 0x1CC5B

    def judge_parts(self, part, partner, other):
        places = {t3_legacy.MISSING: (0, 0), self.PART: (1, 0), self.PARTNER: (2, 0),
                  self.UNI: (3, 0)}
        unifont = {cp: self.GLYPH for cp in (self.PART, self.PARTNER, self.UNI)}
        return t3_legacy.judge(self.chart([self.box(), part, partner, other]), places,
                               self.CELL, (0, 0), unifont, [(0x1FB00, 0x1FB3B)],
                               [(0x1CC5A, 0x1CC5F)])

    def test_a_split_picture_draws_as_unifont_stretched_to_its_cell(self):
        whole = t3_legacy.stretched(self.GLYPH, self.CELL)
        sources, faults = self.judge_parts(whole, whole, self.glyph())
        self.assertEqual(faults, [])
        self.assertEqual(sources, {self.PART: "Unifont stretched",
                                   self.PARTNER: "Unifont stretched", self.UNI: "Unifont"})

    def test_a_split_picture_not_stretched_fails_and_only_its_parts_stretch(self):
        whole = t3_legacy.stretched(self.GLYPH, self.CELL)
        shifted = {(x + 1, y) for x, y in whole if x < 10}
        sources, faults = self.judge_parts(self.glyph(), shifted, whole)
        self.assertEqual(sources, {self.PART: "Unifont", self.PARTNER: "another font",
                                   self.UNI: "another font"})
        self.assertEqual(faults, [
            "U+1CC00 draws from another font, not Unifont",
            "U+1CC5A draws from Unifont, not Unifont stretched to its cell",
            "U+1CC5B draws from another font, not Unifont stretched to its cell"])

    # A chart of four cells of 11x24: U+10FFFD's hollow box, an ASCII
    # eight, the segmented eight and the segmented one.
    EIGHT, ONE = 0x1FBF8, 0x1FBF1

    @staticmethod
    def bars(top, bottom, x0=2, x1=8):
        """Two upright bars of a digit from row `top` to row `bottom`."""
        return {(x, y) for x in (x0, x1) for y in range(top, bottom + 1)}

    def judge_digits(self, eight, one, unifont=None):
        places = {t3_legacy.MISSING: (0, 0), self.EIGHT: (2, 0), self.ONE: (3, 0)}
        cells = [self.box(), self.bars(4, 19) | {(4, 4), (4, 19)}, eight, one]
        return t3_legacy.judge(self.chart(cells), places, self.CELL, (0, 0),
                               unifont or {}, [(0x1FB00, 0x1FB3B)], figure=(1, 0))

    def test_the_segmented_digits_draw_from_the_text_font_on_the_figures_rows(self):
        sources, faults = self.judge_digits(self.bars(4, 19), self.bars(6, 17, 8, 8))
        self.assertEqual(faults, [])
        self.assertEqual(sources, {self.EIGHT: "Cullet Mono", self.ONE: "Cullet Mono"})
        self.assertEqual(t3_legacy.SEGMENTED, range(0x1FBF0, 0x1FBFA))

    def test_a_segmented_digit_off_the_figures_rows_or_from_unifont_fails(self):
        sources, faults = self.judge_digits(self.bars(5, 20), self.bars(3, 17, 8, 8))
        self.assertEqual(faults, [
            "U+1FBF1's ink takes rows 3 to 17 of its cell, outside rows 4 to 19 of the 8's",
            "U+1FBF8's ink takes rows 5 to 20 of its cell, not rows 4 to 19 as the 8's does"])
        sources, faults = self.judge_digits(self.glyph(), self.bars(6, 17),
                                            unifont={self.EIGHT: self.GLYPH})
        self.assertEqual(sources[self.EIGHT], "Unifont")
        self.assertEqual(faults, ["U+1FBF8 draws from Unifont, not Cullet Mono"])

    def test_the_figure_is_the_first_eight_of_the_text(self):
        lines = ["Symbols, U+1FB00", "1FB80-1FBBF  x", "1FBC0-1FBFF  " + chr(0x1FBF8)]
        self.assertEqual(t3_legacy.figure_place(lines), (3, 1))
        with self.assertRaises(ValueError):
            t3_legacy.figure_place(["no figure here"])

    def test_ranges(self):
        self.assertEqual(t3_legacy.ranges([3, 1, 2, 7, 9, 10]),
                         "U+0001-U+0003, U+0007, U+0009-U+000A")
        self.assertEqual(t3_legacy.ranges([]), "")


class ClockTest(unittest.TestCase):
    """The frame clock's checks (t3_clock.py), without a guest: the mode's
    refresh rate from the kernel's DRM state, the agent's CPU readings, the
    render-timer windows and each check's verdict both ways, roll's bar,
    the cost's figures, and the variants, disc and agent."""

    # The DRM state as the agent's answer gives it, each line without its
    # tab: a plane, then the CRTC that shows QEMU's 75 Hz 1280x800 mode,
    # then a connector.
    PLANES = ["plane[31]: plane-0", "crtc=crtc-0", "mode: \"9x9\": 1 1 1 1 1 1 1 1 1 1 0x0 0x0",
              "crtc[39]: crtc-0", "enable=1", "active=1", "self_refresh_active=0",
              "mode: \"1280x800\": 75 107300 1280 1600 1638 1728 800 804 808 828 0x48 0xa",
              "connector[40]: Virtual-1", "crtc=crtc-0"]
    HZ = 107300e3 / (1728 * 828)

    @staticmethod
    def line(t, flips, pid=848, frames=None, cpu=0.03):
        """A render-timer line as t3_bench.timer_lines reads it."""
        return {"t": t, "pid": pid, "interval_ms": 1000.0, "flips": float(flips),
                "frames": float(flips if frames is None else frames), "cpu_ms_mean": cpu,
                "cpu_ms_p95": 2 * cpu}

    def seconds(self, flips, pid=848, start=100.0):
        return [self.line(start + n + 1, f, pid) for n, f in enumerate(flips)]

    def test_the_mode_s_refresh_rate(self):
        self.assertEqual(t3_clock.mode_hz(self.PLANES), ("1280x800", self.HZ))
        self.assertAlmostEqual(self.HZ, 74.99, places=2)
        # with its tabs, as the agent's port carries it
        self.assertEqual(t3_clock.mode_hz(["\t" + x if "[" not in x else x
                                           for x in self.PLANES]), ("1280x800", self.HZ))
        # a CRTC that is not active shows no mode, and a mode in another
        # block is not the CRTC's
        off = [x.replace("active=1", "active=0") for x in self.PLANES]
        self.assertIsNone(t3_clock.mode_hz(off))
        self.assertIsNone(t3_clock.mode_hz(["no readable /sys/kernel/debug/dri/*/state"]))

    def test_the_cpu_readings(self):
        got = t3_clock.parse_cpu(["uptime 123.45", "thread 800 800 5000 exe",
                                  "thread 800 801 7000 render console",
                                  "thread 790 790 10 vtium", "thread 800 802  vtium:disk$0",
                                  "noise"])
        self.assertEqual(got["uptime"], 123.45)
        self.assertEqual(got["threads"], {800: (800, 5000, "exe"),
                                          801: (800, 7000, "render console"),
                                          790: (790, 10, "vtium")})
        self.assertEqual(t3_clock.classify(got["threads"]),
                         {800: "loop", 801: "render", 790: "rest"})

    def test_the_window_holds_whole_seconds(self):
        lines = self.seconds([75] * 6)
        got = t3_clock.inside(lines, 100.5, 105.0)
        self.assertEqual([x["t"] for x in got], [102.0, 103.0, 104.0, 105.0])

    def test_off_both_ways(self):
        still = self.seconds([0, 0, 0])
        self.assertIsNone(t3_clock.judge_still(still, 12, True))
        self.assertIsNone(t3_clock.judge_still([], 12, True))
        self.assertIn("reports 75 flips", t3_clock.judge_still(self.seconds([0, 75, 0]), 12, True))
        self.assertIn("differ", t3_clock.judge_still(still, 12, False))
        self.assertIn("logged no line before", t3_clock.judge_still([], 0, True))

    def test_refresh_both_ways(self):
        judge = t3_clock.judge_refresh
        self.assertIsNone(judge(self.seconds([75, 74, 75, 75]), self.HZ, True))
        # one second of a busy host does not move the median
        self.assertIsNone(judge(self.seconds([75, 64, 75, 73]), self.HZ, True))
        for flips, why in (([37, 38, 37, 38], "outside"),  # waits for two flips
                           ([60, 60, 60, 60], "outside"),  # paced by a 60 Hz timer
                           ([150, 150, 150, 150], "outside"),  # flips not paced at all
                           ([0, 0, 0, 0], "outside"),
                           ([75, 75], "fewer than 3")):
            with self.subTest(flips):
                self.assertIn(why, judge(self.seconds(flips), self.HZ, True))
        self.assertIn("no active mode", judge(self.seconds([75] * 4), None, True))
        self.assertIn("did not move", judge(self.seconds([75] * 4), self.HZ, False))
        two = self.seconds([75, 75]) + self.seconds([75, 75], pid=900, start=102.0)
        self.assertIn("more than one vtium", judge(two, self.HZ, True))

    def test_a_stop_and_the_flips_after_it(self):
        tty3 = self.seconds([75, 75, 75], pid=1500)
        self.assertIsNone(t3_clock.judge_stopped(tty3, {848}, "the switch"))
        self.assertIn("flipped 3 times in 1 seconds",
                      t3_clock.judge_stopped(tty3 + self.seconds([0, 3]), {848}, "the switch"))
        self.assertIn("did not run before", t3_clock.judge_stopped([], set(), "the blank"))
        self.assertEqual(t3_clock.running(self.seconds([75, 0])), {848})
        self.assertIsNone(t3_clock.judge_back(self.seconds([75, 75]), {848}, "the wake"))
        self.assertIn("did not run again",
                      t3_clock.judge_back(tty3, {848}, "the switch back"))

    def screen(self, centre, height=800, lift=15):
        """A screen of 3 columns, black but for a white ramp at rows 38 to
        57 and roll's bar around row `centre`, which wraps over the top and
        bottom edges, as roll draws it: up to `lift` levels, fading to none
        half its height of 80 rows away."""
        rows = []
        for y in range(height):
            d = abs(y - centre) % height
            d = min(d, height - d) / 40.0
            v = round(lift * (1 - min(d, 1.0) ** 2)) if d < 1 else 0
            if 38 <= y < 58:
                v = 252
            rows.append(bytes([v, v, v]) * 3)
        return t3img.Image(3, height, b"".join(rows))

    def test_roll_s_bar(self):
        self.assertEqual(t3_clock.bar_offset(self.screen(27)), 27)
        self.assertEqual(t3_clock.bar_offset(self.screen(-5)), -5)
        self.assertEqual(t3_clock.bar_offset(self.screen(300)), 300)
        self.assertIsNone(t3_clock.bar_offset(self.screen(300, lift=0)))
        # 2 s after the clock came back, a clock that started at 0 puts the
        # bar 27 rows down; one that kept 20 s of time puts it 267 down
        self.assertIsNone(t3_clock.judge_restart(self.screen(27), 2.1, "the switch back"))
        self.assertIsNone(t3_clock.judge_restart(self.screen(-5), 2.1, "the switch back"))
        self.assertIn("kept its time",
                      t3_clock.judge_restart(self.screen(267), 2.1, "the switch back"))
        self.assertIn("no roll bar",
                      t3_clock.judge_restart(self.screen(0, lift=0), 2.1, "the wake"))

    def reading(self, uptime, loop, render, rest=0, disk=0):
        return {"uptime": uptime, "threads": {800: (800, loop, "exe"),
                                              801: (800, render, "render console"),
                                              802: (800, disk, "vtium:disk$0"),
                                              790: (790, rest, "vtium")}}

    def test_the_cost(self):
        # 6 s at 75 frames a second: the loop ran 72 ms, the render thread
        # 90 ms; 6 s under off: each ran 0.6 ms
        on = (self.reading(100.0, 0, 0), self.reading(106.0, 72e6, 90e6))
        off = (self.reading(110.0, 72e6, 90e6), self.reading(116.0, 72.6e6, 90.6e6))
        got = t3_clock.cost(on, off, self.seconds([75] * 5), self.HZ, 4)
        self.assertEqual(got["frames_per_s"], 75.0)
        self.assertAlmostEqual(got["loop_cpu_ms"], (12 - 0.1) / 75, places=3)
        self.assertAlmostEqual(got["render_cpu_ms"], (15 - 0.1) / 75, places=3)
        self.assertEqual(got["rest_cpu_ms"], 0.0)
        self.assertAlmostEqual(got["frame_cpu_ms"], (11.9 + 14.9) / 75, places=3)
        self.assertAlmostEqual(got["snapshot_share_max"], 11.9 / 26.8, places=3)
        self.assertEqual(got["threads_cpu_ms"]["loop exe"], round(11.9 / 75, 4))
        self.assertEqual(got["mode_hz"], 74.99)
        self.assertIn("the snapshot's share at most 44%", t3_clock.summary(got))
        # what cannot be measured fails the check
        self.assertIn("fewer than 3", t3_clock.cost(on, off, self.seconds([75]), self.HZ,
                                                     4)["error"])
        self.assertIn("no frame", t3_clock.cost(on, off, self.seconds([0, 0, 0]), self.HZ,
                                                4)["error"])
        bare = ({"uptime": 100.0, "threads": {}}, {"uptime": 106.0, "threads": {}})
        self.assertIn("no thread", t3_clock.cost(bare, off, self.seconds([75] * 5), self.HZ,
                                                 4)["error"])
        no_render = tuple({"uptime": r["uptime"], "threads": {790: r["threads"][790]}}
                          for r in on)
        self.assertIn("render thread", t3_clock.cost(no_render, off, self.seconds([75] * 5),
                                                     self.HZ, 4)["error"])
        self.assertIn("not measured", t3_clock.summary({"error": "x"}))

    def test_the_figures_reach_the_records(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertIsNone(t3_clock.saved_figures(d))
            with open(t3_clock.figures_path(d), "w") as f:
                json.dump({"frame_cpu_ms": 0.3}, f)
            self.assertEqual(t3_clock.saved_figures(d), {"frame_cpu_ms": 0.3})

    def test_the_variants(self):
        for variant in t3_scenario.CLOCK_VARIANTS:
            with self.subTest(variant):
                v = t3_scenario.VARIANTS[variant]
                gl = t3_scenario.VARIANTS["gl-1280x800"]
                for key in ("device", "display", "conf", "renderer", "capture", "memory_mb"):
                    self.assertEqual(v[key], gl[key])
                self.assertIn("filters", v["tree_features"])
                self.assertLessEqual(set(gl["tree_features"]), set(v["tree_features"]))
                # it logs in under the built-in vtlook, so its login settles
                self.assertNotIn("conf_extra", v)
                self.assertTrue(v["looks"] and v["agent"])
                self.assertFalse(v["vt_switch"])
                self.assertEqual(v["screens"], [])
                self.assertEqual(t3_scenario.variant_cases(variant), v["checks"])
                for check in v["checks"]:
                    self.assertIn(check, t3_scenario.CHECK_RUNS)
                    self.assertEqual(check in t3_evaluate.NO_BASELINE, check != t3_clock.OFF)
                    self.assertEqual(t3_evaluate.describe(check), (t3_clock.CHECKS[check], None))
                self.assertNotIn(variant, t3_scenario.DEFAULT_VARIANTS)
        four, one = (t3_scenario.VARIANTS[v] for v in t3_scenario.CLOCK_VARIANTS)
        self.assertEqual((four["cpus"], one["cpus"]), (4, 1))
        self.assertEqual(four["checks"], [t3_clock.OFF, t3_clock.REFRESH, t3_clock.BLANK,
                                          t3_clock.SWITCH, t3_clock.COST])
        self.assertEqual(one["checks"], [t3_clock.COST])
        # clock-off's capture is the one case a baseline judges, unapproved
        # until the maintainer reviews it
        self.assertEqual(t3_evaluate.baseline_for("gl-1280x800-clock", t3_clock.OFF)[0],
                         os.path.join(t3_common.BASELINES, "gl-1280x800-clock", "clock-off.png"))
        self.assertIn("gl-1280x800-clock/clock-off", t3_evaluate.UNAPPROVED)
        self.assertEqual(t3_evaluate.baseline_for("gl-1280x800-clock-1cpu", t3_clock.COST),
                         (None, None))

    def test_the_looks(self):
        # the disc carries tier 3's vtlooks and setup installs them where
        # vtium.conf's vtlook finds them; roll's period in t3-roll is the
        # one the bar's place is read with
        looks = os.path.join(t3_common.GUEST, "looks")
        self.assertEqual(sorted(os.listdir(looks)),
                         sorted([t3_clock.ROLL + ".vtlook", t3_clock.ROLL_AFTERGLOW + ".vtlook",
                                 t3_ghostty.LOOK + ".vtlook"]))
        with open(os.path.join(looks, t3_clock.ROLL + ".vtlook")) as f:
            roll = f.read()
        self.assertIn("[spatial roll]\nperiod = %d\n" % t3_clock.ROLL_PERIOD, roll)
        with open(os.path.join(looks, t3_clock.ROLL_AFTERGLOW + ".vtlook")) as f:
            both = f.read()
        self.assertLess(both.index("[spatial roll]"), both.index("[spatial afterglow]"))
        with open(os.path.join(t3_common.GUEST, "setup")) as f:
            self.assertIn('install -Dm644 -t /etc/vtium/looks "$disc"/looks/*.vtlook', f.read())
        with tempfile.TemporaryDirectory() as d:
            tar = os.path.join(d, "tree.tar")
            with tarfile.open(tar, "w"):
                pass
            impl = {"tar": tar, "features": {}}
            with mock.patch.object(t3_scenario, "make_iso"), \
                    mock.patch.object(t3_scenario, "TEXT_FONTS", []):
                t3_scenario.build_disc("gl-1280x800-clock", d, impl)
            self.assertEqual(sorted(os.listdir(os.path.join(d, "disc", "looks"))),
                             sorted(os.listdir(looks)))
            # the screen the checks draw is on the disc with the others
            self.assertIn(t3_clock.SCREEN + ".sh", os.listdir(os.path.join(d, "disc", "screens")))

    def test_the_agent_refuses_other_clock_values(self):
        # values the agent writes into vtium.conf and passes to nothing
        # else; each one outside its pattern is refused before anything runs
        with open(os.path.join(t3_common.GUEST, "t3-agent")) as f:
            agent = f.read()
        for request in ('"clock-conf "*)', "clock-cpu)"):
            self.assertIn("\n        %s" % request, agent)
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        ask = HeadsTest.start_agent(self, d.name)
        bad = ["clock-conf t3-roll refresh", "clock-conf t3-roll refresh 0 now",
               "clock-conf T3-roll refresh 0", "clock-conf ../roll refresh 0",
               "clock-conf t3-roll fast 0", "clock-conf t3-roll refresh -1",
               "clock-conf t3-roll refresh 0;id", "clock-conf $(touch pwned) refresh 0",
               "clock-conf t3-roll off 3&&touch pwned", "clock-conf -roll refresh 0"]
        for n, request in enumerate(bad, 1):
            with self.subTest(request):
                self.assertEqual(ask(n, request), ["refused %s" % request])
        self.assertEqual(os.listdir(d.name), [])


class UseCasesTest(unittest.TestCase):
    """Tier 3's runner of vtium-config's use cases (t3_use_cases): the
    variant and its cases, the plan read back, the session's script playing
    a plan's steps against a stand-in for vtium-config, the agent's answers
    read back, and the judge of each check over the console's log, the
    screen, the commands' output and vtium-config's exit status."""

    PLAN = "\n".join([
        "plan\t1", "case\tlooks/use-it", "kind\thow-do-i", "title\tHow do I use it?",
        "waits-for\ta decision", "terminal\t100x40", "head\tconsole", "starts\ttui",
        "file\t/etc/vtium/vtium.conf", "device\tdisplay Virtual-1 RHT:0x1234:",
        "draft\tfrom-installed",
        "check\t0\t12\tthe start\tconsole draws vtium-builtin",
        "step\t1\t14\tGo to the Looks tab.", "macro\t1\tClick \"Looks\"",
        "check\t1\t15\tafter step 1\tscreen shows \"Font sets\"",
        "step\t2\t16\tPress q to quit.", "offered\t2\tq\tQuit", "macro\t2\tq",
        "step\t3\t17\tRun `vtium-config install`.", "command\t3\tvtium-config install",
        "step\t4\t18\tRestart vtium.", "restart\t4",
        "check\t4\t20\tthe restart\tconsole draws mono",
        "check\t4\t21\tthe restart\tinstalled has \"mono\"",
        "look-for\t4\tthe console in mono",
        ""])

    def plan(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        path = os.path.join(d.name, "plan.tsv")
        with open(path, "w") as f:
            f.write(self.PLAN)
        return t3_use_cases.read_plan(path)

    def test_the_variant_plays_every_case_once_each_with_a_caption(self):
        names = t3_use_cases.case_names()
        self.assertGreaterEqual(len(names), 26)
        self.assertIn("looks/create-a-new-look", names)
        self.assertEqual(t3_scenario.variant_cases(t3_use_cases.VARIANT),
                         [t3_use_cases.case_id(n) for n in names])
        self.assertEqual(t3_use_cases.case_id("looks/create-a-new-look"),
                         "looks--create-a-new-look")
        for case in t3_scenario.variant_cases(t3_use_cases.VARIANT):
            self.assertIn(case, t3_evaluate.NO_BASELINE)
            self.assertIn(t3_use_cases.title_of(t3_use_cases.NAMES[case]),
                          t3_evaluate.CHECKS[case])
            self.assertIs(t3_scenario.CHECK_RUNS[case], t3_use_cases.CHECK_RUNS[case])
        v = t3_scenario.VARIANTS[t3_use_cases.VARIANT]
        self.assertTrue(v["agent"])
        self.assertFalse(v["login"])
        self.assertFalse(v.get("first_switch", True))

    def test_a_prefix_skips_unselected_cases_and_must_match_one(self):
        vm = types.SimpleNamespace(skipped={})
        errors = {}
        with mock.patch.dict(os.environ, T3_USE_CASE="looks/create"):
            t3_use_cases.run_case("heads/example", {}, vm, None, {}, errors, LOG)
        self.assertEqual(errors, {})
        self.assertIn("looks/create", vm.skipped["heads--example"])
        with mock.patch.dict(os.environ, T3_USE_CASE="no-such-case/"), \
                mock.patch.object(t3_use_cases, "build_program", side_effect=AssertionError), \
                self.assertRaisesRegex(RuntimeError, "no-such-case/"):
            t3_use_cases.write_disc(None, None)

    def test_a_plan_reads_back_its_steps_actions_and_checks(self):
        plan = self.plan()
        self.assertEqual(plan["case"], "looks/use-it")
        self.assertEqual(plan["waits_for"], "a decision")
        self.assertEqual(plan["terminal"], (100, 40))
        self.assertEqual(plan["head"], "console")
        self.assertEqual(plan["starts"], "tui")
        self.assertEqual(plan["start"], [{"line": 12, "at": "the start",
                                          "text": "console draws vtium-builtin"}])
        self.assertEqual([s["number"] for s in plan["steps"]], [1, 2, 3, 4])
        one, two, three, four = plan["steps"]
        self.assertEqual(one["sentence"], "Go to the Looks tab.")
        self.assertEqual(one["line"], 14)
        self.assertEqual(one["actions"], [("macro", "Click \"Looks\"")])
        self.assertEqual(two["actions"], [("offered", "[q] Quit"), ("macro", "q")])
        self.assertEqual(three["actions"], [("command", "vtium-config install")])
        self.assertEqual(four["actions"], [("restart", None)])
        self.assertEqual([c["text"] for c in four["checks"]],
                         ["console draws mono", "installed has \"mono\""])
        self.assertEqual(four["look_for"], ["the console in mono"])
        # the session plays the macro lines and commands, the agent the restart
        self.assertTrue(t3_use_cases.for_session(one))
        self.assertTrue(t3_use_cases.for_session(two))
        self.assertTrue(t3_use_cases.for_session(three))
        self.assertFalse(t3_use_cases.for_session(four))
        # the keys from the start up to a step, which played as a macro
        # reach the same screen; a label check presses no key
        self.assertEqual(t3_use_cases.keys_so_far(plan, 3),
                         ["Set Live", "Click \"Looks\"", "q", "$ vtium-config install"])

    def test_a_task_at_the_shell_starts_there_in_the_keys_from_the_start(self):
        # vtium-config opens before the first step only where the plan
        # starts in the TUI; at the shell, it opens at the first macro line,
        # and again at a macro line after a command, which runs once it left
        plan = t3_use_cases.read_plan(self.write_plan([
            "plan\t1", "case\tlooks/add", "starts\tshell",
            "step\t1\t10\tRun `vtium-config look add big`.",
            "command\t1\tvtium-config look add big",
            "step\t2\t11\tGo to the Looks tab.", "macro\t2\tClick \"Looks\"",
            "step\t3\t12\tPress q to quit.", "offered\t3\tq\tQuit", "macro\t3\tq",
            "step\t4\t13\tRun `vtium-config install`.", "command\t4\tvtium-config install",
            "step\t5\t14\tGo to the Looks tab.", "macro\t5\tClick \"Looks\"", ""]))
        self.assertEqual(plan["starts"], "shell")
        self.assertEqual(t3_use_cases.keys_so_far(plan, 1), ["$ vtium-config look add big"])
        self.assertEqual(t3_use_cases.keys_so_far(plan, 5),
                         ["$ vtium-config look add big", "Set Live", "Click \"Looks\"", "q",
                          "$ vtium-config install", "Set Live", "Click \"Looks\""])
        # a plan that names no start starts at the shell, since a runner
        # opens vtium-config before the first step only where the plan says
        plan = t3_use_cases.read_plan(self.write_plan(["plan\t1", "case\tlooks/add", ""]))
        self.assertEqual(plan["starts"], "shell")

    def test_a_program_s_grid_and_an_edit_in_another_editor_read_back(self):
        # the session writes a program's request for a grid; the agent saves
        # vtium.conf as root, so the session plays nothing of an edit
        plan = t3_use_cases.read_plan(self.write_plan([
            "plan\t1", "case\tlooks/resize", "starts\ttui",
            "step\t1\t10\tGo to the Looks tab.", "macro\t1\tClick \"Looks\"",
            "step\t2\t11\tEdit vtium.conf in another editor.",
            "edit\t2\t/etc/vtium/vtium.conf",
            "step\t3\t14\tA program asks for a grid of 100x40.", "grid\t3\t100x40", ""]))
        one, two, three = plan["steps"]
        self.assertEqual(two["actions"], [("edit", "/etc/vtium/vtium.conf")])
        self.assertEqual(three["actions"], [("grid", "100x40")])
        self.assertFalse(t3_use_cases.for_session(two))
        self.assertTrue(t3_use_cases.for_session(three))
        self.assertEqual(t3_use_cases.keys_so_far(plan, 3),
                         ["Set Live", "Click \"Looks\"",
                          "# /etc/vtium/vtium.conf saved in another editor",
                          "# a program asks for a grid of 100x40"])

    def test_an_edit_as_text_reads_back_before_the_key_that_runs_the_editor(self):
        # the session hands the person's editor the step's text, edits/N,
        # before it presses the key that runs the editor
        plan = t3_use_cases.read_plan(self.write_plan([
            "plan\t1", "case\tinstall-and-restore/save", "starts\ttui",
            "step\t1\t10\tPress e to edit as text.", "offered\t1\te\tEdit as text",
            "editor\t1", "macro\t1\te", ""]))
        one, = plan["steps"]
        self.assertEqual(one["actions"],
                         [("offered", "[e] Edit as text"), ("editor", None), ("macro", "e")])
        self.assertTrue(t3_use_cases.for_session(one))
        self.assertEqual(t3_use_cases.keys_so_far(plan, 1),
                         ["Set Live", "# the editor saves the text of step 1", "e"])

    def test_an_edit_in_another_editor_is_the_agent_s(self):
        asked = []

        def ask(request, timeout=30):
            asked.append(request)
            return answer
        run = t3_use_cases.Run.__new__(t3_use_cases.Run)
        run.vm, run.name, run.log = types.SimpleNamespace(ask=ask), "looks/edit", lambda _: None
        run.step, run.left = 0, None
        edit = {"number": 2, "line": 11, "sentence": "Edit vtium.conf in another editor.",
                "actions": [("edit", "/etc/vtium/vtium.conf")], "checks": [], "look_for": []}
        answer = ["edited"]
        run.play(edit)
        self.assertEqual(asked, ["uc-edit looks/edit 2"])
        answer = ["install: cannot create regular file"]
        with self.assertRaises(RuntimeError) as e:
            run.play(edit)
        self.assertIn("did not save vtium.conf at step 2", str(e.exception))

    def write_plan(self, rows):
        path = os.path.join(tempfile.mkdtemp(), "plan.tsv")
        self.addCleanup(shutil.rmtree, os.path.dirname(path))
        with open(path, "w") as f:
            f.write("\n".join(rows))
        return path

    def test_a_key_on_the_console_reads_back_as_the_trial_and_its_key(self):
        path = os.path.join(tempfile.mkdtemp(), "plan.tsv")
        self.addCleanup(shutil.rmtree, os.path.dirname(path))
        with open(path, "w") as f:
            f.write("\n".join([
                "plan\t1", "case\tlooks/save", "step\t1\t10\tPress Ctrl-S to save.",
                "macro\t1\tCtrl+S",
                "step\t2\t11\tPress k on the console to keep the new configuration.",
                "trial\t2", "console\t2\tk",
                "check\t2\t12\tafter step 2\tinstalled has \"mono\"", ""]))
        plan = t3_use_cases.read_plan(path)
        one, two = plan["steps"]
        self.assertEqual(two["actions"], [("trial", None), ("console", "k")])
        # the session plays the save, and the driver presses the key
        self.assertTrue(t3_use_cases.for_session(one))
        self.assertFalse(t3_use_cases.for_session(two))
        self.assertTrue(t3_use_cases.on_console(two))
        self.assertFalse(t3_use_cases.on_console(one))
        self.assertEqual(t3_use_cases.keys_so_far(plan, 2),
                         ["Set Live", "Ctrl+S", "# k on the console"])
        self.assertEqual(t3_use_cases.console_qcodes("k"), ["k"])
        self.assertEqual(t3_use_cases.console_qcodes("Esc"), ["esc"])
        self.assertEqual(t3_use_cases.console_qcodes("Enter"), ["ret"])

    def test_a_case_the_guest_lacks_a_device_for_is_skipped_and_no_other(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        # a stand-in for the use-case reader, which cannot map one case's
        # devices onto the guest's, and cannot plan another at all
        program = os.path.join(d.name, "use-cases")
        with open(program, "w") as f:
            f.write("#!/bin/sh\nfor a; do last=$a; done\n"
                    "case $last in *no-edid) echo \"use-cases: the guest has 0 displays on a card "
                    "with no path\" >&2; exit 3;; *broken) echo \"use-cases: a line that does "
                    "not read\" >&2; exit 2;; esac\n"
                    "mkdir -p \"$3/$last\" && : > \"$3/$last/plan.tsv\"\n"
                    "case $last in *log-in) printf 'step\\t2\\nlogin\\t2\\n' "
                    "> \"$3/$last/plan.tsv\";; esac\n")
        os.chmod(program, 0o755)
        plans = os.path.join(d.name, "plans")
        names = ["heads/no-edid", "heads/broken", "looks/new", "looks/log-in"]
        unplanned = t3_use_cases.plan_cases(program, plans, "guest.devices", names)
        self.assertEqual(sorted(unplanned), ["heads/broken", "heads/no-edid", "looks/log-in"])
        # a case that logs out of the console would end the session that
        # plays it, so this runner skips it
        self.assertEqual(unplanned["looks/log-in"], (True, t3_use_cases.LOGS_OUT))
        self.assertEqual(unplanned["heads/no-edid"][0], True)
        self.assertIn("0 displays on a card with no path", unplanned["heads/no-edid"][1])
        self.assertEqual(unplanned["heads/broken"], (False, "use-cases: a line that does not read"))
        self.assertTrue(os.path.isfile(os.path.join(plans, "looks", "new", "plan.tsv")))
        work = os.path.join(d.name, "work")
        os.makedirs(os.path.join(work, "use-cases"))
        t3_use_cases.save_unplanned(work, unplanned)
        # the case the guest lacks a device for is skipped with the reader's
        # reason, and the guest is never asked anything for it
        vm = types.SimpleNamespace(serial=os.path.join(d.name, "serial.log"), skipped={},
                                   ask=mock.Mock(side_effect=AssertionError("asked")))
        open(vm.serial, "w").close()
        caps, errors, said = {}, {}, []
        t3_use_cases.run_case("heads/no-edid", {}, vm, work, caps, errors, said.append)
        self.assertEqual((caps, errors), ({}, {}))
        self.assertEqual(list(vm.skipped), ["heads--no-edid"])
        self.assertIn("cannot run on this guest", vm.skipped["heads--no-edid"])
        self.assertIn("0 displays on a card with no path", vm.skipped["heads--no-edid"])
        # the status skip passes; a case that also has an error fails
        case = "heads-and-rules--show-a-terminal-on-a-display-that-reports-no-edid"
        meta = {"skipped": {case: vm.skipped["heads--no-edid"]}, "errors": {}}
        entry = t3_evaluate.evaluate("use-cases", case, None, meta, LOG)
        self.assertEqual(entry["status"], "skip")
        self.assertIn("cannot run on this guest", entry["note"])
        meta["errors"][case] = "the session could not start"
        entry = t3_evaluate.evaluate("use-cases", case, None, meta, LOG)
        self.assertEqual(entry["status"], "fail")
        # the case the reader could not plan for another reason fails at its
        # start, with the reader's reason, and keeps its evidence as any
        # case does
        with mock.patch.object(t3_use_cases.t3_heads, "serial_size", lambda _vm: 0):
            run = t3_use_cases.Run(vm, work, "heads/broken", lambda _: None)
        with self.assertRaises(RuntimeError) as e:
            run.machine()
        self.assertIn("the use-case reader cannot plan the case on this guest", str(e.exception))
        self.assertIn("a line that does not read", str(e.exception))
        # nothing played, so vtium-config never opened
        self.assertEqual(t3_use_cases.keys_so_far(run.plan, 0), [])

    def played(self, steps, shows_trial=True):
        """Run.play over `steps` against a stand-in guest whose session
        plays each step it is handed at once, except a step that saves,
        which plays until a key on the console answers its trial; the
        console logs TRIAL_SHOWN as the save begins when `shows_trial`.
        Returns the keys pressed on the console, the requests the agent
        got, and the error, or None."""
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        serial = os.path.join(d.name, "serial.log")
        open(serial, "w").close()
        keys, asked, state = [], [], {"saving": None}

        def ask(request, timeout=30):
            asked.append(request)
            words = request.split()
            if words[0] == "uc-step":
                if words[2] == "1":
                    state["saving"] = 1
                    if shows_trial:
                        with open(serial, "a") as f:
                            f.write("[ 3.0] vtium[9]: %s\n" % t3_use_cases.TRIAL_SHOWN)
                return ["handed"]
            if words[0] == "uc-wait":
                if words[2] == str(state["saving"]):
                    return ["running"]
                return ["played ok", "exited no"]
            return []

        def press(*qcodes):
            keys.append(qcodes)
            state["saving"] = None
        vm = types.SimpleNamespace(serial=serial, ask=ask, keys=press)
        run = t3_use_cases.Run.__new__(t3_use_cases.Run)
        run.vm, run.name, run.log, run.since = vm, "looks/save", lambda _: None, 0
        run.plan = {"steps": steps}
        run.trial_seen, run.kept, run.step, run.left = 0, 0, 0, None
        run.wait = {"done": True}
        with mock.patch.object(t3_use_cases, "STEP_TIMEOUT", 2), \
                mock.patch.object(t3_use_cases, "TRIAL_TIMEOUT", 1):
            try:
                for n, step in enumerate(steps):
                    run.play(step, steps[n + 1] if n + 1 < len(steps) else None)
            except RuntimeError as e:
                return keys, asked, str(e)
        return keys, asked, None

    def test_a_trial_is_kept_by_the_case_s_key_on_the_console_and_by_nothing_else(self):
        save = {"number": 1, "line": 10, "sentence": "Press Ctrl-S to save.",
                "actions": [("macro", "Ctrl+S")], "checks": [], "look_for": []}
        keep = {"number": 2, "line": 11, "sentence": "Press k on the console.",
                "actions": [("trial", None), ("console", "k")], "checks": [], "look_for": []}
        # the save plays on while the case's key answers its trial
        keys, asked, why = self.played([save, keep])
        self.assertIsNone(why)
        self.assertEqual(keys, [("k",)])
        self.assertEqual(asked[-1], "uc-wait looks/save 1")
        # a save that no key on the console follows keeps no trial: the
        # driver presses nothing, and the save's trial runs out
        keys, asked, why = self.played([save])
        self.assertEqual(keys, [])
        self.assertIn("did not play within", why)
        # a key on the console waits for the trial it answers
        keys, asked, why = self.played([save, keep], shows_trial=False)
        self.assertEqual(keys, [])
        self.assertIn("the console shows no trial", why)

    @staticmethod
    def read(path):
        with open(path) as f:
            return f.read()

    def session(self, plan_text, config):
        """Starts guest/t3-use-cases on the plan `plan_text` of the case
        looks/use-it, with `config` as vtium-config's stand-in; returns
        (tell, out) where tell(request) hands it a request through its pipe
        and waits for the step's done file, and out is its folder."""
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        plans = os.path.join(d.name, "plans")
        os.makedirs(os.path.join(plans, "looks", "use-it"))
        with open(os.path.join(plans, "looks", "use-it", "plan.tsv"), "w") as f:
            f.write(plan_text)
        fake = os.path.join(d.name, "vtium-config")
        with open(fake, "w") as f:
            f.write(config)
        os.chmod(fake, 0o755)
        ctl = os.path.join(d.name, "steps")
        os.mkfifo(ctl)
        out = os.path.join(d.name, "out")
        events = os.path.join(d.name, "events")
        proc = subprocess.Popen(
            ["bash", os.path.join(t3_common.GUEST, "t3-use-cases")],
            env=dict(os.environ, HOME=d.name, T3_UC_PLANS=plans, T3_UC_CTL=ctl,
                     T3_UC_OUT=out, T3_UC_CONFIG=fake, T3_EVENTS=events,
                     T3_UC_TTY=os.path.join(d.name, "tty"),
                     T3_UC_LINE_LIMIT="10", T3_UC_LEAVE_LIMIT="2"),
            stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            start_new_session=True)

        def stop():
            os.killpg(proc.pid, signal.SIGKILL)
            proc.wait()
        self.addCleanup(stop)
        deadline = time.time() + 10
        while not (os.path.exists(events) and "T3-USE-CASES ready" in self.read(events)):
            self.assertLess(time.time(), deadline, "the session never said it was ready")
            time.sleep(0.05)
        case = os.path.join(out, "looks--use-it")

        def tell(request, done=None):
            with open(ctl, "w") as f:
                f.write(request + "\n")
            if done is None:
                return
            deadline = time.time() + 20
            while not os.path.exists(os.path.join(case, done)):
                self.assertLess(time.time(), deadline, "no %s after %s" % (done, request))
                time.sleep(0.05)
        return tell, case

    def test_the_session_waits_quietly_for_its_pipe(self):
        # the agent makes the pipe when it hands over the first step; until
        # then the session's screen, which a demonstration video records,
        # stays as it is
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        events, err = os.path.join(d.name, "events"), os.path.join(d.name, "stderr")
        with open(err, "w") as stderr:
            proc = subprocess.Popen(
                ["bash", os.path.join(t3_common.GUEST, "t3-use-cases")],
                env=dict(os.environ, HOME=d.name, T3_UC_PLANS=d.name,
                         T3_UC_CTL=os.path.join(d.name, "run", "steps"),
                         T3_UC_OUT=os.path.join(d.name, "out"), T3_EVENTS=events),
                stdin=subprocess.DEVNULL, stdout=stderr, stderr=stderr,
                start_new_session=True)
        self.addCleanup(lambda: (os.killpg(proc.pid, signal.SIGKILL), proc.wait()))
        deadline = time.time() + 10
        while not (os.path.exists(events) and "T3-USE-CASES ready" in self.read(events)):
            self.assertLess(time.time(), deadline, "the session never said it was ready")
            time.sleep(0.05)
        time.sleep(0.5)
        self.assertEqual(self.read(err), "")

    # vtium-config's stand-in: it records each macro line it reads, writes
    # each line's fields file and then its step file as the player does, its
    # action bar offering [q] Quit, writes no fields file for the line Bare,
    # as the player writes none for a screen with no viewer, writes
    # failure.txt for the line Fail, and leaves with status 0 at the line q.
    FAKE = """#!/bin/bash
while [ $# -gt 0 ]; do [ "$1" = --macro-debug ] && dbg=$2; shift; done
# the player refuses a debug folder that exists, and makes it
[ -e "$dbg" ] && { echo "$dbg exists already" >&2; exit 1; }
mkdir "$dbg"
n=0
while IFS= read -r line; do
    n=$((n + 1))
    echo "$line" >> "$dbg/../lines"
    if [ "$line" = Fail ]; then echo "no such label" > "$dbg/failure.txt"; continue; fi
    [ "$line" = Bare ] ||
        printf 'Line\\t%s\\n' "$line" > "$(printf '%s/step-%04d.fields' "$dbg" "$n")"
    printf 'screen after %s\\n [q]   Quit\\n' "$line" > "$(printf '%s/step-%04d.txt' "$dbg" "$n")"
    [ "$line" = q ] && exit 0
done
"""

    def test_the_session_plays_a_step_s_macro_lines_and_commands_in_order(self):
        tell, case = self.session(self.PLAN, self.FAKE)
        tell("step looks/use-it 1", "step-1/done")
        with open(os.path.join(case, "lines")) as f:
            self.assertEqual(f.read().splitlines(), ["Set Live", "Click \"Looks\""])
        with open(os.path.join(case, "step-1", "played")) as f:
            self.assertEqual(f.read(), "ok\n")
        with open(os.path.join(case, "step-1", "screen")) as f:
            self.assertEqual(f.read(), "screen after Click \"Looks\"\n [q]   Quit\n")
        # the fields of that screen, from the fields file beside its step file
        with open(os.path.join(case, "step-1", "fields")) as f:
            self.assertEqual(f.read(), "Line\tClick \"Looks\"\n")
        with open(os.path.join(case, "exited")) as f:
            self.assertEqual(f.read(), "no\n")
        tell("step looks/use-it 2", "step-2/done")
        with open(os.path.join(case, "lines")) as f:
            self.assertEqual(f.read().splitlines()[2:], ["q"])
        with open(os.path.join(case, "step-2", "screen")) as f:
            self.assertEqual(f.read(), "screen after q\n [q]   Quit\n")
        deadline = time.time() + 5
        while self.read(os.path.join(case, "exited")) == "no\n":
            self.assertLess(time.time(), deadline)
            time.sleep(0.05)
        self.assertEqual(self.read(os.path.join(case, "exited")), "0\n")
        # the command runs at the session's shell once vtium-config left;
        # the restart is the agent's, so the session's step 4 plays nothing
        plan = self.PLAN.replace("command\t3\tvtium-config install",
                                 "command\t3\techo installed; exit 3")
        tell2, case2 = self.session(plan, self.FAKE)
        tell2("step looks/use-it 3", "step-3/done")
        with open(os.path.join(case2, "said")) as f:
            self.assertEqual(f.read(), "installed\n")
        with open(os.path.join(case2, "commands")) as f:
            self.assertEqual(f.read(), "status 3 of `echo installed; exit 3`\n")
        tell2("step looks/use-it 4", "step-4/done")
        self.assertFalse(os.path.exists(os.path.join(case2, "lines")))

    # vtium-config's stand-in for an edit as text: at the line e it runs the
    # person's editor, $VISUAL, on a file of its own, as Edit as text runs
    # it on a copy of vtium.conf, and records each line as FAKE does.
    EDITS = FAKE.replace(
        '    [ "$line" = q ] && exit 0\n',
        '    [ "$line" = e ] && sh -c "$VISUAL \\"\\$1\\"" sh "$dbg/../edited"\n'
        '    [ "$line" = q ] && exit 0\n')

    def test_the_session_hands_the_person_s_editor_the_step_s_text(self):
        plan = self.PLAN.replace(
            "step\t2\t16\tPress q to quit.\noffered\t2\tq\tQuit\nmacro\t2\tq",
            "step\t2\t16\tPress e to edit as text.\noffered\t2\te\tEdit as text\n"
            "editor\t2\nmacro\t2\te")
        self.assertIn("editor\t2", plan)
        fake = self.EDITS.replace("[q]   Quit", "[e]   Edit as text")
        tell, case = self.session(plan, fake)
        edits = os.path.join(os.path.dirname(os.path.dirname(case)), "plans", "looks",
                             "use-it", "edits")
        os.makedirs(edits)
        with open(os.path.join(edits, "2"), "w") as f:
            f.write("version = 1\nfont-size = 12\n")
        tell("step looks/use-it 1", "step-1/done")
        tell("step looks/use-it 2", "step-2/done")
        self.assertEqual(self.read(os.path.join(case, "step-2", "played")), "ok\n")
        self.assertEqual(self.read(os.path.join(case, "edited")),
                         "version = 1\nfont-size = 12\n")

    def test_the_session_writes_a_program_s_request_for_a_grid_on_its_terminal(self):
        plan = self.PLAN.replace("command\t3\tvtium-config install", "grid\t3\t100x40")
        tell, case = self.session(plan, self.FAKE)
        tell("step looks/use-it 3", "step-3/done")
        self.assertEqual(self.read(os.path.join(case, "step-3", "played")), "ok\n")
        tty = os.path.join(os.path.dirname(case), "..", "tty")
        self.assertEqual(self.read(tty), "\x1b[8;40;100t")
        # a grid that is not COLSxROWS fails the step and writes nothing more
        plan = self.PLAN.replace("command\t3\tvtium-config install", "grid\t3\t100x40;id")
        tell, case = self.session(plan, self.FAKE)
        tell("step looks/use-it 3", "step-3/done")
        self.assertEqual(self.read(os.path.join(case, "step-3", "played")),
                         "failed\n100x40;id is not a grid of COLSxROWS\n")
        self.assertFalse(os.path.exists(os.path.join(os.path.dirname(case), "..", "tty")))

    def test_a_step_whose_screen_has_no_fields_file_keeps_none(self):
        # the session keeps a fields file for the step only when the player
        # wrote one beside the screen, so the host reports a field check
        # after a screen with none as the stand-in runner does
        plan = self.PLAN.replace("macro\t1\tClick \"Looks\"", "macro\t1\tBare")
        tell, case = self.session(plan, self.FAKE)
        tell("step looks/use-it 1", "step-1/done")
        self.assertEqual(self.read(os.path.join(case, "step-1", "screen")),
                         "screen after Bare\n [q]   Quit\n")
        self.assertFalse(os.path.exists(os.path.join(case, "step-1", "fields")))
        # the agent's uc-evidence sends the session's folder as it is
        out = subprocess.run(["bash", "-c", "tar -C \"$1\" --exclude=macro -czf - . | "
                              "base64 -w 76 | sed 's/^/files /'", "bash", case],
                             capture_output=True, text=True, check=True)
        evidence = out.stdout.splitlines()

        def ask(request, timeout=30):
            if request.startswith("uc-wait"):
                return ["played ok", "screen screen after Bare", "exited no"]
            return evidence if request.startswith("uc-evidence") else []
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        serial = os.path.join(d.name, "serial.log")
        open(serial, "w").close()
        run = t3_use_cases.Run.__new__(t3_use_cases.Run)
        run.vm, run.name, run.since, run.dir = (types.SimpleNamespace(serial=serial, ask=ask),
                                                "looks/use-it", 0, d.name)
        run.plan, run.waited = {"head": "console"}, 0
        run.wait_step(1)
        check = "field \"Line\" shows \"Bare\""
        self.assertIsNone(run.fields())
        self.assertEqual(t3_use_cases.judge(check, run.state(check)),
                         "the player wrote no fields file beside the screen")

    def test_the_session_stops_a_step_at_a_macro_line_that_fails(self):
        plan = self.PLAN.replace("macro\t1\tClick \"Looks\"", "macro\t1\tFail\nmacro\t1\tq")
        tell, case = self.session(plan, self.FAKE)
        tell("step looks/use-it 1", "step-1/done")
        with open(os.path.join(case, "step-1", "played")) as f:
            played = f.read()
        self.assertTrue(played.startswith("failed\nthe macro line Fail failed:\n"), played)
        self.assertIn("no such label", played)
        with open(os.path.join(case, "lines")) as f:
            self.assertEqual(f.read().splitlines(), ["Set Live", "Fail"])
        # a command while vtium-config still runs fails its step
        plan = self.PLAN.replace("macro\t2\tq", "macro\t2\tx")
        tell, case = self.session(plan, self.FAKE)
        tell("step looks/use-it 2", "step-2/done")
        tell("step looks/use-it 3", "step-3/done")
        with open(os.path.join(case, "step-3", "played")) as f:
            self.assertIn("comes while vtium-config still runs", f.read())
        tell("end looks/use-it", "ended")

    def test_the_session_presses_a_labelled_key_only_when_the_screen_offers_it(self):
        # a case may start with a labelled Press: the session starts
        # vtium-config and reads the screen it opened on, whose bar offers
        # [q] Quit, read with one space between words
        plan = self.PLAN.replace("macro\t1\tClick \"Looks\"", "offered\t1\tq\tQuit\nmacro\t1\tq")
        tell, case = self.session(plan, self.FAKE)
        tell("step looks/use-it 1", "step-1/done")
        with open(os.path.join(case, "step-1", "played")) as f:
            self.assertEqual(f.read(), "ok\n")
        with open(os.path.join(case, "lines")) as f:
            self.assertEqual(f.read().splitlines(), ["Set Live", "q"])
        # a label the screen lacks fails the step, naming the key and the
        # label, and the key is not pressed
        plan = self.PLAN.replace("offered\t2\tq\tQuit", "offered\t2\tq\tFly away")
        tell, case = self.session(plan, self.FAKE)
        tell("step looks/use-it 1", "step-1/done")
        tell("step looks/use-it 2", "step-2/done")
        with open(os.path.join(case, "step-2", "played")) as f:
            played = f.read()
        self.assertTrue(played.startswith(
            "failed\nthe screen does not offer the key q with the label \"Fly away\", "
            "as \"[q] Fly away\", so the key is not pressed:\n"), played)
        self.assertIn("screen after Click \"Looks\"", played)
        with open(os.path.join(case, "lines")) as f:
            self.assertEqual(f.read().splitlines(), ["Set Live", "Click \"Looks\""])
        self.assertEqual(self.read(os.path.join(case, "exited")), "no\n")
        tell("end looks/use-it", "ended")

    def test_the_session_opens_vtium_config_before_the_first_step_where_the_plan_says(self):
        # the plan's starts record decides: in the TUI, the session opens
        # vtium-config before step 1, so a command there comes while it
        # runs; at the shell, step 1's command runs with none open
        plan = self.PLAN.replace("macro\t1\tClick \"Looks\"", "command\t1\techo at the shell")
        tell, case = self.session(plan, self.FAKE)
        tell("step looks/use-it 1", "step-1/done")
        with open(os.path.join(case, "step-1", "played")) as f:
            self.assertIn("comes while vtium-config still runs", f.read())
        with open(os.path.join(case, "lines")) as f:
            self.assertEqual(f.read().splitlines(), ["Set Live"])
        tell("end looks/use-it", "ended")
        tell, case = self.session(plan.replace("starts\ttui", "starts\tshell"), self.FAKE)
        tell("step looks/use-it 1", "step-1/done")
        self.assertEqual(self.read(os.path.join(case, "step-1", "played")), "ok\n")
        self.assertEqual(self.read(os.path.join(case, "said")), "at the shell\n")
        self.assertFalse(os.path.exists(os.path.join(case, "lines")))

    def test_the_agent_s_answer_to_wait_reads_back(self):
        self.assertEqual(t3_use_cases.parse_wait(["running"]), {"done": False})
        got = t3_use_cases.parse_wait([
            "played failed", "played the macro line Fail failed:", "played no such label",
            "screen  Looks  Fonts", "screen ", "screen [q] Quit", "exited 0",
            "said wrote /etc/vtium/vtium.conf", "command status 0 of `vtium-config install`"])
        self.assertEqual(got, {"done": True, "ok": False,
                               "why": "the macro line Fail failed:\nno such label",
                               "screen": " Looks  Fonts\n\n[q] Quit\n", "exited": "0",
                               "said": "wrote /etc/vtium/vtium.conf\n",
                               "commands": ["status 0 of `vtium-config install`"]})
        self.assertTrue(t3_use_cases.parse_wait(["played ok", "exited no"])["ok"])

    LOG = "\n".join([
        "[    9.1] vtium[700]: app: display-group console: font set vtium-builtin, cell 8x16, grid 100x30, palette legacy",
        "[    9.2] vtium[700]: app: display-group other: font set mono, cell 8x16, grid 80x25, palette vga",
        "[   12.0] vtium[700]: app: OSC 50: the font is now mono",
        "[   12.1] vtium[700]: app: display-group console: font set mono, cell 16x32, grid 50x15, palette vga",
        ""])

    def test_the_console_s_facts_come_from_its_last_lines(self):
        facts = t3_use_cases.facts(self.LOG, "console")
        self.assertEqual(facts, {"font": "mono", "draws": "mono", "fell-back": "no",
                                 "cell": "16x32", "grid": "50x15", "palette": "vga",
                                 "runs": "console other"})
        # the display groups run are those the current vtium logged a line for
        later = self.LOG + ("[   14.0] vtium[701]: log: vtium Revision v1\n"
                            "[   14.1] vtium[701]: display-group route: font set mono, cell "
                            "16x32, grid 50x15, palette vga\n")
        self.assertEqual(t3_use_cases.facts(later, "console")["runs"], "route")
        judge = t3_use_cases.judge
        self.assertIsNone(judge("console runs other", self.state()))
        self.assertIn("not route", judge("console runs route", self.state()) or "")
        before = t3_use_cases.facts(self.LOG.split("[   12.0]")[0], "console")
        self.assertEqual(before["font"], "vtium-builtin")
        self.assertEqual(before["grid"], "100x30")
        self.assertEqual(t3_use_cases.facts("", "console")["cell"], None)
        # a refused switch names the font asked for, its trial's size taken off
        refused = self.LOG + ("[   13.0] vtium[700]: app: OSC 50 asked for the font trial:24:wide: "
                              "the font is not active. The font stays mono. vtium counts the "
                              "later refusals of OSC 50 until a font switch.\n")
        self.assertEqual(t3_use_cases.facts(refused, "console")["font"], "wide")
        # a font set whose font is not active draws the built-in font
        inactive = ("[ 1.0] vtium[700]: log: vtium Revision v1\n"
                    "[ 1.1] vtium[700]: vtium uses its built-in font, one character at a time "
                    "and with no combined characters, because the font helper could not draw the "
                    "font (the font helper failed: source=bdf:/f/wide.bdf: vtium treats this file "
                    "as missing because the font is not active.)\n"
                    "[ 1.2] vtium[700]: display-group console: font set wide, cell 8x16, grid 100x30, "
                    "palette legacy\n")
        facts = t3_use_cases.facts(inactive, "console")
        self.assertEqual((facts["font"], facts["draws"], facts["fell-back"]),
                         ("wide", "vtium-builtin", "yes"))
        # a vtium started since, or a switch since, draws its font again
        for since in ("[ 2.0] vtium[701]: log: vtium Revision v1\n",
                      "[ 2.0] vtium[700]: app: OSC 50: the font is now wide\n"):
            facts = t3_use_cases.facts(inactive + since + inactive.splitlines()[-1] + "\n",
                                       "console")
            self.assertEqual((facts["draws"], facts["fell-back"]), ("wide", "no"))

    def state(self, **over):
        state = {"screen": "Looks  Font sets\n[q] Quit\n", "said": "Nothing was saved.\n",
                 "exited": "no", "log": self.LOG, "head": "console", "grid": "50x15"}
        state.update(over)
        return state

    def test_each_runner_check_holds_or_fails_with_what_it_found(self):
        judge = t3_use_cases.judge
        holds = ["screen shows \"Font sets [q] Quit\"", "screen lacks \"Keep\"",
                 "said shows \"Nothing was saved.\"", "said lacks \"error\"",
                 "console draws mono", "console font mono", "console cell 16x32",
                 "console grid 50x15", "console palette vga", "console fell-back no",
                 "exited no"]
        for check in holds:
            with self.subTest(check):
                self.assertIsNone(judge(check, self.state()))
        fails = {"screen shows \"Keep\"": "the screen does not show \"Keep\"",
                 "screen lacks \"Font sets\"": "the screen shows \"Font sets\"",
                 "said shows \"error\"": "the commands never said \"error\"",
                 "said lacks \"saved\"": "the commands said \"saved\"",
                 "console draws vtium-builtin": "the console's draws is mono, not vtium-builtin",
                 "console cell 8x16": "the console's cell is 16x32, not 8x16",
                 "console palette nord": "the console's palette is vga, not nord",
                 "exited 0": "vtium-config exited no, not 0"}
        for check, says in fails.items():
            with self.subTest(check):
                why = judge(check, self.state())
                self.assertIsNotNone(why)
                self.assertIn(says, why)
        # the grid is the session's pty, and the head line must agree
        why = judge("console grid 50x15", self.state(grid="100x30"))
        self.assertIn("the session's pty is 100x30", why)
        self.assertIsNone(judge("exited 0", self.state(exited="0")))
        self.assertIn("has drawn no screen", judge("screen shows \"Looks\"", self.state(screen="")))
        self.assertIn("logged no line", judge("console cell 8x16", self.state(log="")))

    FIELDS = ("big\tused by the terminal console\nName\tbig\nFont set\tmono\n"
              "Size\tautomatic, from vtium.conf\n")
    BAR = " File ▾  Actions ▾ │ Fonts  Effects  Looks  Flow  Settings  Help      "

    def test_a_field_the_top_row_and_a_command_s_status_hold_or_fail(self):
        judge = t3_use_cases.judge
        # a field, by its label, from the fields file, whose value counts
        # whole: the player leaves out the marks the screen draws beside it
        fields = self.state(fields=self.FIELDS)
        self.assertIsNotNone(judge("field \"Font set\" shows \"mono\"",
                                   self.state(fields="Font set\tmono ◂ ▸\n")))
        self.assertIsNone(judge("field \"Font set\" shows \"mono\"", fields))
        self.assertIsNone(judge("field \"Size\" shows \"automatic, from vtium.conf\"", fields))
        self.assertEqual(judge("field \"Font set\" shows \"wide\"", fields),
                         "the field \"Font set\" shows \"mono\", not \"wide\"")
        self.assertEqual(judge("field \"Size\" shows \"automatic\"", fields),
                         "the field \"Size\" shows \"automatic, from vtium.conf\", "
                         "not \"automatic\"")
        self.assertEqual(judge("field \"Font sets\" shows \"mono\"", fields),
                         "the screen has no field \"Font sets\"; its fields are \"big\", "
                         "\"Name\", \"Font set\", \"Size\"")
        self.assertIn("no field at all", judge("field \"Name\" shows \"big\"",
                                               self.state(fields="")))
        # the line being typed with nothing typed: the label, a tab and no value
        typed = self.state(fields="Name\t\nFont set\tmono\n")
        self.assertIsNone(judge("field \"Name\" shows \"\"", typed))
        self.assertEqual(judge("field \"Name\" shows \"big\"", typed),
                         "the field \"Name\" shows \"\", not \"big\"")
        self.assertEqual(judge("field \"Name\" shows \"\"", fields),
                         "the field \"Name\" shows \"big\", not \"\"")
        self.assertIn("no fields file", judge("field \"Name\" shows \"big\"",
                                              self.state(fields=None)))
        # the top row's count of the changes not saved
        wait, none = "changes wait to be saved", "no change waits to be saved"
        for facts in ("mine · LIVE ● 4 not saved", "LIVE ●", "LIVE ● 2 not saved · 1 problem",
                      "LIVE 1 not saved, 1 problem", "LIVE ● 1284, 57 problems",
                      "LIVE ● 99999, 9999", "● 99999999, 99999999"):
            screen = self.state(screen="%s%s\n─────\n" % (self.BAR, facts))
            self.assertIsNone(judge(wait, screen), facts)
            self.assertIn("says that changes wait to be saved", judge(none, screen))
        for facts in ("mine · LIVE", "LIVE · 2 problems", "LIVE · 57"):
            screen = self.state(screen="%s%s\n─────\n" % (self.BAR, facts))
            self.assertIsNone(judge(none, screen), facts)
            self.assertIn("says that no change waits to be saved", judge(wait, screen))
        # a count that moved off the row's end reads as neither
        for facts in ("● 4 not saved · mine · LIVE", "mine · LIVE 4 not saved", "mine", "",
                      "mine · LIVE ● 3, 1 problem", "LIVE ● 3 · 1 problem",
                      "LIVE ● 3 not saved, 1 problem", "LIVE · 1 problem, 2"):
            screen = self.state(screen="%s%s\n─────\n" % (self.BAR, facts))
            for check in (wait, none):
                self.assertIn("does not end with the document's facts", judge(check, screen),
                              facts)
        # the last command's exit status, as the session records it
        commands = self.state(commands=["status 0 of `vtium-config draft new mine`",
                                        "status 2 of `vtium-config fly-away`"])
        self.assertIsNone(judge("command exited 2", commands))
        self.assertEqual(judge("command exited 0", commands),
                         "the command `vtium-config fly-away` exited 2, not 0")
        self.assertEqual(judge("command exited 0", self.state(commands=[])),
                         "the case has run no command")
        self.assertEqual(t3_use_cases.kind_of("field \"Size\" shows \"24 pt\""), "runner")
        self.assertEqual(t3_use_cases.kind_of(wait), "runner")
        self.assertEqual(t3_use_cases.kind_of("command exited 0"), "runner")

    def test_the_runner_reads_every_form_of_the_top_row_the_frame_draws(self):
        # the use-case reader's tests draw the top row through
        # vtium-config's frame in each of its forms, and write each distinct
        # one to tests/top-rows after whether changes wait; this runner
        # reads each row as the stand-in runner does
        path = os.path.join(t3_common.ROOT, "tools", "use-cases", "tests", "top-rows")
        with open(path) as f:
            rows = [line.rstrip("\n").split("\t", 1) for line in f
                    if line.strip() and not line.startswith("#")]
        self.assertGreater(len(rows), 20)
        for want, row in rows:
            self.assertEqual(t3_use_cases.waiting(row), want == "wait", row)

    def test_the_runner_reads_each_check_in_the_form_the_plan_writes(self):
        # the use-case reader writes each check into the plan in its one
        # form, which its tests/canonical-checks lists, so this runner's
        # whole-text matches meet the same text the stand-in runner reads
        path = os.path.join(t3_common.ROOT, "tools", "use-cases", "tests", "canonical-checks")
        with open(path) as f:
            lines = [line.rstrip("\n") for line in f
                     if line.strip() and not line.startswith("#")]
        state = self.state(fields=self.FIELDS, commands=["status 0 of `true`"])
        kinds = {}
        for text in lines:
            kind = t3_use_cases.kind_of(text)
            kinds.setdefault(kind, []).append(text)
            if kind == "runner":
                with self.subTest(text):
                    self.assertNotIn("cannot read the check", t3_use_cases.judge(text, state) or "")
        self.assertEqual(kinds["stand-in"], ["console received \"\\e]50;mono\"",
                                             "console never-received \"x\"",
                                             t3_use_cases.BASELINE])
        self.assertEqual(kinds["files"], [
            "nothing changed", "draft has \"mono\"", "installed lacks \"big\"",
            "batch has \"fonts/mono.bdf\"", "draft head console font-name mono",
            "installed look big font-name mono", "draft display Virtual-1 reaches console",
            "draft input USB Keyboard reaches roams"])
        self.assertEqual(len(kinds["runner"]), 17, kinds["runner"])

    def test_a_field_check_reads_the_fields_the_session_kept_for_its_step(self):
        # the agent's uc-evidence copies out the session's folder, where the
        # session keeps the fields of each step's screen beside it
        buf = io.BytesIO()
        with tarfile.open(fileobj=buf, mode="w:gz") as tar:
            for name, text in (("./step-1/fields", "Name\tsmall\n"),
                               ("./step-2/fields", "Name\tbig\n")):
                info = tarfile.TarInfo(name)
                info.size = len(text.encode())
                tar.addfile(info, io.BytesIO(text.encode()))
        evidence = ["files " + chunk for chunk in
                    re.findall(".{1,76}", base64.b64encode(buf.getvalue()).decode())]
        asked = []

        def ask(request, timeout=30):
            asked.append(request)
            if request.startswith("uc-wait"):
                return ["played ok", "screen Name  big", "exited no",
                        "command status 3 of `vtium-config install`"]
            return evidence if request.startswith("uc-evidence") else []
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        serial = os.path.join(d.name, "serial.log")
        open(serial, "w").close()
        run = t3_use_cases.Run.__new__(t3_use_cases.Run)
        run.vm, run.name, run.since, run.dir = (types.SimpleNamespace(serial=serial, ask=ask),
                                                "looks/use-it", 0, d.name)
        run.plan, run.waited = {"head": "console"}, 0
        self.assertIsNone(run.fields(), "no step has played")
        run.wait_step(2)
        self.assertIsNone(run.check(2, {"text": "field \"Name\" shows \"big\"", "line": 9}))
        self.assertIn("uc-evidence looks/use-it", asked)
        # the fields are step 2's, the step the session's account is of
        small = "field \"Name\" shows \"small\""
        self.assertEqual(t3_use_cases.judge(small, run.state(small)),
                         "the field \"Name\" shows \"big\", not \"small\"")
        self.assertEqual(t3_use_cases.judge("command exited 0", run.state("command exited 0")),
                         "the command `vtium-config install` exited 3, not 0")

    def test_each_check_is_the_runner_s_the_files_judge_s_or_the_stand_in_s(self):
        kind = t3_use_cases.kind_of
        self.assertEqual(kind("screen shows \"x\""), "runner")
        self.assertEqual(kind("console grid 100x30"), "runner")
        self.assertEqual(kind("exited 0"), "runner")
        self.assertEqual(kind("draft look big font-name mono"), "files")
        self.assertEqual(kind("installed has \"x\""), "files")
        self.assertEqual(kind("batch lacks \"x\""), "files")
        self.assertEqual(kind("nothing changed"), "files")
        self.assertEqual(kind("console received \"\\e]50;mono\""), "stand-in")
        self.assertEqual(kind("console never-received \"x\""), "stand-in")
        self.assertEqual(kind("the screen matches its baseline"), "stand-in")
        # a check that something is absent reads once
        self.assertTrue(t3_use_cases.reads_once("screen lacks \"x\""))
        self.assertTrue(t3_use_cases.reads_once("said lacks \"x\""))
        self.assertFalse(t3_use_cases.reads_once("console draws mono"))
        self.assertFalse(t3_use_cases.reads_once("installed has \"x\""))

    def test_a_screen_baseline_is_skipped_and_the_log_says_why(self):
        # tier 3's guest has devices of its own, so its screens differ from
        # the stand-in runner's, and only the stand-in runner judges them
        logged = []
        run = t3_use_cases.Run.__new__(t3_use_cases.Run)
        run.name, run.log = "looks/use-it", logged.append
        self.assertIsNone(run.check(3, {"text": "the screen matches its baseline", "line": 12}))
        self.assertEqual(logged, ["looks/use-it: the screen matches its baseline: only the "
                                  "stand-in runner judges a screen against its baseline"])
        logged.clear()
        self.assertIsNone(run.check(3, {"text": "console received \"x\"", "line": 13}))
        self.assertEqual(logged, ["looks/use-it: console received \"x\": only the stand-in "
                                  "runner reads the bytes vtium-config sent"])

    def test_the_judge_s_lines_read_back_by_the_check_s_line(self):
        got = t3_use_cases.judged([
            "ok looks/x:27 at the new look: draft look big font-name mono",
            "FAIL looks/x:29 at the new look: installed lacks \"big\"",
            "    the installed vtium.conf has \"big\"",
            "runner looks/x:26 at the new look: screen shows \"big\"",
            "ok looks/x at the end, against the start: nothing changed"])
        self.assertEqual(got, {27: None, 29: "the installed vtium.conf has \"big\"",
                               0: None})

    def test_the_files_copied_out_unpack_as_the_judge_reads_them(self):
        buf = io.BytesIO()
        with tarfile.open(fileobj=buf, mode="w:gz") as tar:
            for name, text in (("./etc/vtium.conf", b"version = 1\n"), ("./draft", b"d\n")):
                info = tarfile.TarInfo(name)
                info.size = len(text)
                tar.addfile(info, io.BytesIO(text))
        lines = ["files " + chunk for chunk in
                 re.findall(".{1,76}", base64.b64encode(buf.getvalue()).decode())]
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        t3_use_cases.unpack(lines, d.name)
        with open(os.path.join(d.name, "etc", "vtium.conf")) as f:
            self.assertEqual(f.read(), "version = 1\n")
        with open(os.path.join(d.name, "draft")) as f:
            self.assertEqual(f.read(), "d\n")
        with self.assertRaises(RuntimeError):
            t3_use_cases.unpack(["refused uc-files"], d.name)

    def test_a_case_that_waits_for_a_fix_passes_while_it_fails(self):
        verdict = t3_use_cases.verdict
        self.assertEqual(verdict(None, None), (True, None))
        self.assertEqual(verdict(None, "step 2: wrong"), (False, "step 2: wrong"))
        ok, why = verdict("a decision", "step 2: wrong")
        self.assertTrue(ok)
        self.assertIn("fails as expected, waiting for a decision", why)
        ok, why = verdict("a decision", None)
        self.assertFalse(ok)
        self.assertIn("take out its line waits-for a decision", why)

    def fitted(self, cells, sizes=None, off=0):
        """Run.fit on a stand-in guest whose console draws, after each size
        the displays are asked for, the next of `cells` at that size; returns
        the sizes asked for and the error, or None."""
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        serial = os.path.join(d.name, "serial.log")
        line = "[ 1.0] vtium[9]: display-group console: font set mono, cell %s, grid %s, palette legacy\n"
        with open(serial, "w") as f:
            f.write(line % (cells[0], "50x15"))
            for n in range(1, off + 1):
                f.write("[ 1.1] vtium[9]: display Virtual-%d stays off: no rule in vtium.conf "
                        "matches it\n" % n)
        vm = types.SimpleNamespace(serial=serial, vnc_heads={("video0", 0): "a",
                                                             ("video0", 1): "b"})
        if sizes is not None:
            vm.use_cases_sizes = dict(sizes)
        run = t3_use_cases.Run.__new__(t3_use_cases.Run)
        run.vm, run.name, run.log, run.since = vm, "looks/x", lambda _: None, 0
        run.log_text = lambda: t3_use_cases.t3_heads.serial_after(vm, 0)
        run.plan = {"terminal": (100, 30), "head": "console"}
        asked = []
        left = list(cells[1:])

        def ask(path, w, h):
            asked.append((path, w, h))
            with open(serial, "a") as f:
                f.write("[ 2.0] vtium[9]: display Virtual-%s lists new modes: setting %dx%d\n"
                        % (path, w, h))
            if path == "b":
                cell = left.pop(0)
                cw, ch = (int(n) for n in cell.split("x"))
                with open(serial, "a") as f:
                    f.write(line % (cell, "%dx%d" % (w // cw, h // ch)))
        with mock.patch.object(t3_use_cases, "vnc_set_size", ask), \
                mock.patch.object(t3_use_cases, "HEAD_TIMEOUT", 0.5):
            try:
                run.fit()
            except RuntimeError as e:
                return asked, str(e)
        return asked, None

    def test_a_case_s_displays_take_the_size_of_its_terminal_in_its_cell(self):
        asked, why = self.fitted(["16x32", "16x32"])
        self.assertIsNone(why)
        self.assertEqual(asked, [("a", 1600, 960), ("b", 1600, 960)])
        # a cell in points grows with the display, so the grid never fits,
        # and the displays go back to their first size for the next case
        asked, why = self.fitted(["16x34", "21x43", "26x54", "33x68", "8x16"])
        self.assertEqual(len(asked), 2 * t3_use_cases.FIT_TRIES + 2)
        self.assertEqual(asked[-2:], [("a", 800, 480), ("b", 800, 480)])
        self.assertIn("the console's grid is ", why)
        self.assertIn("not the case's terminal 100x30", why)
        # a head no display reaches gets no size from them
        asked, why = self.fitted(["8x16"], off=2)
        self.assertEqual(asked, [])
        self.assertIn("vtium logged: display Virtual-1 stays off: no rule", why)
        # a display no rule names stays off beside the head's own, which
        # takes the case's size
        asked, why = self.fitted(["16x32", "16x32"], off=1)
        self.assertIsNone(why)
        self.assertEqual(asked, [("a", 1600, 960), ("b", 1600, 960)])
        # displays at the size asked already cannot change the grid
        asked, why = self.fitted(["8x16"], sizes={("video0", 0): (800, 480),
                                                  ("video0", 1): (800, 480)})
        self.assertEqual(asked, [])
        self.assertIn("the console's grid is 50x15 in a 8x16 cell", why)
        # a display larger than the largest is never asked for
        asked, why = self.fitted(["64x137", "8x16"])
        self.assertEqual(asked, [])
        self.assertIn("in a 64x137 cell", why)

    def test_a_recording_keeps_its_displays_at_its_own_size(self):
        # the grid the recording's size gives stands, whatever the case's
        # terminal, and the displays are asked for no size
        rec = types.SimpleNamespace(size=(1280, 800))
        with mock.patch.object(t3_use_cases, "RECORDER", rec):
            self.assertEqual(t3_use_cases.first_size(), (1280, 800))
            asked, why = self.fitted(["16x32", "16x32"])
        self.assertIsNone(why)
        self.assertEqual(asked, [])
        self.assertEqual(t3_use_cases.first_size(), t3_use_cases.FIRST)

    def test_the_guest_s_devices_read_as_a_case_names_them(self):
        edid = bytearray(128)
        edid[0:8] = bytes([0, 255, 255, 255, 255, 255, 255, 0])
        edid[8:10] = (0x4914).to_bytes(2, "big")  # RHT: 18, 8 and 20, five bits each
        edid[10:12] = (0x1234).to_bytes(2, "little")
        lines = ["display Virtual-1 " + edid.hex(), "display Virtual-2 ",
                 "keyboard 0001:0001 AT Translated Set 2 keyboard", "pointer x y"]
        self.assertEqual(t3_use_cases.guest_devices(lines),
                         ["display Virtual-1 RHT:0x1234:", "display Virtual-2",
                          "keyboard 0001:0001 AT Translated Set 2 keyboard"])
        edid[12:16] = (7).to_bytes(4, "little")
        self.assertEqual(t3_use_cases.edid_id(bytes(edid)), "RHT:0x1234:0x00000007")
        # a serial string wins over the serial number
        edid[90:108] = bytes([0, 0, 0, 0xff, 0]) + b"LEFT0001\n    "
        self.assertEqual(t3_use_cases.edid_id(bytes(edid)), "RHT:0x1234:LEFT0001")

    def test_the_judge_places_the_guest_s_devices_by_the_keys_udev_gives_them(self):
        # The guest's USB keyboard shares its id with the virtio keyboard,
        # so vtium-config names it by its serial: the judge must read the
        # devices as the guest reports them, with the keys udev gives them.
        usb = ("keyboard 0627:0001 path:pci-0000:00:11.0-usb-0:3.2:1.0 "
               "serial:0627:0001:68284-0000:00:11.0:00.0-3.2 QEMU QEMU USB Keyboard")
        lines = ["keyboard 0001:0001 path:platform-i8042-serio-0 AT Translated Set 2 keyboard",
                 usb]
        self.assertEqual(t3_use_cases.guest_devices(lines), lines)
        self.assertEqual([t3_use_cases.plain(d) for d in lines], t3_use_cases.GUEST[3:5])
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        work = d.name
        plans = os.path.join(work, "disc", "use-cases", "plans", "heads", "kiosk")
        os.makedirs(plans)
        with open(os.path.join(plans, "plan.tsv"), "w") as f:
            f.write("plan\t1\ncase\theads/kiosk\ndevice\t%s\n" % t3_use_cases.GUEST[4])
        here = os.path.join(work, "use-cases")
        os.makedirs(here)
        with open(os.path.join(here, t3_use_cases.REPORTED), "w") as f:
            f.write("".join(line + "\n" for line in lines))
        # a stand-in for the use-case reader, which keeps its arguments
        args = os.path.join(work, "args")
        with open(os.path.join(here, "use-cases"), "w") as f:
            f.write("#!/bin/sh\nprintf '%%s\\n' \"$@\" > %s\n"
                    "echo 'ok heads/kiosk:46 at the policy: draft input x reaches y'\n"
                    % shlex.quote(args))
        os.chmod(os.path.join(here, "use-cases"), 0o755)
        tar = io.BytesIO()
        with tarfile.open(fileobj=tar, mode="w:gz") as t:
            info = tarfile.TarInfo("draft")
            t.addfile(info, io.BytesIO(b""))
        files = ["files " + base64.b64encode(tar.getvalue()).decode()]
        vm = types.SimpleNamespace(serial=os.path.join(work, "serial.log"),
                                   use_cases_devices=lines,
                                   ask=lambda request, timeout=30: files)
        open(vm.serial, "w").close()
        with mock.patch.object(t3_use_cases.t3_heads, "serial_size", lambda _vm: 0):
            run = t3_use_cases.Run(vm, work, "heads/kiosk", lambda _: None)
        self.assertEqual(run.files(14), {46: None})
        with open(args) as f:
            said = f.read().split("\n")
        self.assertEqual(said[said.index("--devices") + 1],
                         os.path.join(here, t3_use_cases.REPORTED))
        # the plan names the USB keyboard as GUEST does, which the guest's
        # report names with its keys: the guest reports it
        with mock.patch.object(run, "ask", side_effect=RuntimeError("asked")):
            with self.assertRaises(RuntimeError) as e:
                run.machine()
        self.assertEqual(str(e.exception), "asked")

    def test_the_agent_refuses_requests_that_name_no_plan(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        os.makedirs(os.path.join(d.name, "looks", "use-it", "edits"))
        with open(os.path.join(d.name, "looks", "use-it", "plan.tsv"), "w") as f:
            f.write("step\t2\t11\tEdit vtium.conf in another editor.\n"
                    "edit\t2\t/etc/elsewhere.conf\n")
        open(os.path.join(d.name, "looks", "use-it", "edits", "2"), "w").close()
        # an edit saves only the installed vtium.conf, at a step whose plan
        # edits it
        for words in (["edit", "looks/use-it", "2"], ["edit", "looks/use-it", "3"],
                      ["edit", "looks/use-it", "x"], ["edit", "looks/nope", "2"],
                      ["edit", "looks/use-it"],
                      ["machine", "looks/nope"], ["machine", "../etc"],
                      ["step", "looks/use-it", "x"], ["step", "looks/use-it", "1;id"],
                      ["wait", "looks/use-it"], ["files", "now"], ["rm", "-rf"],
                      ["machine", "looks/use-it", "extra"]):
            with self.subTest(words):
                out = subprocess.run(
                    ["bash", os.path.join(t3_common.GUEST, "t3-use-cases-agent"), *words],
                    env=dict(os.environ, T3_UC_PLANS=d.name, T3_UC_RUN=d.name,
                             T3_UC_PERSON=pwd.getpwuid(os.getuid()).pw_name),
                    capture_output=True, text=True, timeout=10)
                self.assertEqual(out.stdout, "refused uc-%s\n" % " ".join(words))



class DemoTest(unittest.TestCase):
    """A demonstration video of a use case (t3_demo): the displays it
    records, the frame each slot of the video shows in the steps and the
    live mode, the captures it keeps, the ffmpeg command line, and the case
    it plays alone."""

    def img(self, value, w=4, h=2):
        return t3img.Image(w, h, bytes([value]) * (w * h * 3))

    def test_the_console_s_display_comes_first(self):
        self.assertEqual(t3_demo.displays([]),
                         [("Virtual-1", {"device": "video0", "head": 0})])
        devices = ["display Virtual-2 RHT:0x1234:", "keyboard 0001:0001 AT Translated Set 2 "
                   "keyboard", "display Virtual-3 RHT:0x1234:", "display Virtual-1 RHT:0x1234:"]
        self.assertEqual([(c, o["head"]) for c, o in t3_demo.displays(devices)],
                         [("Virtual-1", 0), ("Virtual-2", 1), ("Virtual-3", 2)])
        self.assertEqual([c for c, _ in t3_demo.displays(devices[:2])], ["Virtual-2"])

    def test_steps_hold_each_frame_a_second_and_the_last_two(self):
        self.assertEqual(t3_demo.steps_slots(3), [0, 1, 2, 2])
        self.assertEqual(t3_demo.steps_slots(1), [0, 0])
        self.assertEqual(t3_demo.steps_slots(2, rate=2), [0, 0, 1, 1, 1, 1])
        self.assertEqual(t3_demo.steps_slots(0), [])

    def test_live_keeps_the_case_s_pace(self):
        # a capture that came late repeats the frame before; of two frames
        # in one slot the later shows; the last frame shows END_SECONDS more
        times = [0.0, 0.1, 0.35, 0.37, 0.4]
        self.assertEqual(t3_demo.live_slots(times, 10, end=0.2),
                         [0, 1, 1, 1, 4, 4, 4])
        self.assertEqual(t3_demo.live_slots([0.0], 15), [0] * 31)
        self.assertEqual(t3_demo.live_slots([], 15), [])
        # the slots span the capture's time at the video's rate
        times = [n / 15 for n in range(45)]
        self.assertEqual(t3_demo.live_slots(times, 15, end=0), list(range(45)))

    def test_ffmpeg_writes_vp9_in_webm_at_the_display_s_size(self):
        cmd = t3_demo.ffmpeg_command("d/%06d.ppm", 15, (800, 480), "o/case.webm")
        self.assertEqual(cmd[0], "ffmpeg")
        self.assertEqual(cmd[cmd.index("-framerate") + 1], "15")
        self.assertEqual(cmd[cmd.index("-i") + 1], "d/%06d.ppm")
        self.assertIn("scale=800:480", cmd[cmd.index("-vf") + 1])
        self.assertEqual(cmd[cmd.index("-c:v") + 1], "libvpx-vp9")
        self.assertEqual(cmd[cmd.index("-pix_fmt") + 1], "yuv420p")
        self.assertEqual(cmd[cmd.index("-b:v") + 1], "0")
        self.assertIn("-an", cmd)
        self.assertIn("-y", cmd)
        self.assertEqual(cmd[-1], "o/case.webm")
        self.assertEqual(t3_demo.ffmpeg_command("f", 1, (8, 8), "o")[
            t3_demo.ffmpeg_command("f", 1, (8, 8), "o").index("-g") + 1], "10")

    def test_a_recording_is_1280x800_by_default(self):
        args = t3_demo.parse_args(["--case", "looks/use-it"])
        self.assertEqual(args.size, (1280, 800))
        self.assertEqual(t3_demo.Recorder("looks/use-it", "steps", "w", print).size,
                         (1280, 800))
        # a look's 16x32 cell gives vtium-config's smallest terminal, 80x25
        self.assertEqual((args.size[0] // 16, args.size[1] // 32), (80, 25))

    def test_size_asks_for_another_size(self):
        args = t3_demo.parse_args(["--case", "looks/use-it", "--size", "1920x1080"])
        self.assertEqual(args.size, (1920, 1080))
        for size in ("1921x1080", "1920x", "big", "4000x2000", "0x480"):
            with self.subTest(size), mock.patch("sys.stderr", io.StringIO()), \
                    self.assertRaises(SystemExit):
                t3_demo.parse_args(["--case", "looks/use-it", "--size", size])

    def test_the_recording_s_guest_boots_its_displays_at_its_size(self):
        variants = {t3_use_cases.VARIANT: t3_use_cases.variant()}
        plain = variants[t3_use_cases.VARIANT]
        self.assertIn("xres=800,yres=480,", plain["device"])
        rec = t3_demo.Recorder("looks/use-it", "steps", "w", print, size=(1920, 1080))
        with t3_demo.recording(rec, variants):
            v = variants[t3_use_cases.VARIANT]
            self.assertIn("xres=1920,yres=1080,", v["device"])
            self.assertEqual({o["size"] for o in v["outputs"] + v["sized"]}, {(1920, 1080)})
            self.assertIn("images", v["tree_features"])
            self.assertIs(t3_use_cases.RECORDER, rec)
            self.assertEqual(t3_use_cases.first_size(), (1920, 1080))
        self.assertIs(variants[t3_use_cases.VARIANT], plain)
        self.assertIsNone(t3_use_cases.RECORDER)

    def recorder(self, mode="steps", rate=15):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        rec = t3_demo.Recorder("looks/use-it", mode, os.path.join(d.name, "work"),
                               lambda _line: None, rate=rate)
        return rec, d.name

    def test_a_capture_equal_to_the_one_before_is_kept_once(self):
        rec, _ = self.recorder()
        os.makedirs(rec.dir)
        paths = []
        for at, value in ((0.0, 1), (0.5, 1), (1.0, 2)):
            path = rec.path("Virtual-1")
            t3_qemu.write_ppm(path, self.img(value))
            rec.keep("Virtual-1", at, path, self.img(value))
            paths.append(path)
        frames = rec.frames["Virtual-1"]
        self.assertEqual([p for _, p in frames], [paths[0], paths[0], paths[2]])
        self.assertFalse(os.path.exists(paths[1]))
        self.assertEqual([at for at, _ in frames], [0.0, 0.5, 1.0])

    class FakeVM:
        """A VM whose screen shows the next of `screens` at each capture."""

        def __init__(self, screens, delay=0.0):
            self.screens, self.delay, self.outputs = list(screens), delay, []

        def cmd(self, name, **arguments):
            return {}

        def screendump(self, path, output=None):
            time.sleep(self.delay)
            self.outputs.append(output)
            img = self.screens.pop(0) if len(self.screens) > 1 else self.screens[0]
            t3_qemu.write_ppm(path, img)
            return img

    def run_of(self, vm, devices=()):
        return types.SimpleNamespace(vm=vm, plan={"devices": list(devices)}, left=None)

    def test_steps_keep_a_settled_frame_at_the_start_and_after_each_step(self):
        rec, out = self.recorder()
        vm = self.FakeVM([self.img(1), self.img(1), self.img(2), self.img(2),
                          self.img(3), self.img(3)])
        run = self.run_of(vm)
        with mock.patch.object(t3_demo, "SETTLE", 0.0):
            rec.begin(run)
            rec.after_step(run, {"number": 1})
            # a step that a key on the console ends keeps no frame of its own
            run.left = 2
            rec.after_step(run, {"number": 2})
            run.left = None
            rec.after_step(run, {"number": 3})
            rec.end(run)
        self.assertIsNone(rec.error)
        self.assertEqual(len(rec.frames["Virtual-1"]), 3)
        self.assertEqual(vm.outputs[0], {"device": "video0", "head": 0})
        runs = []
        with mock.patch.object(t3_demo.subprocess, "run",
                               lambda cmd, check: runs.append(cmd)):
            written = rec.encode(os.path.join(out, "videos"), "use-it")
        self.assertEqual(len(runs), 1)
        self.assertEqual(runs[0][runs[0].index("-framerate") + 1], "1")
        seq = os.path.dirname(runs[0][runs[0].index("-i") + 1])
        self.assertEqual(len(os.listdir(seq)), 4)
        self.assertEqual(written[0], (os.path.join(out, "videos", "use-it.webm"), 3, 4.0))
        # the poster is the first settled frame that differs from the start's
        poster = t3img.read(os.path.join(out, "videos", "use-it.png"))
        self.assertEqual(poster.data, self.img(2).data)

    def test_live_captures_while_the_case_plays_and_takes_turns_on_qmp(self):
        rec, out = self.recorder(mode="live", rate=50)
        vm = self.FakeVM([self.img(1), self.img(1)] + [self.img(n % 250) for n in range(2, 400)])
        run = self.run_of(vm, ["display Virtual-1 RHT:0x1234:"])
        with mock.patch.object(t3_demo, "SETTLE", 0.0):
            rec.begin(run)
            self.assertIn("cmd", vm.__dict__)
            time.sleep(0.2)
            rec.after_step(run, {"number": 1})
            time.sleep(0.1)
            rec.end(run)
        self.assertEqual(rec.poster, os.path.join(rec.dir, "poster.ppm"))
        self.assertNotIn("cmd", vm.__dict__)
        self.assertIsNone(rec.error)
        frames = rec.frames["Virtual-1"]
        self.assertGreater(len(frames), 5)
        times = [at for at, _ in frames]
        self.assertEqual(times, sorted(times))
        self.assertLess(times[0], 0.05)
        self.assertGreater(rec.captured_rate(), 10)

    def test_a_live_capture_behind_its_time_skips_the_ticks_it_missed(self):
        rec, _ = self.recorder(mode="live", rate=100)
        vm = self.FakeVM([self.img(1), self.img(1)] + [self.img(n % 250) for n in range(2, 400)])
        # the first capture of the live thread takes 100 ms, ten ticks of 10 ms
        delays = [0.0, 0.0, 0.1]
        plain = vm.screendump

        def slow(path, output=None):
            time.sleep(delays.pop(0) if delays else 0.0)
            return plain(path, output)
        vm.screendump = slow
        with mock.patch.object(t3_demo, "SETTLE", 0.0):
            rec.begin(run := self.run_of(vm))
            time.sleep(0.3)
            rec.end(run)
        times = [at for at, _ in rec.frames["Virtual-1"]][1:]
        # the thread skips the ticks it missed instead of capturing them late
        # and at once
        gaps = [b - a for a, b in zip(times, times[1:])]
        self.assertTrue(gaps, times)
        self.assertLessEqual(sum(g < 0.002 for g in gaps), 1, gaps)

    def test_a_screen_that_keeps_changing_is_kept_as_its_last_capture(self):
        rec, out = self.recorder()
        vm = self.FakeVM([self.img(n) for n in range(1, 200)])
        with mock.patch.object(t3_demo, "SETTLE", 0.01), \
                mock.patch.object(t3_demo, "SETTLE_TIMEOUT", 0.05):
            rec.begin(self.run_of(vm))
        self.assertLess(len(vm.outputs), 100)
        self.assertIsNone(rec.error)
        (at, path), = rec.frames["Virtual-1"]
        self.assertEqual(t3img.read(path).data, self.img(len(vm.outputs)).data)

    @staticmethod
    def screen(value, inked):
        """A 10x10 screen of color 0 whose first `inked` pixels have the
        color `value`."""
        return t3img.Image(10, 10, bytes([value]) * (inked * 3) + bytes(3 * (100 - inked)))

    def test_ink_is_the_share_of_pixels_off_the_most_common_color(self):
        self.assertEqual(t3_demo.ink(self.img(7), stride=1), 0.0)
        self.assertAlmostEqual(t3_demo.ink(self.screen(9, 4), stride=1), 0.04)
        # the color most pixels have is the background, whichever it is
        self.assertAlmostEqual(t3_demo.ink(self.screen(9, 70), stride=1), 0.3)

    def test_the_video_spans_the_frames_that_show_something(self):
        self.assertEqual(t3_demo.shown_span([0.0, 0.001, 0.2, 0.0, 0.3, 0.005]), (2, 4))
        self.assertEqual(t3_demo.shown_span([0.5]), (0, 0))
        # a recording in which no frame shows anything keeps every frame
        self.assertEqual(t3_demo.shown_span([0.0, 0.001, 0.0]), (0, 2))

    def test_the_empty_screens_at_the_start_and_the_end_stay_out_of_the_video(self):
        rec, out = self.recorder()
        screens = [self.screen(0, 0), self.screen(5, 30), self.screen(0, 0),
                   self.screen(6, 30), self.screen(7, 1)]
        vm = self.FakeVM([s for s in screens for _ in range(2)])
        run = self.run_of(vm)
        with mock.patch.object(t3_demo, "SETTLE", 0.0), \
                mock.patch.object(t3_demo, "INK_STRIDE", 1):
            rec.begin(run)
            for number in range(1, 5):
                rec.after_step(run, {"number": number})
            rec.end(run)
            runs = []
            with mock.patch.object(t3_demo.subprocess, "run",
                                   lambda cmd, check: runs.append(cmd)):
                written = rec.encode(os.path.join(out, "videos"), "use-it")
        seq = os.path.dirname(runs[0][runs[0].index("-i") + 1])
        shown = [t3img.read(os.path.join(seq, name)).data for name in sorted(os.listdir(seq))]
        # the empty screen between two that show something stays
        self.assertEqual(shown, [screens[n].data for n in (1, 2, 3, 3)])
        self.assertEqual(written[0], (os.path.join(out, "videos", "use-it.webm"), 3, 4.0))

    def test_a_live_video_starts_at_its_first_frame_that_shows_something(self):
        rec, out = self.recorder(mode="live", rate=1)
        os.makedirs(rec.dir)
        rec.heads = t3_demo.displays([])
        for at, screen in ((0.0, self.screen(0, 0)), (1.0, self.screen(5, 30)),
                           (2.0, self.screen(6, 30))):
            path = rec.path("Virtual-1")
            t3_qemu.write_ppm(path, screen)
            rec.keep("Virtual-1", at, path, screen)
        runs = []
        with mock.patch.object(t3_demo, "INK_STRIDE", 1), \
                mock.patch.object(t3_demo.subprocess, "run",
                                  lambda cmd, check: runs.append(cmd)):
            written = rec.encode(os.path.join(out, "videos"), "use-it")
        # a second of each frame, from the first that shows something, and
        # the last two seconds more
        self.assertEqual(written[0], (os.path.join(out, "videos", "use-it.webm"), 2, 4.0))

    def test_each_display_of_a_case_with_two_heads_gets_its_video(self):
        rec, out = self.recorder()
        os.makedirs(rec.dir)
        # a case names its console's display last
        rec.heads = t3_demo.displays(["display Virtual-2 RHT:0x1234:",
                                      "display Virtual-1 RHT:0x1234:"])
        for connector in ("Virtual-1", "Virtual-2"):
            for at, screen in ((0.0, self.screen(0, 0)), (1.0, self.screen(5, 30)),
                               (2.0, self.screen(6, 30))):
                path = rec.path(connector)
                t3_qemu.write_ppm(path, screen)
                rec.keep(connector, at, path, screen)
        runs = []
        with mock.patch.object(t3_demo, "INK_STRIDE", 1), \
                mock.patch.object(t3_demo.subprocess, "run",
                                  lambda cmd, check: runs.append(cmd)):
            written = rec.encode(os.path.join(out, "videos"), "use-it")
        videos = os.path.join(out, "videos")
        self.assertEqual(len(runs), 2)
        self.assertEqual([r[-1] for r in runs], [os.path.join(videos, "use-it.webm"),
                                                 os.path.join(videos, "use-it-Virtual-2.webm")])
        # the second display's video spans the same frames as the console's
        self.assertEqual(written[2], (os.path.join(videos, "use-it-Virtual-2.webm"), 2, 3.0))

    def test_a_display_that_cannot_be_captured_stops_the_recording_not_the_case(self):
        rec, out = self.recorder()

        def broken(*_args, **_kwargs):
            raise RuntimeError("QMP screendump: no such head")
        with mock.patch.object(t3_demo, "wait_stable", broken):
            rec.begin(self.run_of(self.FakeVM([self.img(1)])))
        self.assertIn("no such head", rec.error)
        with self.assertRaisesRegex(RuntimeError, "no such head"):
            rec.encode(out, "use-it")

    @staticmethod
    def bdf(name, cell):
        w, h = cell
        return ("STARTFONT 2.1\nFONT %s\nSIZE %d 75 75\nFONTBOUNDINGBOX %d %d 0 -2\n"
                "CHARS 0\nENDFONT\n" % (name, h, w, h))

    def tree_and_plans(self, d):
        """A tree with three of Terminus's strikes, and the plans of two
        cases: the recorder's, with a test font of 16x32, one of 7x13 and a
        font of its own, and another case's, with a test font of 16x32."""
        fonts = os.path.join(d, "tree", "usr", "share", "vtium", "fonts")
        os.makedirs(fonts)
        for strike, cell in (("ter-u16n", (8, 16)), ("ter-u32n", (16, 32)),
                             ("ter-u32b", (16, 32))):
            with gzip.open(os.path.join(fonts, strike + ".bdf.gz"), "wt") as f:
                f.write(self.bdf("-xos4-Terminus-%s" % strike, cell))
        test = "-vtium-usecase-medium-r-normal--%d-%d0-75-75-c-%d0-iso10646-1"
        files = {}
        for case, name, font in (
                ("looks/use-it", "mono.bdf", self.bdf(test % (32, 32, 16), (16, 32))),
                ("looks/use-it", "odd.bdf", self.bdf(test % (13, 13, 7), (7, 13))),
                ("looks/use-it", "own.bdf", self.bdf("-misc-own", (16, 32))),
                ("looks/use-it-twice", "mono.bdf", self.bdf(test % (32, 32, 16), (16, 32)))):
            path = os.path.join(d, "plans", case, "machine", "usr", "local", "share", "fonts",
                                "vtium-use-cases", "fonts", name)
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "w") as f:
                f.write(font)
            files[(case, name)] = (path, font)
        return os.path.join(d, "tree"), os.path.join(d, "plans"), files

    def test_the_recording_draws_its_case_s_test_fonts_in_terminus(self):
        rec, d = self.recorder()
        rec.tree, plans, files = self.tree_and_plans(d)
        rec.prepare(plans)

        def read(key):
            with open(files[key][0]) as f:
                return f.read()
        # the test font of 16x32 is now Terminus's regular strike of 16x32
        self.assertEqual(read(("looks/use-it", "mono.bdf")),
                         self.bdf("-xos4-Terminus-ter-u32n", (16, 32)))
        # no strike has the cell 7x13, a case's own font stays, and so does
        # another case's test font
        for key in (("looks/use-it", "odd.bdf"), ("looks/use-it", "own.bdf"),
                    ("looks/use-it-twice", "mono.bdf")):
            self.assertEqual(read(key), files[key][1], key)

    def test_a_recording_with_no_tree_keeps_the_test_fonts(self):
        rec, d = self.recorder()
        _, plans, files = self.tree_and_plans(d)
        rec.prepare(plans)
        path, font = files[("looks/use-it", "mono.bdf")]
        with open(path) as f:
            self.assertEqual(f.read(), font)

    def test_the_disc_s_plans_go_to_the_recorder(self):
        seen = []
        rec = types.SimpleNamespace(prepare=seen.append)
        with tempfile.TemporaryDirectory() as d:
            program = os.path.join(d, "use-cases-program")
            open(program, "w").close()
            disc, work = os.path.join(d, "disc"), os.path.join(d, "work")
            os.makedirs(disc)
            with mock.patch.object(t3_use_cases, "build_program", lambda log: program), \
                    mock.patch.object(t3_use_cases, "plan_cases", lambda *a: {}):
                t3_use_cases.write_disc(disc, work)
                self.assertEqual(seen, [])
                with mock.patch.object(t3_use_cases, "RECORDER", rec):
                    t3_use_cases.write_disc(disc, work)
        self.assertEqual(seen, [os.path.join(disc, "use-cases", "plans")])

    def test_the_recorder_s_case_plays_alone(self):
        rec, _ = self.recorder()
        with mock.patch.object(t3_use_cases, "RECORDER", rec):
            self.assertTrue(t3_use_cases.chosen("looks/use-it"))
            self.assertFalse(t3_use_cases.chosen("looks/use-it-twice"))
            self.assertFalse(t3_use_cases.chosen("looks/use", only=""))
            self.assertIn("plays only looks/use-it", t3_use_cases.not_played())
        self.assertTrue(t3_use_cases.chosen("looks/use-it-twice", only="looks/use"))

    def test_play_case_tells_the_recorder_each_step(self):
        calls = []
        rec = types.SimpleNamespace(begin=lambda run: calls.append("begin"),
                                    after_step=lambda run, step: calls.append(step["number"]),
                                    end=lambda run: calls.append("end"))
        steps = [{"number": n, "checks": [], "look_for": []} for n in (1, 2)]
        run = types.SimpleNamespace(plan={"start": [], "steps": steps}, machine=lambda: None,
                                    play=lambda step, after: None)
        self.assertIsNone(t3_use_cases.play_case(run, rec))
        self.assertEqual(calls, ["begin", 1, 2, "end"])
        calls.clear()

        def broken():
            raise RuntimeError("no machine")
        run.machine = broken
        run.evidence = lambda step, check, why: why
        self.assertIn("no machine", t3_use_cases.play_case(run, rec))
        self.assertEqual(calls, ["end"])


class GhosttyTest(unittest.TestCase):
    """gl-1280x800-ghostty (t3_ghostty): the author's crt.glsl installed as
    root's, listed in the batch file and named by the variant's vtlook, and
    the check of the console's log."""

    LOADED = ("[    8.165475] vtium[840]: vtlook t3-ghostty-crt "
              "(/etc/vtium/looks/t3-ghostty-crt.vtlook:7): spatial filter 1 of 1, crt "
              "(/etc/vtium/shaders/crt.glsl), on display-group console, display Virtual-1: loaded in "
              "Ghostty's dialect on the desktop OpenGL context 4.3 (Core Profile) Mesa "
              "26.2.5-arch1.1. The translation report is empty.")

    def test_the_variant(self):
        v = t3_scenario.VARIANTS["gl-1280x800-ghostty"]
        self.assertIn("filters", v["tree_features"])
        self.assertTrue(t3_scenario.uses_virgl("gl-1280x800-ghostty"))
        self.assertEqual(v["renderer"], "gpu")
        self.assertNotIn("gl-1280x800-ghostty", t3_scenario.DEFAULT_VARIANTS)
        self.assertIn(t3_ghostty.CASE, t3_scenario.variant_cases("gl-1280x800-ghostty"))
        self.assertIn(t3_ghostty.CASE, t3_evaluate.NO_BASELINE)
        with open(os.path.join(t3_common.GUEST, v["conf"])) as f:
            self.assertIn("\nvtlook=%s\n" % t3_ghostty.LOOK, f.read())
        with open(os.path.join(t3_common.GUEST, "looks", t3_ghostty.LOOK + ".vtlook")) as f:
            self.assertIn("\n[spatial %s]\n" % t3_ghostty.SHADER, f.read())
        with open(os.path.join(t3_common.GUEST, "setup")) as f:
            self.assertIn('install -Dm644 -t /etc/vtium/shaders "$disc"/ghostty-shaders/*.glsl',
                          f.read())

    def test_the_disc_carries_the_author_s_file_and_the_batch_lists_it(self):
        with tempfile.TemporaryDirectory() as d:
            tar = os.path.join(d, "tree.tar")
            with tarfile.open(tar, "w"):
                pass
            impl = {"tar": tar, "features": {}}
            with mock.patch.object(t3_scenario, "make_iso"), \
                    mock.patch.object(t3_scenario, "TEXT_FONTS", []):
                t3_scenario.build_disc("gl-1280x800-ghostty", d, impl)
            disc = os.path.join(d, "disc")
            with open(os.path.join(disc, "ghostty-shaders", "crt.glsl"), "rb") as f:
                got = f.read()
            with open(t3_ghostty.SOURCE, "rb") as f:
                self.assertEqual(got, f.read())
            with open(os.path.join(disc, "batch.conf")) as f:
                self.assertIn("\n%s\n" % t3_ghostty.GUEST_FILE, f.read())
            self.assertIn(t3_ghostty.LOOK + ".vtlook", os.listdir(os.path.join(disc, "looks")))

    def test_the_check_passes_on_the_loaded_line(self):
        self.assertIsNone(t3_ghostty.verdict("boot\n%s\n%s\n" % (self.LOADED, self.LOADED)))

    def test_the_check_fails_on_a_warning_or_no_line(self):
        refused = self.LOADED.split(": loaded")[0] + (
            ": the driver refused it: 0:12(3): error. A shader in Ghostty's dialect must "
            "define Ghostty's function mainImage(out vec4 fragColor, in vec2 fragCoord).")
        why = t3_ghostty.verdict("%s\n%s\n" % (self.LOADED, refused))
        self.assertIn("warned", why)
        self.assertIn("mainImage", why)
        self.assertIn("never names", t3_ghostty.verdict("vt: using tty /dev/tty2\n"))


def identify_image(width, height, rows=()):
    """A black image of `width` by `height` whose `rows` are white."""
    data = bytearray(width * height * 3)
    for y in rows:
        data[y * width * 3:(y + 1) * width * 3] = b"\xff" * (width * 3)
    return t3img.Image(width, height, bytes(data))


class TestIdentify(unittest.TestCase):
    """The identify check (t3_identify): vtium identify on the VT on screen,
    the label it shows at the display's top, and the label's going."""

    SAID = ("vtium on VT 2 labels each of its displays for 5 seconds with the name of "
            "the display and the name of its display group.")

    def lines(self, code="0", said=SAID):
        return ["T3-IDENTIFY-EXIT %s" % code, "T3-IDENTIFY-SAID %s" % said,
                "T3-DONE identify"]

    def test_the_variant_runs_it_with_a_baseline(self):
        # It runs on usb-keyboards after vtium-status, while tty2's vtium is
        # on screen and tty3's runs behind it, and unlike the other checks
        # its capture is judged by a baseline.
        checks = t3_scenario.VARIANTS["usb-keyboards"]["checks"]
        self.assertEqual(checks[:2], ["vtium-status", t3_identify.CASE])
        self.assertIs(t3_scenario.CHECK_RUNS[t3_identify.CASE], t3_identify.run)
        self.assertNotIn(t3_identify.CASE, t3_evaluate.NO_BASELINE)
        self.assertEqual(t3_evaluate.describe(t3_identify.CASE),
                         (t3_identify.CHECKS[t3_identify.CASE], None))
        self.assertEqual(t3_evaluate.baseline_for("usb-keyboards", t3_identify.CASE)[0],
                         os.path.join(t3_evaluate.BASELINES, "usb-keyboards", "identify.png"))
        with open(os.path.join(t3_common.GUEST, "screens", "identify.sh")) as f:
            script = f.read()
        self.assertIn("vtium identify 2>&1", script)
        self.assertNotIn("--vt", script.split("# screen-text:")[1])

    def test_the_account(self):
        self.assertEqual(t3_identify.parse(self.lines()), ("0", self.SAID))
        self.assertEqual(t3_identify.parse(["T3-DONE identify"]), (None, None))
        self.assertIsNone(t3_identify.judge_said(*t3_identify.parse(self.lines())))
        for code, said, why in (
                ("1", "No vtium runs on VT 1, the VT on screen", "exited '1'"),
                (None, None, "exited None"),
                ("0", "vtium on VT 3 labels each of its displays", "another vtium"),
                ("0", "", "another vtium")):
            with self.subTest(code=code, said=said):
                self.assertIn(why, t3_identify.judge_said(code, said))

    def test_the_label(self):
        shown = identify_image(8, 40, rows=(0, 1, 2, 3))
        self.assertIsNone(t3_identify.judge_label(shown, identify_image(8, 40)))
        self.assertEqual(t3_identify.changed_rows(shown, identify_image(8, 40)), [0, 1, 2, 3])
        self.assertIn("no label", t3_identify.judge_label(shown, shown))
        low = identify_image(8, 40, rows=(0, 10))
        self.assertIn("reaches row 10", t3_identify.judge_label(low, identify_image(8, 40)))
        self.assertIn("differ in size",
                      t3_identify.judge_label(shown, identify_image(8, 41)))

    def run_check(self, lines, captures):
        """The check run with the guest reporting `lines` and the display
        settling on `captures` in turn: the screen before, then each
        wait_stable after it, which fails as wait_stable does when the next
        capture does not satisfy its predicate."""
        captures = list(captures)

        def wait_stable(vm, path, timeout=60, want=None):
            img = captures.pop(0)
            if want is not None and not want(img):
                raise RuntimeError("screen settled but not in the expected state")
            return img

        caps, errors = {}, {}
        with mock.patch.object(t3_devices, "run_screen", return_value=lines), \
                mock.patch.object(t3_identify, "wait_stable", wait_stable):
            t3_identify.run({}, None, "/work", caps, errors, lambda _: None)
        return caps, errors

    def test_the_run(self):
        before = identify_image(8, 40, rows=(30,))
        shown = identify_image(8, 40, rows=(0, 1, 30, 31))
        gone = identify_image(8, 40, rows=(30, 31))
        self.assertEqual(self.run_check(self.lines(), [before, shown, gone]),
                         ({t3_identify.CASE: "/work/identify.ppm"}, {}))
        # the label never showed, or never went
        caps, errors = self.run_check(self.lines(), [before, gone, gone])
        self.assertEqual(caps, {})
        self.assertIn("showed no label, or the label did not go", errors[t3_identify.CASE])
        # vtium identify asked no vtium
        caps, errors = self.run_check(self.lines("1", "No vtium runs on VT 1"), [before])
        self.assertEqual(caps, {})
        self.assertIn("exited '1'", errors[t3_identify.CASE])
        # the label reached below the top quarter
        caps, errors = self.run_check(self.lines(), [before, shown,
                                                     identify_image(8, 40, rows=(30,))])
        self.assertIn("below the top quarter", errors[t3_identify.CASE])

class TreeWithoutTest(unittest.TestCase):
    """A run refuses a tree with a feature that a variant cannot run under
    ("tree_without"), before any VM boots."""

    def test_clashing_set_is_refused(self):
        errors = t3_scenario.check_tree_without(["reload-direct", "split-survive"],
                                                ["split"])
        self.assertIn("reload-direct cannot run on a tree built with split", errors[0])
        self.assertEqual(len(errors), 2)
        self.assertIn('make tier3 VARIANTS="reload-direct"', errors[1])
        self.assertIn('make tier3 VARIANTS="split-survive"', errors[1])

    def test_a_clash_with_features_no_variant_needs_suggests_runs_that_avoid_it(self):
        # make tier3 FEATURES=split VARIANTS="boot-claim legacy-computing":
        # no variant needs split, so it comes from FEATURES, and the hint
        # keeps it only for the variant that can run under it
        errors = t3_scenario.check_tree_without(["boot-claim", "legacy-computing"],
                                                ["libseat", "logind", "split"])
        self.assertIn("boot-claim cannot run on a tree built with split", errors[0])
        self.assertEqual(errors[1], "Run the variants that clash in separate make tier3 calls, "
                         'such as: make tier3 VARIANTS="boot-claim"; '
                         'make tier3 FEATURES="split" VARIANTS="legacy-computing"')

    def test_compatible_set_passes(self):
        self.assertEqual(t3_scenario.check_tree_without(
            ["reload-direct", "novt-open", "hand-over"], ["filters"]), [])
        self.assertEqual(t3_scenario.check_tree_without(
            ["split-survive", "split-direct"], ["split"]), [])
        self.assertEqual(t3_scenario.check_tree_without(
            ["split-survive"], ["session-processes"])[0][:13], "split-survive")

    def test_every_listed_variant_names_its_features(self):
        for name in t3_scenario.TREE_WITHOUT:
            with self.subTest(name):
                v = t3_scenario.VARIANTS[name]
                self.assertTrue(v["tree_without"])
                # a variant never forbids what it needs
                self.assertFalse(set(v["tree_without"]) & set(v.get("tree_features", ())))
        self.assertTrue(set(t3_scenario.NOVT_VARIANTS) <= set(t3_scenario.TREE_WITHOUT))

    def test_the_guest_without_systemd_cannot_load_libseat(self):
        guests = t3_scenario.SYSVINIT_VARIANTS
        self.assertEqual(t3_scenario.tree_groups(["seat-seatd", *guests]),
                         [["seat-seatd"], guests])
        errors = t3_scenario.check_tree_without(["busybox-power-off"], ["libseat"])
        self.assertIn("libseat.so.1", errors[0])

    def test_minspec_and_root_apply_get_compatible_builds(self):
        variants = ["2d-1280x800", "default-font-16", "2d-potato-min", "kmsg-notice", "apply-root"]
        self.assertEqual(t3_scenario.tree_groups(variants), [variants[:1], variants[1:]])

    def test_groups(self):
        self.assertEqual(t3_scenario.tree_groups(["2d-1280x800", "reload-direct", "split-direct"]),
                         [["2d-1280x800", "split-direct"], ["reload-direct"]])

    def test_run_refuses_before_building(self):
        for tree_target, tree in (("tier3-tree", None), (None, "given")):
            with self.subTest(tree_target=tree_target), tempfile.TemporaryDirectory() as d:
                if tree:
                    tree = os.path.join(d, "tree")
                    write_tree(tree, dict(ImplementationTest.TREE,
                                          **{"usr/lib/sysusers.d/vtium-split.conf": "x"}))
                args = t3.main.__globals__["argparse"].Namespace(
                    variants=["reload-direct", "split-survive"], tree=tree,
                    tree_target=tree_target, features="split", jobs=1, deadline=60)
                with mock.patch.object(t3_scenario, "base_of", return_value=(d, "x")), \
                        mock.patch.object(t3_impl, "RUNDIR", d), \
                        mock.patch.object(t3, "preflight", return_value=[]), \
                        mock.patch.object(t3, "build_tree") as build, \
                        mock.patch.object(t3_runner, "run_variants") as run, \
                        mock.patch.object(t3_runner, "run_lock", contextlib.nullcontext), \
                        mock.patch.object(t3_runner, "raise_on_sigterm"):
                    with self.assertRaisesRegex(SystemExit, "reload-direct cannot run"):
                        t3.run(args, LOG)
                    build.assert_not_called()
                    run.assert_not_called()


def tc_case(id, cols, rows, title=None, **fields):
    """A synthetic test case as t3_testcases.testcases gives one."""
    return dict({"id": id, "title": title or id.upper(), "covers": "sgr.bold",
                 "expected": "it is right", "fail": "it is wrong", "size": "%dx%d" % (cols, rows),
                 "cols": cols, "rows": rows}, **fields)


def tc_run_view(fits=2, refuse=None, right=None):
    """A stand-in for `specimens run-view`: up to `fits` test cases share a
    screen, side by side, 3 columns apart, its title on row 0 and its
    fixture below; more are refused as the tool refuses them, and `refuse`
    names an id refused for another reason. `right` is {id: columns} of
    the test cases that judge the right edge, each put alone with its last
    column on the grid's last."""
    def run_view(cols, rows, ids):
        if refuse in ids:
            raise RuntimeError("specimens run-view: %s takes more than the grid" % refuse)
        if len(ids) > fits:
            raise RuntimeError("specimens run-view %dx%d: specimens: these test cases take 2 "
                               "run views on a grid of %dx%d" % (cols, rows, cols, rows))
        out, left = b"\x1b[H\x1b[2J", 1
        if ids and ids[0] in (right or {}):
            left = cols - right[ids[0]] + 1
        for id in ids:
            out += b"\x1b[1;%dH\x1b[33m%s\x1b[m\x1b[2;%dHfixture" % (left, id.upper().encode(),
                                                                   left)
            left += 3
        return out
    return run_view


def tc_ppm(path, width, height, pixel):
    """Write a PPM of `width` by `height` whose pixel (x, y) is pixel(x, y)."""
    data = bytes(v for y in range(height) for x in range(width) for v in pixel(x, y))
    with open(path, "wb") as f:
        f.write(b"P6\n%d %d\n255\n" % (width, height) + data)


class TestCasesTest(unittest.TestCase):
    """Tier 3 plays the test repository's test cases and judges each by
    tier 2's baseline (t3_testcases, ADR-1503 D11)."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)

    def path(self, *parts):
        path = os.path.join(self.dir.name, *parts)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        return path

    def test_the_variants_draw_tier_2s_configurations(self):
        # Tier 2's column TIER3 names the four 2D variants of tier 3's text
        # font set, each a variant that exists.
        got = t3_testcases.configurations()
        self.assertEqual(got, {"2d-1280x800": "tier3-text-19",
                               "2d-1366x768-potato": "tier3-text-19",
                               "2d-7680x2160": "tier3-text-19",
                               "2d-7680x2160-font32": "tier3-text-38"})
        for variant in got:
            self.assertIn(variant, t3_scenario.VARIANTS)
        self.assertIsNone(t3_testcases.configuration_of("2d-potato-min"))

    def test_the_variants_run_a_console_with_bidi(self):
        # Tier 2 draws the test cases with bidi (tools/tier2/Cargo.toml),
        # so each variant that judges by its baselines runs a console built
        # with it, and screen/bidi and emoji/utf-8 draw alike in both.
        with open(os.path.join(t3_common.ROOT, "tools", "tier2", "Cargo.toml")) as f:
            self.assertRegex(f.read(), r'(?m)^vtium = \{ path = "[^"]*", features = \["bidi"\] \}$')
        for variant in t3_testcases.configurations():
            with self.subTest(variant):
                self.assertIn("bidi", t3_scenario.VARIANTS[variant]["tree_features"])

    def test_a_variant_in_two_configurations_is_refused(self):
        path = self.path("configurations.tsv")
        with open(path, "w") as f:
            f.write("# NAME\tFONT\tHEIGHT\tDEPTH\tPATHS\tTIER3\n"
                    "a\tunifont\t16\tcolor\tcpu\t2d-x\n"
                    "b\tunifont\t32\tcolor\tcpu\t-\n"
                    "c\tunifont\t48\tcolor\tcpu\t2d-y, 2d-x\n")
        with self.assertRaisesRegex(ValueError, "2d-x draws in both a and c"):
            t3_testcases.configurations(path)

    def test_a_narrowed_test_case_is_skipped_with_its_reason(self):
        cases = [tc_case("g/a", 2, 2),
                 tc_case("g/b", 2, 2, configurations="other, more",
                         **{"configurations-reason": "it needs a font of its own"})]
        played, skipped = t3_testcases.selection("tier3-text-19", cases)
        self.assertEqual([c["id"] for c in played], ["g/a"])
        self.assertEqual(skipped, {"g/b": "runs only in other, more: it needs a font of its own"})

    def test_a_test_case_tier_3_cannot_capture_is_skipped_with_its_reason(self):
        # The looping kitty animation never settles, so tier 3 skips it in
        # every variant, with the reason in tier 3's own list; every test
        # case that list names is one the repository holds.
        ids = {c["id"] for c in t3_testcases.testcases()}
        self.assertLessEqual(set(t3_testcases.NOT_PLAYED), ids)
        for configuration in ("tier3-text-19", "tier3-text-38"):
            played, skipped = t3_testcases.selection(configuration, t3_testcases.testcases())
            self.assertNotIn("pictures/kitty-animation", [c["id"] for c in played])
            self.assertRegex(skipped["pictures/kitty-animation"],
                             "^tier 3 does not play it: .*never settles")

    def test_every_played_test_case_has_a_tier_2_baseline(self):
        # Tier 2 draws each test case in each configuration a variant
        # plays, and the cells of its baselines are the variant's cell.
        cases = t3_testcases.testcases()
        for configuration, cell in (("tier3-text-19", (10, 19)), ("tier3-text-38", (20, 38))):
            played, skipped = t3_testcases.selection(configuration, cases)
            self.assertTrue(skipped)
            for c in played:
                with self.subTest(configuration=configuration, case=c["id"]):
                    self.assertTrue(os.path.exists(
                        t3_testcases.baseline_of(configuration, c["id"])))
            self.assertEqual(t3_testcases.cell_of(configuration, played), cell)

    def test_baselines_in_two_cells_are_refused(self):
        cases = [tc_case("g/a", 2, 2), tc_case("g/b", 2, 1)]
        tc_ppm(self.path("c", "g", "a.ppm"), 4, 6, lambda x, y: (0, 0, 0))
        tc_ppm(self.path("c", "g", "b.ppm"), 6, 3, lambda x, y: (0, 0, 0))
        with self.assertRaisesRegex(ValueError, "several cells: 2x3 .g/a., 3x3 .g/b."):
            t3_testcases.cell_of("c", cases, self.dir.name)

    def test_the_layout_fills_screens_and_isolates(self):
        # Shared test cases fill a screen until the next one needs another;
        # an isolated one, and one that judges the right edge, has a screen
        # of its own; the grid's last row is the prompt's.
        cases = [tc_case("g/a", 2, 2), tc_case("g/b", 2, 3),
                 tc_case("g/r", 2, 2, **{"right-edge": "it judges the edge"}), tc_case("g/c", 2, 2),
                 tc_case("g/i", 3, 2, isolated="it changes the screen")]
        grids = []

        def run_view(cols, rows, ids):
            grids.append((cols, rows))
            return tc_run_view(right={"g/r": 2})(cols, rows, ids)
        screens = t3_testcases.layout(20, 9, cases, run_view)
        self.assertEqual([s["ids"] for s in screens],
                         [["g/a", "g/b"], ["g/c"], ["g/r"], ["g/i"]])
        self.assertEqual(screens[0]["placed"], {"g/a": [0, 1, 2, 2], "g/b": [3, 1, 2, 3]})
        self.assertEqual(screens[2]["placed"], {"g/r": [18, 1, 2, 2]})
        self.assertEqual(screens[3]["placed"], {"g/i": [0, 1, 3, 2]})
        self.assertEqual(set(grids), {(20, 8)})

    def test_a_right_edge_test_case_off_the_right_edge_is_refused(self):
        # A test case that judges the right edge ends on the grid's last
        # column, as on tier 2's grid of its own width; a run view that
        # puts it at the grid's first column is refused.
        cases = [tc_case("g/r", 2, 2, **{"right-edge": "it judges the edge"})]
        with self.assertRaisesRegex(ValueError, "puts g/r, which judges the right edge, at "
                                    "column 1, so its last column is not the grid's 20"):
            t3_testcases.layout(20, 9, cases, tc_run_view())
        with self.assertRaisesRegex(ValueError, "at column 18, so"):
            t3_testcases.layout(20, 9, cases, tc_run_view(right={"g/r": 3}))
        self.assertEqual(t3_testcases.layout(20, 9, cases, tc_run_view(right={"g/r": 2}))[0]
                         ["placed"], {"g/r": [18, 1, 2, 2]})

    def test_a_refusal_other_than_more_screens_raises(self):
        cases = [tc_case("g/a", 2, 2), tc_case("g/b", 2, 2)]
        with self.assertRaisesRegex(RuntimeError, "g/b takes more"):
            t3_testcases.layout(20, 9, cases, tc_run_view(refuse="g/b"))

    def test_a_title_written_twice_is_refused(self):
        data = b"\x1b[1;1H\x1b[33mG/A\x1b[m\x1b[5;1H\x1b[33mG/A\x1b[m"
        with self.assertRaisesRegex(ValueError, "title of g/a 2 times"):
            t3_testcases.placed(data, [tc_case("g/a", 2, 2)])

    def test_the_disc_holds_each_screen_and_the_plan(self):
        cases = [tc_case("g/a", 2, 2), tc_case("g/i", 2, 2, isolated="it changes the screen"),
                 tc_case("g/n", 2, 2, configurations="other",
                         **{"configurations-reason": "why"})]
        for id in ("g/a", "g/i"):
            tc_ppm(self.path("base", "tier3-text-19", id + ".ppm"), 20, 38, lambda x, y: (0,) * 3)
        screens, work = self.path("screens", "x"), self.path("work", "x")
        screens, work = os.path.dirname(screens), os.path.dirname(work)
        plan = t3_testcases.disc("2d-1280x800", screens, work, (205, 410), False,
                                 run_view=tc_run_view(), cases=cases,
                                 root=self.path("base", "x")[:-2])
        self.assertEqual(plan, t3_testcases.load_plan(work))
        self.assertEqual((plan["cell"], plan["grid"], plan["origin"]), ([10, 19], [20, 21], [2, 5]))
        self.assertEqual(plan["skipped"], {"g/n": "runs only in other: why"})
        self.assertEqual([s["name"] for s in plan["screens"]], ["testcases-1", "testcases-2"])
        with open(os.path.join(screens, "testcases", "2"), "rb") as f:
            self.assertEqual(f.read(), tc_run_view()(20, 20, ["g/i"]))
        with open(os.path.join(screens, "testcases-1.sh")) as f:
            self.assertIn("\ntestcases 20x21 1\n", f.read())

    def screen_script(self, present=True):
        screens = self.path("screens", "testcases", "x")[:-len("/testcases/x")]
        shutil.copy(os.path.join(t3_evaluate.GUEST, "screens", "testcases.inc"), screens)
        if present:
            with open(os.path.join(screens, "testcases", "1"), "wb") as f:
                f.write(b"\x1b[1;1Hdrawn")
        elif os.path.exists(os.path.join(screens, "testcases", "1")):
            os.unlink(os.path.join(screens, "testcases", "1"))
        with open(os.path.join(screens, "testcases-1.sh"), "w") as f:
            f.write(t3_testcases.script(1, (6, 4), ["g/a"]))
        return os.path.join(screens, "testcases-1.sh")

    def run_screen(self, size, present=True):
        events = self.path("events")
        open(events, "w").close()
        out = subprocess.run(
            ["bash", "-c", 'stty() { echo "%s"; }; export -f stty; bash "$1"' % size, "-",
             self.screen_script(present)],
            capture_output=True, check=True, env=dict(os.environ, T3_EVENTS=events)).stdout
        with open(events) as f:
            return out, f.read().splitlines()

    def test_a_screen_draws_its_bytes_on_its_grid(self):
        self.assertEqual(self.run_screen("4 6"), (b"\x1b[1;1Hdrawn\x1b[4;1H", []))

    def test_a_screen_consumes_kitty_replies_before_the_prompt(self):
        # The two replies in pictures/kitty-spec used to echo at the
        # prompt, scrolling the screen before the driver captured it.
        import pty
        import select
        import termios
        master, slave = pty.openpty()
        self.addCleanup(os.close, master)
        self.addCleanup(os.close, slave)
        termios.tcsetwinsize(slave, (4, 6))
        before = termios.tcgetattr(slave)
        with subprocess.Popen(["bash", self.screen_script()], stdin=slave, stdout=slave) as draw:
            output = b""
            while b"\x1b[5n" not in output:
                self.assertTrue(select.select([master], [], [], 3)[0], output)
                output += os.read(master, 1024)
                self.assertFalse(termios.tcgetattr(slave)[3] & termios.ECHO, output)
            os.write(master, b"\x1b_Gi=44;ENOENT:no frame\x1b\\\x1b_Gi=44,p=1;ECYCLE:cycle\x1b\\\x1b[0n")
            self.assertEqual(draw.wait(timeout=5), 0)
        self.assertEqual(termios.tcgetattr(slave), before)
        self.assertTrue(select.select([master], [], [], 3)[0])
        self.assertEqual(os.read(master, 1024), b"\x1b[4;1H")
        os.write(master, b"\n")
        self.assertTrue(select.select([slave], [], [], 3)[0])
        self.assertEqual(os.read(slave, 1024), b"\n")

    def test_a_screen_on_another_grid_or_without_bytes_reports_it(self):
        out, events = self.run_screen("5 6")
        self.assertEqual(events, ["T3-TESTCASE-GRID testcases-1 6x4 6x5"])
        self.assertEqual(t3_testcases.faults(events, "testcases-1"),
                         "the screen is laid out for 6x4 cells, and the terminal has 6x5")
        self.assertIsNone(t3_testcases.faults(events, "testcases-2"))
        out, events = self.run_screen("4 6", present=False)
        self.assertEqual(events, ["T3-NO-TESTCASES testcases-1"])

    def judge(self, at, unapproved=(), cell=(2, 3), errors=None, baseline=True):
        """The report entries of a synthetic run: a 7x5 grid of 2x3 cells at
        (1, 2) on a 15x18 display, its capture showing test case g/a, 2x2
        cells, at column 2 and row 1 in the pixels of its baseline, the plan
        placing it at `at`, beside g/n, which a narrowing skips."""
        def baseline_pixel(x, y):
            return (10 * x, 20 * y, 7)

        def display_pixel(x, y):
            bx, by = x - 1 - 2 * 2, y - 2 - 1 * 3
            return baseline_pixel(bx, by) if 0 <= bx < 4 and 0 <= by < 6 else (1, 1, 1)
        work = os.path.dirname(self.path("work", "x"))
        base = os.path.dirname(os.path.dirname(self.path("base", "tier3-text-19", "x")))
        if baseline:
            tc_ppm(self.path("base", "tier3-text-19", "g", "a.ppm"), 4, 6, baseline_pixel)
        elif os.path.exists(self.path("base", "tier3-text-19", "g", "a.ppm")):
            os.unlink(self.path("base", "tier3-text-19", "g", "a.ppm"))
        tc_ppm(self.path("work", "testcases-1.ppm"), 15, 18, display_pixel)
        with open(os.path.join(work, t3_testcases.PLAN), "w") as f:
            json.dump({"configuration": "tier3-text-19", "cell": [2, 3], "grid": [7, 5],
                       "origin": [1, 2], "skipped": {"g/n": "runs only in other: why"},
                       "screens": [{"name": "testcases-1", "placed": {"g/a": at + [2, 2]}}]}, f)
        cases = [tc_case("g/a", 2, 2), tc_case("g/n", 2, 2, configurations="other",
                                               **{"configurations-reason": "why"})]
        meta = {"cell": list(cell), "errors": errors or {}}
        caps = {"testcase:g/a": os.path.join(work, "testcases-1.ppm")}
        return {e["name"]: e for e in t3_testcases.evaluate(
            "2d-1280x800", caps, meta, work, base,
            {"tier3-text-19/" + id: "not yet" for id in unapproved}, cases)}

    def test_a_crop_on_its_cells_passes(self):
        got = self.judge([2, 1])
        a, n = got["2d-1280x800/testcase:g/a"], got["2d-1280x800/testcase:g/n"]
        self.assertEqual((a["status"], a["stats"]["pixels"], a["cells"]), ("pass", 0, [2, 1, 2, 2]))
        self.assertEqual((a["covers"], a["configuration"]), ("sgr.bold", "tier3-text-19"))
        self.assertEqual((n["status"], n["note"]), ("skip", "runs only in other: why"))
        self.assertEqual(t3img.read(os.path.join(t3_common.ROOT, a["actual"])).width, 4)

    def test_a_crop_one_cell_off_fails(self):
        for at in ([3, 1], [1, 1], [2, 2], [2, 0]):
            with self.subTest(at=at):
                a = self.judge(at)["2d-1280x800/testcase:g/a"]
                self.assertEqual(a["status"], "fail")
                self.assertGreater(a["stats"]["pixels"], 12)

    def test_an_unapproved_baseline_is_compared_and_fails_nothing(self):
        a = self.judge([3, 1], unapproved=["g/a"])["2d-1280x800/testcase:g/a"]
        self.assertEqual(a["status"], "unapproved")
        self.assertIn("judged, it would be fail", a["note"])
        self.assertEqual(self.judge([2, 1], ["g/a"])["2d-1280x800/testcase:g/a"]["note"][-4:],
                         "pass")

    def judge_alone(self, at, lines):
        """The report entry of a synthetic run of g/r, a 2x2 test case that
        judges the right edge, on a 7x5 grid of 2x3 cells at (1, 2) on a
        15x18 display. Tier 2 draws it as "ab" over "c.": c wraps from the
        last column. The plan places it at `at`, and the grid's rows 1 and
        2 show `lines`, a character a cell, "." a blank one."""
        def cell_pixel(ch, x, y):
            return (0, 0, 0) if ch == "." else (ord(ch), 40 * x, 50 * y)

        def baseline_pixel(x, y):
            return cell_pixel(["ab", "c."][y // 3][x // 2], x % 2, y % 3)

        def display_pixel(x, y):
            col, row = (x - 1) // 2, (y - 2) // 3
            if x < 1 or y < 2 or not (0 <= col < 7 and 0 <= row < 5):
                return (9, 9, 9)
            ch = lines[row - 1][col] if 1 <= row <= 2 else "."
            return cell_pixel(ch, (x - 1) % 2, (y - 2) % 3)
        work = os.path.dirname(self.path("work", "x"))
        base = os.path.dirname(os.path.dirname(self.path("base", "tier3-text-19", "x")))
        tc_ppm(self.path("base", "tier3-text-19", "g", "r.ppm"), 4, 6, baseline_pixel)
        tc_ppm(self.path("work", "testcases-1.ppm"), 15, 18, display_pixel)
        with open(os.path.join(work, t3_testcases.PLAN), "w") as f:
            json.dump({"configuration": "tier3-text-19", "cell": [2, 3], "grid": [7, 5],
                       "origin": [1, 2], "skipped": {},
                       "screens": [{"name": "testcases-1", "placed": {"g/r": at + [2, 2]}}]}, f)
        cases = [tc_case("g/r", 2, 2, **{"right-edge": "it judges the edge"})]
        caps = {"testcase:g/r": os.path.join(work, "testcases-1.ppm")}
        return t3_testcases.evaluate("2d-1280x800", caps, {"cell": [2, 3]}, work, base, {},
                                     cases)[0]

    def test_a_right_edge_test_case_and_its_wrap_pass(self):
        # On a grid wider than the test case, it ends on the grid's last
        # column and c wraps to the grid's first: folded, they are tier 2's
        # drawing.
        e = self.judge_alone([5, 1], [".....ab", "c......"])
        self.assertEqual((e["status"], e["stats"]["pixels"]), ("pass", 0))
        self.assertEqual(t3img.read(os.path.join(t3_common.ROOT, e["actual"])).width, 4)

    def test_a_right_edge_test_case_at_the_left_edge_fails(self):
        # Drawn from the grid's first column, c does not wrap: it stands
        # between the grid's edges, and the row below misses it.
        e = self.judge_alone([0, 1], ["abc....", "......."])
        self.assertEqual(e["status"], "fail")
        self.assertEqual(e["error"], "row 1 draws in 1 cells between the grid's first and "
                                     "last 2 columns, from column 3")
        self.assertGreater(e["stats"]["pixels"], 0)
        # A cell drawn at both edges cannot be tier 2's.
        e = self.judge_alone([5, 1], ["a....ab", "c......"])
        self.assertEqual(e["status"], "fail")
        self.assertIn("row 1, column 1 is drawn both", e["error"])

    def test_another_cell_an_error_or_no_baseline_fails(self):
        a = self.judge([2, 1], cell=(3, 3))["2d-1280x800/testcase:g/a"]
        self.assertEqual(a["status"], "fail")
        self.assertIn("a 3x3 cell, and tier 2's configuration tier3-text-19 in 2x3", a["error"])
        a = self.judge([2, 1], errors={"testcase:g/a": "screen did not settle"})
        self.assertEqual(a["2d-1280x800/testcase:g/a"]["error"], "screen did not settle")
        a = self.judge([2, 1], baseline=False)["2d-1280x800/testcase:g/a"]
        self.assertEqual(a["status"], "missing")


class RetiredScreensTest(unittest.TestCase):
    """A variant that plays the test cases draws none of the screens they
    replace (t3_testcases.REPLACED), and a screen retires only where each
    test case that replaces it runs on an approved tier 2 baseline
    (ADR-1503 D11)."""

    def test_each_replacing_test_case_runs_on_an_approved_baseline(self):
        unapproved = t3_testcases.read_unapproved()
        cases = t3_testcases.testcases()
        narrowed = [v for v in t3_scenario.VARIANTS
                    if t3_scenario.screens_of(v) is t3_scenario.PLAYING_SCREENS]
        self.assertEqual(sorted(narrowed),
                         ["2d-1366x768-potato", "2d-7680x2160", "2d-7680x2160-font32"])
        for variant in narrowed:
            configuration = t3_testcases.configuration_of(variant)
            self.assertIsNotNone(configuration, variant)
            played = {c["id"] for c in t3_testcases.selection(configuration, cases)[0]}
            for screen, replacing in t3_testcases.REPLACED.items():
                self.assertNotIn(screen, t3_scenario.screens_of(variant))
                for id in replacing:
                    with self.subTest(variant=variant, screen=screen, testcase=id):
                        self.assertIn(id, played)
                        self.assertTrue(os.path.exists(t3_testcases.baseline_of(configuration, id)))
                        self.assertNotIn("%s/%s" % (configuration, id), unapproved)

    def test_a_variant_others_are_judged_by_keeps_their_screens(self):
        # gl-1280x800 is judged by 2d-1280x800's baselines and gpu-1280x800
        # by its captures, so 2d-1280x800 draws every screen they draw.
        judged_by = list(t3_evaluate.BASELINES_OF.items()) + list(
            t3_scenario.SAME_AS_CAPTURE.items())
        for variant, other in judged_by:
            if variant in t3_scenario.VARIANTS:
                with self.subTest(variant=variant, judged_by=other):
                    self.assertLessEqual(set(t3_scenario.screens_of(variant)),
                                         set(t3_scenario.screens_of(other)))

    def test_vt_restore_keeps_its_screen(self):
        self.assertEqual(t3_scenario.PLAYING_SCREENS[-1], t3_evaluate.SAME_AS["vt-restore"])


class TmuxCleanupTest(unittest.TestCase):
    # tmux can exit without its restore sequences, and a page that leaves
    # mode 2031 on lets the console type its color scheme report into the
    # driver's next command (#154). Each page that attaches tmux calls
    # after_tmux from acceptance.inc once tmux has exited, and after_tmux
    # turns mode 2031 off.
    def test_every_tmux_page_cleans_up(self):
        screens = os.path.join(t3_common.GUEST, "screens")
        pages = []
        for name in sorted(os.listdir(screens)):
            path = os.path.join(screens, name)
            if not os.path.isfile(path):
                continue
            with open(path, encoding="utf-8") as f:
                text = f.read()
            if re.search(r"\btmux\b.*\battach\b", text):
                pages.append(name)
                with self.subTest(name):
                    self.assertRegex(text, r"(?m)^\s*after_tmux\s*$")
        self.assertEqual(pages, ["img-tmux-pane.sh", "tmux-grid.inc"])
        with open(os.path.join(screens, "acceptance.inc"), encoding="utf-8") as f:
            helper = f.read().split("after_tmux() {", 1)[1].split("\n}", 1)[0]
        self.assertIn("\\033[?2031l", helper)


if __name__ == "__main__":
    # A skipped test says why, so a skip is never read as a pass.
    result = unittest.main(exit=False).result
    for test, reason in result.skipped:
        print("skipped %s: %s" % (test.id(), reason), file=sys.stderr)
    sys.exit(not result.wasSuccessful())
