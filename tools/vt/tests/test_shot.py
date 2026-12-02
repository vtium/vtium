#!/usr/bin/env python3
"""Tests tools/vt/shot.sh, the console screen capture, with stand-ins for
ffmpeg, sudo and /dev/dri, so no DRM device, root or real capture is needed:
which card it takes, the VAAPI and plain downloads, the blank-frame check,
and the server the acceptance pass asks for each page's screen.

    python3 -I tools/vt/tests/test_shot.py [-v] [TestCase.test_name ...]
"""

import os
import stat
import struct
import subprocess
import sys
import tempfile
import threading
import unittest
import zlib

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
SHOT = os.path.join(ROOT, "tools", "vt", "shot.sh")
# The longest any test waits on the script. It only makes a broken test fail instead of hanging.
WAIT_BOUND = 60


def png(width, height):
    """A real PNG of WIDTHxHEIGHT gray pixels."""
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    raw = b"".join(b"\0" + b"\x80" * width for _ in range(height))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 0, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


# The stand-in ffmpeg. It logs each call, one line of arguments separated by
# tabs, to $STANDIN_LOG. A kmsgrab call opens the card only when the card's
# file name is in $STANDIN_OPEN, as kmsgrab opens only a card whose plane
# shows a picture; the VAAPI filter works only when $STANDIN_VAAPI is 1; an
# image2pipe output writes a PNG to stdout. A call that reads a PNG is the
# blank-frame check: it prints signalstats' figures for a frame of one color
# when $STANDIN_FRAME is blank, of many colors when it is busy, and none when
# it is mute.
FFMPEG = r'''
import os, sys
args = sys.argv[1:]
with open(os.environ["STANDIN_LOG"], "a") as f:
    f.write("ffmpeg\t" + "\t".join(args) + "\n")
if "kmsgrab" in args:
    card = args[args.index("-device") + 1]
    if os.path.basename(card) not in os.environ.get("STANDIN_OPEN", "").split():
        sys.stderr.write("[kmsgrab @ 0x1] No usable planes found.\n")
        sys.exit(1)
    vf = args[args.index("-vf") + 1] if "-vf" in args else ""
    if "hwmap" in vf and os.environ.get("STANDIN_VAAPI") != "1":
        sys.stderr.write("[AVHWDeviceContext @ 0x2] Failed to initialise VAAPI connection: -1 (unknown libva error).\n")
        sys.exit(1)
    if args[-1] == "-" and "image2pipe" in args:
        sys.stdout.buffer.write(PNG)
    sys.exit(0)
frame = os.environ.get("STANDIN_FRAME", "busy")
if frame == "blank":
    figures = dict(YMIN=40, YMAX=40, UMIN=137, UMAX=137, VMIN=120, VMAX=120)
elif frame == "busy":
    figures = dict(YMIN=16, YMAX=235, UMIN=16, UMAX=240, VMIN=16, VMAX=240)
else:
    figures = {}
for k, v in figures.items():
    sys.stderr.write("[Parsed_metadata_2 @ 0x3] lavfi.signalstats.%s=%d\n" % (k, v))
'''

# The stand-in sudo: logs its call, fails as sudo -n fails without cached
# credentials when $STANDIN_SUDO_FAIL is 1, and runs the command otherwise.
SUDO = r'''
import os, sys
args = sys.argv[1:]
with open(os.environ["STANDIN_LOG"], "a") as f:
    f.write("sudo\t" + "\t".join(args) + "\n")
if os.environ.get("STANDIN_SUDO_FAIL") == "1":
    sys.stderr.write("sudo: a password is required\n")
    sys.exit(1)
while args and args[0].startswith("-"):
    if args.pop(0) == "--":
        break
os.execv(args[0], args)
'''


