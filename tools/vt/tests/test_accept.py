#!/usr/bin/env python3
"""Tests the acceptance pass (ADR-1501): accept.sh's walk through the pages, the pass
record it writes, the resume, and feedback.sh's reading and comparing of
records, all on a pseudo-terminal with scripted keys and no VT or sudo. The
walk runs over stand-in pages (ACCEPT_PAGES), and the real pages in
tools/vt/sections are checked on their own: their guidance, their size, and
what they send when a terminal says it shows pictures and when it says it
does not.

    python3 -I tools/vt/tests/test_accept.py [-v] [TestCase.test_name ...]
"""

import base64
import fcntl
import hashlib
import json
import math
import os
import pty
import re
import select
import shutil
import signal
import struct
import subprocess
import tempfile
import termios
import threading
import time
import unicodedata
import unittest

# The longest any test waits on another process. It only makes a broken test fail instead of hanging.
WAIT_BOUND = 120

# The tests start the tools as a terminal starts them, with the signals a
# terminal sends at their defaults. A launcher can leave one of them ignored:
# nohup ignores SIGHUP, and a shell ignores SIGINT and SIGQUIT in a job it
# starts in the background. Every process the tests start inherits that, and
# bash cannot trap a signal that was ignored when it started, so accept.sh
# would go on through the hangup a test sends it, and the test would see the
# walk carry on instead of end. So the tests put these signals back to their
# defaults before they start anything.
for _sig in (signal.SIGHUP, signal.SIGINT, signal.SIGQUIT, signal.SIGTERM):
    if signal.getsignal(_sig) == signal.SIG_IGN:
        signal.signal(_sig, signal.default_int_handler if _sig == signal.SIGINT else signal.SIG_DFL)

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
VT = os.path.join(ROOT, "tools", "vt")
ACCEPT_SH = os.path.join(VT, "accept.sh")
FEEDBACK_SH = os.path.join(VT, "feedback.sh")
SECTIONS = os.path.join(VT, "sections")
CARD_MAP = os.path.join(VT, "card.map")
ACCEPTANCE = os.path.join(ROOT, "docs", "acceptance")
KEYS = os.path.join(ROOT, "crates", "vtium-settings", "src", "keys.rs")

DA1_TEXT = b"\x1b[?62;22c"
# DECRQM for mode 8, BDSM, which the walk asks before the card's right-to-left
# screen
DECRQM_BIDI = b"\x1b[8$p"


def built_specimens():
    """The specimens binary, which draws the walk's title card and the test
    card's screens and names the card's questions, built as cargo builds it
    here."""
    p = subprocess.run(["cargo", "build", "-q", "-p", "vtium-specimens", "--bin", "specimens",
                        "--message-format=json"], cwd=ROOT, capture_output=True, text=True, timeout=1800)
    if p.returncode != 0:
        raise RuntimeError(f"cargo cannot build specimens:\n{p.stderr}")
    for line in p.stdout.splitlines():
        m = json.loads(line)
        if m.get("reason") == "compiler-artifact" and m.get("executable") and m["target"]["name"] == "specimens":
            return m["executable"]
    raise RuntimeError("cargo built no specimens binary")


SPECIMENS = built_specimens()
DA1_PICTURES = b"\x1b[?62;4;22c"

# The stand-in pages: two plain ones, one this build cannot show, and one
# that turns on reverse video for the whole screen, which the walk must turn
# off before the next page.
PAGES = {
    "10-one.sh": "# look-for: the words page one\n# wrong-looks-like: anything else\nprintf 'page one\\n'\n",
    "20-two.sh": "# look-for: the words page two\n# wrong-looks-like: anything else\nprintf 'page two\\n'\n",
    "30-unshown.sh": "# look-for: a picture\n# wrong-looks-like: no picture\n"
                     "printf '  This build cannot show this page.\\n  no pictures here\\n'\nexit 77\n",
    "40-reverse.sh": "# look-for: the screen reversed\n# wrong-looks-like: a dark screen\n"
                     "printf '\\033[?5hpage four\\n'\n",
}
IDS = ["10-one", "20-two", "30-unshown", "40-reverse"]


def read(path):
    with open(path, encoding="utf-8") as f:
        return f.read()


def write(path, text, mode=0o644):
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)
    os.chmod(path, mode)


class Pty:
    """A program on a pseudo-terminal of 80x25, or SIZE as (rows, columns),
    read up to each prompt before
    it is answered. It answers DA1 with da1 and the cursor position query
    with row 10, as a terminal would, or with TRACK with the row the cursor
    is on, from what the program drew since it last cleared the screen. It
    answers XTWINOPS 16 and 14, the cell and the text area in pixels, with
    8x16 and 640x400, or with WINOPS false neither. FONT is the font it
    starts in, which need not be one of FRITS: vtium names the font
    vconsole.conf gives by that font's name, and OSC 50 switches only to a
    frit or a built-in. It answers DECRQM for mode 8, BDSM, with BDSM, 2
    (reset) as a build with bidi does, or not at all when BDSM is None."""

    def __init__(self, argv, env, da1=DA1_TEXT, frits=("unifont",), size=(25, 80), font="unifont",
                 winops=True, track=False, bdsm=b"2"):
        self.pid, self.fd = pty.fork()
        if self.pid == 0:
            os.execve(argv[0], argv, env)
        fcntl.ioctl(self.fd, termios.TIOCSWINSZ, struct.pack("HHHH", *size, 0, 0))
        self.size = size
        self.winops = winops
        self.track = track
        self.da1 = da1
        self.bdsm = bdsm
        # As vtium does: OSC 50 switches to a frit in its frits directory,
        # here FRITS, and to nothing else; its query names the font in use.
        self.frits = frits
        self.font = font
        # bytes the stand-in sends right after its next answer to the cursor
        # position query, in the same write: input that arrives while the
        # walk draws a page, before its prompt
        self.after_dsr = b""
        # out is what is left after the last wait_for; seen is everything.
        self.out = b""
        self.seen = b""
        self.answered = 0

    def pump(self, timeout):
        if select.select([self.fd], [], [], max(timeout, 0))[0]:
            try:
                data = os.read(self.fd, 4096)
            except OSError:
                data = b""
            if not data:
                return False
            self.out += data
            self.seen += data
            self.answer()
        return True

    def answer(self):
        """Answers every query seen since the last answer, in order, and
        takes each OSC 50 font switch."""
        while True:
            rest = self.seen[self.answered:]
            queries = [(b"\x1b[c", self.da1), (b"\x1b[6n", b"\x1b[10;1R"), (b"\x1b]50;?\x07", None)]
            if self.winops:
                queries += [(b"\x1b[14t", b"\x1b[4;400;640t"), (b"\x1b[16t", b"\x1b[6;16;8t")]
            if self.bdsm is not None:
                queries += [(DECRQM_BIDI, b"\x1b[8;" + self.bdsm + b"$y")]
            found = [(rest.find(q), q, a) for q, a in queries if rest.find(q) >= 0]
            switch = re.search(rb"\x1b\]50;([^?\x07][^\x07]*)\x07", rest)
            if switch and (not found or switch.start() < min(found)[0]):
                self.answered += switch.end()
                name = switch.group(1).decode()
                if name in self.frits:
                    self.font = name
                continue
            if not found:
                return
            at, q, a = min(found)
            self.answered += at + len(q)
            if q == b"\x1b[6n" and self.track:
                drawn = self.seen[:self.answered].rsplit(b"\x1b[2J", 1)[-1]
                a = b"\x1b[%d;1R" % min(extent(drawn.decode(errors="replace"), top=1)[0], self.size[0])
            if q == b"\x1b[6n" and self.after_dsr:
                a, self.after_dsr = a + self.after_dsr, b""
            os.write(self.fd, a if a is not None else b"\x1b]50;" + self.font.encode() + b"\x07")

    def wait_for(self, text, timeout=WAIT_BOUND):
        end = time.monotonic() + timeout
        while text not in self.out:
            if time.monotonic() > end or not self.pump(end - time.monotonic()):
                raise AssertionError(f"no {text!r} in:\n{self.out[-2000:].decode(errors='replace')}")
        self.out = self.out[self.out.index(text) + len(text):]

    def send(self, data):
        os.write(self.fd, data)

    def paste(self, *pieces):
        """Pastes the text of PIECES, sent one after another, as a terminal
        does: between ESC [ 200 ~ and ESC [ 201 ~ while the program has asked
        for bracketed paste (DECSET 2004), as it is otherwise."""
        on = self.seen.rfind(b"\x1b[?2004h") > self.seen.rfind(b"\x1b[?2004l")
        pieces = list(pieces)
        if on:
            pieces[0] = b"\x1b[200~" + pieces[0]
            pieces[-1] = pieces[-1] + b"\x1b[201~"
        for p in pieces:
            self.send(p)

    def finish(self, timeout=WAIT_BOUND):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            pid, status = os.waitpid(self.pid, os.WNOHANG)
            if pid:
                while self.pump(0.05):
                    pass
                return os.waitstatus_to_exitcode(status)
            self.pump(0.05)
        os.kill(self.pid, signal.SIGKILL)
        os.waitpid(self.pid, 0)
        raise AssertionError("did not exit")


ASK = b"y yes  n no  u unsure  s skip  c comment  r redraw  b back  q quit"


class Case(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="vtium-accept-")
        self.sysfs = os.path.join(self.tmp, "sys")
        self.proc = os.path.join(self.tmp, "proc")
        self.machine()
        self.passes = os.path.join(self.tmp, "my passes")
        self.pages = os.path.join(self.tmp, "pages")
        os.mkdir(self.pages)
        for name, text in PAGES.items():
            write(os.path.join(self.pages, name), text)

    def tearDown(self):
        subprocess.run(["rm", "-rf", "--", self.tmp], check=True)

    def machine(self, kernel="7.2.14-test"):
        """A stand-in /sys and /proc: a machine with one GPU, one display
        connected and one not, and the kernel KERNEL."""
        def put(path, data):
            path = os.path.join(self.sysfs, path)
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "wb") as f:
                f.write(data if isinstance(data, bytes) else data.encode())
        if not os.path.isdir(self.sysfs):
            put("class/dmi/id/sys_vendor", "Example Boards\n")
            put("class/dmi/id/product_name", "EB-1\n")
            put("class/dmi/id/product_version", "2.0\n")
            dev = os.path.join(self.sysfs, "devices/pci0000:00/0000:03:00.0")
            os.makedirs(dev)
            os.makedirs(os.path.join(self.sysfs, "bus/pci/drivers/amdgpu"))
            os.symlink(os.path.join(self.sysfs, "bus/pci/drivers/amdgpu"), os.path.join(dev, "driver"))
            put("devices/pci0000:00/0000:03:00.0/vendor", "0x1002\n")
            put("devices/pci0000:00/0000:03:00.0/device", "0x744c\n")
            os.makedirs(os.path.join(self.sysfs, "class/drm/card0"))
            os.symlink(dev, os.path.join(self.sysfs, "class/drm/card0/device"))
            # an EDID: Dell (DEL), product 0xA0F1, named DELL U2723QE
            edid = bytearray(128)
            edid[0:8] = b"\x00\xff\xff\xff\xff\xff\xff\x00"
            v = (ord("D") - 64) << 10 | (ord("E") - 64) << 5 | (ord("L") - 64)
            edid[8:12] = bytes([v >> 8, v & 255, 0xF1, 0xA0])
            edid[72:90] = b"\x00\x00\x00\xfc\x00" + b"DELL U2723QE\n"
            put("class/drm/card0-DP-1/status", "connected\n")
            put("class/drm/card0-DP-1/modes", "3840x2160\n1920x1080\n")
            put("class/drm/card0-DP-1/edid", bytes(edid))
            put("class/drm/card0-HDMI-A-1/status", "disconnected\n")
        os.makedirs(os.path.join(self.proc, "sys/kernel"), exist_ok=True)
        write(os.path.join(self.proc, "sys/kernel/osrelease"), kernel + "\n")

    def env(self, label="vtium dev build v1-test", **extra):
        env = {"PATH": os.environ["PATH"], "TERM": "linux", "HOME": self.tmp,
               "ACCEPT_SYSFS": self.sysfs, "ACCEPT_PROC": self.proc,
               "ACCEPT_DIR": self.passes, "ACCEPT_PAGES": self.pages, "ACCEPT_LABEL": label,
               # the stand-in pages alone; the tests of the card's questions
               # set ACCEPT_NOCARD to None
               "ACCEPT_SPECIMENS": SPECIMENS, "ACCEPT_NOCARD": "1",
               # as a review run gives them, so no pass reads the machine's
               # own /etc/vtium/vtium.conf; None leaves one out
               "ACCEPT_MODES": "", "ACCEPT_MODE_FROM": ""}
        env.update(extra)
        return {k: v for k, v in env.items() if v is not None}

    def walk(self, env, *argv, da1=DA1_TEXT, frits=("unifont",), size=(25, 80), font="unifont", **kw):
        return Pty(["/bin/bash", ACCEPT_SH, *argv], env, da1, frits, size, font, **kw)

    def record(self):
        """The one record in the passes directory, and its path."""
        names = [n for n in os.listdir(self.passes) if n.endswith(".md")]
        self.assertEqual(len(names), 1, names)
        path = os.path.join(self.passes, names[0])
        return path, read(path)

    def rows(self, text):
        """The table's rows of a record: (page, answer, comment) as written."""
        out = []
        for line in text.splitlines():
            if line.startswith("| ") and not line.startswith("| page |"):
                cells = re.split(r"(?<!\\) \| ", line[2:-2])
                out.append(tuple(cells))
        return out

    def feedback(self, *argv):
        return subprocess.run(["bash", FEEDBACK_SH, *argv], env=self.env(), capture_output=True, text=True,
                              timeout=WAIT_BOUND)


