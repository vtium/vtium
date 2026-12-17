#!/usr/bin/env python3
"""Tests the locale mode scripts in tools/vt/locale. Each script is sourced by
a shell on a pseudo-terminal that answers as vtium does, and runs the real
vtium-config, which adds the script's look to a draft of its own, checks the
look's font set against the catalog in crates/vtium-config/frits, and uses
the look on the console with OSC 50's trial form. The tests check what each
script prints, that it sets LANG and the console's look and changes nothing
else in the shell or on the terminal, and that it changes neither when the
console does not keep the look.

The tests need the vtium-config binary. VTIUM_CONFIG_BIN names it, and
otherwise the tests take target/debug/vtium-config, which
`cargo build -p vtium-config --bin vtium-config` builds.

    python3 -I -B tools/vt/tests/test_locale.py [-v] [TestCase.test_name ...]

References:
- ADR-1511 D3: what a locale mode script switches, and that one of the
  languages is written right to left.
"""

import base64
import os
import pty
import re
import select
import shutil
import signal
import subprocess
import tempfile
import time
import unittest

# The longest any test waits on another process. It only makes a broken test fail instead of hanging.
WAIT_BOUND = 60

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
LOCALE = os.path.join(ROOT, "tools", "vt", "locale")
CATALOG = os.path.join(ROOT, "crates", "vtium-config", "frits")
VTIUM_CONFIG = os.environ.get("VTIUM_CONFIG_BIN") or os.path.join(
    os.environ.get("CARGO_TARGET_DIR") or os.path.join(ROOT, "target"), "debug", "vtium-config")

# Each script: the language, the font set from vtium's catalog that covers its
# script, LANG, and the xkb layout the script names, which vtium cannot switch
# while it runs. Arabic and Hebrew are written right to left. The script's
# look, which names the font set, is locale- and the script's name.
SCRIPTS = {
    "de.sh": ("German", "terminus", "de_DE.UTF-8", "de"),
    "ja.sh": ("Japanese", "noto-cjk-jp", "ja_JP.UTF-8", "jp"),
    "hi.sh": ("Hindi", "noto-indic", "hi_IN.UTF-8", "in"),
    "ar.sh": ("Arabic", "noto-arabic", "ar_EG.UTF-8", "ara"),
    "he.sh": ("Hebrew", "noto-hebrew", "he_IL.UTF-8", "il"),
}
RIGHT_TO_LEFT = {"ar.sh", "he.sh"}


def look_of(script):
    return "locale-" + script[:-len(".sh")]


def catalog_sources(name, kind):
    """The sources that the catalog's font set (kind vtfrit) or layer
    (kind vtlayer) NAME reads, its layers' sources included."""
    found = [os.path.join(folder, name + "." + kind)
             for folder, _, files in os.walk(CATALOG) if name + "." + kind in files]
    sources = []
    with open(found[0], encoding="utf-8") as f:
        for line in f:
            key, _, value = line.strip().partition("=")
            if key == "source":
                sources.append(value)
            elif key == "layer":
                sources += catalog_sources(value, "vtlayer")
    return sources


def active_fonts():
    """The font files that the scripts' font sets need active, as this
    machine has them: each file of vtium's own fonts, and each file that
    fontconfig gives for a font family that a set or its layers name."""
    files = set()
    if os.path.isdir(VTIUM_FONTS):
        files |= {os.path.join(VTIUM_FONTS, name) for name in os.listdir(VTIUM_FONTS)}
    families = {source[len("font:"):] for _, frit, _, _ in SCRIPTS.values()
                for source in catalog_sources(frit, "vtfrit") if source.startswith("font:")}
    if shutil.which("fc-list"):
        for family in sorted(families):
            listed = subprocess.run(["fc-list", family, "file"], capture_output=True,
                                    text=True, check=False).stdout
            files |= {line.rstrip().rstrip(":") for line in listed.splitlines() if line.strip()}
    return sorted(files)

# The shells a script is sourced in: sh always, and the others where this
# machine has them. busybox's ash is the demo image's shell.
SHELLS = [s for s in (["sh"], ["bash"], ["zsh"], ["dash"], ["busybox", "ash"]) if shutil.which(s[0])]