class Case(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp = self._tmp.name
        self.standins = os.path.join(self.tmp, "standins")
        self.dri = os.path.join(self.standins, "dri")
        os.makedirs(self.dri)
        self.log = os.path.join(self.tmp, "log")
        open(self.log, "w").close()
        self.script("ffmpeg", "PNG = %r\n" % png(64, 48) + FFMPEG)
        self.script("sudo", SUDO)
        self.out = os.path.join(self.tmp, "shot.png")

    def tearDown(self):
        self._tmp.cleanup()

    def script(self, name, body):
        path = os.path.join(self.standins, name)
        with open(path, "w") as f:
            f.write("#!%s -I\n%s" % (sys.executable, body))
        os.chmod(path, 0o755)

    def cards(self, *names):
        for n in names:
            open(os.path.join(self.dri, n), "w").close()

    def env(self, **extra):
        env = {k: v for k, v in os.environ.items() if not k.startswith(("VTIUM_", "STANDIN_", "SUDO_"))}
        env.update(VTIUM_VT_STANDINS=self.standins, STANDIN_LOG=self.log, STANDIN_OPEN="card1", STANDIN_VAAPI="1",
                   STANDIN_FRAME="busy")
        env.update(extra)
        return env

    def shot(self, *args, **env):
        return subprocess.run(["bash", SHOT, *args], env=self.env(**env), capture_output=True, text=True,
                              timeout=WAIT_BOUND, cwd=self.tmp)

    def calls(self, name="ffmpeg"):
        with open(self.log) as f:
            return [l.rstrip("\n").split("\t")[1:] for l in f if l.split("\t")[0] == name]

    def grabs(self):
        """The cards kmsgrab was asked to open, in order."""
        return [os.path.basename(c[c.index("-device") + 1]) for c in self.calls() if "kmsgrab" in c]

    def ok(self, p):
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)

    def failed(self, p, why):
        self.assertEqual(p.returncode, 1, p.stdout + p.stderr)
        self.assertIn(why, p.stderr)


class Cards(Case):
    """Which card the capture takes."""

    def test_the_first_card_kmsgrab_opens_is_taken(self):
        self.cards("card0", "card1", "card2", "renderD128")
        p = self.shot("--out", self.out)
        self.ok(p)
        self.assertIn("card1", p.stdout)
        # card0 is tried and passed over, card2 never tried, the render node never a card
        self.assertEqual(self.grabs()[:2], ["card0", "card1"])
        self.assertNotIn("card2", self.grabs())
        self.assertNotIn("renderD128", self.grabs())
        self.assertEqual(set(self.grabs()), {"card0", "card1"})

    def test_cards_are_tried_in_number_order(self):
        self.cards("card10", "card2", "card0")
        p = self.shot("--out", self.out, STANDIN_OPEN="card2 card10")
        self.ok(p)
        self.assertEqual(self.grabs()[:2], ["card0", "card2"])
        self.assertNotIn("card10", self.grabs())

    def test_card_names_the_card_and_no_other_is_tried(self):
        self.cards("card0", "card1", "card2")
        p = self.shot("--card", os.path.join(self.dri, "card2"), "--out", self.out, STANDIN_OPEN="card1 card2")
        self.ok(p)
        self.assertEqual(set(self.grabs()), {"card2"})

    def test_no_card_that_opens_fails_and_names_each_card(self):
        self.cards("card0", "card1")
        p = self.shot("--out", self.out, STANDIN_OPEN="")
        self.failed(p, "no card")
        self.assertIn("card0: [kmsgrab @ 0x1] No usable planes found.", p.stderr)
        self.assertIn("card1: [kmsgrab @ 0x1] No usable planes found.", p.stderr)
        self.assertIn("CAP_SYS_ADMIN", p.stderr)
        self.assertFalse(os.path.exists(self.out))

    def test_no_card_at_all_fails(self):
        p = self.shot("--out", self.out)
        self.failed(p, "no DRM card")

    def test_a_card_that_is_not_a_card_is_refused(self):
        p = self.shot("--card", os.path.join(self.tmp, "nothing"), "--out", self.out)
        self.assertEqual(p.returncode, 2, p.stdout + p.stderr)