class Walk(Case):
    """accept.sh's pass: the keys, the record, back, quit and resume."""

    def test_a_pass_records_each_answer_its_comment_and_the_build(self):
        d = self.walk(self.env(ACCEPT_VT="5", ACCEPT_BINARY="/build/vtium", ACCEPT_FEATURES="images"))
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"page one")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(b"page two")
        d.wait_for(ASK)
        d.send(b"c")
        d.wait_for(b"> ")
        d.send(b"red | is orange \\ & <br> here\r")
        d.wait_for(b"> ")
        d.send(b"second line\r")
        d.wait_for(b"> ")
        d.send(b".\r")
        d.wait_for(b"y yes  n no  u unsure  s skip")
        d.send(b"n")
        # The page this build cannot show is recorded as skip at once.
        d.wait_for(b"no pictures here")
        d.wait_for(b"recorded as skip  any key: next page")
        d.send(b" ")
        d.wait_for(b"page four")
        d.wait_for(ASK)
        d.send(b"u")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        path, text = self.record()
        lines = text.splitlines()
        self.assertRegex(lines[0], r"^# vtium acceptance pass \d{8}T\d{6}-\d{7}$")
        meta = {m.group(1): m.group(2) for m in (re.match(r"^- ([a-z0-9]+): (.*)$", l) for l in lines) if m}
        self.assertEqual(meta["label"], "vtium dev build v1-test")
        self.assertEqual(meta["vt"], "5")
        self.assertEqual(meta["binary"], "/build/vtium")
        self.assertEqual(meta["features"], "images")
        self.assertEqual(meta["terminal"], "TERM=linux, 25 rows by 80 columns at the start")
        self.assertEqual(meta["da1"], "62;22")
        self.assertEqual(meta["answered"], "4 of 4")
        self.assertEqual(os.path.basename(path), meta["pass"] + ".md")
        self.assertEqual(self.rows(text), [
            ("10-one", "yes", ""),
            ("20-two", "no", "red \\| is orange \\\\ &amp; &lt;br&gt; here<br>second line"),
            ("30-unshown", "skip", "this build cannot show this page"),
            ("40-reverse", "unsure", ""),
        ])
        self.assertIn("- 20-two: the words page two\n", text)
        # The record's directory is the user's alone.
        self.assertEqual(os.stat(self.passes).st_mode & 0o777, 0o700)
        p = self.feedback()
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("20-two                    no\n    red | is orange \\ & <br> here\n    second line\n", p.stdout)
        self.assertIn("\nskipped\n  30-unshown\n", p.stdout)

    def test_the_walk_puts_back_what_a_page_changed_before_the_next(self):
        # the page that reverses the screen first, then another
        write(os.path.join(self.pages, "05-reverse.sh"), PAGES["40-reverse.sh"])
        d = self.walk(self.env(), "reverse", "one")
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"page four")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(b"page one")
        d.wait_for(ASK)
        d.send(b"q")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        seen = d.seen
        after = seen[seen.index(b"page four"):seen.index(b"page one")]
        for reset in (b"\x1b[?5l", b"\x1b[7 q", b"\x1b]104\x1b\\", b"\x1b[r", b"\x1b_Ga=d,d=A,q=2\x1b\\"):
            self.assertIn(reset, after)

    def test_the_walk_puts_back_what_a_card_screen_set_with_the_cards_own_reset(self):
        # The card's RESET (tools/specimens/src/card.rs): OSC 104, 110 and
        # 111, reverse video for the screen off, the scroll region whole,
        # and the cursor's default shape. `specimens reset` prints it, and
        # the walk sends it whole before each page, so the walk and the card
        # share one reset (ADR-1517 D1).
        card_reset = b"\x1b]104\x1b\\\x1b]110\x1b\\\x1b]111\x1b\\\x1b[?5l\x1b[r\x1b[7 q"
        p = subprocess.run([SPECIMENS, "reset"], capture_output=True, timeout=WAIT_BOUND)
        self.assertEqual((p.returncode, p.stdout), (0, card_reset))
        write(os.path.join(self.pages, "05-reverse.sh"), PAGES["40-reverse.sh"])
        d = self.walk(self.env(), "reverse", "one")
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"page four")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(b"page one")
        d.wait_for(ASK)
        d.send(b"q")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        after = d.seen[d.seen.index(b"page four"):d.seen.index(b"page one")]
        self.assertIn(card_reset, after)

    def test_back_answers_a_page_again_and_the_later_answer_stands(self):
        d = self.walk(self.env())
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"page one")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(b"page two")
        d.wait_for(ASK)
        d.send(b"b")
        d.wait_for(b"page one")
        d.wait_for(ASK)
        d.send(b"n")
        d.wait_for(b"page two")
        d.wait_for(ASK)
        d.send(b"q")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        _, text = self.record()
        self.assertEqual(self.rows(text)[:2], [("10-one", "no", ""), ("20-two", "-", "")])

    def test_an_empty_comment_keeps_the_comment_the_page_had(self):
        d = self.walk(self.env(), "one", "two")
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"page one")
        d.wait_for(ASK)
        d.send(b"c")
        d.wait_for(b"> ")
        d.send(b"first comment\r")
        d.wait_for(b"> ")
        d.send(b".\r")
        d.wait_for(b"y yes  n no  u unsure  s skip")
        d.send(b"n")
        d.wait_for(b"page two")
        d.wait_for(ASK)
        d.send(b"b")
        d.wait_for(b"page one")
        d.wait_for(ASK)
        # A comment ended at once is empty: the page is drawn again, and the
        # comment it had stands with the answer that follows.
        d.send(b"c")
        d.wait_for(b"> ")
        d.send(b".\r")
        d.wait_for(b"page one")
        d.wait_for(ASK)
        d.send(b"n")
        d.wait_for(b"page two")
        d.wait_for(ASK)
        d.send(b"q")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        _, text = self.record()
        self.assertEqual(self.rows(text), [("10-one", "no", "first comment"), ("20-two", "-", "")])

    def test_a_paste_at_the_answer_prompt_answers_nothing(self):
        # The walk asks for bracketed paste, and a paste's y, n, c, u, s, b,
        # r and q, arriving in more than one piece, answer nothing: the page
        # stays, nothing is recorded, and the next key typed answers it.
        d = self.walk(self.env(), "one", "two")
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"page one")
        d.wait_for(ASK)
        d.paste(b"https://example.org/ycnq?a=b", b"&u=s rb\nyes")
        # r, typed after the paste, draws the same page again: the walk read
        # the whole paste and is still on page one
        d.send(b"r")
        d.wait_for(b"[1/2] one")
        d.wait_for(ASK)
        self.assertNotIn(b"comment:", d.seen)
        path, text = self.record()
        self.assertEqual(self.rows(text), [("10-one", "-", ""), ("20-two", "-", "")])
        d.send(b"s")
        d.wait_for(b"page two")
        d.wait_for(ASK)
        d.send(b"q")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        # the walk asked for bracketed paste, and turns it off as it ends
        self.assertIn(b"\x1b[?2004h", d.seen)
        self.assertIn(b"\x1b[?2004l", d.seen[d.seen.rindex(b"q exit"):])
        _, text = self.record()
        self.assertEqual(self.rows(text), [("10-one", "skip", ""), ("20-two", "-", "")])

    def test_a_paste_in_a_comment_is_comment_text(self):
        d = self.walk(self.env(), "one", "two")
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"page one")
        d.wait_for(ASK)
        d.send(b"c")
        d.wait_for(b"> ")
        d.send(b"see ")
        d.paste(b"https://example.org/q?y=n")
        d.send(b"\r")
        d.wait_for(b"> ")
        d.send(b".\r")
        d.wait_for(b"y yes  n no  u unsure  s skip")
        d.send(b"n")
        d.wait_for(b"page two")
        d.wait_for(ASK)
        # after the comment the walk asks for bracketed paste again, and a
        # paste answers nothing
        d.paste(b"yyy")
        d.send(b"r")
        d.wait_for(b"[2/2] two")
        d.wait_for(ASK)
        d.send(b"q")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        _, text = self.record()
        self.assertEqual(self.rows(text), [("10-one", "no", "see https://example.org/q?y=n"), ("20-two", "-", "")])

    def test_a_paste_at_a_prompt_any_key_answers_moves_nothing(self):
        # The title's "press a key" and a skipped page's "any key: next page"
        # take any key, but a paste is no key: it neither quits the walk at
        # the title nor moves it past the skipped page.
        d = self.walk(self.env(), "unshown", "reverse")
        d.wait_for(b"press a key to start the pass")
        d.paste(b"qqq")
        d.send(b" ")
        d.wait_for(b"no pictures here")
        d.wait_for(b"recorded as skip  any key: next page")
        d.paste(b"nnn")
        d.send(b"q")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        self.assertNotIn(b"page four", d.seen)
        _, text = self.record()
        self.assertEqual(self.rows(text), [("30-unshown", "skip", "this build cannot show this page"),
                                           ("40-reverse", "-", "")])

    def test_a_paste_that_starts_before_the_prompt_answers_nothing(self):
        # The paste's start and first letters arrive while the page is drawn,
        # before its prompt, so drain reads them; the rest arrives once the
        # prompt is shown, and read_key drops it.
        d = self.walk(self.env(), "one", "two")
        d.wait_for(b"press a key to start the pass")
        d.after_dsr = b"\x1b[200~nnn"
        d.send(b" ")
        d.wait_for(b"page one")
        d.wait_for(ASK)
        self.assertEqual(d.after_dsr, b"")
        d.send(b"yyy\x1b[201~")
        d.send(b"r")
        d.wait_for(b"[1/2] one")
        d.wait_for(ASK)
        _, text = self.record()
        self.assertEqual(self.rows(text), [("10-one", "-", ""), ("20-two", "-", "")])
        d.send(b"q")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)

    def test_a_paste_in_a_comment_with_the_line_editors_paste_off(self):
        # With enable-bracketed-paste off in the user's inputrc, the walk
        # leaves the terminal's bracketed paste off while the line editor
        # reads, so the paste comes as plain lines, never as markers. The
        # inputrc also binds the start marker to self-insert, as a line editor
        # that does not know it would take it, so a marker reaching it would
        # land in the comment as junk. The paste's "." line ends the comment
        # and its y, after it, answers nothing.
        inputrc = os.path.join(self.tmp, "inputrc")
        write(inputrc, 'set enable-bracketed-paste off\n"\\e[200~": self-insert\n"\\e[201~": self-insert\n')
        d = self.walk(self.env(INPUTRC=inputrc), "one", "two")
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"page one")
        d.wait_for(ASK)
        d.send(b"c")
        d.wait_for(b"> ")
        d.paste(b"a\r.\ry")
        d.wait_for(b"y yes  n no  u unsure  s skip")
        d.send(b"n")
        d.wait_for(b"page two")
        d.wait_for(ASK)
        d.send(b"q")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        _, text = self.record()
        self.assertEqual(self.rows(text), [("10-one", "no", "a"), ("20-two", "-", "")])

    def test_a_terminal_smaller_than_80x25_is_named_on_the_title_and_each_page(self):
        d = self.walk(self.env(), "one", size=(24, 80))
        d.wait_for(b"The terminal is smaller than 80x25")
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"(80x24, smaller than 80x25)")
        d.wait_for(b"page one")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        _, text = self.record()
        self.assertIn("- terminal: TERM=linux, 24 rows by 80 columns at the start\n", text)
        # at 80x25 neither shows
        os.unlink(self.record()[0])
        d = self.walk(self.env(), "one")
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        self.assertNotIn(b"smaller than 80x25", d.seen)

    def quit_after_one(self, label="vtium dev build v1-test"):
        d = self.walk(self.env(label))
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"page one")
        d.wait_for(ASK)
        d.send(b"c")
        d.wait_for(b"> ")
        d.send(b"kept across the resume\r")
        d.wait_for(b"> ")
        d.send(b".\r")
        d.wait_for(b"y yes  n no  u unsure  s skip")
        d.send(b"y")
        d.wait_for(b"page two")
        d.wait_for(ASK)
        d.send(b"q")
        d.wait_for(b"3 pages still to answer: the next run offers to resume this pass.")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        path, text = self.record()
        self.assertIn("- answered: 1 of 4\n", text)
        return path

    def test_a_pass_quit_part_way_resumes_at_its_first_unanswered_page(self):
        path = self.quit_after_one()
        d = self.walk(self.env())
        d.wait_for(b"stopped part way")
        d.wait_for(b"r resume it at page 2 (1 of 4 answered)  n new pass  q quit")
        d.send(b"r")
        d.wait_for(b"[2/4] two")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(b"recorded as skip")
        d.send(b" ")
        d.wait_for(ASK)
        d.send(b"n")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        # The same record, finished, with the first answer and its comment kept.
        again, text = self.record()
        self.assertEqual(again, path)
        self.assertIn("- answered: 4 of 4\n", text)
        self.assertEqual(self.rows(text), [
            ("10-one", "yes", "kept across the resume"),
            ("20-two", "yes", ""),
            ("30-unshown", "skip", "this build cannot show this page"),
            ("40-reverse", "no", ""),
        ])

    def test_a_new_pass_leaves_the_stopped_one_as_it_was(self):
        path = self.quit_after_one()
        before = read(path)
        d = self.walk(self.env())
        d.wait_for(b"n new pass")
        d.send(b"n")
        d.wait_for(b"[1/4] one")
        d.wait_for(ASK)
        d.send(b"q")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        self.assertEqual(read(path), before)
        self.assertEqual(len([n for n in os.listdir(self.passes) if n.endswith(".md")]), 2)

    def test_another_build_never_resumes_a_pass(self):
        self.quit_after_one(label="vtium dev build v1-test")
        d = self.walk(self.env(label="vtium dev build v2-test"))
        d.wait_for(b"press a key to start the pass")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        self.assertNotIn(b"r resume it", d.seen)

    def test_a_pass_limited_to_some_pages_walks_them_in_order_and_says_so(self):
        # ACCEPT_ONLY names pages by number or by file name, in any order;
        # the walk takes them in file name order.
        d = self.walk(self.env(ACCEPT_ONLY="40-reverse 20"))
        d.wait_for(b"only 2 of the 4 pages: this is not a full pass")
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"[1/2] two")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(b"[2/2] reverse")
        d.wait_for(ASK)
        d.send(b"n")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        self.assertNotIn(b"page one", d.seen)
        _, text = self.record()
        self.assertIn("\n- pages: only 20-two and 40-reverse, of the 4 pages; this is not a full pass\n", text)
        self.assertIn("- answered: 2 of 2\n", text)
        self.assertEqual(self.rows(text), [("20-two", "yes", ""), ("40-reverse", "no", "")])
        # feedback.sh prints the limit with the pass.
        p = self.feedback()
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("pages     only 20-two and 40-reverse, of the 4 pages; this is not a full pass\n", p.stdout)

    def test_a_full_pass_says_nothing_of_pages(self):
        d = self.walk(self.env())
        d.wait_for(b"press a key to start the pass")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        self.assertNotIn(b"not a full pass", d.seen)

    def test_an_unknown_page_refuses_to_start_and_names_the_page(self):
        marker = os.path.join(self.tmp, "ran")
        for only, args, name in (("20 99", (), "99"), ("", ("two", "three"), "three"),
                                 ("10 one-two", (), "one-two"), (f"$(touch {marker})", (), "$(touch")):
            with self.subTest(only=only, args=args):
                p = subprocess.run(["/bin/bash", ACCEPT_SH, *args], env=self.env(ACCEPT_ONLY=only),
                                   stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=WAIT_BOUND)
                self.assertEqual(p.returncode, 2, p.stdout + p.stderr)
                self.assertIn(f"accept: no such page: {name}", p.stderr)
                self.assertFalse(os.path.exists(self.passes))
        # The words are names, never shell code.
        self.assertFalse(os.path.exists(marker))

    def answer_waits(self, **extra):
        """How many seconds the walk waits for each answer it asks the
        terminal for, as accept.sh passes them to read -t, read from a
        stand-in read that BASH_ENV defines and that logs its -t before it
        reads; no clock is read."""
        log = os.path.join(self.tmp, "waits")
        if os.path.exists(log):
            os.remove(log)
        shim = os.path.join(self.tmp, "read-shim.sh")
        # the walk asks with IFS empty, so the shim looks at each word
        write(shim, 'read() {\n'
                    '\tlocal a prev= asks=\n'
                    '\tfor a; do [ "$a" != -rsd ] || asks=1; done\n'
                    '\tfor a; do [ -z "$asks" ] || [ "$prev" != -t ] || '
                    f'printf "%s\\n" "$a" >>{log!r}; prev=$a; done\n'
                    '\tbuiltin read "$@"\n}\n')
        d = self.walk(self.env(BASH_ENV=shim, **extra))
        d.wait_for(b"press a key to start the pass")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        return read(log).split()

    def test_the_walk_waits_a_second_for_each_answer_unless_told_otherwise(self):
        # unset, as before the setting: a second for the DA1 answer and
        # the font OSC 50's query names
        waits = self.answer_waits()
        self.assertGreaterEqual(len(waits), 2, waits)
        self.assertEqual(set(waits), {"1"})
        waits = self.answer_waits(ACCEPT_ANSWER_WAIT="7.5")
        self.assertGreaterEqual(len(waits), 2, waits)
        self.assertEqual(set(waits), {"7.5"})

    def test_an_answer_wait_that_is_not_a_number_above_0_refuses_the_pass(self):
        for wait in ("0", "0.0", "-1", "abc", "1s", "$(touch x)", ""):
            with self.subTest(wait=wait):
                p = subprocess.run(["/bin/bash", ACCEPT_SH], env=self.env(ACCEPT_ANSWER_WAIT=wait),
                                   stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=WAIT_BOUND)
                if wait == "":
                    # empty is unset: the default of one second
                    self.assertNotIn("ACCEPT_ANSWER_WAIT", p.stderr)
                    continue
                self.assertEqual(p.returncode, 2, p.stdout + p.stderr)
                self.assertIn("accept: ACCEPT_ANSWER_WAIT is how many seconds", p.stderr)
                self.assertFalse(os.path.exists(self.passes))

    def test_check_lists_the_chosen_pages_and_starts_nothing(self):
        p = subprocess.run(["/bin/bash", ACCEPT_SH, "--check"], env=self.env(ACCEPT_ONLY="40, 10-one"),
                           stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=WAIT_BOUND)
        self.assertEqual((p.returncode, p.stdout, p.stderr), (0, "10-one\n40-reverse\n", ""))
        self.assertFalse(os.path.exists(self.passes))
        p = subprocess.run(["/bin/bash", ACCEPT_SH, "--check"], env=self.env(ACCEPT_ONLY="5"),
                           stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=WAIT_BOUND)
        self.assertEqual(p.returncode, 2, p.stdout)
        self.assertIn("accept: no such page: 5", p.stderr)

    def test_a_limited_pass_and_a_full_pass_never_resume_each_other(self):
        self.quit_after_one()
        d = self.walk(self.env(ACCEPT_ONLY="10 20"))
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"[1/2] one")
        d.wait_for(ASK)
        d.send(b"q")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        self.assertNotIn(b"r resume it", d.seen)
        # The full pass that stopped is still the one a full run resumes,
        # and the limited one is resumed only by the same pages.
        d = self.walk(self.env())
        d.wait_for(b"r resume it at page 2 (1 of 4 answered)")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        d = self.walk(self.env(ACCEPT_ONLY="10 20"))
        d.wait_for(b"r resume it at page 1 (0 of 2 answered)")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)

    def test_nothing_is_recorded_in_a_directory_not_the_users_own(self):
        os.symlink(self.tmp, self.passes)
        d = self.walk(self.env())
        d.wait_for(b"is a symlink, or not a directory of yours alone")
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(ASK)
        d.send(b"q")
        d.wait_for(b"not recorded")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        self.assertEqual([n for n in os.listdir(self.tmp) if n.endswith(".md")], [])

    def test_nothing_is_recorded_in_a_directory_others_may_read(self):
        # The passes directory is the user's alone: one that group or others
        # may read or enter is refused, though it is the user's own.
        os.mkdir(self.passes, 0o755)
        os.chmod(self.passes, 0o755)
        d = self.walk(self.env())
        d.wait_for(b"is a symlink, or not a directory of yours alone")
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(ASK)
        d.send(b"q")
        d.wait_for(b"not recorded")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        self.assertEqual(os.listdir(self.passes), [])

    def test_the_build_is_read_from_the_terminal_when_it_shows_pictures(self):
        d = self.walk(self.env(), "one", da1=DA1_PICTURES)
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(ASK)
        d.send(b"s")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        _, text = self.record()
        self.assertIn("- da1: 62;4;22\n", text)
        self.assertIn("- vt: not given\n", text)
        self.assertEqual(self.rows(text), [("10-one", "skip", "")])


RECORD = """# vtium acceptance pass {id}

- pass: {id}
- label: {label}
- vt: 5
- binary: not given
- features: not given
- terminal: TERM=xterm-vtium, 25 rows by 80 columns at the start
- da1: 62;22
- started: 2026-11-03T10:00:00-07:00
- updated: 2026-11-03T10:20:00-07:00
- answered: {n} of 4

| page | answer | comment |
|---|---|---|
{rows}
## What each page shows when it is right

- 10-sgr: colors
"""


def card_map():
    """card.map's lines: (page, [test ids]) for each page that became test
    cases, in the file's order."""
    out = []
    for line in read(CARD_MAP).splitlines():
        if line and not line.startswith("#"):
            page, *tests = line.split()
            out.append((page, tests))
    return out


def newest_committed_before_the_card():
    """The committed pass in docs/acceptance that started last among those
    that answer a page which left sections for the card."""
    gone = {f[:-3] for f in os.listdir(SECTIONS) if f.endswith(".sh")}
    retired = {page for page, _ in card_map() if page.split("@")[0] not in gone}
    started = {}
    for n in os.listdir(ACCEPTANCE):
        if n.endswith(".md") and n != "README.md":
            text = read(os.path.join(ACCEPTANCE, n))
            m = re.search(r"^- started: (\S+)$", text, re.M)
            pages = re.findall(r"^\| (\S+) \| ", text, re.M)
            if m and retired.intersection(pages):
                started[n] = m.group(1)
    return os.path.join(ACCEPTANCE, max(started, key=started.get))


class Shots(Case):
    """The walk asks a capture server (shot.sh --serve) for each page's screen."""

    def serve(self, replies):
        """A stand-in server on new FIFOs: answers each request with the next of
        REPLIES, in which {path} is the path asked for. Returns the FIFOs'
        directory and the list the paths asked for go into."""
        fifos = os.path.join(self.tmp, "fifos")
        os.mkdir(fifos, 0o700)
        for n in ("request", "reply"):
            os.mkfifo(os.path.join(fifos, n), 0o600)
        asked = []
        # Plain descriptors, which a cleanup closes while the thread still
        # waits on one, as a buffered file's lock would not let it.
        req = os.open(os.path.join(fifos, "request"), os.O_RDWR)
        rep = os.open(os.path.join(fifos, "reply"), os.O_RDWR)
        self.addCleanup(os.close, req)
        self.addCleanup(os.close, rep)

        def run():
            got = b""
            for r in replies:
                while b"\n" not in got:
                    more = os.read(req, 4096)
                    if not more:
                        return
                    got += more
                line, got = got.split(b"\n", 1)
                path = line.decode()
                asked.append(path)
                os.write(rep, (r.format(path=path) + "\n").encode())
        threading.Thread(target=run, daemon=True).start()
        return fifos, asked

    def test_each_page_is_shot_beside_the_record_and_a_failure_is_recorded(self):
        fifos, asked = self.serve(["ok 64x48 card1 {path}", "failed: no card that kmsgrab opens"])
        d = self.walk(self.env(ACCEPT_SHOTS=fifos, ACCEPT_ONLY="10 20"))
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"page one")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(b"page two")
        d.wait_for(ASK + b" (no shot)")
        d.send(b"n")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        path, text = self.record()
        shots = path[:-len(".md")]
        self.assertEqual(asked, [os.path.join(shots, "10-one.png"), os.path.join(shots, "20-two.png")])
        self.assertTrue(os.path.isdir(shots))
        self.assertEqual(os.stat(shots).st_mode & 0o777, 0o700)
        self.assertIn(f"\n- shots: {shots}, a PNG of each page's screen as the walk drew it (tools/vt/shot.sh); "
                      "20-two not saved: no card that kmsgrab opens\n", text)
        self.assertEqual([r[:2] for r in self.rows(text)], [("10-one", "yes"), ("20-two", "no")])

    def test_without_shots_no_shot_is_asked_and_the_record_says_nothing(self):
        d = self.walk(self.env(ACCEPT_ONLY="10"))
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        path, text = self.record()
        self.assertNotIn("- shots:", text)
        self.assertFalse(os.path.exists(path[:-len(".md")]))