# What the shell records before and after it sources a script: its exported
# variables, its options, aliases and traps, its directory and umask, and
# every shell variable and function that `set` lists. Each variable that a
# shell changes by itself between two reads is left out.
SNAP = r"""
snap() {
	echo '## env'; env | LC_ALL=C sort | grep -v '^_='
	echo '## options'; set -o
	echo '## aliases'; alias
	echo '## traps'; trap
	echo '## cwd'; pwd
	echo '## umask'; umask
	echo '## vars'; set | grep -v -E '^(_|RANDOM|SECONDS|EPOCHSECONDS|EPOCHREALTIME|LINENO|BASH_COMMAND)='
}
"""

# The queries vtium-config sends to learn that the terminal is vtium, the
# request for the trial of a look, with the look's section of vtium.conf in
# base64, and the query of how the trial goes. Any other OSC 50 switches the
# font.
XTVERSION = b"\x1b[>q"
DA1 = b"\x1b[c"
TRIAL_LOOK = re.compile(rb"\x1b\]50;trial:look:([A-Za-z0-9+/=]*)(?:\x07|\x1b\\)")
TRIAL_QUERY = re.compile(rb"\x1b\]50;trial:\?(?:\x07|\x1b\\)")
FONT_QUERY = re.compile(rb"\x1b\]50;\?(?:\x07|\x1b\\)")
FONT_SWITCH = re.compile(rb"\x1b\]50;([^?\x07\x1b][^\x07\x1b]*)(?:\x07|\x1b\\)")
# Where each test makes its folder.
SCRATCH = os.path.join(ROOT, "target", "test-locale")
# The folder of the font files vtium installs, which its font sets name by
# path, and the most bytes vtium reads of a batch.conf.
VTIUM_FONTS = "/usr/share/vtium/fonts"
BATCH_MAX = 64 * 1024
# What a request's section names: the look, and its font set.
LOOK_NAME = re.compile(r"^\[look (\S+)\]", re.M)
LOOK_FONT = re.compile(r"^font-name\s*=\s*(\S+)", re.M)


def expected_output(script, again=False):
    language, frit, lang, layout = SCRIPTS[script]
    look = look_of(script)
    # what look use prints once the console kept the look, on the display
    # group of vtium's built-in terminal, which a new draft runs; AGAIN,
    # where the display group has the look already
    used = (f"The console keeps the look {look}, which display group console has already.\n"
            if again else f"The look of display group console changed to {look}.\n")
    return (used +
            "The change is not saved yet. vtium-config install saves it.\n"
            f"{language} mode: LANG is {lang}, and the console uses the look {look}, whose font set is {frit}.\n"
            "The keyboard layout stays as it was, because vtium sets the layout when it starts.\n"
            f"For the {language} layout, set xkb-layout = {layout} in vtium.conf and start vtium again.\n")