class Download(Case):
    """The VAAPI path and the plain download."""

    def setUp(self):
        super().setUp()
        self.cards("card0", "card1")

    def capture_filter(self):
        """The filter of the call that wrote the PNG."""
        c = [c for c in self.calls() if "kmsgrab" in c and "image2pipe" in c]
        return [x[x.index("-vf") + 1] for x in c]

    def test_vaapi_detiles_and_warns_of_half_color(self):
        p = self.shot("--out", self.out)
        self.ok(p)
        self.assertEqual(self.capture_filter(),
                         ["hwmap=derive_device=vaapi,scale_vaapi=format=nv12,hwdownload,format=nv12"])
        self.assertIn("VAAPI", p.stdout)
        self.assertIn("NV12", p.stderr)
        with open(self.out, "rb") as f:
            self.assertEqual(f.read(), png(64, 48))
        self.assertIn("64x48", p.stdout)

    def test_without_vaapi_the_plain_download_is_taken_and_said(self):
        p = self.shot("--out", self.out, STANDIN_VAAPI="0")
        self.ok(p)
        self.assertEqual(self.capture_filter()[-1], "hwdownload,format=bgr0")
        self.assertIn("plain download", p.stdout)
        self.assertIn("Failed to initialise VAAPI", p.stderr)
        self.assertIn("tiled", p.stderr)

    def test_plain_takes_the_plain_download_alone(self):
        p = self.shot("--plain", "--out", self.out)
        self.ok(p)
        self.assertEqual(self.capture_filter(), ["hwdownload,format=bgr0"])

    def test_kmsgrab_runs_as_root_through_sudo_and_the_check_does_not(self):
        p = self.shot("--out", self.out)
        self.ok(p)
        sudo = self.calls("sudo")
        self.assertTrue(sudo)
        self.assertTrue(all("kmsgrab" in c for c in sudo), sudo)
        self.assertIn("needs root", p.stderr)

    def test_no_prompt_asks_sudo_not_to_prompt(self):
        p = self.shot("--no-prompt", "--out", self.out)
        self.ok(p)
        self.assertTrue(all(c[0] == "-n" for c in self.calls("sudo")), self.calls("sudo"))

    def test_a_sudo_that_fails_fails_the_capture(self):
        p = self.shot("--no-prompt", "--out", self.out, STANDIN_SUDO_FAIL="1")
        self.failed(p, "a password is required")
        self.assertFalse(os.path.exists(self.out))

    def test_no_ffmpeg_fails_and_says_so(self):
        os.remove(os.path.join(self.standins, "ffmpeg"))
        p = self.shot("--out", self.out)
        self.failed(p, "needs ffmpeg")

    def test_the_cursor_plane_is_named(self):
        p = self.shot("--out", self.out)
        self.ok(p)
        self.assertIn("mouse pointer", p.stderr)

    def test_out_is_needed(self):
        p = self.shot()
        self.assertEqual(p.returncode, 2, p.stdout + p.stderr)


class Blank(Case):
    """The blank-frame check."""

    def setUp(self):
        super().setUp()
        self.cards("card1")

    def test_a_frame_of_one_color_fails_and_leaves_no_file(self):
        p = self.shot("--out", self.out, STANDIN_FRAME="blank")
        self.failed(p, "one color")
        self.assertFalse(os.path.exists(self.out))
        # nor the file the capture is written into before it is checked
        self.assertFalse([n for n in os.listdir(self.tmp) if n.startswith(".vt-shot")])

    def test_a_frame_of_many_colors_passes(self):
        p = self.shot("--out", self.out, STANDIN_FRAME="busy")
        self.ok(p)
        self.assertTrue(os.path.exists(self.out))

    def test_the_check_reads_the_written_png_without_sudo(self):
        p = self.shot("--out", self.out)
        self.ok(p)
        checks = [c for c in self.calls() if "kmsgrab" not in c]
        self.assertEqual(len(checks), 1, checks)
        self.assertIn("signalstats", checks[0][checks[0].index("-vf") + 1])

    def test_no_figures_keeps_the_shot_and_says_the_check_could_not_tell(self):
        p = self.shot("--out", self.out, STANDIN_FRAME="mute")
        self.ok(p)
        self.assertIn("cannot tell", p.stderr)
        self.assertTrue(os.path.exists(self.out))

    def test_output_that_is_not_a_png_fails(self):
        self.script("ffmpeg", "PNG = b'not a png'\n" + FFMPEG)
        p = self.shot("--out", self.out)
        self.failed(p, "not a PNG")
        self.assertFalse(os.path.exists(self.out))