class Feedback(Case):
    """feedback.sh: printing, listing and comparing records."""

    def put(self, pid, label, rows):
        os.makedirs(self.passes, mode=0o700, exist_ok=True)
        n = sum(1 for r in rows if r[1] != "-")
        text = RECORD.format(id=pid, label=label, n=n, rows="".join(f"| {p} | {a} | {c} |\n" for p, a, c in rows))
        path = os.path.join(self.passes, pid + ".md")
        write(path, text)
        return path

    def test_compare_lists_the_pages_whose_answer_changed_and_fails_on_yes_to_no(self):
        self.put("20261101T100000-1", "vtium dev build v1", [
            ("10-sgr", "yes", ""), ("20-underline", "yes", ""), ("30-strike", "no", "off the middle"),
            ("40-old", "yes", "")])
        self.put("20261103T100000-2", "vtium dev build v2", [
            ("10-sgr", "yes", ""), ("20-underline", "no", "curly is straight<br>since today"),
            ("30-strike", "yes", ""), ("50-new", "skip", "")])
        p = self.feedback("--compare")
        self.assertEqual(p.returncode, 1, p.stderr)
        self.assertEqual(p.stdout, (
            "A  20261101T100000-1  vtium dev build v1, 4 of 4 answered\n"
            "B  20261103T100000-2  vtium dev build v2, 4 of 4 answered\n"
            "\n"
            "page                      A        B\n"
            "20-underline              yes      no       <- went from yes to no\n"
            "    B: curly is straight\n"
            "    B: since today\n"
            "30-strike                 no       yes\n"
            "    A: off the middle\n"
            "40-old                    yes      (none)   (a page B does not have)\n"
            "50-new                    (none)   skip     (a page new in B)\n"
            "\n"
            "1 page went from yes to no: 20-underline\n"))

    def test_compare_passes_with_no_page_gone_from_yes_to_no(self):
        a = self.put("20261101T100000-1", "v1", [("10-sgr", "no", ""), ("20-underline", "-", "")])
        b = self.put("20261103T100000-2", "v2", [("10-sgr", "yes", ""), ("20-underline", "unsure", "")])
        # A committed record is named by its path, and a local one by its id.
        committed = os.path.join(self.tmp, "committed.md")
        os.rename(a, committed)
        p = self.feedback("--compare", committed, "20261103T100000-2")
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("10-sgr                    no       yes\n", p.stdout)
        self.assertIn("20-underline              -        unsure\n", p.stdout)
        self.assertTrue(p.stdout.endswith("\nno page went from yes to no\n"))
        self.assertTrue(os.path.exists(b))

    def pair_rows(self, out):
        """The comparison's rows of a page paired with a test: (page, test,
        A, B, whether it is marked as gone from yes to no)."""
        return [(m.group(1), m.group(2), m.group(3), m.group(4), bool(m.group(5)))
                for m in re.finditer(r"^(\S+) -> (\S+) +(\S+) +(\S+)( +<- went from yes to no)?$", out, re.M)]

    def test_compare_pairs_each_page_the_card_took_over_with_its_tests(self):
        # A pass of the pages before test cases took them over, and one of
        # the test cases after: each page is set beside each of its test
        # cases (ADR-1517 D4 slice 5), and neither stands alone.
        pairs = card_map()
        self.assertGreater(len(pairs), 23)
        tests = sorted({t for _, ts in pairs for t in ts})
        self.put("20261101T100000-1", "vtium dev build v1", [(page, "yes", "") for page, _ in pairs])
        self.put("20261209T100000-2", "vtium dev build v2", [(t, "no", "") for t in tests])
        p = self.feedback("--compare")
        self.assertEqual(p.returncode, 1, p.stderr)
        want = [(page, t, "yes", "no", True) for page, ts in pairs for t in ts]
        self.assertEqual(self.pair_rows(p.stdout), want)
        self.assertIn(f"\n{len(pairs)} pages of A became test cases in B, and each is paired with its test cases "
                      "(card.map)\n", p.stdout)
        self.assertNotIn("(a page", p.stdout)
        self.assertIn(f"\n{len(want)} pages went from yes to no: ", p.stdout)
        # the other way round, the page's pass is B
        p = self.feedback("--compare", "20261209T100000-2", "20261101T100000-1")
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(self.pair_rows(p.stdout), [(page, t, "no", "yes", False) for page, ts in pairs for t in ts])
        self.assertIn(f"\n{len(pairs)} pages of B became test cases in A", p.stdout)
        # a pair whose answers agree is not listed
        self.put("20261210T100000-3", "vtium dev build v3", [(t, "yes", "") for t in tests])
        p = self.feedback("--compare", "20261101T100000-1", "20261210T100000-3")
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(self.pair_rows(p.stdout), [])
        self.assertIn("(every page has the same answer in both)", p.stdout)

    def test_compare_pairs_the_newest_committed_pass_with_a_pass_of_the_new_walk(self):
        # The newest committed pass that answers pages the card took over,
        # beside a pass of the walk on the card's screens, on a pty.
        before = newest_committed_before_the_card()
        d = self.walk(self.env(ACCEPT_NOCARD=None), "card", size=(50, 200))
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        for _ in card_questions():
            d.wait_for(ASK)
            d.send(b"n")
        # the test cases asked in a font set, which the stand-in pages'
        # folder lacks, so each is a skip
        for _ in lone_questions():
            d.wait_for(SKIPPED)
            d.send(b" ")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        after, text = self.record()
        p = self.feedback("--compare", before, after)
        self.assertEqual(p.returncode, 1, p.stderr)
        old = {r[0]: r[1] for r in self.rows(read(before))}
        kept = [(page, ts) for page, ts in card_map() if page in old]
        want = [(page, t, old[page], new_answer(t), old[page] == "yes" and new_answer(t) == "no")
                for page, ts in kept for t in ts]
        # the comparison lists the pairs in pass A's order, and only those
        # whose answers differ
        want = [w for w in want if w[2] != w[3]]
        self.assertEqual(sorted(self.pair_rows(p.stdout)), sorted(want))
        self.assertGreater(len(kept), 0)
        self.assertIn(f"\n{len(kept)} pages of A became test cases in B", p.stdout)
        # no page that became tests stands alone, and a test whose page
        # the earlier pass lacks is new
        for page, ts in card_map():
            self.assertNotRegex(p.stdout, rf"(?m)^{re.escape(page)}  ")
            if page not in old:
                for t in ts:
                    self.assertRegex(p.stdout, rf"(?m)^{re.escape(t)} +\(none\) +{new_answer(t)} +\(a page new in B\)$")
        # answered yes, no pair went from yes to no
        write(after, text.replace("| no |", "| yes |"))
        p = self.feedback("--compare", before, after)
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
        self.assertEqual([r for r in self.pair_rows(p.stdout) if r[4]], [])
        self.assertTrue(p.stdout.endswith("\nno page went from yes to no\n"), p.stdout[-300:])

    def test_compare_without_the_cards_page_map_is_refused(self):
        self.put("20261101T100000-1", "v1", [("10-sgr", "yes", "")])
        self.put("20261103T100000-2", "v2", [("10-sgr", "no", "")])
        bare = os.path.join(self.tmp, "bare")
        os.makedirs(bare)
        script = os.path.join(bare, "feedback.sh")
        shutil.copy(FEEDBACK_SH, script)
        p = subprocess.run(["bash", script, "--compare"], env=self.env(), capture_output=True, text=True,
                           timeout=WAIT_BOUND)
        self.assertEqual(p.returncode, 2, p.stdout + p.stderr)
        self.assertIn(os.path.join(bare, "card.map"), p.stderr)

    def test_compare_of_one_pass_is_refused(self):
        self.put("20261101T100000-1", "v1", [("10-sgr", "yes", "")])
        p = self.feedback("--compare")
        self.assertEqual(p.returncode, 2)
        self.assertIn("--compare needs two passes", p.stderr)

    def test_list_and_newest(self):
        self.put("20261103T100000-2", "vtium dev build v2", [("10-sgr", "yes", ""), ("20-u", "-", "")])
        self.put("20261101T100000-1", "vtium dev build v1", [("10-sgr", "yes", "")])
        p = self.feedback("--list")
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(p.stdout, "pass                     answered   label\n"
                                   "20261101T100000-1        1/4        vtium dev build v1\n"
                                   "20261103T100000-2        1/4        vtium dev build v2\n")
        p = self.feedback("--newest", "vtium dev build v1")
        self.assertEqual(p.stdout, os.path.join(self.passes, "20261101T100000-1.md") + "\n")
        self.assertEqual(self.feedback("--newest", "vtium dev build v3").returncode, 1)

    def test_a_comment_reads_back_as_it_was_typed(self):
        typed = "a | b \\ c & d <br> e &lt; f\\n g"
        # As accept.sh writes it: & < > as entities, \ and | escaped.
        cell = typed.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
        cell = cell.replace("\\", "\\\\").replace("|", "\\|") + "<br>second"
        self.put("20261101T100000-1", "v1", [("10-sgr", "no", cell)])
        p = self.feedback("--tsv", "20261101T100000-1")
        self.assertEqual(p.returncode, 0, p.stderr)
        row = [l for l in p.stdout.splitlines() if not l.startswith("#")]
        self.assertEqual(row, ["10-sgr\tno\t" + (typed + "\nsecond").replace("\\", "\\\\").replace("\n", "\\n")])
        p = self.feedback("20261101T100000-1")
        self.assertIn("10-sgr                    no\n    " + typed + "\n    second\n", p.stdout)

    def test_an_unknown_pass_is_refused(self):
        p = self.feedback("20991101T100000-1")
        self.assertEqual(p.returncode, 2)
        self.assertIn("no pass 20991101T100000-1", p.stderr)


ESCAPE = re.compile(r"\x1b(\[([0-9;:?$ ]*)([@-~])|\][^\x07\x1b]*(\x07|\x1b\\)|[P_][^\x1b]*\x1b\\|[()][0-9A-Z]|.)")


def widest(line):
    """The furthest column a line of a page's output reaches, as a terminal
    would place it: a carriage return goes back to column 0, CUP and CHA move
    to their column, other escape sequences take none, wide characters two
    columns, REP the last character's width again for each repeat, and
    combining marks, joiners and selectors none."""
    col = most = last = 0
    at = 0
    while at < len(line):
        m = ESCAPE.match(line, at)
        if m:
            if m.group(3) == "b":
                # REP repeats the last character printed
                col += int(m.group(2) or 1) * last
                most = max(most, col)
            elif m.group(3) in ("H", "f", "G"):
                params = (m.group(2) or "").split(";")
                n = params[-1] if m.group(3) != "G" else params[0]
                col = max(int(n or 1) - 1, 0) if n.isdigit() or n == "" else col
            at = m.end()
            continue
        ch = line[at]
        at += 1
        if ch == "\r":
            col = 0
        elif unicodedata.combining(ch) or ch in "\u200d\ufe0e\ufe0f\u20e3" or ord(ch) < 0x20 or \
                0x1f3fb <= ord(ch) <= 0x1f3ff:
            continue
        else:
            last = 2 if unicodedata.east_asian_width(ch) in "WF" else 1
            col += last
            most = max(most, col)
    return most


def extent(text, top=3, cell=(10, 20)):
    """The last row (1-based) and the furthest column a page's output reaches
    on a terminal whose cell is CELL pixels (width, height), starting at row
    TOP: text and cursor moves as a terminal makes them, and each picture the
    rows and columns it covers."""
    ESCAPE = re.compile(r"\x1b(\[([0-9;:?$ ]*)([@-~])|\][^\x07\x1b]*(\x07|\x1b\\)|([P_])([^\x1b]*)\x1b\\|[()][0-9A-Z]|.)")
    row, col, rows, cols, last = top, 0, top, 0, 1
    at = 0
    def cover(r, c):
        nonlocal rows, cols
        rows, cols = max(rows, r), max(cols, c)
    while at < len(text):
        m = ESCAPE.match(text, at)
        if m:
            at = m.end()
            if m.group(3):
                p = [int(x) if x.isdigit() else 0 for x in (m.group(2) or "").split(";")]
                f = m.group(3)
                if f in "Hf":
                    row = p[0] or 1
                    col = (p[1] if len(p) > 1 and p[1] else 1) - 1
                elif f == "G":
                    col = (p[0] or 1) - 1
                elif f == "d":
                    row = p[0] or 1
                elif f in "BE":
                    row += p[0] or 1
                elif f == "A":
                    row -= p[0] or 1
                elif f == "C":
                    col += p[0] or 1
                elif f == "b":
                    col += (p[0] or 1) * last
                    cover(row, col)
            elif m.group(4) and m.group(0).startswith("\x1b]1337;File="):
                keys = dict(kv.split("=", 1) for kv in m.group(0)[len("\x1b]1337;File="):].split(":")[0].split(";") if "=" in kv)
                cover(row + int(keys.get("height", 1)) - 1, col + int(keys.get("width", 1)))
            elif m.group(5) == "_" and m.group(6).startswith("G"):
                keys = dict(kv.split("=", 1) for kv in m.group(6)[1:].split(";")[0].split(",") if "=" in kv)
                if keys.get("a") in ("T", "p"):
                    cover(row + int(keys.get("r", 1)) - 1, col + int(keys.get("c", 1)))
            elif m.group(5) == "P":
                raster = re.search(r'"\d+;\d+;(\d+);(\d+)', m.group(6))
                if raster:
                    w, h = int(raster.group(1)), int(raster.group(2))
                    cover(row + math.ceil(h / cell[1]) - 1, col + math.ceil(w / cell[0]))
            continue
        ch = text[at]
        at += 1
        if ch == "\r":
            col = 0
        elif ch == "\n":
            row += 1
            cover(row, col)
        elif unicodedata.combining(ch) or ord(ch) < 0x20 or ch in "‍︎️":
            continue
        else:
            last = 2 if unicodedata.east_asian_width(ch) in "WF" else 1
            col += last
            cover(row, col)
    return rows, cols


TEXT = os.path.join(SECTIONS, "text", "udhr-article1.tsv")
LANGUAGES = [l.split("\t") for l in read(TEXT).splitlines() if not l.startswith("#")]
SENTENCES = {l[2] for l in LANGUAGES}


def responder_run(page, answers, timeout=WAIT_BOUND, env=None):
    """Runs PAGE on a pseudo-terminal that answers each query in ANSWERS, a
    list of (query, answer), and returns its exit status and everything it
    sent. ENV adds to the page's environment, such as ACCEPT_VTIUM_CONF,
    which marks a review run."""
    pid, fd = pty.fork()
    if pid == 0:
        os.execve("/bin/bash", ["/bin/bash", page],
                  {"PATH": os.environ["PATH"], "TERM": "linux", "ACCEPT_TOP": "3", **(env or {})})
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 25, 80, 0, 0))
    seen, answered, end = b"", 0, time.monotonic() + timeout
    while time.monotonic() < end:
        if select.select([fd], [], [], 0.1)[0]:
            try:
                data = os.read(fd, 65536)
            except OSError:
                data = b""
            if not data:
                break
            seen += data
            while True:
                found = [(seen.find(q, answered), q, a) for q, a in answers if seen.find(q, answered) >= 0]
                if not found:
                    break
                at, q, a = min(found)
                answered = at + len(q)
                os.write(fd, a)
    _, status = os.waitpid(pid, 0)
    os.close(fd)
    return os.waitstatus_to_exitcode(status), seen


def ink_move_run(cells):
    """Runs 94-ink-move on a pseudo-terminal that shows pictures and answers
    XTWINOPS 16 with the cell of CELLS, a list of (width, height), that the
    step being drawn has: CELLS[0] until step 0's sixels are drawn, then
    CELLS[1] until step 1's, and so on. A key moves the page to its next
    step once a step's two sixels are in. Returns the exit status and, for
    each step in CELLS, the raster attributes and first color of the
    step's sixels."""
    page = os.path.join(SECTIONS, "94-ink-move.sh")
    pid, fd = pty.fork()
    if pid == 0:
        os.execve("/bin/bash", ["/bin/bash", page], {"PATH": os.environ["PATH"], "TERM": "linux", "ACCEPT_TOP": "3"})
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 25, 80, 0, 0))
    answers = [(KITTY_QUERY, b"\x1b_Gi=31;OK\x1b\\" + DA1_PICTURES), (b"\x1b[c", DA1_PICTURES)]
    sixel = re.compile(rb'\x1bP0;1;0q("[0-9;]*#1;2;[0-9;]*)')
    seen, answered, step, steps, sixels = b"", 0, 0, [], []
    end = time.monotonic() + WAIT_BOUND
    while time.monotonic() < end:
        if not select.select([fd], [], [], 0.1)[0]:
            continue
        try:
            data = os.read(fd, 65536)
        except OSError:
            data = b""
        if not data:
            break
        seen += data
        while True:
            w, h = cells[min(step, len(cells) - 1)]
            asks = answers + [(b"\x1b[16t", b"\x1b[6;%d;%dt" % (h, w))]
            found = [(seen.find(q, answered), q, a) for q, a in asks if seen.find(q, answered) >= 0]
            more = sixel.search(seen, answered)
            if more and (not found or more.start() < min(found)[0]):
                answered = more.end()
                sixels.append(more.group(1))
                if len(sixels) == 2:
                    steps.append(sixels)
                    sixels, step = [], step + 1
                    # the next step, or the end of the page once the steps
                    # asked for are in
                    os.write(fd, b" " if step < len(cells) else b"q")
                continue
            if not found:
                break
            at, q, a = min(found)
            answered = at + len(q)
            os.write(fd, a)
        if len(steps) == len(cells):
            break
    os.kill(pid, signal.SIGTERM)
    _, status = os.waitpid(pid, 0)
    os.close(fd)
    code = os.waitstatus_to_exitcode(status)
    return (0 if code in (0, -signal.SIGTERM) else code), steps


PICTURES = ["69-kitty-spec.sh", "71-kitty-animation.sh", "72-kitty-placeholders.sh", "73-kitty-relative.sh", "95-sixel.sh",
            "96-kitty.sh", "97-kitty-layers.sh", "98-kitty-png.sh", "99-iterm2.sh"]
KITTY_QUERY = b"\x1b_Gi=31,s=1,v=1,a=q,f=24;AAAA\x1b\\\x1b[c"
HELPER_QUERY = b"\x1b_Gi=32,a=q,f=100;"