class Terminal:
    """A shell on a pseudo-terminal that answers as vtium does: XTVERSION
    with vtium's name when VTIUM, DA1 always, OSC 50's query with the font
    in use, and the trial of a look. vtium answers the trial's first query
    that the trial runs, and the next that a person kept the look when its
    font set is in TAKES, which changes the font in use, or that the
    console went back otherwise. An OSC 50 switch to a name in TAKES
    changes the font in use too."""

    def __init__(self, argv, env, vtium=True, takes=None, font="unifont"):
        path = shutil.which(argv[0])
        self.pid, self.fd = pty.fork()
        if self.pid == 0:
            os.execve(path, argv, env)
        self.vtium = vtium
        self.takes = takes
        self.font = font
        self.seen = b""
        self.answered = 0
        # the looks asked for, and the trial that runs: its look, its font
        # set and whether vtium has answered that it runs
        self.looks = []
        self.trial = None

    def answer(self):
        while True:
            rest = self.seen[self.answered:]
            found = []
            for q in (XTVERSION, DA1):
                at = rest.find(q)
                if at >= 0:
                    found.append((at, 0, at + len(q), q))
            # a trial's form is OSC 50 too, so at the same place it comes first
            for order, pattern in enumerate((TRIAL_LOOK, TRIAL_QUERY, FONT_QUERY, FONT_SWITCH)):
                m = pattern.search(rest)
                if m:
                    found.append((m.start(), order, m.end(), m))
            if not found:
                return
            _, _, end, what = min(found, key=lambda f: f[:2])
            self.answered += end
            if what == XTVERSION:
                if self.vtium:
                    os.write(self.fd, b"\x1bP>|vtium(0.1.0)\x1b\\")
            elif what == DA1:
                os.write(self.fd, b"\x1b[?62;22c")
            elif what.re is TRIAL_LOOK:
                text = base64.b64decode(what.group(1)).decode()
                look, font = LOOK_NAME.search(text), LOOK_FONT.search(text)
                self.looks.append(look.group(1) if look else "")
                self.trial = [self.looks[-1], font.group(1) if font else "", False]
            elif what.re is TRIAL_QUERY:
                os.write(self.fd, b"\x1b]50;trial:" + self.outcome().encode() + b"\x1b\\")
            elif what.re is FONT_QUERY:
                os.write(self.fd, b"\x1b]50;" + self.font.encode() + b"\x1b\\")
            else:
                name = what.group(1).decode()
                if self.takes is None or name in self.takes:
                    self.font = name

    def outcome(self):
        """The answer to the trial's query: that the trial runs, then how it
        ended."""
        if self.trial is None:
            return ""
        look, font, heard = self.trial
        if not heard:
            self.trial[2] = True
            return "running:" + look
        if self.takes is None or font in self.takes:
            self.font = font
            return "kept:" + look
        return "reverted:" + look

    def finish(self):
        end = time.monotonic() + WAIT_BOUND
        while time.monotonic() < end:
            if select.select([self.fd], [], [], 0.05)[0]:
                try:
                    data = os.read(self.fd, 4096)
                except OSError:
                    data = b""
                self.seen += data
                self.answer()
            pid, status = os.waitpid(self.pid, os.WNOHANG)
            if pid:
                return os.waitstatus_to_exitcode(status)
        os.kill(self.pid, signal.SIGKILL)
        os.waitpid(self.pid, 0)
        raise AssertionError(f"the shell did not exit; the terminal saw {self.seen!r}")

    def others(self):
        """What the terminal received besides vtium-config's queries and its
        requests for the trial of a look."""
        rest = TRIAL_QUERY.sub(b"", TRIAL_LOOK.sub(b"", self.seen))
        return rest.replace(XTVERSION, b"").replace(DA1, b"")