class Serve(Case):
    """The server the acceptance pass asks for each page's screen."""

    def setUp(self):
        super().setUp()
        self.cards("card1")
        self.passes = os.path.join(self.tmp, "passes")
        os.mkdir(self.passes, 0o700)
        self.fifos = os.path.join(self.tmp, "fifos")
        os.mkdir(self.fifos, 0o700)
        os.mkfifo(os.path.join(self.fifos, "request"), 0o600)
        os.mkfifo(os.path.join(self.fifos, "reply"), 0o600)
        self.server = subprocess.Popen(["bash", SHOT, "--serve", self.fifos, "--under", self.passes],
                                       env=self.env(), stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
                                       cwd=self.tmp)
        self.req = os.open(os.path.join(self.fifos, "request"), os.O_RDWR)
        self.rep = os.fdopen(os.open(os.path.join(self.fifos, "reply"), os.O_RDWR), "r")

    def tearDown(self):
        self.server.terminate()
        self.server.communicate(timeout=WAIT_BOUND)
        os.close(self.req)
        self.rep.close()
        super().tearDown()

    def ask(self, line):
        os.write(self.req, (line + "\n").encode())
        got = []
        t = threading.Thread(target=lambda: got.append(self.rep.readline()), daemon=True)
        t.start()
        t.join(WAIT_BOUND)
        self.assertTrue(got, "no reply")
        return got[0].rstrip("\n")

    def test_a_page_under_the_passes_is_captured_there(self):
        d = os.path.join(self.passes, "20261202T120000-0000001")
        os.mkdir(d, 0o700)
        path = os.path.join(d, "10-one.png")
        reply = self.ask(path)
        self.assertTrue(reply.startswith("ok "), reply)
        with open(path, "rb") as f:
            self.assertEqual(f.read(), png(64, 48))
        self.assertTrue(all(c[0] == "-n" for c in self.calls("sudo")), self.calls("sudo"))

    def test_a_path_outside_the_passes_is_refused(self):
        for path in (os.path.join(self.tmp, "x.png"), self.passes + "/../x.png", self.passes + "/a/b.txt",
                     "relative.png"):
            reply = self.ask(path)
            self.assertTrue(reply.startswith("refused"), (path, reply))
        self.assertFalse(os.path.exists(os.path.join(self.tmp, "x.png")))
        self.assertEqual(self.grabs(), [])

    def test_a_blank_frame_is_a_failed_reply(self):
        d = os.path.join(self.passes, "p")
        os.mkdir(d, 0o700)
        # The server's environment is fixed at its start, so one that sees a blank frame takes its place.
        self.server.terminate()
        self.server.communicate(timeout=WAIT_BOUND)
        self.server = subprocess.Popen(["bash", SHOT, "--serve", self.fifos, "--under", self.passes],
                                       env=self.env(STANDIN_FRAME="blank"), stdout=subprocess.PIPE,
                                       stderr=subprocess.PIPE, text=True, cwd=self.tmp)
        reply = self.ask(os.path.join(d, "10-one.png"))
        self.assertTrue(reply.startswith("failed: "), reply)
        self.assertIn("one color", reply)
        self.assertFalse(os.path.exists(os.path.join(d, "10-one.png")))


if __name__ == "__main__":
    unittest.main()