class Pages(Case):
    """The real pages in tools/vt/sections."""

    def page_files(self):
        return sorted(f for f in os.listdir(SECTIONS) if f.endswith(".sh"))

    def test_every_page_has_its_guidance_and_fits_80x25(self):
        for f in self.page_files():
            with self.subTest(page=f):
                text = read(os.path.join(SECTIONS, f))
                for key in ("look-for", "wrong-looks-like"):
                    joined = " ".join(re.findall(rf"^# {key}: (.*)$", text, re.M))
                    self.assertTrue(joined, f"no # {key}: lines")
                    # four rows of the footer at 80 columns, after its label
                    self.assertLessEqual(len(joined), 4 * 69, key)
                p = subprocess.run(["bash", os.path.join(SECTIONS, f)], capture_output=True, timeout=WAIT_BOUND,
                                   stdin=subprocess.DEVNULL, env={"PATH": os.environ["PATH"]})
                self.assertIn(p.returncode, (0, 77), p.stderr)
                self.assertEqual(p.stderr, b"")
                lines = p.stdout.decode().split("\n")[:-1]
                # a language page's sentence may wrap onto a second row;
                # every other line fits its row
                rows = 0
                for line in lines:
                    w = widest(line)
                    rows += max(1, -(-w // 80))
                    if line not in SENTENCES:
                        self.assertLessEqual(w, 80, line)
                    self.assertLessEqual(w, 160, line)
                self.assertLessEqual(rows, 17)

    def run_page(self, name, **env):
        p = subprocess.run(["bash", os.path.join(SECTIONS, name)], capture_output=True, timeout=WAIT_BOUND,
                           stdin=subprocess.DEVNULL, env={"PATH": os.environ["PATH"], **env})
        self.assertEqual(p.returncode, 0, p.stderr)
        return p.stdout.decode()

    def test_the_sizes_page_judges_a_look_s_use_on_the_console(self):
        # The maintainer judges u's use of the look on the console: the
        # console drawn at the look's size for 10 seconds, and back on Esc.
        # The use case looks/try-a-size-of-a-look-on-the-console checks the
        # cell and the grid a look card names and the size list's line, so
        # the page leaves them out (ADR-1516 D10). Try live's k is gone
        # (ADR-1201 D4, its note of 2026-11-29).
        text = read(os.path.join(SECTIONS, "74-looks-sizes.sh"))
        look_for = " ".join(re.findall(r"^# look-for: (.*)$", text, re.M))
        for words in ("Did the text change", "20 pt", "10 seconds", "Esc"):
            self.assertIn(words, look_for)
        for words in ("k keeps", "any key but k", "preview", "highlighted size", "grid"):
            self.assertNotIn(words, look_for)

    def test_double_size_shows_powerline_only_in_a_font_set_with_a_powerline_font(self):
        # A font set without a font for the Powerline range draws U+E0B0
        # as a hollow box: the tour's frits give Unifont only cover= ranges
        # outside the Private Use Area, and the built-in font does not hold
        # it. So the page cannot pass there.
        powerline = ""
        for frit, shown in (("glyph-fit-default", True), ("acceptance-outline", False),
                            ("acceptance-bitmap", False), ("", False)):
            with self.subTest(frit=frit):
                out = self.run_page("58-double-size-scripts.sh", ACCEPT_FRIT=frit)
                if shown:
                    self.assertIn(powerline, out)
                    self.assertNotIn("no Powerline font", out)
                else:
                    self.assertNotIn(powerline, out)
                    self.assertIn("no Powerline font", out)
                self.assertIn("\x1b#6😀", out)

    def test_skip_ink_shows_the_whole_sample_on_its_double_width_line(self):
        out = self.run_page("21-skip-ink.sh")
        words = "gjpqy: jog, pygmy, quip, yoga, gauge"
        wide = [l for l in out.split("\n") if l.startswith("\x1b#6")]
        self.assertEqual(len(wide), 1)
        self.assertIn(f"\x1b[4m{words}\x1b[0m", wide[0])
        # a double-width line takes two columns for each character, and
        # the pass runs on displays as narrow as 80 columns
        self.assertLessEqual(2 * widest(wide[0]), 80, wide[0])

    def test_every_page_is_a_file_of_its_own_numbered_in_order(self):
        names = self.page_files()
        self.assertEqual(len(set(n[:2] for n in names)), len(names), "two pages share a number")
        for n in names:
            self.assertRegex(n, r"^[0-9]{2}-[a-z0-9-]+\.sh$")

    def picture_pages(self):
        return [f for f in self.page_files() if f in PICTURES]

    def test_a_build_without_pictures_gets_skip_from_every_picture_page(self):
        for f in self.picture_pages():
            with self.subTest(page=f):
                status, seen = responder_run(os.path.join(SECTIONS, f), [(KITTY_QUERY, DA1_TEXT),
                                                                         (b"\x1b[c", DA1_TEXT)])
                self.assertEqual(status, 77)
                self.assertIn(b"This build cannot show this page.", seen)
                self.assertIn(b"vtium was built without pictures", seen)
                self.assertNotIn(b"\x1bPq", seen.replace(b"\x1bP0;1;0q", b"\x1bPq"))

    def test_a_review_run_of_a_build_with_pictures_is_a_regression_when_no_picture_is_shown(self):
        # run-vt.sh names the build's features in ACCEPT_FEATURES. A build
        # with images answers the kitty query and puts 4 in its DA1 answer,
        # so in a review run of one a page whose query goes unanswered is a
        # regression (78), not a skip; a build without images stays a skip
        # (77), as it does away from a review run.
        conf = {"ACCEPT_VTIUM_CONF": "/run/vtium-vt/config/vtium.conf"}
        for f in self.picture_pages() + ["94-ink-move.sh"]:
            for env, want, says in (({**conf, "ACCEPT_FEATURES": "images"}, 78, b"recorded as no: a regression"),
                                    ({**conf, "ACCEPT_FEATURES": "bidi,images gpu"}, 78, b"recorded as no: a regression"),
                                    ({**conf, "ACCEPT_FEATURES": "none"}, 77, b"vtium was built without pictures"),
                                    ({**conf, "ACCEPT_FEATURES": "images-extra"}, 77, b"vtium was built without pictures"),
                                    ({"ACCEPT_FEATURES": "images"}, 77, b"This build cannot show this page.")):
                with self.subTest(page=f, env=env):
                    status, seen = responder_run(os.path.join(SECTIONS, f), [(KITTY_QUERY, DA1_TEXT),
                                                                             (b"\x1b[c", DA1_TEXT)], env=env)
                    self.assertEqual(status, want, seen[-500:])
                    self.assertIn(says, seen)
        # A terminal that answers nothing at all, as the review found.
        for features, want, says in (("images", 78, b"regression"), ("none", 77, b"recorded as skip")):
            with self.subTest(page="96-kitty.sh", answers=None, features=features):
                status, seen = responder_run(os.path.join(SECTIONS, "96-kitty.sh"), [],
                                             env={**conf, "ACCEPT_FEATURES": features})
                self.assertEqual(status, want, seen[-500:])
                self.assertIn(says, seen)

    def test_the_helper_pages_are_regressions_when_the_helper_does_not_decode(self):
        # A build with pictures whose image helper does not decode: a
        # review run gives vtium the helper built with it, so there the page
        # is a regression (78); in another terminal it is a skip (77).
        for f in ("98-kitty-png.sh", "99-iterm2.sh"):
            for env, want, says in (({"ACCEPT_VTIUM_CONF": "/run/vtium-vt/config/vtium.conf"}, 78,
                                     b"A review run should show this page, and it cannot."),
                                    ({}, 77, b"This build cannot show this page.")):
                with self.subTest(page=f, review=bool(env)):
                    status, seen = responder_run(os.path.join(SECTIONS, f), [
                        (KITTY_QUERY, b"\x1b_Gi=31;OK\x1b\\" + DA1_PICTURES),
                        (HELPER_QUERY, b"\x1b_Gi=32;EINVAL:no helper\x1b\\")], env=env)
                    self.assertEqual(status, want)
                    self.assertIn(says, seen)
                    self.assertIn(b"The image helper did not decode a PNG", seen)

    def test_a_build_with_pictures_gets_each_picture_page(self):
        answers = [(KITTY_QUERY, b"\x1b_Gi=31;OK\x1b\\" + DA1_PICTURES), (b"\x1b[c", DA1_PICTURES),
                   (HELPER_QUERY, b"\x1b_Gi=32;OK\x1b\\"), (b"\x1b[16t", b"\x1b[6;20;10t")]
        want = {
            "69-kitty-spec.sh": [b"\x1b_Ga=c,i=44,r=1,c=5\x1b\\", b"\x1b_Ga=p,i=44,p=1,P=44,Q=1\x1b\\"],
            "71-kitty-animation.sh": [b"\x1b_Ga=T,i=21,q=2,C=1,f=24,s=16,v=16,c=10,r=5,m=0;",
                                      b"\x1b_Ga=f,i=21,q=2,f=24,s=16,v=16,z=500,m=0;",
                                      b"\x1b_Ga=a,i=21,q=2,r=1,z=500;\x1b\\", b"\x1b_Ga=a,i=21,q=2,s=3,v=1;\x1b\\",
                                      b"\x1b_Ga=a,i=22,q=2,s=3,v=3;\x1b\\"],
            "72-kitty-placeholders.sh": [b"\x1b_Ga=t,i=23,q=2,f=24,s=32,v=16,m=0;",
                                         b"\x1b_Ga=p,U=1,i=23,q=2,c=4,r=2;\x1b\\",
                                         # row 0's four cells, in the image's color
                                         "\x1b[38;5;23m\U0010EEEE\u0305\u0305\U0010EEEE\u0305\u030D"
                                         "\U0010EEEE\u0305\u030E\U0010EEEE\u0305\u0310".encode()],
            "73-kitty-relative.sh": [b"\x1b_Ga=T,i=24,p=1,q=2,C=1,f=24,s=8,v=8,c=4,r=2,m=0;",
                                     b"\x1b_Ga=p,i=25,p=1,q=2,P=24,Q=1,H=6,V=3,c=4,r=2;\x1b\\",
                                     b"\x1b_Ga=p,i=24,p=1,q=2,C=1,c=4,r=2;\x1b\\"],
            "95-sixel.sh": [b'\x1bP0;1;0q"1;1;60;40#1;2;100;0;0', b'\x1bP0;1;0q"1;1;540;60#1;2;100;60;0'],
            "96-kitty.sh": [b"\x1b_Ga=T,i=1,q=2,C=1,f=32,s=32,v=16,c=20,r=5,z=-1073741825,m=0;",
                            b"\x1b_Ga=T,i=2,q=2,C=1,f=32,s=32,v=32,c=20,r=5,z=-1,m=1;", b"\x1b\\\x1b_Gm=0;",
                            b"\x1b_Ga=T,i=3,q=2,C=1,f=24,s=32,v=16,c=20,r=5,z=0,m=0;",
                            b"\x1b_Ga=p,i=1,q=2,c=4,r=2,z=-1073741825;\x1b\\<cursor"],
            "97-kitty-layers.sh": [b"\x1b_Ga=t,i=5,f=32,s=32,v=24,q=2,m=0;", b"\x1b_Ga=d,d=i,i=5,p=3,q=2;\x1b\\"],
            "98-kitty-png.sh": [b"\x1b_Ga=T,i=7,q=2,C=1,f=100,c=20,r=5,m=0;iVBORw0KGgo",
                                b"\x1b_Ga=T,i=9,q=2,C=1,f=24,s=32,v=16,o=z,c=20,r=5,z=0,m=0;eNr"],
            "99-iterm2.sh": [b"\x1b]1337;File=inline=1;width=20;height=5;preserveAspectRatio=0:iVBORw0KGgo"],
        }
        self.assertEqual(sorted(want), sorted(PICTURES))
        self.assertEqual(self.picture_pages(), sorted(PICTURES))
        for f, sent in want.items():
            with self.subTest(page=f):
                status, seen = responder_run(os.path.join(SECTIONS, f), answers)
                self.assertEqual(status, 0, seen[-500:])
                self.assertNotIn(b"cannot show", seen)
                for s in sent:
                    self.assertIn(s, seen)


    def test_each_picture_page_fits_80x25_as_it_draws_its_pictures(self):
        # As a build with pictures draws them, with a cell 10 pixels wide and
        # 20 tall: every row and column the text and the pictures cover, from
        # the row the walk starts the page on, within the 17 rows and 80
        # columns a page has.
        answers = [(KITTY_QUERY, b"\x1b_Gi=31;OK\x1b\\" + DA1_PICTURES), (b"\x1b[c", DA1_PICTURES),
                   (HELPER_QUERY, b"\x1b_Gi=32;OK\x1b\\"), (b"\x1b[16t", b"\x1b[6;20;10t")]
        for f in self.picture_pages():
            with self.subTest(page=f):
                status, seen = responder_run(os.path.join(SECTIONS, f), answers)
                self.assertEqual(status, 0, seen[-500:])
                rows, cols = extent(seen.decode(errors="replace"), top=3, cell=(10, 20))
                self.assertLessEqual(rows, 3 + 17 - 1)
                self.assertLessEqual(cols, 80)

    def test_ink_move_sizes_each_steps_sixels_in_the_cell_the_terminal_has_then(self):
        # vtium can learn a font set's cell size some time after the walk
        # switches to it, even after the page has asked for the cell size
        # and drawn its first step. The walk on 2026-11-22 drew step 0 in a
        # 19×36 cell, and the cell became 16×32 before step 1. A sixel's
        # raster attributes give its size in pixels, so each step's frame
        # and bar cover 3 rows and as many columns as the page means only
        # when the page sizes them in the cell the terminal has when the
        # step is drawn.
        status, sixels = ink_move_run([(19, 36), (16, 32), (16, 32)])
        self.assertEqual(status, 0)
        self.assertEqual(sixels, [
            [b'"1;1;570;108#1;2;100;60;0', b'"1;1;228;108#1;2;0;60;100'],
            [b'"1;1;480;96#1;2;100;60;0', b'"1;1;192;96#1;2;0;60;100'],
            [b'"1;1;480;96#1;2;100;60;0', b'"1;1;192;96#1;2;0;60;100'],
        ])


# A stand-in for the review run's vtium-config. It records its arguments,
# the home and XDG folders it was given, the vtium.conf and font sets it
# was handed, and the mode of the page's folder, in LOOKS_LOG. Like the real
# vtium-config, it refuses a font set folder that other users can write to.
# With LOOKS_WAIT set it stays open, as the TUI does, until a signal ends it.
LOOKS_STANDIN = r"""#!/bin/bash
[ "$1 $3 $5 $7" = "--configdir --frits --vtium tui" ] || { echo "unexpected arguments: $*" >&2; exit 2; }
printf '%s\n' "$@" >"$LOOKS_LOG/argv"
printf '%s\n' "HOME=$HOME" "XDG_CONFIG_HOME=$XDG_CONFIG_HOME" "XDG_DATA_HOME=$XDG_DATA_HOME" \
	"XDG_STATE_HOME=$XDG_STATE_HOME" "XDG_CACHE_HOME=$XDG_CACHE_HOME" >"$LOOKS_LOG/env"
cp "$2/vtium.conf" "$LOOKS_LOG/vtium.conf"
cp "$2/batch.conf" "$LOOKS_LOG/batch.conf" || exit 2
ls -A "$4" >"$LOOKS_LOG/frits"
for d in "$4" "${2%/etc}"; do
	case $(stat -c %A -- "$d") in
	????????w?) echo "the font set folder $d is writable by other users" >&2; exit 2 ;;
	esac
done
stat -c %a -- "${2%/etc}" >"$LOOKS_LOG/mode"
if [ -n "${LOOKS_WAIT:-}" ]; then
	echo "the TUI is open"
	exec sleep 60
fi
if [ "${8:-}" = --macro ]; then
	[ "${10}" = --live ] && [ "${11}" = --macro-debug ] || exit 2
	cp "$9" "$LOOKS_LOG/macro"
	mkdir "${12}" || exit 2
	case $LOOKS_RESULT in
	theme) echo "Pointer theme vtium's own pictures" >"${12}/preview.txt" ;;
	set) echo "Font set mine" >"${12}/preview.txt" ;;
	missed) ;;
	*) echo Use >"${12}/live.log" ;;
	esac
	[ "${LOOKS_RESULT:-}" != stopped ]
	exit $?
fi
exit 3
"""

LOOKS_PAGES = ["64-look-pointer.sh", "74-looks-sizes.sh", "76-looks-font-set.sh"]
STAGE_CONF = "version = 1\nallow-font-ops\n"


def looks_conf(dir, top=()):
    """The vtium.conf a Looks page gives vtium-config, from its folder DIR,
    with the top-level lines TOP after font-frits."""
    return "\n".join(["version = 1", f"font-frits = {dir}/frits", *top, "[look big]",
                      "font-name = acceptance-outline", "font-size = 20", "[look small]",
                      "font-name = acceptance-bitmap", "pointer-theme = /usr/share/vtium/pointers.svg",
                      "[display-group desk]", "look = big", "[rules]", "display * -> desk", ""])



class Looks(Case):
    """The Looks pages (common.inc's looks_tui), run on a stand-in stage: the
    vtium.conf they write, what they give vtium-config, where their folder
    goes, and that the folder is gone when the page ends, however it ends."""

    def setUp(self):
        super().setUp()
        self.stage = os.path.join(self.tmp, "stage")
        os.makedirs(os.path.join(self.stage, "config"))
        os.makedirs(os.path.join(self.stage, "frits"))
        # the pass's own vtium.conf keeps allow-font-ops on, for page 74
        write(os.path.join(self.stage, "config", "vtium.conf"), STAGE_CONF)
        write(os.path.join(self.stage, "frits", "acceptance-outline.vtfrit"), "source=outline:/fonts/text.ttf\nsource=hex:/fonts/tail.hex\n")
        write(os.path.join(self.stage, "frits", "acceptance-bitmap.vtfrit"), "source=file:/fonts/console.psf\nsource=hex:/fonts/tail.hex\n")
        write(os.path.join(self.stage, "vtium"), "#!/bin/sh\nexit 0\n", 0o755)
        write(os.path.join(self.stage, "vtium-config"), LOOKS_STANDIN, 0o755)
        self.log = os.path.join(self.tmp, "log")
        self.home = os.path.join(self.tmp, "home")
        self.run_dir = os.path.join(self.tmp, "run")
        # mktemp's own default, which the page must not use
        self.tmpdir = os.path.join(self.tmp, "tmpdir")
        for d in (self.log, self.home, self.run_dir, self.tmpdir):
            os.mkdir(d, 0o700)

    def looks(self, page, hangup=False, runtime=True, home=None, replay=None):
        """Runs PAGE on a pseudo-terminal, presses a key at its prompt, and
        returns its exit status and everything it printed. With HANGUP, it
        hangs up the page's terminal while the stand-in TUI is open: every
        process of the page gets SIGHUP, as when vtium stops."""
        env = {"PATH": os.environ["PATH"], "TERM": "linux", "ACCEPT_TOP": "3", "HOME": home or self.home,
               "TMPDIR": self.tmpdir, "LOOKS_LOG": self.log,
               "ACCEPT_VTIUM_CONF": os.path.join(self.stage, "config", "vtium.conf")}
        if runtime:
            env["XDG_RUNTIME_DIR"] = self.run_dir
        if replay:
            env["LOOKS_RESULT"] = replay
        if hangup:
            env["LOOKS_WAIT"] = "1"
        pid, fd = pty.fork()
        if pid == 0:
            os.execve("/bin/bash", ["/bin/bash", os.path.join(SECTIONS, page)], env)
        fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 25, 80, 0, 0))
        seen, pressed, hung = b"", False, False
        manual = False
        end = time.monotonic() + WAIT_BOUND
        try:
            while time.monotonic() < end:
                if not select.select([fd], [], [], 0.1)[0]:
                    continue
                try:
                    data = os.read(fd, 65536)
                except OSError:
                    data = b""
                if not data:
                    break
                seen += data
                if not replay and b"m for manual steps" in seen and not manual:
                    os.write(fd, b"m")
                    manual = True
                prompt = b"Press a key to open vtium-config" if replay else b"Quit it with q"
                if not pressed and prompt in seen:
                    os.write(fd, b"x")
                    pressed = True
                if replay and seen.endswith(b"\x1b]50;trial:?\x07"):
                    os.write(fd, b"\x1b]50;trial:" + replay.encode() + b"\x07")
                if hangup and not hung and b"the TUI is open" in seen:
                    os.killpg(pid, signal.SIGHUP)
                    hung = True
            _, status = os.waitpid(pid, 0)
        except BaseException:
            os.killpg(pid, signal.SIGKILL)
            os.waitpid(pid, 0)
            raise
        finally:
            os.close(fd)
        self.assertTrue(pressed, seen[-500:])
        self.assertEqual(hung, hangup, seen[-500:])
        return os.waitstatus_to_exitcode(status), seen.decode(errors="replace")

    def folder(self):
        """The page's folder, from the --configdir the stand-in was given."""
        argv = read(os.path.join(self.log, "argv")).splitlines()
        return os.path.dirname(argv[1])

    def test_a_looks_page_runs_vtium_config_on_a_vtium_conf_of_its_own_then_removes_it(self):
        status, seen = self.looks("64-look-pointer.sh")
        self.assertEqual(status, 0, seen[-500:])
        self.assertIn("vtium-config ended with status 3.", seen)
        dir = self.folder()
        # in the runtime directory, never in /tmp, and only the user's
        self.assertEqual(os.path.dirname(dir), self.run_dir)
        self.assertRegex(os.path.basename(dir), r"^vtium-looks\.[A-Za-z0-9]{6}$")
        self.assertEqual(read(os.path.join(self.log, "mode")), "700\n")
        self.assertEqual(read(os.path.join(self.log, "argv")).splitlines(),
                         ["--configdir", f"{dir}/etc", "--frits", f"{dir}/frits",
                          "--vtium", os.path.join(self.stage, "vtium"), "tui"])
        self.assertEqual(read(os.path.join(self.log, "env")).splitlines(),
                         [f"HOME={dir}/home", f"XDG_CONFIG_HOME={dir}/home/.config",
                          f"XDG_DATA_HOME={dir}/home/.local/share", f"XDG_STATE_HOME={dir}/home/.local/state",
                          f"XDG_CACHE_HOME={dir}/home/.cache"])
        self.assertEqual(read(os.path.join(self.log, "frits")).splitlines(),
                         ["acceptance-bitmap.vtfrit", "acceptance-outline.vtfrit"])
        self.assertEqual(read(os.path.join(self.log, "vtium.conf")), looks_conf(dir))
        self.assertFalse(os.path.exists(dir))
        self.assertEqual(os.listdir(self.run_dir), [])
        self.assertEqual(os.listdir(self.tmpdir), [])
        # The stage's own vtium.conf is untouched.
        self.assertEqual(read(os.path.join(self.stage, "config", "vtium.conf")), STAGE_CONF)

    def test_the_looks_pages_share_one_vtium_conf(self):
        # u uses a look through OSC 50, which allow-font-ops lets through
        # by default, and vtium-config sends no grid request, so no Looks
        # page turns allow-window-ops on: all three share one vtium.conf.
        for page in LOOKS_PAGES:
            with self.subTest(page=page):
                status, seen = self.looks(page)
                self.assertEqual(status, 0, seen[-500:])
                self.assertEqual(read(os.path.join(self.log, "vtium.conf")), looks_conf(self.folder()))

    def test_a_looks_page_gives_vtium_config_the_consoles_display_modes(self):
        # The console's vtium.conf carries the machine's display modes, and
        # the page's own vtium.conf carries them on, so the TUI is given the
        # mode each display runs at. Only the console's top level counts.
        write(os.path.join(self.stage, "config", "vtium.conf"),
              "# the machine's display modes\nmode=[DP-3]7680x2160@120\nuse-original-mode\n" + STAGE_CONF +
              "  mode = 1920x1080  # a second display\n[look x]\nmode=640x480\n")
        for page in LOOKS_PAGES:
            with self.subTest(page=page):
                status, seen = self.looks(page)
                self.assertEqual(status, 0, seen[-500:])
                top = ["mode=[DP-3]7680x2160@120", "use-original-mode", "mode=1920x1080"]
                self.assertEqual(read(os.path.join(self.log, "vtium.conf")), looks_conf(self.folder(), top))

    def test_previews_need_the_named_screen_before_the_operator_judges_the_picture(self):
        for page, expected, wrong in (("64-look-pointer.sh", "theme", "set"),
                                      ("76-looks-font-set.sh", "set", "theme")):
            with self.subTest(page=page):
                status, seen = self.looks(page, replay=expected)
                self.assertEqual(status, 0, seen[-500:])
                self.assertIn("Did ", seen)
                steps = read(os.path.join(self.log, "macro")).splitlines()
                self.assertIn("Screenshot preview", steps)
                self.assertFalse({"Ctrl+S", "u", "k", "Space"} & set(steps))
                self.assertFalse(os.path.exists(self.folder()))
                status, seen = self.looks(page, replay=wrong)
                self.assertEqual(status, 78, seen[-500:])
                self.assertNotIn("Did ", seen)
                self.assertFalse(os.path.exists(self.folder()))

    def test_the_sizes_page_plays_use_and_checks_the_console_before_asking(self):
        for outcome in ("reverted:big", "timed-out:big"):
            with self.subTest(outcome=outcome):
                status, seen = self.looks("74-looks-sizes.sh", replay=outcome)
                self.assertEqual(status, 0, seen[-500:])
                self.assertIn("Did the text", seen)
                self.assertEqual(read(os.path.join(self.log, "batch.conf")).splitlines(),
                                 ["/fonts/console.psf", "/fonts/tail.hex", "/fonts/text.ttf"])
                self.assertNotIn("Open Looks with Alt+L", seen)
                # The console owns the countdown. The player never keeps a
                # trial, answers for the operator, saves or installs.
                macro = read(os.path.join(self.log, "macro")).splitlines()
                self.assertEqual([line for line in macro if not line.startswith("Sleep ")],
                                 ["Set Live", "Alt+L", 'Choose "big"', "Expect At looks.look",
                                  "u", "Expect At looks.look", "Escape", "q"])
                self.assertFalse(os.path.exists(self.folder()))

    def test_the_sizes_page_records_a_failed_replay_as_a_regression(self):
        for outcome in ("stopped", "missed", "kept:big", "reverted:small"):
            with self.subTest(outcome=outcome):
                status, seen = self.looks("74-looks-sizes.sh", replay=outcome)
                self.assertEqual(status, 78, seen[-500:])
                self.assertIn("regression", seen)
                self.assertFalse(os.path.exists(self.folder()))

    def test_the_sizes_page_runs_on_a_console_that_leaves_window_ops_off(self):
        # u sends the look's size with its font set through OSC 50, and
        # vtium-config sends no grid request, so the page needs no
        # allow-window-ops in the console's vtium.conf and runs the TUI.
        for conf in ("version = 1\n", "version = 1\nallow-window-ops\nno-allow-window-ops\n"):
            with self.subTest(conf=conf):
                write(os.path.join(self.stage, "config", "vtium.conf"), conf)
                status, seen = self.looks("74-looks-sizes.sh")
                self.assertEqual(status, 0, seen[-500:])
                self.assertIn("vtium-config ended with status 3.", seen)

    def page_ends(self, page, **env):
        """Runs PAGE off a terminal with ENV and returns its exit status,
        what it printed and the reason it wrote for the record."""
        why = os.path.join(self.tmp, "why")
        if os.path.exists(why):
            os.unlink(why)
        p = subprocess.run(["bash", os.path.join(SECTIONS, page)], capture_output=True, text=True,
                           timeout=WAIT_BOUND, stdin=subprocess.DEVNULL,
                           env={"PATH": os.environ["PATH"], "ACCEPT_WHY": why, **env})
        return p.returncode, p.stdout, read(why) if os.path.exists(why) else ""

    def test_a_review_run_that_did_not_stage_what_the_tui_needs_is_a_regression(self):
        # The VT 5 pass of 2026-12-02 recorded these pages as skip when the
        # review run had stopped staging vtium-config: a run that fails to
        # set a page up is a regression, a no, with the reason.
        conf = os.path.join(self.stage, "config", "vtium.conf")
        for missing, says in (("vtium-config", "did not stage vtium-config"), ("vtium", "did not stage vtium in"),
                              ("frits", "did not stage its frits")):
            path = os.path.join(self.stage, missing)
            os.rename(path, path + ".away")
            try:
                for page in LOOKS_PAGES:
                    with self.subTest(missing=missing, page=page):
                        status, out, why = self.page_ends(page, ACCEPT_VTIUM_CONF=conf)
                        self.assertEqual(status, 78, out)
                        self.assertIn("recorded as no: a regression", out)
                        self.assertIn(says, why)
            finally:
                os.rename(path + ".away", path)
        # A run whose checkout does not hold vtium-config says so, whether
        # or not an old one is staged: a skip with a reason of its own.
        for page in LOOKS_PAGES:
            with self.subTest(page=page, holds_config=False):
                status, out, why = self.page_ends(page, ACCEPT_VTIUM_CONF=conf, ACCEPT_NO_CONFIG_TOOL="1")
                self.assertEqual(status, 77, out)
                self.assertIn("recorded as skip", out)
                self.assertIn("this checkout does not hold it", why)
        # Away from a review run nothing stages vtium-config: a skip.
        for page in LOOKS_PAGES:
            with self.subTest(page=page, review=False):
                status, out, why = self.page_ends(page)
                self.assertEqual(status, 77, out)
                self.assertIn("recorded as skip", out)
                self.assertIn("away from a review run", why)
        # With all of it staged, the page goes on to the TUI, which needs a
        # terminal: a skip.
        status, out, why = self.page_ends("64-look-pointer.sh", ACCEPT_VTIUM_CONF=conf)
        self.assertEqual(status, 77, out)
        self.assertIn("needs a terminal", why)

    def test_a_page_that_cannot_make_its_folder_is_a_regression(self):
        # The review run gives the pass the user's runtime directory; a page
        # that cannot make its folder there is a regression.
        status, seen = self.looks("64-look-pointer.sh", runtime=False, home="/nonexistent/home")
        self.assertEqual(status, 78, seen[-500:])
        self.assertIn("could not make a folder", seen)

    def test_without_a_runtime_directory_the_folder_goes_in_the_home_folder(self):
        status, seen = self.looks("74-looks-sizes.sh", runtime=False)
        self.assertEqual(status, 0, seen[-500:])
        self.assertIn("vtium-config ended with status 3.", seen)
        self.assertEqual(os.path.dirname(self.folder()), self.home)
        self.assertEqual(os.listdir(self.home), [])
        self.assertEqual(os.listdir(self.tmpdir), [])

    def test_a_hangup_while_the_tui_is_open_leaves_no_folder(self):
        status, seen = self.looks("74-looks-sizes.sh", hangup=True)
        self.assertEqual(status, 129, seen[-500:])
        self.assertNotIn("vtium-config ended", seen)
        self.assertEqual(os.path.dirname(self.folder()), self.run_dir)
        self.assertEqual(os.listdir(self.run_dir), [])

    def test_each_looks_page_prints_its_steps_and_runs_the_tui(self):
        for page in LOOKS_PAGES:
            with self.subTest(page=page):
                status, seen = self.looks(page)
                self.assertEqual(status, 0, seen[-500:])
                self.assertIn("  Open Looks with Alt+L", seen)
                self.assertIn("vtium-config ended with status 3.", seen)
                self.assertEqual(os.listdir(self.run_dir), [])

    def test_every_page_that_runs_the_tui_is_listed(self):
        found = sorted(f for f in os.listdir(SECTIONS)
                       if f.endswith(".sh") and re.search(r"^looks_tui\b", read(os.path.join(SECTIONS, f)), re.M))
        self.assertEqual(found, LOOKS_PAGES)