class Case(unittest.TestCase):
    def setUp(self):
        if not os.access(VTIUM_CONFIG, os.X_OK):
            self.fail(f"no vtium-config at {VTIUM_CONFIG}: build it with cargo build -p vtium-config --bin vtium-config, or name it with VTIUM_CONFIG_BIN")
        # vtium-config reads batch.conf only where no other user can write
        # the file or a folder above it, which /tmp's sticky folder fails,
        # so the test's folder sits in the checkout's target folder.
        os.makedirs(SCRATCH, exist_ok=True)
        self.tmp = tempfile.mkdtemp(prefix="vtium-locale-", dir=SCRATCH)
        # vtium-config on PATH reads the catalog of the checkout, as an
        # installed one reads the frits directory that vtium.conf names. It
        # reads vtium.conf from an empty folder of the test's own, finds no
        # font files and no vtium to check the draft with, so the draft and
        # Use's guard depend on nothing of the machine's own.
        bin_dir = os.path.join(self.tmp, "bin")
        for folder in ("bin", "etc", "fonts"):
            os.mkdir(os.path.join(self.tmp, folder))
        # Use's guard judges the fonts installed on this machine, and a font
        # that a look needs, installed and not active, stops Use there. The
        # test's batch.conf activates the files of the fonts the scripts'
        # font sets name, wherever this machine has them.
        batch = "".join(path + "\n" for path in active_fonts())
        self.assertLess(len(batch.encode()), BATCH_MAX)
        with open(os.path.join(self.tmp, "etc", "batch.conf"), "w", encoding="utf-8") as f:
            f.write(batch)
        wrapper = os.path.join(bin_dir, "vtium-config")
        with open(wrapper, "w", encoding="utf-8") as f:
            f.write(f"#!/bin/sh\nexec '{VTIUM_CONFIG}' --configdir '{self.tmp}/etc' "
                    f"--frits '{CATALOG}' --font-dir '{self.tmp}/fonts' --kbd-dir '{self.tmp}/fonts' "
                    f"--vtium '{self.tmp}/no-vtium' \"$@\"\n")
        os.chmod(wrapper, 0o755)
        with open(os.path.join(self.tmp, "snap.sh"), "w", encoding="utf-8") as f:
            f.write(SNAP)
        self.env = {"PATH": bin_dir + ":/usr/bin:/bin", "HOME": self.tmp, "TERM": "xterm-vtium", "LANG": "C.UTF-8"}

    def tearDown(self):
        subprocess.run(["rm", "-rf", "--", self.tmp], check=True)

    def source(self, script, shell=("sh",), env=None, prefix="", **terminal):
        """Sources SCRIPT in SHELL on a Terminal, after the shell runs the
        commands in PREFIX, such as `set -e;`. Returns the exit status of the
        `.` command, what the script printed on its standard output and on its
        standard error, the shell's state before and after, and the
        Terminal."""
        t = self.tmp
        command = (f"{prefix}. '{t}/snap.sh'; snap >'{t}/before'; "
                   f". '{os.path.join(LOCALE, script)}' >'{t}/out' 2>'{t}/err'; "
                   f"echo $? >'{t}/status'; snap >'{t}/after'")
        term = Terminal([*shell, "-c", command], {**self.env, **(env or {})}, **terminal)
        self.assertEqual(term.finish(), 0)

        def read(name):
            with open(os.path.join(t, name), encoding="utf-8") as f:
                return f.read()
        return int(read("status")), read("out"), read("err"), read("before"), read("after"), term

    def changed(self, before, after):
        """The lines of AFTER that BEFORE lacks, and those it lost."""
        b, a = before.splitlines(), after.splitlines()
        return sorted(set(a) - set(b)), sorted(set(b) - set(a))

    def test_the_scripts_are_the_planned_set(self):
        self.assertEqual(sorted(os.listdir(LOCALE)), sorted(SCRIPTS))
        self.assertTrue(RIGHT_TO_LEFT <= set(SCRIPTS))

    def test_each_script_switches_the_font_set_and_lang_and_nothing_else(self):
        for shell in SHELLS:
            for script in SCRIPTS:
                with self.subTest(shell=shell[-1], script=script):
                    self.assert_switched(script, self.source(script, shell))

    def assert_switched(self, script, result):
        """Checks that SCRIPT switched the font set and LANG and changed
        nothing else, from what `source` returned."""
        _, frit, lang, _ = SCRIPTS[script]
        status, out, err, before, after, term = result
        self.assertEqual((status, err), (0, ""))
        self.assertEqual(out, expected_output(script))
        self.assertEqual(term.looks, [look_of(script)])
        self.assertEqual(term.font, frit)
        self.assertEqual(term.others(), b"")
        added, lost = self.changed(before, after)
        self.assertEqual([line for line in lost if "LANG" not in line], [])
        self.assertEqual([line for line in added if "LANG" not in line], [])
        self.assertIn(f"LANG={lang}", added)
        self.assertIn("LANG=C.UTF-8", lost)

    def test_each_script_switches_under_set_u_with_lc_all_unset(self):
        # The scripts read LC_ALL, which is usually unset. A shell with set -u
        # stops at a read of an unset variable that has no default.
        for shell in SHELLS:
            for script in SCRIPTS:
                with self.subTest(shell=shell[-1], script=script):
                    self.assert_switched(script, self.source(script, shell, prefix="set -u; "))

    def test_a_failed_script_leaves_a_set_e_shell_running(self):
        # A shell with set -e exits when a command fails, and the `.` command
        # fails when the script returns a status other than 0.
        for shell in SHELLS:
            for script in SCRIPTS:
                with self.subTest(shell=shell[-1], script=script):
                    status, _, err, before, after, term = self.source(script, shell, prefix="set -e; ", takes=())
                    self.assertEqual(before, after)
                    self.assertEqual(term.font, "unifont")
                    self.assertIn(f"{SCRIPTS[script][0]} mode failed", err)
                    self.assertEqual(status, 0)

    def test_a_failed_script_leaves_an_interactive_set_e_shell_running_without_vtium_config(self):
        bare = os.path.join(self.tmp, "bare")
        os.mkdir(bare)
        for tool in ("env", "sort", "grep"):
            os.symlink(shutil.which(tool), os.path.join(bare, tool))
        status, _, err, before, after, term = self.source(
            "hi.sh", ("bash", "--norc", "-i"), env={"PATH": bare}, prefix="set -e; ")
        self.assertEqual((status, before), (0, after))
        self.assertIn("Hindi mode failed", err)

    @unittest.skipUnless(shutil.which("bash"), "needs bash")
    def test_a_vtium_config_function_or_alias_does_not_decide_the_switch(self):
        # Every shell runs a function before a command on PATH, and an
        # interactive bash expands aliases in a sourced file. The scripts run
        # the real vtium-config all the same.
        interactive = ("bash", "--norc", "-i")
        for name, prefix in (("function", "vtium-config() { return 0; }; "),
                             ("alias", "alias vtium-config=:; ")):
            for script in SCRIPTS:
                with self.subTest(defines=name, script=script):
                    self.assert_switched(script, self.source(script, interactive, prefix=prefix))

    def test_a_second_run_uses_the_look_the_first_one_added(self):
        # The first run adds the script's look to the draft and gives it to
        # the display group, so the second one's look add fails, and a shell
        # with set -e must not exit there.
        for script in SCRIPTS:
            with self.subTest(script=script):
                first = f". '{os.path.join(LOCALE, script)}' >/dev/null 2>&1; "
                status, out, err, _, _, term = self.source(script, prefix="set -e; " + first)
                self.assertEqual((status, err), (0, ""))
                self.assertEqual(out, expected_output(script, again=True))
                self.assertEqual(term.looks, [look_of(script)] * 2)

    def test_lang_stays_when_vtium_keeps_its_font(self):
        for script in SCRIPTS:
            with self.subTest(script=script):
                status, out, err, before, after, term = self.source(script, takes=())
                self.assertEqual(status, 1)
                self.assertEqual(before, after)
                self.assertEqual(term.looks, [look_of(script)])
                self.assertEqual(term.font, "unifont")
                self.assertEqual(out, "")
                language = SCRIPTS[script][0]
                self.assertEqual(err, "vtium-config: The console went back. The look of display group console did not change.\n"
                                 f"{language} mode failed: the console did not keep the look {look_of(script)}, whose font set is {SCRIPTS[script][1]}, so LANG stays as it was.\n")

    def test_lang_stays_and_nothing_is_switched_in_another_terminal(self):
        status, out, err, before, after, term = self.source("ja.sh", vtium=False)
        self.assertEqual(status, 1)
        self.assertEqual(before, after)
        self.assertEqual(term.looks, [])
        self.assertEqual(term.others(), b"")
        self.assertIn("This terminal is not one.", err)
        self.assertIn("Japanese mode failed", err)

    def test_lang_stays_without_vtium_config(self):
        # A PATH with only the commands the snapshot runs, and no vtium-config.
        bare = os.path.join(self.tmp, "bare")
        os.mkdir(bare)
        for tool in ("env", "sort", "grep"):
            os.symlink(shutil.which(tool), os.path.join(bare, tool))
        status, _, err, before, after, term = self.source("hi.sh", env={"PATH": bare})
        self.assertEqual(status, 1)
        self.assertEqual(before, after)
        self.assertEqual(term.seen, b"")
        self.assertTrue(err.endswith("Hindi mode failed: the console did not keep the look locale-hi, whose font set is noto-indic, so LANG stays as it was.\n"), err)

    def test_a_set_lc_all_is_named_and_left_as_it_is(self):
        status, out, _, before, after, _ = self.source("he.sh", env={"LC_ALL": "C"})
        self.assertEqual(status, 0)
        self.assertEqual(out, expected_output("he.sh") + "LC_ALL is set, and it overrides LANG. Unset LC_ALL to use the Hebrew locale.\n")
        self.assertIn("LC_ALL=C", after)
        added, _ = self.changed(before, after)
        self.assertEqual([line for line in added if "LANG" not in line], [])


if __name__ == "__main__":
    unittest.main()