def flat(text):
    """TEXT with each run of spaces and line breaks one space, as a page's
    folded lines read."""
    return " ".join(text.split())


def sgr_blinks(text):
    """Whether TEXT sets SGR 5 or 6, blinking text, in any SGR sequence; the
    5 of an extended color (38;5;N, 48;5;N, 58;5;N) is no blink."""
    for m in re.finditer(r"\x1b\[([0-9;:]*)m", text):
        params = m.group(1).split(";")
        i = 0
        while i < len(params):
            p = params[i]
            if p in ("38", "48", "58"):
                i += 3 if params[i + 1:i + 2] == ["5"] else 5
                continue
            if p in ("5", "6"):
                return True
            i += 1
    return False


class Blink(Case):
    """The pages that blink text name the blink style vtium draws it in, read
    from the config file vtium reads (tools/vt/blink.inc), and the record
    keeps it."""

    def page(self, name, **env):
        return subprocess.run(["bash", os.path.join(SECTIONS, name)], capture_output=True, text=True, timeout=WAIT_BOUND,
                              stdin=subprocess.DEVNULL, env={"PATH": os.environ["PATH"], **env})

    def conf(self, text, mode=0o644):
        path = os.path.join(self.tmp, "vtium.conf")
        if os.path.exists(path):
            os.unlink(path)
        write(path, text, mode)
        return path

    def test_every_page_that_blinks_text_names_the_style(self):
        pages = [f for f in sorted(os.listdir(SECTIONS)) if f.endswith(".sh")]
        blinking = []
        for f in pages:
            p = self.page(f)
            if sgr_blinks(p.stdout):
                blinking.append(f)
                with self.subTest(page=f):
                    self.assertIn("\nBlink: ", p.stdout)
                    self.assertIn('"Blink:" line', read(os.path.join(SECTIONS, f)))
        self.assertEqual(blinking, ["35-blink.sh", "36-rapid-blink.sh"])

    def test_each_style_and_where_it_comes_from(self):
        right = {
            "full": "Blink: full. Right: blinking text disappears in the off phase, about once a second, and comes back.",
            "partial": "Blink: partial. Right: blinking text dims halfway to its background about once a second and "
                       "never disappears.",
            "off": "Blink: off. Right: blinking text stays steady and never changes.",
        }
        for value in ("full", "partial", "off"):
            with self.subTest(value=value):
                # the last blink-text= line wins; comments and a value vtium
                # cannot use are ignored, and spaces around = are dropped
                conf = self.conf(f"# blink-text=nonsense\nblink-text=full\n  blink-text = {value}  # the operator's\n"
                                 "blink-text=sideways\n#blink-text=off\n")
                for f in ("35-blink.sh", "36-rapid-blink.sh"):
                    out = self.page(f, ACCEPT_VTIUM_CONF=conf).stdout
                    self.assertIn(right[value], flat(out))
                    self.assertIn(f"The blink style is blink-text={value} in {conf}.", flat(out))
        missing = os.path.join(self.tmp, "none.conf")
        out = self.page("35-blink.sh", ACCEPT_VTIUM_CONF=missing).stdout
        self.assertIn(right["partial"], flat(out))
        self.assertIn(f"The blink style is vtium's default; {missing} does not exist.", flat(out))
        # a file the user cannot read is said to be one, and the default assumed
        if os.geteuid() != 0:
            conf = self.conf("blink-text=off\n", 0o000)
            out = flat(self.page("35-blink.sh", ACCEPT_VTIUM_CONF=conf).stdout)
            self.assertIn("Blink: partial.", out)
            self.assertIn(f"{conf} cannot be read as you", out)
        # the blink switch off keeps every blinking text steady
        conf = self.conf("blink-text=full\nno-blink\n")
        out = flat(self.page("35-blink.sh", ACCEPT_VTIUM_CONF=conf).stdout)
        self.assertIn("Blink: off.", out)
        self.assertIn(f"The blink style is no-blink in {conf}.", out)
        # vtium's command line wins over the file
        out = flat(self.page("35-blink.sh", ACCEPT_VTIUM_CONF=conf, ACCEPT_BLINK="on",
                             ACCEPT_BLINK_TEXT="off").stdout)
        self.assertIn("Blink: off.", out)
        self.assertIn("The blink style is --blink-text=off on vtium's command line.", out)

    def keys_with(self, default):
        """A copy of the checkout's key table with blink-text's default set to
        DEFAULT, or with none when DEFAULT is None."""
        text = read(KEYS)
        at = text.index('name: "blink-text",')
        line = re.compile(r'default: Default::Text\("[a-z]+"\),')
        m = line.search(text, at)
        new = "" if default is None else f'default: Default::Text("{default}"),'
        path = os.path.join(self.tmp, "keys.rs")
        write(path, text[:m.start()] + new + text[m.end():])
        return path

    def test_the_default_is_the_key_tables(self):
        # The default the pages name is the one the checkout's key table
        # gives vtium, read independently of blink.inc here.
        text = read(KEYS)
        at = text.index('name: "blink-text",')
        table = re.compile(r'default: Default::Text\("([a-z]+)"\)').search(text, at).group(1)
        missing = os.path.join(self.tmp, "none.conf")
        out = flat(self.page("35-blink.sh", ACCEPT_VTIUM_CONF=missing).stdout)
        self.assertIn(f"Blink: {table}.", out)
        self.assertIn("The blink style is vtium's default;", out)
        # a table with another default moves the page with it
        for default in ("full", "off", "partial"):
            with self.subTest(default=default):
                out = flat(self.page("35-blink.sh", ACCEPT_VTIUM_CONF=missing,
                                     ACCEPT_VTIUM_KEYS=self.keys_with(default)).stdout)
                self.assertIn(f"Blink: {default}.", out)
                self.assertIn("The blink style is vtium's default;", out)
        # a table that gives none: the page says it cannot tell
        out = flat(self.page("35-blink.sh", ACCEPT_VTIUM_CONF=missing, ACCEPT_VTIUM_KEYS=self.keys_with(None)).stdout)
        self.assertIn("Blink: unknown.", out)
        self.assertIn("the checkout's key table gives no default for blink-text", out)

    def test_partial_names_the_1_bit_display_and_each_page_fits(self):
        bit = "On a 1-bit display vtium draws partial as full: blinking text hides."
        cases = {"full": "blink-text=full\n", "partial": "blink-text=partial\n", "off": "blink-text=off\n"}
        for value, text in cases.items():
            with self.subTest(value=value):
                conf = self.conf(text)
                out = flat(self.page("35-blink.sh", ACCEPT_VTIUM_CONF=conf).stdout)
                (self.assertIn if value == "partial" else self.assertNotIn)(bit, out)
        # every page that blinks fits its 17 rows and 80 columns with the
        # longest source line, a file that cannot be read
        conf = self.conf("blink-text=off\n", 0o000)
        for f in ("35-blink.sh", "36-rapid-blink.sh"):
            with self.subTest(page=f):
                lines = self.page(f, ACCEPT_VTIUM_CONF=conf).stdout.split("\n")[:-1]
                self.assertLessEqual(len(lines), 17)
                for line in lines:
                    self.assertLessEqual(widest(line), 80, line)

    def test_the_record_keeps_the_style_and_a_compare_names_a_change(self):
        for value in ("full", "partial"):
            conf = self.conf(f"blink-text={value}\n")
            d = self.walk(self.env(ACCEPT_VTIUM_CONF=conf), "one")
            d.wait_for(b"press a key to start the pass")
            d.send(b" ")
            d.wait_for(ASK)
            d.send(b"y")
            d.wait_for(b"q exit")
            d.send(b"q")
            self.assertEqual(d.finish(), 0)
        names = sorted(n for n in os.listdir(self.passes) if n.endswith(".md"))
        self.assertEqual(len(names), 2)
        texts = [read(os.path.join(self.passes, n)) for n in names]
        self.assertIn(f"- blink-text: full (blink-text=full in {conf}); the pages that blink text are judged in it\n",
                      texts[0])
        self.assertIn(f"- blink-text: partial (blink-text=partial in {conf}); the pages that blink text are judged in "
                      "it\n", texts[1])
        p = self.feedback("--compare", *(os.path.join(self.passes, n) for n in names))
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("the blink style differs, so a changed blink page may come from it:\n  A: full (", p.stdout)
        self.assertIn("\n  B: partial (", p.stdout)
        # the same style twice: no such lines
        p = self.feedback("--compare", os.path.join(self.passes, names[1]), os.path.join(self.passes, names[1]))
        self.assertNotIn("blink style differs", p.stdout)


class Frits(Case):
    """A page walked once in each font set its "# frits:" line names."""

    def setUp(self):
        super().setUp()
        for name in os.listdir(self.pages):
            os.unlink(os.path.join(self.pages, name))
        os.mkdir(os.path.join(self.pages, "frits"))
        self.font = os.path.join(self.tmp, "font.ttf")
        write(self.font, "the outline font's bytes\n")
        self.gone = os.path.join(self.tmp, "gone.ttf")
        write(os.path.join(self.pages, "frits", "outline.vtfrit"),
              f"# checks: the outline font\nname=outline\nsource=outline:{self.font}\nsource=builtin:unifont\n")
        write(os.path.join(self.pages, "frits", "absent.vtfrit"),
              f"name=absent\nsource=outline:{self.gone}\n")
        write(os.path.join(self.pages, "frits", "refused.vtfrit"), "name=refused\nsource=builtin:unifont\n")
        write(os.path.join(self.pages, "10-lang.sh"),
              "# look-for: the words\n# wrong-looks-like: anything else\n# frits: outline absent refused\n"
              "printf 'drawn in %s\\n' \"$ACCEPT_FRIT\"\n")
        write(os.path.join(self.pages, "20-plain.sh"),
              "# look-for: plain\n# wrong-looks-like: anything else\nprintf 'page plain\\n'\n")

    def sha(self, path):
        with open(path, "rb") as f:
            return hashlib.sha256(f.read()).hexdigest()

    def test_frits_lists_the_font_sets_of_the_chosen_pages_and_starts_nothing(self):
        # vt.sh asks --frits which font sets to check before it starts vtium:
        # each name of a "# frits:" or "# font-switch:" line once, sorted.
        write(os.path.join(self.pages, "30-switch.sh"),
              "# look-for: big\n# wrong-looks-like: anything else\n# font-switch: large outline\nprintf 'big\\n'\n")
        for only, want in (("", "absent\nlarge\noutline\nrefused\n"), ("20", ""), ("30", "large\noutline\n"),
                           ("10, 20", "absent\noutline\nrefused\n")):
            with self.subTest(only=only):
                p = subprocess.run(["/bin/bash", ACCEPT_SH, "--frits"], env=self.env(ACCEPT_ONLY=only),
                                   stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=WAIT_BOUND)
                self.assertEqual((p.returncode, p.stdout, p.stderr), (0, want, ""))
        self.assertFalse(os.path.exists(self.passes))

    def walk_all(self):
        # vtium's frits directory holds outline and absent, not refused
        d = self.walk(self.env(), frits=("unifont", "outline", "absent"))
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"[1/4] lang @ outline")
        d.wait_for(b"drawn in outline")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(b"[2/4] lang @ absent")
        d.wait_for(b"the font set absent needs files this machine lacks: " + self.gone.encode())
        d.wait_for(b"recorded as skip  any key: next page")
        d.send(b" ")
        d.wait_for(b"[3/4] lang @ refused")
        d.wait_for(b"vtium did not switch to the font set refused: OSC 50 named 'outline'")
        d.wait_for(b"recorded as skip  any key: next page")
        d.send(b" ")
        d.wait_for(b"page plain")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        return d

    def test_each_frit_is_its_own_entry_and_a_missing_or_refused_one_is_a_skip(self):
        d = self.walk_all()
        _, text = self.record()
        self.assertEqual(self.rows(text), [
            ("10-lang@outline", "yes", ""),
            ("10-lang@absent", "skip", "the font set absent needs files this machine lacks: " + self.gone),
            ("10-lang@refused", "skip", "vtium did not switch to the font set refused: OSC 50 named &#39;outline&#39;"
             .replace("&#39;", "'")),
            ("20-plain", "yes", ""),
        ])
        self.assertIn("- font-start: unifont\n", text)
        self.assertIn(f"- frit: outline sha256 {self.sha(os.path.join(self.pages, 'frits', 'outline.vtfrit'))}\n",
                      text)
        self.assertRegex(text, rf"- font: outline {re.escape(self.font)} sha256 {self.sha(self.font)}( package .*)?\n")
        self.assertIn(f"- font: absent {self.gone} missing\n", text)
        # the console's own font comes back for the page that names none
        seen = d.seen
        self.assertIn(b"\x1b]50;unifont\x07", seen[seen.index(b"[3/4]"):seen.index(b"page plain")])

    def test_a_test_case_the_card_leaves_out_is_asked_alone_in_each_of_its_font_sets(self):
        # Each test case that names font sets is drawn alone, its title in
        # the card's heading color and its fixture below, once the walk has
        # switched the console to each font set; its question follows, and
        # the record names it by its id, @ and the font set.
        lone = lone_questions()
        names = sorted({f for _, f in lone})
        for name in names:
            write(os.path.join(self.pages, "frits", f"{name}.vtfrit"), f"name={name}\nsource=builtin:unifont\n")
        heading = {q[0]: q[1] for q in all_questions()}
        d = self.walk(self.env(ACCEPT_NOCARD=None), "card", frits=("unifont", *names), size=(50, 200))
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        for _ in card_questions():
            d.wait_for(ASK)
            d.send(b"y")
        for id, f in lone:
            d.wait_for(f"] {id} @ {f}".encode())
            d.wait_for(ASK)
            screen = d.seen[d.seen.rindex(b"\x1b]50;" + f.encode() + b"\x07"):]
            self.assertRegex(screen, rb"\x1b\[4;1H\x1b\[33m" + re.escape(heading[id].encode()) + rb"\x1b\[m", id)
            self.assertIn(b"test:     \x1b[33m" + heading[id].encode(), screen)
            d.send(b"n")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        _, text = self.record()
        rows = [r[:2] for r in self.rows(text)]
        self.assertEqual(rows[len(card_questions()):], [(f"{id}@{f}", "no") for id, f in lone])

    def test_a_pass_never_resumes_across_a_changed_font_file(self):
        d = self.walk(self.env(), frits=("unifont", "outline"))
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(b"recorded as skip  any key: next page")
        d.send(b"q")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        write(self.font, "the outline font, updated\n")
        d = self.walk(self.env(), frits=("unifont", "outline"))
        d.wait_for(b"press a key to start the pass")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        self.assertNotIn(b"r resume it", d.seen)

    def test_compare_names_the_font_files_that_changed(self):
        self.walk_all()
        first, _ = self.record()
        os.rename(first, os.path.join(self.tmp, "first.md"))
        write(self.font, "the outline font, updated\n")
        self.walk_all()
        p = self.feedback("--compare", os.path.join(self.tmp, "first.md"), self.record()[0])
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("font files that differ, so a changed page may come from a font update:\n", p.stdout)
        self.assertIn(f"  A: outline {self.font} sha256 ", p.stdout)
        self.assertIn(f"  B: outline {self.font} sha256 {self.sha(self.font)}", p.stdout)


def bin_without(where, names, fakes):
    """A directory for PATH that holds every program of this PATH except
    NAMES, as links, and the scripts FAKES ({name: text}): a machine with
    those tools missing or replaced."""
    os.mkdir(where)
    for d in os.environ["PATH"].split(os.pathsep):
        if not os.path.isdir(d):
            continue
        for name in os.listdir(d):
            path = os.path.join(d, name)
            if name in names or name in fakes or os.path.lexists(os.path.join(where, name)):
                continue
            if os.path.isfile(path) and os.access(path, os.X_OK):
                os.symlink(os.path.realpath(path), os.path.join(where, name))
    for name, text in fakes.items():
        write(os.path.join(where, name), text, 0o755)
    return where


# A stand-in pacman: -Qo names the owner of the files ending in .ttf and in
# ter-v16n.psf.gz, as pacman words it. CALLED is the file it logs to.
FAKE_PACMAN = """#!/bin/bash
echo pacman "$@" >>"$CALLED"
[ "$1" = -Qo ] || exit 1
case $2 in
*.ttf) echo "$2 is owned by ttf-dejavu 2.37+18+g9b5d1b2f-7" ;;
*/ter-v16n.psf.gz) echo "$2 is owned by terminus-font 4.49.1-7" ;;
*) echo "error: No package owns $2" >&2; exit 1 ;;
esac
"""

# A stand-in dpkg-query, answering -S and -W as Debian 13's does: a diversion
# line, which names no owner, and a file that two packages share.
FAKE_DPKG_QUERY = """#!/bin/bash
echo dpkg-query "$@" >>"$CALLED"
case $1 in
-S)
	case $2 in
	*.ttf) echo "fonts-dejavu-mono: $2"; echo "diversion by fonts-local from: $2" ;;
	*/Uni2-Terminus16.psf.gz) echo "console-setup-linux, console-setup-mini: $2" ;;
	*) echo "dpkg-query: no path found matching pattern $2" >&2; exit 1 ;;
	esac ;;
-W)
	case $3 in
	fonts-dejavu-mono) printf 2.37-8 ;;
	console-setup-linux) printf 1.240 ;;
	console-setup-mini) printf 1.239 ;;
	*) exit 1 ;;
	esac ;;
*) exit 2 ;;
esac
"""


class Packages(Case):
    """The record names the package that owns each font file, through pacman
    or, where pacman is absent, dpkg-query, and finds a kbd: font in each
    console font folder the font helper searches."""

    def setUp(self):
        super().setUp()
        for name in os.listdir(self.pages):
            os.unlink(os.path.join(self.pages, name))
        os.mkdir(os.path.join(self.pages, "frits"))
        self.root = os.path.join(self.tmp, "root")
        self.font = os.path.join(self.tmp, "DejaVuSansMono.ttf")
        write(self.font, "the outline font's bytes\n")
        # the Unifont file a hex: source names, as the tour's frits name it
        self.hex = os.path.join(self.tmp, "unifont_all-17.0.03.hex")
        write(self.hex, "0041:0000000018242442427E424242420000\n")
        # Terminus in kbd's folder and in Debian's, and Uni2-Terminus16 in
        # Debian's alone
        self.files = {}
        for folder, name in (("usr/share/kbd/consolefonts", "ter-v16n.psf.gz"),
                             ("usr/share/consolefonts", "ter-v16n.psf.gz"),
                             ("usr/share/consolefonts", "Uni2-Terminus16.psf.gz")):
            os.makedirs(os.path.join(self.root, folder), exist_ok=True)
            path = os.path.join(self.root, folder, name)
            write(path, f"{folder}/{name}\n")
            self.files[folder, name] = path
        write(os.path.join(self.pages, "frits", "both.vtfrit"),
              f"name=both\nsource=outline:{self.font}\nsource=kbd:ter-v16n\nsource=kbd:Uni2-Terminus16\n"
              f"source=hex:{self.hex}\ncover=U+0000-U+DFFF\n")
        write(os.path.join(self.pages, "10-lang.sh"),
              "# look-for: the words\n# wrong-looks-like: anything else\n# frits: both\n"
              "printf 'drawn in %s\\n' \"$ACCEPT_FRIT\"\n")
        self.called = os.path.join(self.tmp, "called")

    def font_lines(self, fakes, names=()):
        path = bin_without(os.path.join(self.tmp, "bin"), names, fakes)
        d = self.walk(self.env(PATH=path, ACCEPT_FONT_ROOT=self.root, CALLED=self.called),
                      frits=("unifont", "both"))
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"drawn in both")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        _, text = self.record()
        self.assertEqual(self.rows(text), [("10-lang@both", "yes", "")])
        return [line for line in text.splitlines() if line.startswith("- font: ")]

    def sha(self, path):
        with open(path, "rb") as f:
            return hashlib.sha256(f.read()).hexdigest()

    def test_without_pacman_dpkg_query_names_each_package_and_debians_folder_is_searched(self):
        lines = self.font_lines({"dpkg-query": FAKE_DPKG_QUERY}, names=("pacman",))
        kbd = self.files["usr/share/kbd/consolefonts", "ter-v16n.psf.gz"]
        deb = self.files["usr/share/consolefonts", "Uni2-Terminus16.psf.gz"]
        self.assertEqual(lines, [
            f"- font: both {self.font} sha256 {self.sha(self.font)} package fonts-dejavu-mono 2.37-8",
            f"- font: both {kbd} sha256 {self.sha(kbd)}",
            f"- font: both {deb} sha256 {self.sha(deb)} package console-setup-linux 1.240, console-setup-mini 1.239",
            f"- font: both {self.hex} sha256 {self.sha(self.hex)}",
        ])

    def test_with_pacman_the_record_is_pacmans_and_dpkg_query_is_never_asked(self):
        lines = self.font_lines({"pacman": FAKE_PACMAN, "dpkg-query": FAKE_DPKG_QUERY})
        kbd = self.files["usr/share/kbd/consolefonts", "ter-v16n.psf.gz"]
        deb = self.files["usr/share/consolefonts", "Uni2-Terminus16.psf.gz"]
        self.assertEqual(lines, [
            f"- font: both {self.font} sha256 {self.sha(self.font)} package ttf-dejavu 2.37+18+g9b5d1b2f-7",
            f"- font: both {kbd} sha256 {self.sha(kbd)} package terminus-font 4.49.1-7",
            f"- font: both {deb} sha256 {self.sha(deb)}",
            f"- font: both {self.hex} sha256 {self.sha(self.hex)}",
        ])
        self.assertNotIn("dpkg-query", read(self.called))

    def test_with_neither_tool_the_record_names_no_package(self):
        lines = self.font_lines({}, names=("pacman", "dpkg-query"))
        self.assertEqual([line.split(" sha256 ")[1].split(" ", 1)[1:] for line in lines], [[], [], [], []])


class Languages(Case):
    """The language pages and their text."""

    def test_every_language_page_names_a_language_of_the_text_and_both_frits(self):
        codes = [l[0] for l in LANGUAGES]
        pages = [f for f in sorted(os.listdir(SECTIONS))
                 if f.endswith(".sh") and "language_page" in read(os.path.join(SECTIONS, f))]
        self.assertEqual(len(pages), 13)
        for f in pages:
            text = read(os.path.join(SECTIONS, f))
            code = re.search(r"^language_page (\S+)$", text, re.M).group(1)
            self.assertIn(code, codes)
            self.assertIn("# frits: acceptance-outline acceptance-bitmap\n", text)
        for frit in ("acceptance-outline", "acceptance-bitmap"):
            self.assertTrue(os.path.isfile(os.path.join(SECTIONS, "frits", frit + ".vtfrit")))

    def test_the_text_is_whole_and_each_excerpt_is_in_its_sentence(self):
        by = {l[0]: l for l in LANGUAGES}
        for code, fields in by.items():
            with self.subTest(language=code):
                self.assertEqual(len(fields), 6)
                if code not in ("vietnamese-marks", "emoji"):
                    self.assertIn(unicodedata.normalize("NFC", fields[3]), unicodedata.normalize("NFC", fields[2]))
        self.assertEqual(by["vietnamese-marks"][2], unicodedata.normalize("NFD", by["vietnamese"][2]))
        self.assertNotEqual(by["vietnamese-marks"][2], by["vietnamese"][2])
        self.assertEqual(by["english"][2], "All human beings are born free and equal in dignity and rights.")

    def test_a_language_page_shows_every_style_and_marks_none_as_not_drawn(self):
        p = subprocess.run(["bash", os.path.join(SECTIONS, "84-greek.sh")], capture_output=True, timeout=WAIT_BOUND,
                           stdin=subprocess.DEVNULL,
                           env={"PATH": os.environ["PATH"], "ACCEPT_FRIT": "acceptance-bitmap", "ACCEPT_TOP": "3"})
        self.assertEqual(p.returncode, 0, p.stderr)
        out = p.stdout.decode()
        for sgr in ("0", "1", "3", "1;3", "2", "7", "4", "4:2", "4:3", "4:4", "4:5", "4;58:5:196", "9", "53", "73", "74"):
            self.assertIn(f"\x1b[{sgr}mελεύθεροι και ίσοι\x1b[0m", out)
        # vtium draws every style the page shows: overline and SGR 73 and
        # 74 among them, so no style is marked as one it does not draw.
        self.assertNotIn("not drawn yet", out)
        self.assertNotIn("*", out)
        self.assertIn("Font acceptance-bitmap: whole-multiple bitmaps; marks placed by vtium's rules", out)


class Hardware(Case):
    """What a pass records of the machine it ran on."""

    HARDWARE = ("- machine: Example Boards EB-1 2.0\n"
                "- kernel: 7.2.14-test\n"
                "- gpu: card0 driver amdgpu, 0x1002:0x744c at 0000:03:00.0\n"
                "- display: DP-1, runs at its preferred mode 3840x2160, EDID make DEL product 0xA0F1 model DELL U2723QE\n"
                "- text-area: 640x400 pixels, as vtium reports it (XTWINOPS 14)\n")

    def one_pass(self, quit=False, **env):
        d = self.walk(self.env(**env), "one", "two")
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(ASK)
        d.send(b"q" if quit else b"y")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)

    def test_a_pass_names_its_hardware_and_says_it_is_evidence_about_it_only(self):
        self.one_pass()
        _, text = self.record()
        self.assertIn(self.HARDWARE, text)
        self.assertRegex(text, r"- hardware: [0-9a-f]{64}; this pass is evidence about the hardware above only\n")

    def display_line(self, **env):
        """The record's display line, from a pass run with ENV."""
        for n in os.listdir(self.passes) if os.path.isdir(self.passes) else ():
            os.remove(os.path.join(self.passes, n))
        self.one_pass(**env)
        _, text = self.record()
        return [l for l in text.splitlines() if l.startswith("- display: ")]

    def test_a_pass_names_the_mode_each_display_runs_at_and_where_it_comes_from(self):
        # run-vt.sh gives the pass the display-mode lines vtium is given and
        # where they come from. The display runs at the line that matches
        # it best, as vtium picks: one naming the card and the connector,
        # then one naming the connector, then one naming neither.
        edid = "EDID make DEL product 0xA0F1 model DELL U2723QE"
        machine = "the machine's vtium.conf, /etc/vtium/vtium.conf"
        for modes, line in (
                ("mode=[DP-1]1920x1080@60",
                 f"runs at 1920x1080@60 from {machine} (mode=[DP-1]1920x1080@60), preferred mode 3840x2160"),
                ("mode=1920x1080 mode=[HDMI-A-1]1280x720 mode=[DP-1]1920x1080@60 "
                 "mode=pci-0000:03:00.0[DP-1]3840x2160@30 mode=pci-0000:04:00.0[DP-1]1920x1080",
                 f"runs at 3840x2160@30 from {machine} (mode=pci-0000:03:00.0[DP-1]3840x2160@30), "
                 "preferred mode 3840x2160"),
                ("mode=[HDMI-A-1]1280x720", "runs at its preferred mode 3840x2160"),
                ("mode=[DP-1]1234x567",
                 f"runs at its preferred mode 3840x2160, since it offers no 1234x567 for {machine} "
                 "(mode=[DP-1]1234x567)"),
                ("use-original-mode",
                 f"keeps the mode the console showed, from {machine} (use-original-mode), preferred mode 3840x2160"),
                ("use-original-mode no-use-original-mode", "runs at its preferred mode 3840x2160"),
                # a mode line turns use-original-mode off
                ("use-original-mode mode=1920x1080",
                 f"runs at 1920x1080 from {machine} (mode=1920x1080), preferred mode 3840x2160")):
            with self.subTest(modes=modes):
                self.assertEqual(self.display_line(ACCEPT_MODES=modes, ACCEPT_MODE_FROM=machine),
                                 [f"- display: DP-1, {line}, {edid}"])
        # No line: the preferred mode.
        self.assertEqual(self.display_line(ACCEPT_MODES="", ACCEPT_MODE_FROM=""),
                         [f"- display: DP-1, runs at its preferred mode 3840x2160, {edid}"])
        # A pass started by hand, in a login or a shell, reads the lines of
        # the vtium.conf ACCEPT_VTIUM_CONF names.
        conf = os.path.join(self.tmp, "vtium.conf")
        write(conf, "font-size=34\nmode = [DP-1]1920x1080  # the desk\n[look big]\nmode=640x480\n")
        self.assertEqual(self.display_line(ACCEPT_VTIUM_CONF=conf, ACCEPT_MODES=None, ACCEPT_MODE_FROM=None),
                         [f"- display: DP-1, runs at 1920x1080 from {conf} (mode=[DP-1]1920x1080), "
                          f"preferred mode 3840x2160, {edid}"])

    def test_a_pass_never_resumes_on_other_hardware(self):
        self.one_pass(quit=True)
        self.machine(kernel="7.3.0-test")
        d = self.walk(self.env(), "one", "two")
        d.wait_for(b"press a key to start the pass")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        self.assertNotIn(b"r resume it", d.seen)

    def test_compare_warns_when_two_passes_ran_on_different_hardware(self):
        self.one_pass()
        first, _ = self.record()
        os.rename(first, os.path.join(self.tmp, "first.md"))
        self.machine(kernel="7.3.0-test")
        self.one_pass()
        p = self.feedback("--compare", os.path.join(self.tmp, "first.md"), self.record()[0])
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("\nWARNING: the two passes ran on different hardware, and each is evidence about its own only:\n"
                      "  A: kernel: 7.2.14-test\n  B: kernel: 7.3.0-test\n", p.stdout)
        # the same hardware twice: no warning
        self.one_pass()
        newest = sorted(n for n in os.listdir(self.passes) if n.endswith(".md"))
        p = self.feedback("--compare", *[os.path.join(self.passes, n) for n in newest[-2:]])
        self.assertNotIn("WARNING", p.stdout)


ADR_1501 = [os.path.join(ROOT, "docs", "architecture", "project", n)
            for n in os.listdir(os.path.join(ROOT, "docs", "architecture", "project"))
            if n.startswith("ADR-1501-") and n.endswith(".md")][0]


def decision(n):
    """The text of ADR-1501's decision Dn, from its heading to the next."""
    text = read(ADR_1501)
    return re.search(rf"^### D{n}:.*?(?=^### |^## )", text, re.M | re.S).group(0)


class Record(Case):
    """ADR-1501 names the pages and the font sets the walk has."""

    def test_the_records_page_table_names_every_page(self):
        # D2's table names each page in its first column: one page, several
        # separated by commas, or a range "A to B" in file name order.
        stems = sorted(f[:-3] for f in os.listdir(SECTIONS) if f.endswith(".sh"))
        named = []
        for line in decision(2).splitlines():
            m = re.match(r"^\| ([0-9][^|]*?) \|", line)
            if not m:
                continue
            for part in m.group(1).split(", "):
                ends = part.split(" to ")
                self.assertTrue(all(e in stems for e in ends), f"the record names no such page: {part}")
                named += stems[stems.index(ends[0]):stems.index(ends[-1]) + 1]
        self.assertEqual(sorted(set(stems) - set(named)), [], "pages the record's table does not name")
        self.assertEqual(len(named), len(set(named)), "a page named twice")

    def test_the_records_font_sets_are_the_ones_the_walk_loads(self):
        # D6's list, one "- `name`: ..." line for each font set, names every
        # frit in sections/frits, and every frit a page loads, with
        # "# frits:" or "# font-switch:", is one of them.
        frits = sorted(f[:-7] for f in os.listdir(os.path.join(SECTIONS, "frits")) if f.endswith(".vtfrit"))
        listed = sorted(re.findall(r"^- `([a-z0-9-]+)`: ", decision(6), re.M))
        self.assertEqual(listed, frits, "D6's list of font sets")
        for f in os.listdir(SECTIONS):
            if f.endswith(".sh"):
                for key in ("frits", "font-switch"):
                    for line in re.findall(rf"^# {key}: (.*)$", read(os.path.join(SECTIONS, f)), re.M):
                        for name in line.split():
                            self.assertIn(name, frits, f"{f} loads a font set the walk does not have")

    def test_no_page_of_its_own_duplicates_a_card_test(self):
        # The card holds every still test (ADR-1517 D1), and the test
        # repository the checks of each page card.map names: such a page has
        # left sections, or is retired there, which the walk leaves out of a
        # full pass. Each test case the map names exists, named with @ and a
        # font set exactly when the walk asks it in one, and a page walked in
        # a font set names its test cases in that font set. A page walked in
        # no font set may name a test case the walk asks in one, as 95-sixel
        # names pictures/sixel@acceptance-bitmap. No page of its own is named
        # as a test case is.
        questions = all_questions()
        ids = [q[0] for q in questions]
        sets = {q[0]: q[4].split(",") if q[4] else [] for q in questions}
        pages = sorted(f[:-3] for f in os.listdir(SECTIONS) if f.endswith(".sh"))
        mapped = card_map()
        self.assertEqual(len({page for page, _ in mapped}), len(mapped), "a page the map names twice")
        retired = set()
        for page, tests in mapped:
            with self.subTest(page=page):
                name, _, frit = page.partition("@")
                if name in pages:
                    retired.add(name)
                self.assertTrue(tests)
                for t in tests:
                    id, _, in_set = t.partition("@")
                    self.assertIn(id, ids, "the map names a test case the repository does not have")
                    if frit:
                        self.assertEqual(in_set, frit, "a test case in another font set than its page")
                    self.assertEqual(bool(in_set), bool(sets[id]), "a font set for a test case on the card")
                    if in_set:
                        self.assertIn(in_set, sets[id])
        p = subprocess.run(["/bin/bash", ACCEPT_SH, "--check"], env={"PATH": os.environ["PATH"], "HOME": self.tmp},
                           stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=WAIT_BOUND)
        self.assertEqual(p.returncode, 0, p.stderr)
        walked = p.stdout.split()
        self.assertEqual(walked, ["card"] + [page for page in pages if page not in retired])
        for page in pages:
            with self.subTest(page=page):
                name = page.split("-", 1)[1]
                self.assertNotIn(page, ids)
                if page not in retired:
                    self.assertNotIn(name, [i.split("/", 1)[1] for i in ids], "a page named as a test case is")

    def test_the_test_cases_the_card_leaves_out_are_asked_in_the_walks_font_sets(self):
        # A test case that narrows its configurations names font sets of
        # the walk, each a frit in sections/frits, and the walk's --frits
        # lists them, so vt.sh checks their fonts before it starts vtium.
        frits = sorted(f[:-7] for f in os.listdir(os.path.join(SECTIONS, "frits")) if f.endswith(".vtfrit"))
        lone = lone_questions()
        self.assertGreater(len(lone), 0)
        for id, f in lone:
            self.assertIn(f, frits, id)
        p = subprocess.run(["/bin/bash", ACCEPT_SH, "--frits", "card"],
                           env={"PATH": os.environ["PATH"], "HOME": self.tmp, "ACCEPT_SPECIMENS": SPECIMENS},
                           stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=WAIT_BOUND)
        self.assertEqual((p.returncode, p.stderr), (0, ""))
        self.assertEqual(p.stdout.split(), sorted({f for _, f in lone}))

    def test_no_page_says_vtium_does_not_draw_a_style(self):
        for f in sorted(os.listdir(SECTIONS)):
            if not f.endswith(".sh"):
                continue
            with self.subTest(page=f):
                p = subprocess.run(["bash", os.path.join(SECTIONS, f)], capture_output=True, timeout=WAIT_BOUND,
                                   stdin=subprocess.DEVNULL, env={"PATH": os.environ["PATH"], "ACCEPT_TOP": "3"})
                self.assertNotIn(b"not drawn yet", p.stdout)
        self.assertNotIn("not drawn yet", read(os.path.join(SECTIONS, "common.inc")))


class RenderPath(Case):
    """The render path a pass judges, GPU or CPU (ADR-1501 D3, D5)."""

    def one_pass(self, quit=False, **env):
        d = self.walk(self.env(**env), "one", "two")
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(ASK)
        d.send(b"q" if quit else b"y")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        return d

    def test_a_pass_names_its_render_path(self):
        self.one_pass(ACCEPT_RENDER_PATH="gpu")
        path, text = self.record()
        self.assertIn("- render-path: gpu, vtium run with --hwaccel\n", text)
        os.unlink(path)
        self.one_pass(ACCEPT_RENDER_PATH="cpu")
        path, text = self.record()
        self.assertIn("- render-path: cpu, vtium run with --no-hwaccel\n", text)
        os.unlink(path)
        # a pass run by hand names none
        d = self.one_pass()
        _, text = self.record()
        self.assertIn("- render-path: not given\n", text)
        self.assertIn(b"render path", d.seen)

    def test_a_pass_never_resumes_on_the_other_render_path(self):
        self.one_pass(quit=True, ACCEPT_RENDER_PATH="cpu")
        d = self.walk(self.env(ACCEPT_RENDER_PATH="gpu"), "one", "two")
        d.wait_for(b"press a key to start the pass")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        self.assertNotIn(b"r resume it", d.seen)
        d = self.walk(self.env(ACCEPT_RENDER_PATH="cpu"), "one", "two")
        d.wait_for(b"r resume it")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)

    def test_compare_names_a_changed_render_path(self):
        self.one_pass(ACCEPT_RENDER_PATH="cpu")
        first, _ = self.record()
        os.rename(first, os.path.join(self.tmp, "first.md"))
        self.one_pass(ACCEPT_RENDER_PATH="gpu")
        p = self.feedback("--compare", os.path.join(self.tmp, "first.md"), self.record()[0])
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("\nthe render path differs, so a changed page may come from it:\n"
                      "  A: cpu, vtium run with --no-hwaccel\n  B: gpu, vtium run with --hwaccel\n", p.stdout)


class Vtlook(Case):
    """A pass with a vtlook, which make vt-accept LOOK=NAME runs (ADR-1304 D4, D5)."""

    LINE = "- vtlook: crt, which the pass's vtium.conf names: vtlook = crt\n"

    def one_pass(self, quit=False, **env):
        return RenderPath.one_pass(self, quit, **env)

    def test_the_record_names_the_vtlook_the_pass_ran_with(self):
        d = self.one_pass(ACCEPT_LOOK="crt", ACCEPT_RENDER_PATH="gpu")
        path, text = self.record()
        self.assertIn("- render-path: gpu, vtium run with --hwaccel\n" + self.LINE, text)
        self.assertIn(b"render path gpu, vtlook crt", d.seen)
        self.assertEqual(self.feedback("--tsv", path).stdout.count("#vtlook\tcrt, "), 1)
        os.unlink(path)
        # a pass with no vtlook writes the record it always wrote
        d = self.one_pass(ACCEPT_RENDER_PATH="gpu")
        _, text = self.record()
        self.assertNotIn("vtlook", text)
        self.assertNotIn(b"vtlook", d.seen)

    def test_the_pages_get_the_vtlook(self):
        write(os.path.join(self.pages, "50-look.sh"),
              "# look-for: the look\n# wrong-looks-like: none\nprintf 'look is [%s]\\n' \"$ACCEPT_LOOK\"\n")
        d = self.walk(self.env(ACCEPT_LOOK="crt", ACCEPT_NOPROMPT="1"), "look")
        d.wait_for(b"press a key")
        d.send(b"q")
        d.finish()
        self.assertIn(b"look is [crt]", d.seen)

    def test_a_name_vtium_would_not_take_is_refused(self):
        for name in ("../crt", "crt amber", "a" * 65, "crt\n"):
            with self.subTest(name=name):
                p = subprocess.run(["bash", ACCEPT_SH, "--check"], env=self.env(ACCEPT_LOOK=name),
                                   capture_output=True, text=True, timeout=WAIT_BOUND)
                self.assertEqual(p.returncode, 2, p.stdout)
                self.assertIn("ACCEPT_LOOK names a vtlook", p.stderr)

    def test_a_pass_never_resumes_a_pass_of_another_vtlook(self):
        # a pass with crt, quit part way, is resumed by crt alone: neither a
        # pass with another vtlook nor one with none takes it up
        self.one_pass(quit=True, ACCEPT_LOOK="crt", ACCEPT_RENDER_PATH="gpu")
        for other in ({"ACCEPT_LOOK": "amber"}, {}):
            with self.subTest(other=other):
                d = self.walk(self.env(ACCEPT_RENDER_PATH="gpu", **other), "one", "two")
                d.wait_for(b"press a key to start the pass")
                d.send(b"q")
                self.assertEqual(d.finish(), 0)
                self.assertNotIn(b"r resume it", d.seen)
        d = self.walk(self.env(ACCEPT_LOOK="crt", ACCEPT_RENDER_PATH="gpu"), "one", "two")
        d.wait_for(b"r resume it")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        # and a pass with crt does not take up a pass that had none
        for f in os.listdir(self.passes):
            os.unlink(os.path.join(self.passes, f))
        self.one_pass(quit=True, ACCEPT_RENDER_PATH="gpu")
        d = self.walk(self.env(ACCEPT_LOOK="crt", ACCEPT_RENDER_PATH="gpu"), "one", "two")
        d.wait_for(b"press a key to start the pass")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        self.assertNotIn(b"r resume it", d.seen)

    def test_compare_names_a_changed_vtlook(self):
        self.one_pass(ACCEPT_RENDER_PATH="gpu")
        first, _ = self.record()
        os.rename(first, os.path.join(self.tmp, "first.md"))
        self.one_pass(ACCEPT_LOOK="crt", ACCEPT_RENDER_PATH="gpu")
        p = self.feedback("--compare", os.path.join(self.tmp, "first.md"), self.record()[0])
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("\nthe vtlook differs, so a changed page may come from it:\n"
                      "  A: (none)\n  B: crt, which the pass's vtium.conf names: vtlook = crt\n", p.stdout)
        self.assertNotIn("render path differs", p.stdout)

    def test_save_names_the_vtlook_after_the_render_path(self):
        d = self.walk(self.env(label="vtium dev build v0.1.0-alpha.7-3-gabc1234", ACCEPT_LOOK="crt",
                               ACCEPT_RENDER_PATH="gpu"), "one")
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        _, text = self.record()
        into = os.path.join(self.tmp, "acceptance")
        p = self.feedback("--save", "--into", into)
        self.assertEqual(p.returncode, 0, p.stderr)
        started = re.search(r"^- started: (\d{4}-\d{2}-\d{2})T", text, re.M).group(1)
        self.assertEqual(p.stdout, os.path.join(into, f"{started}-v0.1.0-alpha.7-3-gabc1234-gpu-crt.md") + "\n")


VTLOOK_PAGE = os.path.join(SECTIONS, "63-vtlook.sh")
VTLOOKS = ("", "default", "crt", "crt-afterglow", "sharpen", "amber", "green", "white", "protanopia",
           "deuteranopia", "tritanopia", "night", "high-contrast", "dim", "x" * 64)


class VtlookPage(Case):
    """The page that judges a vtlook by eye, 63-vtlook."""

    def page(self, look, path):
        p = subprocess.run(["bash", VTLOOK_PAGE], capture_output=True, timeout=WAIT_BOUND, stdin=subprocess.DEVNULL,
                           env={"PATH": os.environ["PATH"], "ACCEPT_LOOK": look, "ACCEPT_RENDER_PATH": path})
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(p.stderr, b"")
        return p.stdout.decode()

    def test_the_page_names_the_vtlook_and_says_what_to_look_for(self):
        out = self.page("crt", "gpu")
        self.assertTrue(out.startswith("vtlook crt on the GPU path, which the pass's vtium.conf names.\n"), out)
        look_for = re.search(r"^Look for: (.*?)\n┌", out, re.M | re.S).group(1).replace("\n", "")
        for words in ("scanlines", "bowed", "glow", "stripes"):
            self.assertIn(words, look_for)
        # the CPU path draws scanlines and mask, and says it skips the rest
        look_for = re.search(r"^Look for: (.*?)\n┌", self.page("crt", "cpu"), re.M | re.S).group(1)
        self.assertIn("skips curvature and glow", look_for.replace("\n", ""))
        # an animated look says what moves
        look_for = re.search(r"^Look for: (.*?)\n┌", self.page("crt-afterglow", "gpu"), re.M | re.S).group(1)
        self.assertIn("trail", look_for)
        # with no vtlook, the card shows plain
        out = self.page("", "gpu")
        self.assertTrue(out.startswith("No vtlook on the GPU path: the pass's vtium.conf names none.\n"), out)
        self.assertIn("no effect", out)

    def test_every_vtlook_and_path_fits_the_pages_17_rows(self):
        for look in VTLOOKS:
            for path in ("gpu", "cpu", ""):
                with self.subTest(look=look, path=path):
                    lines = self.page(look, path).split("\n")[:-1]
                    self.assertLessEqual(sum(max(1, -(-widest(l) // 80)) for l in lines), 17)
                    for line in lines:
                        self.assertLessEqual(widest(line), 80, line)

    def test_the_block_moves_along_its_track(self):
        out = self.page("crt-afterglow", "gpu")
        # 4 rows up to the track, the block at column 10, then one column
        # at a time to 37, then back down
        self.assertIn("\x1b[4A\x1b[10G██\x1b[10G·\x1b[11G██", out)
        self.assertIn("\x1b[36G·\x1b[37G██\x1b[4B\r", out)
        self.assertNotIn("\x1b[37G·", out)

    def test_a_build_without_pictures_draws_the_picture_in_cells(self):
        out = self.page("crt", "gpu")
        self.assertIn("Picture, in cells, since this build shows no pictures", out)
        self.assertIn("███████████", out)
        self.assertNotIn("\x1b_G", out)

    def test_a_build_with_pictures_gets_the_picture_at_the_panels_pixels(self):
        # with a cell 10 pixels wide and 20 tall, the panel of 31 by 9 cells
        # is 310 by 180 pixels, sent as raw RGB at that size
        answers = [(KITTY_QUERY, b"\x1b_Gi=31;OK\x1b\\" + DA1_PICTURES), (b"\x1b[c", DA1_PICTURES),
                   (b"\x1b[16t", b"\x1b[6;20;10t")]
        status, seen = responder_run(VTLOOK_PAGE, answers)
        self.assertEqual(status, 0, seen[-500:])
        self.assertIn(b"\x1b[10A\x1b[47G\x1b_Ga=T,i=63,q=2,C=1,f=24,s=310,v=180,m=1;", seen)
        chunks = re.findall(rb"\x1b_G(?:a=T[^;]*|m=[01]);([A-Za-z0-9+/=]*)\x1b\\", seen)
        self.assertEqual(seen.count(b"\x1b_Gm=0;"), 1)
        raw = base64.b64decode(b"".join(chunks))
        self.assertEqual(len(raw), 310 * 180 * 3)
        px = lambda x, y: raw[(y * 310 + x) * 3:(y * 310 + x) * 3 + 3]
        # a grid line, the black between lines, the disc's middle, and the
        # ramp's two ends
        self.assertEqual(px(16, 5), b"\xff\xff\xff")
        self.assertEqual(px(8, 5), b"\x00\x00\x00")
        self.assertEqual(px(155, 79), b"\xff\xff\xff")
        self.assertEqual(px(0, 179), b"\x00\x00\x00")
        self.assertEqual(px(309, 179), b"\xff\xff\xff")
        self.assertIn(b"Picture: a grid of lines one pixel wide", seen)
        rows, cols = extent(seen.decode(errors="replace"), top=3, cell=(10, 20))
        self.assertLessEqual(rows, 3 + 17 - 1)
        self.assertLessEqual(cols, 80)


class Save(Case):
    """feedback.sh --save puts a pass where the batch commits it (ADR-1501 D8)."""

    def one_pass(self, label="vtium dev build v0.1.0-alpha.7-3-gabc1234", **env):
        d = self.walk(self.env(label=label, **env), "one")
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        return self.record()

    def test_save_writes_the_pass_under_its_committed_name(self):
        path, text = self.one_pass(ACCEPT_RENDER_PATH="gpu")
        into = os.path.join(self.tmp, "acceptance")
        p = self.feedback("--save", "--into", into)
        self.assertEqual(p.returncode, 0, p.stderr)
        started = re.search(r"^- started: (\d{4}-\d{2}-\d{2})T", text, re.M).group(1)
        want = os.path.join(into, f"{started}-v0.1.0-alpha.7-3-gabc1234-gpu.md")
        self.assertEqual(p.stdout, want + "\n")
        self.assertEqual(read(want), text)
        # never over a pass already saved
        p = self.feedback("--save", "--into", into, path)
        self.assertEqual(p.returncode, 2)
        self.assertIn("already holds", p.stderr)

    def test_save_by_default_writes_into_the_checkouts_docs_acceptance(self):
        self.one_pass(ACCEPT_RENDER_PATH="cpu")
        p = subprocess.run(["bash", FEEDBACK_SH, "--save", "--dry-run"], env=self.env(), capture_output=True,
                           text=True, timeout=WAIT_BOUND)
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertTrue(p.stdout.startswith(os.path.join(ROOT, "docs", "acceptance") + "/"), p.stdout)
        self.assertTrue(p.stdout.endswith("-v0.1.0-alpha.7-3-gabc1234-cpu.md\n"), p.stdout)
        self.assertFalse(os.path.exists(p.stdout.strip()))

    def test_save_refuses_a_pass_not_of_a_review_runs_build(self):
        self.one_pass(label="foot 1.21", ACCEPT_RENDER_PATH="cpu")
        p = self.feedback("--save", "--into", os.path.join(self.tmp, "acceptance"))
        self.assertEqual(p.returncode, 2)
        self.assertIn("is not a pass of a review run's build", p.stderr)
        os.unlink(self.record()[0])
        self.one_pass()
        p = self.feedback("--save", "--into", os.path.join(self.tmp, "acceptance"))
        self.assertEqual(p.returncode, 2)
        self.assertIn("names no render path", p.stderr)


class FontSwitch(Case):
    """A page that switches the console's font set itself, as the reflow
    page does, with its "# font-switch:" line."""

    def setUp(self):
        super().setUp()
        for name in os.listdir(self.pages):
            os.unlink(os.path.join(self.pages, name))
        os.mkdir(os.path.join(self.pages, "frits"))
        self.font = os.path.join(self.tmp, "large.psf")
        write(self.font, "the large font's bytes\n")
        write(os.path.join(self.pages, "frits", "large.vtfrit"), f"name=large\nsource=file:{self.font}\n")
        write(os.path.join(self.pages, "10-switch.sh"),
              "# look-for: the words\n# wrong-looks-like: anything else\n# font-switch: large\n"
              "printf 'switching\\n\\033]50;large\\a'\n")
        write(os.path.join(self.pages, "20-plain.sh"),
              "# look-for: plain\n# wrong-looks-like: anything else\nprintf 'page plain\\n'\n")

    def test_the_walk_puts_its_font_back_and_records_the_font_sets_files(self):
        d = self.walk(self.env(), frits=("unifont", "large"))
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"switching")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(b"page plain")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        seen = d.seen
        self.assertIn(b"\x1b]50;unifont\x07", seen[seen.index(b"switching"):seen.index(b"page plain")])
        _, text = self.record()
        self.assertIn(f"- font: large {self.font} sha256 ", text)

    def test_a_missing_font_file_makes_the_page_a_skip(self):
        os.unlink(self.font)
        d = self.walk(self.env(), "switch", frits=("unifont", "large"))
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"the font set large needs files this machine lacks: " + self.font.encode())
        d.wait_for(b"recorded as skip  any key: next page")
        d.send(b" ")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        self.assertNotIn(b"switching", d.seen)

    def test_a_font_vtium_refuses_to_switch_back_to_makes_the_next_page_a_skip(self):
        # vtium starts in the font vconsole.conf names, ter-124n, and names
        # it so; OSC 50 takes only a frit or a built-in, so the switch back
        # is refused and the console stays in large
        d = self.walk(self.env(), frits=("unifont", "large"), font="ter-124n")
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"switching")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(b"vtium did not switch back to the font it started in, ter-124n: OSC 50 named 'large'")
        d.wait_for(b"recorded as skip  any key: next page")
        d.send(b" ")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        self.assertNotIn(b"page plain", d.seen)
        _, text = self.record()
        self.assertIn("- font-start: ter-124n\n", text)
        self.assertEqual(self.rows(text), [
            ("10-switch", "yes", ""),
            ("20-plain", "skip", "vtium did not switch back to the font it started in, ter-124n: OSC 50 named 'large'"),
        ])


    def test_in_a_review_run_a_font_vtium_refuses_to_switch_back_to_is_a_regression(self):
        # A review run stages the frits, so vtium should switch to each: the
        # refusal is a no, not a skip.
        conf = os.path.join(self.tmp, "vtium.conf")
        write(conf, "version = 1\n")
        d = self.walk(self.env(ACCEPT_VTIUM_CONF=conf), frits=("unifont", "large"), font="ter-124n")
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"switching")
        d.wait_for(ASK)
        d.send(b"y")
        d.wait_for(b"vtium did not switch back to the font it started in, ter-124n: OSC 50 named 'large'")
        d.wait_for(b"recorded as no, a regression  any key: next page")
        d.send(b" ")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        _, text = self.record()
        self.assertEqual(self.rows(text)[1], (
            "20-plain", "no",
            "regression: vtium did not switch back to the font it started in, ter-124n: OSC 50 named 'large'"))

    def test_in_a_review_run_a_missing_font_file_stays_a_skip(self):
        # The machine lacks the file; neither the run nor vtium provides it.
        os.unlink(self.font)
        conf = os.path.join(self.tmp, "vtium.conf")
        write(conf, "version = 1\n")
        d = self.walk(self.env(ACCEPT_VTIUM_CONF=conf), "switch", frits=("unifont", "large"))
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"recorded as skip  any key: next page")
        d.send(b" ")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)


class Skips(Case):
    """A page that ends with common.inc's cannot_show: its reason reaches the
    record."""

    def setUp(self):
        super().setUp()
        for name in os.listdir(self.pages):
            os.unlink(os.path.join(self.pages, name))
        write(os.path.join(self.pages, "10-why.sh"),
              "# look-for: the words\n# wrong-looks-like: anything else\n"
              f". {os.path.join(SECTIONS, 'common.inc')}\n"
              "cannot_show \"The terminal does not say 'why' here.\"\n")

    def test_a_pages_own_reason_for_a_skip_is_recorded(self):
        d = self.walk(self.env())
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"recorded as skip  any key: next page")
        d.send(b" ")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        _, text = self.record()
        self.assertEqual(self.rows(text), [("10-why", "skip", "The terminal does not say 'why' here.")])

    def test_a_page_a_review_run_should_show_is_a_regression_counted_with_the_no_answers(self):
        # A page that ends with common.inc's regression in a review run
        # (ACCEPT_VTIUM_CONF names the run's vtium.conf) is recorded as no at
        # once, its comment the reason after "regression: ", and the record's
        # list and the summary count it with the no answers. The skip stays a
        # skip, and a typed no counts as a no.
        write(os.path.join(self.pages, "20-staged.sh"),
              "# look-for: the TUI\n# wrong-looks-like: anything else\n"
              f". {os.path.join(SECTIONS, 'common.inc')}\n"
              "regression \"The review run did not stage vtium-config in /run/vtium-vt.\"\n")
        write(os.path.join(self.pages, "30-plain.sh"),
              "# look-for: plain\n# wrong-looks-like: anything else\nprintf 'page plain\\n'\n")
        conf = os.path.join(self.tmp, "vtium.conf")
        write(conf, "version = 1\n")
        d = self.walk(self.env(ACCEPT_VTIUM_CONF=conf))
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"recorded as skip  any key: next page")
        d.send(b" ")
        d.wait_for(b"A review run should show this page, and it cannot.")
        d.wait_for(b"recorded as no, a regression  any key: next page")
        d.send(b" ")
        d.wait_for(b"page plain")
        d.wait_for(ASK)
        d.send(b"n")
        d.wait_for(b"q exit")
        self.assertIn(b"no: 2, 1 of them regressions", d.seen)
        self.assertIn(b"skip: 1", d.seen)
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        _, text = self.record()
        self.assertEqual(self.rows(text), [
            ("10-why", "skip", "The terminal does not say 'why' here."),
            ("20-staged", "no", "regression: The review run did not stage vtium-config in /run/vtium-vt."),
            ("30-plain", "no", ""),
        ])
        self.assertIn("- answered: 3 of 3\n- no: 2, 1 of them regressions: pages a review run should show and "
                      "that could not show\n- skip: 1\n", text)
        # feedback.sh lists the no answers and marks the regression.
        p = self.feedback()
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("\nno\n  20-staged (regression)\n  30-plain\n", p.stdout)
        self.assertIn("\nskipped\n  10-why\n", p.stdout)

    def test_away_from_a_review_run_a_regression_is_a_skip(self):
        # In another terminal nothing staged what the page needs, so the page
        # is a skip, as cannot_show makes it.
        write(os.path.join(self.pages, "10-why.sh"),
              "# look-for: the words\n# wrong-looks-like: anything else\n"
              f". {os.path.join(SECTIONS, 'common.inc')}\n"
              "regression \"The terminal does not answer.\"\n")
        d = self.walk(self.env())
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"recorded as skip  any key: next page")
        d.send(b" ")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        _, text = self.record()
        self.assertEqual(self.rows(text), [("10-why", "skip", "The terminal does not answer.")])
        self.assertIn("- no: 0, 0 of them regressions", text)


def reflow_run(*widths, switch=True):
    """Run 79-reflow on an 80×25 review terminal. A successful OSC 50
    switch changes the font name immediately. The font helper can report
    the new cell later. Apply one width per cursor query after the
    switch, then leave the grid at its last width."""
    widths = iter(widths)
    page = os.path.join(SECTIONS, "79-reflow.sh")
    pid, fd = pty.fork()
    if pid == 0:
        os.execve("/bin/bash", ["/bin/bash", page], {
            "PATH": os.environ["PATH"], "TERM": "linux", "ACCEPT_TOP": "3", "ACCEPT_VTIUM_CONF": "review"
        })
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 25, 80, 0, 0))
    font, switched, seen, answered = "unifont", False, b"", 0
    end = time.monotonic() + WAIT_BOUND
    while time.monotonic() < end:
        if not select.select([fd], [], [], 0.1)[0]:
            continue
        try:
            data = os.read(fd, 65536)
        except OSError:
            data = b""
        if not data:
            break
        seen += data
        while True:
            rest = seen[answered:]
            m = re.search(rb"\x1b\]50;([^\x07]*)\x07|\x1b\[6n", rest)
            if not m:
                break
            answered += m.end()
            if m.group(0) == b"\x1b[6n":
                columns = next(widths, None) if switched else None
                if columns is not None:
                    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 25, columns, 0, 0))
                os.write(fd, b"\x1b[10;1R")
            elif m.group(1) == b"?":
                os.write(fd, b"\x1b]50;" + font.encode() + b"\x07")
            elif switch and m.group(1) == b"acceptance-large":
                font, switched = "acceptance-large", True
    _, status = os.waitpid(pid, 0)
    os.close(fd)
    return os.waitstatus_to_exitcode(status), seen


class Reflow(Case):
    """The reflow page, 79-reflow, which switches the font set itself."""

    def test_the_page_waits_for_the_grid_the_new_font_set_gives(self):
        status, seen = reflow_run(40)
        self.assertEqual(status, 0, seen[-600:])
        self.assertIn(b"The grid went from 80 by 25 to 40 by 25 characters.", seen)

    def test_a_wider_fallback_grid_can_give_way_to_a_narrower_grid(self):
        status, seen = reflow_run(120, 60)
        self.assertEqual(status, 0, seen[-600:])
        self.assertIn(b"The grid went from 80 by 25 to 60 by 25 characters.", seen)

    def test_a_wider_grid_cannot_show_the_cut_end_of_each_line(self):
        status, seen = reflow_run(100)
        self.assertEqual(status, 77, seen[-600:])
        self.assertIn(b"100 columns", seen)

    def test_a_refused_font_switch_is_a_regression(self):
        status, seen = reflow_run(switch=False)
        self.assertEqual(status, 78, seen[-600:])
        self.assertIn(b"vtium did not switch to the font set acceptance-large", seen)

    def test_a_switch_that_keeps_the_same_columns_skips_reflow_in_a_review(self):
        status, seen = reflow_run()
        self.assertEqual(status, 77, seen[-600:])
        self.assertIn(b"Reflow needs a narrower grid. The font set acceptance-large gives 80 columns", seen)


def all_questions():
    """Every test case as `specimens questions` names it: (id, heading,
    look-for, wrong-looks-like, the font sets it narrows to), the card's
    first, in the card's order."""
    p = subprocess.run([SPECIMENS, "questions"], capture_output=True, text=True, timeout=WAIT_BOUND)
    assert p.returncode == 0, p.stderr
    return [tuple(line.split("\t")) for line in p.stdout.splitlines()]


def card_questions():
    """The card's questions: (id, heading, look-for, wrong-looks-like) of each
    test case on the card, in the card's order."""
    return [q[:4] for q in all_questions() if not q[4]]


def lone_questions():
    """The test cases the card leaves out, each as (id, font set) once in
    each font set it names, in the order the walk asks them."""
    return [(q[0], f) for q in all_questions() if q[4] for f in q[4].split(",")]


def new_answer(test):
    """The answer a stand-in walk that answers each card question n gives
    TEST, a record's name: a test case asked in a font set, which the
    stand-in pages' folder lacks, is a skip."""
    return "skip" if "@" in test else "no"


# The prompts of a walk with the card: a question, the key that leads from a
# card's screen to its question's screen, a page that cannot show, the end.
FOOTER_KEY = b"press a key for the question on this test"
SKIPPED = b"recorded as skip  any key: next page"
REGRESSED = b"recorded as no, a regression  any key: next page"
CARD_PROMPTS = (ASK, FOOTER_KEY, SKIPPED, REGRESSED, b"q exit")


class CardWalk(Case):
    """The walk asks its questions on the test card's screens (ADR-1517 D1,
    D4 slice 4): one for each of the card's tests, as the specimens binary
    names them, on the card's screen that shows the test, then each page of
    its own. A test added to the card is asked with no change here."""

    # 80x25, where the card shows in slices and each footer takes a screen
    # of its own, and a wide grid, where whole blocks share a screen with
    # the footer below them
    SIZES = ((25, 80), (50, 200))

    def until(self, d, texts):
        """Reads D up to the first of TEXTS to appear; returns it and how
        much of d.seen came before its end."""
        end = time.monotonic() + WAIT_BOUND
        while True:
            hits = sorted((d.out.find(t), t) for t in texts if t in d.out)
            if hits:
                at, t = hits[0]
                d.out = d.out[at + len(t):]
                return t, len(d.seen) - len(d.out)
            if time.monotonic() > end or not d.pump(end - time.monotonic()):
                raise AssertionError(f"none of {texts!r} in:\n{d.out[-2000:].decode(errors='replace')}")

    def full_pass(self, size, *argv, answers=b"ynus", env=None, **kw):
        """A pass at SIZE, of the card and the pages, or of what ARGV names,
        each question answered in turn from ANSWERS. Returns the walk and,
        for each entry asked, in order: its name on the title card's bar;
        the screen the walk showed it on, from the last clear of the screen
        before it; that clear's place in d.seen; and the screen its
        question was asked on. A page that cannot show has no screens."""
        d = self.walk(env or self.env(ACCEPT_NOCARD=None), *argv, size=size, **kw)
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        asked, shown, k = [], None, 0
        while True:
            t, at = self.until(d, CARD_PROMPTS)
            seen = d.seen[:at]
            if t == b"q exit":
                break
            name = re.findall(rb" \[\d+/\d+\] (\S+)", seen)[-1].rstrip(b":").decode()
            clear = seen.rindex(b"\x1b[2J")
            screen = seen[clear:]
            if t == FOOTER_KEY:
                shown = (screen, clear)
                d.send(b" ")
                continue
            if t in (SKIPPED, REGRESSED):
                asked.append((name, None, None, None))
                d.send(b" ")
                continue
            card, place = shown or (screen, clear)
            shown = None
            asked.append((name, card, place, screen))
            d.send(answers[k % len(answers):][:1])
            k += 1
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        return d, asked

    def test_full_pass_shows_and_records_each_question_and_page_once(self):
        questions = card_questions()
        ids = [q[0] for q in questions]
        self.assertGreater(len(ids), 1)
        lone = [id for id, _ in lone_questions()]
        for size in self.SIZES:
            with self.subTest(size=size):
                _, asked = self.full_pass(size)
                path, text = self.record()
                os.unlink(path)
                self.assertEqual([a[0] for a in asked], ids + lone + ["one", "two", "unshown", "reverse"])
                self.check_card_layout(size, questions, asked)
                self.check_answers(ids, questions, text)

    def check_card_layout(self, size, questions, asked):
        for (id, heading, right, _), (name, card, _, screen) in zip(questions, asked):
            self.assertEqual(name, id)
            h = re.escape(heading.encode())
            # the card draws the heading in its heading color, at a
            # place of its own on the screen
            self.assertRegex(card, rb"\x1b\[\d+;\d+H\x1b\[33m" + h + rb"\x1b\[m", id)
            # and the footer names the test by it, with its guidance
            self.assertRegex(screen, rb"test:     \x1b\[33m" + h + rb"\x1b\[m", id)
            self.assertIn(right.split()[0].encode(), screen.rsplit(b"test:", 1)[1])
        places = [a[2] for a in asked[:len(questions)]]
        if size == (50, 200):
            # questions on one screen share it: it is drawn once
            self.assertLess(len(set(places)), len(places))
            self.assertEqual(sorted(places), places)
        else:
            # each footer took a screen of its own
            self.assertEqual(len(set(places)), len(places))

    def check_answers(self, ids, questions, text):
        answers = ["yes", "no", "unsure", "skip"]
        want = [(id, answers[k % 4]) for k, id in enumerate(ids)]
        # each test case asked in a font set, which the stand-in pages'
        # folder lacks: a skip, which takes no answer
        want += [(f"{id}@{f}", "skip") for id, f in lone_questions()]
        want += [("10-one", answers[len(ids) % 4]), ("20-two", answers[(len(ids) + 1) % 4]),
                 ("30-unshown", "skip"), ("40-reverse", answers[(len(ids) + 2) % 4])]
        self.assertEqual([r[:2] for r in self.rows(text)], want)
        self.assertIn(f"- answered: {len(want)} of {len(want)}\n", text)
        # the record's guidance for a card question is its test's look-for
        for id, _, right, _ in questions:
            self.assertIn(f"\n- {id}: {right}\n", text)

    def test_back_answers_a_card_question_again_and_its_one_answer_stands(self):
        ids = [q[0] for q in card_questions()]
        d = self.walk(self.env(ACCEPT_NOCARD=None), "card", size=(50, 200))
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        for key in (b"y", b"b", b"n", b"u"):
            d.wait_for(ASK)
            d.send(key)
        d.wait_for(ASK)
        d.send(b"q")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)
        _, text = self.record()
        rows = [r[:2] for r in self.rows(text)]
        lone = [(f"{id}@{f}", "-") for id, f in lone_questions()]
        self.assertEqual(rows, [(ids[0], "no"), (ids[1], "unsure")] + [(id, "-") for id in ids[2:]] + lone)
        self.assertIn(f"\n- pages: only card, of the 4 pages; this is not a full pass\n", text)

    def test_a_terminal_too_small_for_the_card_skips_each_question_and_says_why(self):
        ids = [q[0] for q in card_questions()]
        _, asked = self.full_pass((25, 39), "card")
        self.assertEqual([a[0] for a in asked], ids + [id for id, _ in lone_questions()])
        self.assertTrue(all(a[1] is None for a in asked))
        _, text = self.record()
        for page, answer, comment in self.rows(text):
            self.assertEqual(answer, "skip")
            if "@" in page:
                # a test case asked in a font set, which the stand-in
                # pages' folder lacks
                self.assertIn("needs files this machine lacks", comment)
            else:
                self.assertIn("do not fit a terminal of 39x25", comment)

    def test_without_prompts_the_walk_shows_each_question_on_the_card(self):
        # ACCEPT_NOPAGE, which checks the screens outside a VT, at 80x25,
        # where each footer takes a screen of its own
        d = self.walk(self.env(ACCEPT_NOCARD=None, ACCEPT_NOPAGE="1"), "card")
        self.assertEqual(d.finish(), 0)
        for _, heading, right, _ in card_questions():
            h = re.escape(heading.encode())
            self.assertRegex(d.seen, rb"\x1b\[\d+;\d+H\x1b\[33m" + h + rb"\x1b\[m")
            self.assertRegex(d.seen, rb"test:     \x1b\[33m" + h + rb"\x1b\[m\r?\nright:    "
                             + re.escape(right.split()[0].encode()))

    # the screens of their own, which follow the card's blocks
    ALONE = ["screen/wide-margin", "screen/ink-scheme", "screen/double-size", "screen/scroll-region",
             "screen/bidi", "screen/reverse-screen", "screen/palette-change", "attributes/blink",
             "attributes/rapid-blink", "screen/cursor-shape", "pictures/kitty-animation", "pictures/kitty-spec"]

    def test_each_screen_of_its_own_is_asked_once_on_a_screen_to_itself(self):
        # Each changes a whole row or the whole screen, or animates, so it
        # shares its screen with no other test (ADR-1517 D1).
        questions = card_questions()
        self.assertEqual([q[0] for q in questions][-len(self.ALONE):], self.ALONE)
        heading = {q[0]: q[1] for q in questions}
        drawn = re.compile(rb"\x1b\[\d+;\d+H\x1b\[33m(.*?)\x1b\[m")
        for size in self.SIZES:
            with self.subTest(size=size):
                p = subprocess.run([SPECIMENS, "screens", str(size[1]), "20"], capture_output=True, text=True,
                                   timeout=WAIT_BOUND)
                _, asked = self.full_pass(size, "card")
                os.unlink(self.record()[0])
                names = [a[0] for a in asked]
                for id in self.ALONE:
                    self.assertEqual(names.count(id), 1, id)
                    card = asked[names.index(id)][1]
                    # the card's screen shows its heading and no other
                    self.assertEqual(drawn.findall(card), [heading[id].encode()], id)
                # and the specimens put each on a screen of its own
                screens = [line.split("\t") for line in p.stdout.splitlines()]
                for id in self.ALONE:
                    n = [sc for sc, i in screens if i == id]
                    self.assertEqual(len(n), 1, id)
                    self.assertEqual([i for sc, i in screens if sc == n[0]], [id])

    def bidi(self, **kw):
        """The card's questions with every one answered y, the terminal
        answering DECRQM for BDSM as KW's bdsm says; the walk, the record's
        row for screen/bidi, and whether the walk drew the bidi screen."""
        d, asked = self.full_pass((50, 200), "card", answers=b"y", **kw)
        _, text = self.record()
        row = [r for r in self.rows(text) if r[0] == "screen/bidi"]
        self.assertEqual(len(row), 1)
        h = re.escape(dict((q[0], q[1]) for q in card_questions())["screen/bidi"].encode())
        drawn = re.search(rb"\x1b\[\d+;\d+H\x1b\[33m" + h + rb"\x1b\[m", d.seen) is not None
        return d, row[0], drawn

    def test_the_walk_asks_whether_the_build_has_bidi_before_the_bidi_screen(self):
        # As the page 68-bidi asked before it left for the card: DECRQM for
        # mode 8, BDSM, answered with a value other than 0 by a build with
        # bidi, which then gets the screen and its question.
        d, row, drawn = self.bidi()
        self.assertEqual(row[:2], ("screen/bidi", "yes"))
        self.assertTrue(drawn)
        # asked once, after the screen before it and before its own
        at = d.seen.index(DECRQM_BIDI)
        self.assertEqual(d.seen.count(DECRQM_BIDI), 1)
        n = [q[0] for q in card_questions()].index("screen/bidi") + 1
        self.assertLess(d.seen.index(b"[" + str(n - 1).encode() + b"/"), at)
        self.assertLess(at, d.seen.index(b"[" + str(n).encode() + b"/"))

    def test_a_build_without_bidi_gets_skip_on_the_bidi_screen(self):
        _, row, drawn = self.bidi(bdsm=b"0")
        self.assertEqual(row, ("screen/bidi", "skip",
                               "vtium was built without bidirectional text: DECRQM answers mode 8 with 0."))
        self.assertFalse(drawn)

    def test_a_terminal_that_does_not_answer_bdsm_is_a_regression_in_a_review_run(self):
        # Away from a review run the terminal may not be vtium: a skip.
        _, row, drawn = self.bidi(bdsm=None)
        self.assertEqual(row, ("screen/bidi", "skip", "The terminal does not answer DECRQM for mode 8, BDSM."))
        self.assertFalse(drawn)
        os.unlink(self.record()[0])
        conf = os.path.join(self.tmp, "vtium.conf")
        write(conf, "")
        _, row, drawn = self.bidi(bdsm=None, env=self.env(ACCEPT_NOCARD=None, ACCEPT_VTIUM_CONF=conf))
        self.assertEqual(row, ("screen/bidi", "no", "regression: The terminal does not answer DECRQM for mode 8, BDSM."))
        self.assertFalse(drawn)

    def test_without_the_specimens_binary_the_walk_refuses_and_says_how_to_build_it(self):
        env = self.env(ACCEPT_SPECIMENS=os.path.join(self.tmp, "no-such-specimens"))
        p = subprocess.run(["bash", ACCEPT_SH], env=env, capture_output=True, text=True, timeout=WAIT_BOUND,
                           stdin=subprocess.DEVNULL)
        self.assertEqual(p.returncode, 2)
        self.assertIn("no specimens binary at", p.stderr)
        self.assertIn("cargo build --release -p vtium-specimens --bin specimens", p.stderr)

    def test_a_review_run_never_takes_the_specimens_binary_from_path(self):
        # A run that run-vt.sh starts names its vtium.conf and the binary it staged.
        bindir = os.path.join(self.tmp, "pathbin")
        os.makedirs(bindir, exist_ok=True)
        if not os.path.lexists(os.path.join(bindir, "specimens")):
            os.symlink(SPECIMENS, os.path.join(bindir, "specimens"))
        conf = os.path.join(self.tmp, "review.conf")
        write(conf, "")
        base = self.env(ACCEPT_SPECIMENS=None, PATH=bindir + os.pathsep + os.environ["PATH"])
        p = subprocess.run(["bash", ACCEPT_SH], env=dict(base, ACCEPT_VTIUM_CONF=conf), capture_output=True,
                           text=True, timeout=WAIT_BOUND, stdin=subprocess.DEVNULL)
        self.assertEqual(p.returncode, 2, p.stdout + p.stderr)
        self.assertIn("no specimens binary", p.stderr)
        self.assertIn("ACCEPT_SPECIMENS", p.stderr)
        # A walk by hand still finds it on PATH.
        p = subprocess.run(["bash", ACCEPT_SH], env=base, capture_output=True, text=True,
                           timeout=WAIT_BOUND, stdin=subprocess.DEVNULL)
        self.assertNotIn("no specimens binary", p.stderr)


SGR = re.compile(rb"\x1b\[[0-9;]*m")


def card(seen, title):
    """The last title card drawn for TITLE in SEEN, as the specimens' title
    card writes it (tools/specimens/src/title.rs): its bar as the screen
    shows it, without its SGR codes; its facts row with them, or None when
    the card has none; whether its rule spans the bar's width; and the row
    the screen below it starts on."""
    at = seen.rindex(b" " + title)
    start = seen.rindex(b"\x1b[1;7m", 0, at)
    end = seen.index(b"\x1b[m", at)
    bar = SGR.sub(b"", seen[start:end]).decode()
    rest = seen[end + len(b"\x1b[m"):]
    m = re.match(rb"\x1b\[2;1H(?:((?:[^\x1b]|\x1b\[[0-9;]*m)*)\x1b\[3;1H)?((?:\xe2\x94\x80)+)\x1b\[m\x1b\[(\d+);1H",
                 rest)
    assert m, rest[:300]
    rule = m.group(2).decode()
    return bar, m.group(1), len(rule) == len(bar), int(m.group(3))


class TitleCard(Case):
    """The title card each page of the walk opens with, in the specimens'
    form: a bar, a row of facts and a rule."""

    def one(self, size=(25, 80), **kw):
        d = self.walk(self.env(ACCEPT_RENDER_PATH="gpu"), "one", size=size, **kw)
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(b"[1/1] one")
        d.wait_for(ASK)
        return d

    def done(self, d):
        d.send(b"q")
        d.wait_for(b"q exit")
        d.send(b"q")
        self.assertEqual(d.finish(), 0)

    def test_the_bar_and_the_rule_fill_the_width(self):
        for cols in (80, 132):
            with self.subTest(cols=cols):
                d = self.one(size=(25, cols))
                self.done(d)
                os.unlink(self.record()[0])
                bar, _, rule, top = card(d.seen, b"[1/1] one")
                self.assertEqual(len(bar), cols, repr(bar))
                self.assertTrue(bar.startswith(" [1/1] one "), bar)
                self.assertTrue(bar.endswith(f" render path gpu  {cols}x25 "), bar)
                self.assertTrue(rule)
                self.assertEqual(top, 4)

    def test_the_facts_row_names_the_label_the_set_and_the_sizes(self):
        d = self.one()
        self.done(d)
        bar, facts, _, _ = card(d.seen, b"[1/1] one")
        self.assertIn("render path gpu", bar)
        self.assertEqual(SGR.sub(b"", facts),
                         b" terminal vtium dev build v1-test  set unifont  cell 8x16  area 640x400")
        # each label plain and each value bold
        self.assertIn(b"terminal \x1b[1mvtium dev build v1-test\x1b[22m", facts)
        self.assertIn(b"cell \x1b[1m8x16\x1b[22m", facts)
        # the title page and the closing page open with the card too
        self.assertIsNotNone(card(d.seen[:d.seen.index(b"press a key to start")], b"vtium acceptance pass")[1])
        self.assertIsNotNone(card(d.seen, b"vtium acceptance pass")[1])

    def test_a_terminal_that_answers_no_xtwinops_gets_no_sizes_and_no_wait(self):
        # The walk would wait 5 seconds for an answer; the page and its
        # prompt come at once all the same.
        d = self.walk(self.env(ACCEPT_RENDER_PATH="gpu", ACCEPT_ANSWER_WAIT="5"), "one", winops=False)
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        sent = time.monotonic()
        d.wait_for(ASK)
        self.assertLess(time.monotonic() - sent, 3)
        self.done(d)
        _, facts, _, _ = card(d.seen, b"[1/1] one")
        self.assertEqual(SGR.sub(b"", facts), b" terminal vtium dev build v1-test  set unifont")

    def tall(self, lines, *keys):
        write(os.path.join(self.pages, "50-tall.sh"),
              "# look-for: rows\n# wrong-looks-like: none\nprintf 'top [%s]\\n' \"$ACCEPT_TOP\"\n"
              f"for i in $(seq 2 {lines}); do echo row $i; done\n")
        if os.path.isdir(self.passes):
            os.unlink(self.record()[0])
        d = self.walk(self.env(), "tall", track=True)
        d.wait_for(b"press a key to start the pass")
        d.send(b" ")
        d.wait_for(ASK)
        for k in keys:
            d.send(k)
            d.wait_for(ASK)
        self.done(d)
        return d

    def test_a_page_with_no_room_for_the_facts_row_gets_the_bar_and_the_rule(self):
        # 19 rows and a footer of 3 fit 25 rows below a bar and a rule, and
        # not below a facts row as well: the page is drawn again without
        # it, as today's page started on row 3.
        d = self.tall(19)
        bar, facts, rule, top = card(d.seen, b"[1/1] tall")
        self.assertEqual((len(bar), facts, rule, top), (80, None, True, 3))
        last = d.seen[d.seen.rindex(b"[1/1] tall"):]
        self.assertIn(b"top [3]", last)
        self.assertNotIn(b"press a key for the questions", last)
        # its first draw had the facts row
        self.assertEqual(d.seen.count(b" [1/1] tall"), 2)
        # r draws it again without the facts row at once
        d = self.tall(19, b"r")
        self.assertEqual(d.seen.count(b" [1/1] tall"), 3)
        self.assertIsNone(card(d.seen, b"[1/1] tall")[1])

    def test_a_page_with_room_for_the_facts_row_keeps_it(self):
        d = self.tall(18)
        _, facts, _, top = card(d.seen, b"[1/1] tall")
        self.assertIsNotNone(facts)
        self.assertEqual(top, 4)
        self.assertIn(b"top [4]", d.seen)
        self.assertEqual(d.seen.count(b" [1/1] tall"), 1)


if __name__ == "__main__":
    unittest.main()
