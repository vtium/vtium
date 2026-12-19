#!/usr/bin/env python3
"""A demonstration video of one of vtium-config's use cases, recorded on a
real vtium console in tier 3's guest.

`make demo-video CASE=NAME MODE=steps|live OUT=DIR SIZE=WxH` runs this
script. It takes tier 3's run lock, builds the install tree as the
use-cases variant needs it, boots that variant once and plays the one case
NAME, such as looks/make-a-look-and-use-it-on-the-console, as t3_use_cases
plays every case.

The guest's displays boot at SIZE, 1280x800 by default, where the 16x32
cell of a look such as the one that case makes gives a grid of 80x25,
vtium-config's smallest. --size asks for another, such as 1920x1080. The
displays keep that size through the case: the recording does not fit them
to the case's terminal, as the ordinary run does (t3_use_cases.Run.fit), so
the console's grid is the one the size gives in the cell the console
draws. The recorder captures the case's displays with QMP's screendump, the
way tier 3 captures its screens, one display at a time by its device and
head. The console's display is the last display the case's plan names, or
the guest's first display when the plan names none.

Two modes choose the frames:

- steps: one settled frame before the first step and one after each step,
  once the step's checks hold. A step that a key on the console ends plays
  on until that key, so its frame is the one after the key. Each frame is
  held STEP_SECONDS in the video.
- live: frames at a fixed rate, RATE a second by default, from the first
  settled frame to the end of the case. A capture that falls behind its
  time skips the frames it missed, and the video repeats the frame before
  in their place, so the video keeps the case's real pace. A capture equal
  to the one before is kept once.

The video leaves out the frames at its start and at its end that show
nothing a reader can read, such as the session's empty screen before
vtium-config starts and after it quits: a frame whose pixels are all but
INK of them one color. An empty frame between two that show something
stays, and a recording in which no frame shows anything keeps every frame.
The console's display decides which frames the videos of all the displays
span, so they stay in step.

ffmpeg encodes each display's frames to VP9 in WebM at the display's own
size, with no sound. The video of the console's display is OUT/NAME.webm,
and the video of each other display the case names is
OUT/NAME-CONNECTOR.webm. The last frame is held END_SECONDS, so a video
that loops pauses on the result before it starts again. The poster,
OUT/NAME.png, is the first settled frame of the console's display that
differs from the frame at the case's start, which shows the shell before
the first step; it is the start's frame when no step changes the screen.
The case must pass: a case that fails writes no video, and its evidence
stays where t3_use_cases keeps it.

The use cases' test fonts draw every printable character as an outlined
box, so that every glyph has ink, and a reader of the docs takes a screen
of boxes for a fault. The recording draws each test font of its case in the
regular strike of Terminus, which every vtium install tree carries, with
the same character cell, so the console reads as text. The font keeps the
test font's path and the font set keeps its name, so each of the case's
checks reads what it reads in the ordinary run: the font set the console
draws, its cell, its grid and its palette. A test font whose cell no
strike has stays a test font. The ordinary run of the use cases keeps
every test font.

    t3_demo.py --case NAME [--mode steps|live] [--rate N] [--size WxH] [--out DIR]
               [--name NAME] [--tree-target TARGET | --tree DIR]

References:
- ADR-1516 D6: how tier 3 plays a case.
- tools/tier3/README.md, "Use cases" and "Demonstration videos".
"""

import argparse
import collections
import contextlib
import glob
import gzip
import hashlib
import os
import shutil
import subprocess
import sys
import threading
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import t3img  # noqa: E402
import t3_common  # noqa: E402
import t3_use_cases  # noqa: E402
from t3_common import RUNDIR, Logger, rel  # noqa: E402
from t3_qemu import wait_stable  # noqa: E402

MODES = ("steps", "live")
# The guest's displays' size while a video records, by default: a 16x32 cell
# gives 80 by 25 cells there, vtium-config's smallest terminal. --size asks
# for another.
SIZE = (1280, 800)
# How long each frame of the steps mode shows, and the rate its video plays
# at: one frame a second.
STEP_SECONDS = 1
# How long the last frame shows, in either mode.
END_SECONDS = 2
# The live mode's frames a second asked for, by default; --rate asks for
# another. tier 3's guest at 800x480 reached about 12 on one display.
RATE = 15
# How long a settled frame's screen must stay the same.
SETTLE = 0.5
# How long a settled frame waits for the screen to settle. A screen that
# keeps changing, such as a countdown, is kept as its last capture shows it.
SETTLE_TIMEOUT = 5
# The guest's displays' QEMU device (t3_use_cases.variant).
DEVICE = "video0"
# ffmpeg's VP9 quality: a constant quality, which keeps a still screen small
# and its text sharp.
CRF = 30
# A frame shows something a reader can read when more than this share of
# its pixels differ from its most common color. An empty screen with its
# cursor, a cell of 16x32 on 1280x800, differs in 0.05% of its pixels, and
# each screen of vtium-config's TUI in the docs' video in 2% or more.
INK = 0.01
# ink() looks at one pixel in this many, which is plenty for a share of 1%.
INK_STRIDE = 7
# How a use case's test font begins its FONT line (tools/use-cases, plan.rs's
# bdf).
TEST_FONT = "FONT -vtium-usecase-"
# Where an install tree carries Terminus's BDF files, gzipped, each regular
# strike ter-uNNn.bdf.gz.
TERMINUS = os.path.join("usr", "share", "vtium", "fonts", "ter-u*n.bdf.gz")


def parse_size(text):
    """The size `text`, such as 1920x1080, as (width, height). A width and a
    height each even, which VP9 in 4:2:0 needs, and at most
    t3_use_cases.LARGEST, which the guest's displays take."""
    try:
        w, h = (int(n) for n in text.lower().split("x"))
    except ValueError:
        raise ValueError("%r is not a size such as 1920x1080" % text) from None
    most = t3_use_cases.LARGEST
    if not (0 < w <= most[0] and 0 < h <= most[1]):
        raise ValueError("%dx%d is outside the displays' sizes, 2x2 to %dx%d"
                         % (w, h, most[0], most[1]))
    if w % 2 or h % 2:
        raise ValueError("%dx%d is odd; VP9 in 4:2:0 takes an even width and height" % (w, h))
    return (w, h)


def displays(devices, guest=t3_use_cases.GUEST):
    """The displays a case's plan names, `devices` its `device` lines mapped
    onto the guest's, as (connector, {"device", "head"}), the console's
    display first. A case names its console's display last. The head is the
    display's place among the guest's displays, `guest` in the form of
    t3_use_cases.GUEST. A plan that names no display has the guest's first."""
    order = [line.split()[1] for line in guest if line.startswith("display ")]
    named = [line.split()[1] for line in devices if line.startswith("display ")]
    named = [c for c in named if c in order] or order[:1]
    named = [named[-1]] + named[:-1]
    return [(c, {"device": DEVICE, "head": order.index(c)}) for c in named]


def bdf_cell(text):
    """The character cell of the BDF font `text`, (width, height) from its
    FONTBOUNDINGBOX line, or None when it has none."""
    for line in text.splitlines():
        fields = line.split()
        if fields[:1] == ["FONTBOUNDINGBOX"] and len(fields) >= 3:
            return (int(fields[1]), int(fields[2]))
        if fields[:1] == ["STARTCHAR"]:
            break
    return None


def terminus_strikes(tree):
    """Terminus's regular strikes in the install tree `tree`, as {cell:
    the strike's BDF text}."""
    strikes = {}
    for path in sorted(glob.glob(os.path.join(tree, TERMINUS))):
        with gzip.open(path, "rt", encoding="latin-1") as f:
            text = f.read()
        cell = bdf_cell(text)
        if cell is not None:
            strikes.setdefault(cell, text)
    return strikes


def real_fonts(machine, tree):
    """Writes in place of each test font among the files of the case's
    machine, the folder `machine`, the regular strike of Terminus in `tree`
    with the same cell. Returns [(path, cell, replaced)] for each test
    font."""
    strikes = terminus_strikes(tree)
    out = []
    for folder, _, names in sorted(os.walk(machine)):
        for name in sorted(names):
            if not name.endswith(".bdf"):
                continue
            path = os.path.join(folder, name)
            with open(path, encoding="latin-1") as f:
                text = f.read()
            font = next((line for line in text.splitlines() if line.startswith("FONT ")), "")
            if not font.startswith(TEST_FONT):
                continue
            cell = bdf_cell(text)
            strike = strikes.get(cell)
            if strike is not None:
                with open(path, "w", encoding="latin-1") as f:
                    f.write(strike)
            out.append((path, cell, strike is not None))
    return out


def ink(img, stride=None):
    """The share of the pixels of `img`, one in `stride` (INK_STRIDE by
    default), that differ from the most common of them."""
    stride = stride or INK_STRIDE
    pixels = [img.data[i:i + 3] for i in range(0, len(img.data) - 2, 3 * stride)]
    if not pixels:
        return 0.0
    common = collections.Counter(pixels).most_common(1)[0][1]
    return (len(pixels) - common) / len(pixels)


def shown_span(inks, least=INK):
    """The first and the last of the frames whose ink is `inks` that show
    something, more than `least`: (first, last), the frames between them
    included. Every frame, when none shows anything."""
    shown = [n for n, share in enumerate(inks) if share > least]
    return (shown[0], shown[-1]) if shown else (0, len(inks) - 1)


def steps_slots(count, hold=STEP_SECONDS, end=END_SECONDS, rate=1):
    """The frame each slot of a video at `rate` frames a second shows, for
    `count` settled frames: each frame `hold` seconds, the last `end`
    seconds."""
    if count == 0:
        return []
    each, last = round(hold * rate), round(end * rate)
    return [n for n in range(count - 1) for _ in range(each)] + [count - 1] * last


def live_slots(times, rate, end=END_SECONDS):
    """The frame each slot of a video at `rate` frames a second shows, for
    frames captured at `times`, seconds from the first, in order: the last
    frame captured by the slot's time, so a frame that came late repeats the
    one before, and of two frames in one slot the later shows. The last
    frame shows `end` seconds more."""
    if not times:
        return []
    out, j = [], 0
    for k in range(int(times[-1] * rate + 1e-9) + 1):
        while j + 1 < len(times) and times[j + 1] <= k / rate + 1e-9:
            j += 1
        out.append(j)
    return out + [len(times) - 1] * round(end * rate)


def ffmpeg_command(frames, rate, size, out):
    """ffmpeg's command line that encodes the numbered frames `frames`, a
    pattern such as DIR/%06d.ppm, played at `rate` frames a second, to VP9
    in WebM at `out`, at `size`, (width, height), with no sound."""
    return ["ffmpeg", "-hide_banner", "-loglevel", "error", "-y",
            "-framerate", str(rate), "-i", frames,
            "-vf", "scale=%d:%d:flags=neighbor" % size,
            "-c:v", "libvpx-vp9", "-pix_fmt", "yuv420p", "-crf", str(CRF), "-b:v", "0",
            "-row-mt", "1", "-g", str(max(1, rate * 10)), "-an", out]


class Recorder:
    """Records the frames of one case as t3_use_cases plays it, and encodes
    them. t3_use_cases calls prepare() once the cases' plans are written,
    before the guest boots, begin() after the case's machine and its checks
    at the start, after_step() after each step's checks, and end() when the
    case stops; then it sets `result`, None for a case that passed or why it
    failed. `tree` is the install tree whose Terminus draws the case's test
    fonts; with none, they stay test fonts. `size` is the guest's displays'
    size while the case plays (t3_use_cases.first_size)."""

    def __init__(self, case, mode, work, log, rate=RATE, tree=None, size=SIZE):
        self.case, self.mode, self.rate, self.log = case, mode, rate, log
        self.tree = tree
        self.size = size
        self.dir = work
        self.heads = []
        # each display's frames by connector, each (seconds, path)
        self.frames = {}
        self.digests = {}
        self.t0 = None
        self.stop = threading.Event()
        self.thread = None
        self.error = None
        self.ticks = 0
        # the console's frame at the start, by its digest, and the poster's
        # path once a settled frame differs from it
        self.start = None
        self.poster = None
        self.result = "the case did not play"

    def prepare(self, plans):
        """Draws the test fonts of the case's plan, under `plans`, in
        Terminus (real_fonts)."""
        if self.tree is None:
            return
        machine = os.path.join(plans, self.case, "machine")
        for path, cell, replaced in real_fonts(machine, self.tree):
            self.log("demo: %s %s Terminus's strike of %dx%d" % (
                os.path.relpath(path, machine), "is drawn in" if replaced
                else "stays the test font: the tree holds no", cell[0], cell[1]))

    def begin(self, run):
        shutil.rmtree(self.dir, ignore_errors=True)
        os.makedirs(self.dir)
        self.heads = displays(run.plan["devices"])
        self.log("demo: recording %s on %s, mode %s" % (
            self.case, ", ".join(c for c, _ in self.heads), self.mode))
        self.t0 = time.monotonic()
        self.settle_all(run.vm)
        if self.error is None:
            self.start = self.digests[self.heads[0][0]]
        if self.mode == "live" and self.error is None:
            self.lock(run.vm)
            self.thread = threading.Thread(target=self.live, args=(run.vm,), daemon=True)
            self.thread.start()

    def after_step(self, run, step):
        if run.left is not None or self.error is not None:
            return
        connector, output = self.heads[0]
        if self.mode == "steps":
            self.settle_all(run.vm)
            if self.poster is None and self.error is None \
                    and self.digests[connector] != self.start:
                self.poster = self.frames[connector][-1][1]
        elif self.poster is None:
            path = os.path.join(self.dir, "poster.ppm")
            try:
                img = wait_stable(run.vm, path, settle=SETTLE, timeout=SETTLE_TIMEOUT,
                                  output=output)
            except RuntimeError as e:
                self.log("demo: the poster: %s" % e)
                return
            if hashlib.sha256(img.data).digest() != self.start:
                self.poster = path

    def settle_all(self, vm):
        """Keeps a settled frame of each display. A screen that keeps
        changing for SETTLE_TIMEOUT is kept as its last capture shows it. A
        display that cannot be captured stops the recording, and the case
        plays on: the recorder's failure is not the case's."""
        if self.error is not None:
            return
        at = time.monotonic() - self.t0
        try:
            for connector, output in self.heads:
                path = self.path(connector)
                try:
                    img = wait_stable(vm, path, settle=SETTLE, timeout=SETTLE_TIMEOUT,
                                      output=output)
                except RuntimeError as e:
                    if not os.path.exists(path):
                        raise
                    self.log("demo: %s: %s; the frame is its last capture" % (connector, e))
                    img = t3img.read(path)
                self.keep(connector, at, path, img)
        except (RuntimeError, OSError) as e:
            self.error = "a settled frame: %s" % e
            self.log("demo: %s" % self.error)

    def end(self, run):
        if self.thread is not None:
            self.stop.set()
            self.thread.join()
            self.thread = None
            run.vm.__dict__.pop("cmd", None)

    def path(self, connector):
        os.makedirs(os.path.join(self.dir, connector), exist_ok=True)
        return os.path.join(self.dir, connector, "c%06d.ppm" % len(self.frames.get(connector, [])))

    def keep(self, connector, at, path, img):
        """Keeps the frame `img` at `path`, captured `at` seconds in, or the
        frame before in its place when the two are the same."""
        digest = hashlib.sha256(img.data).digest()
        frames = self.frames.setdefault(connector, [])
        if frames and self.digests.get(connector) == digest:
            os.unlink(path)
            path = frames[-1][1]
        self.digests[connector] = digest
        frames.append((at, path))

    def lock(self, vm):
        """Makes the VM's QMP commands take turns, as the live mode's thread
        captures while the driver presses keys: the thread's commands and
        the driver's share one QMP connection."""
        lock = threading.Lock()
        plain = vm.cmd

        def cmd(name, **arguments):
            with lock:
                return plain(name, **arguments)
        vm.cmd = cmd

    def live(self, vm):
        """The live mode's thread: captures each display at each tick of
        `rate` a second until end(), and skips the ticks it fell behind."""
        period = 1.0 / self.rate
        tick = 1
        try:
            while not self.stop.wait(max(0.0, self.t0 + tick * period - time.monotonic())):
                at = time.monotonic() - self.t0
                for connector, output in self.heads:
                    path = self.path(connector)
                    self.keep(connector, at, path, vm.screendump(path, output))
                self.ticks += 1
                tick = max(tick + 1, int((time.monotonic() - self.t0) / period) + 1)
        except (RuntimeError, OSError) as e:
            self.error = "the live capture stopped: %s" % e
            self.log("demo: %s" % self.error)

    def span(self):
        """The first and the last frame the videos show (shown_span), by
        the console's display."""
        frames = self.frames.get(self.heads[0][0]) or []
        inks = {}
        for _, path in frames:
            if path not in inks:
                inks[path] = ink(t3img.read(path))
        return shown_span([inks[path] for _, path in frames])

    def slots(self, frames):
        if self.mode == "steps":
            return steps_slots(len(frames))
        return live_slots([at - frames[0][0] for at, _ in frames], self.rate)

    def video_rate(self):
        return 1 if self.mode == "steps" else self.rate

    def encode(self, out, name):
        """Writes each display's video and the poster under `out`, and
        returns what it wrote: [(path, frames, seconds)]."""
        if self.error:
            raise RuntimeError(self.error)
        os.makedirs(out, exist_ok=True)
        for connector, _ in self.heads:
            if not self.frames.get(connector):
                raise RuntimeError("no frame of %s was captured" % connector)
        first, last = self.span()
        written = []
        for n, (connector, _) in enumerate(self.heads):
            frames = self.frames[connector][first:last + 1]
            seq = os.path.join(self.dir, connector + ".slots")
            shutil.rmtree(seq, ignore_errors=True)
            os.makedirs(seq)
            slots = self.slots(frames)
            for k, index in enumerate(slots):
                os.link(frames[index][1], os.path.join(seq, "%06d.ppm" % k))
            opening = t3img.read(frames[0][1])
            if opening.width % 2 or opening.height % 2:
                raise RuntimeError("%s is %dx%d; VP9 in 4:2:0 takes an even width and height"
                                   % (connector, opening.width, opening.height))
            video = os.path.join(out, "%s%s.webm" % (name, "" if n == 0 else "-" + connector))
            subprocess.run(ffmpeg_command(os.path.join(seq, "%06d.ppm"), self.video_rate(),
                                          (opening.width, opening.height), video), check=True)
            written.append((video, len({p for _, p in frames}), len(slots) / self.video_rate()))
            if n == 0:
                poster = os.path.join(out, name + ".png")
                t3img.write_png(poster, t3img.read(self.poster or frames[0][1]))
                written.append((poster, 1, 0))
        return written

    def captured_rate(self):
        """The captures a second the live mode reached."""
        frames = self.frames.get(self.heads[0][0]) if self.heads else None
        if not frames or frames[-1][0] <= 0:
            return 0.0
        return self.ticks / frames[-1][0]


def shown(path):
    """`path` as a message names it: from the checkout's root when it lies
    there, else as it is."""
    path = os.path.abspath(path)
    inside = path.startswith(t3_common.ROOT + os.sep)
    return rel(path) if inside else path


@contextlib.contextmanager
def recording(rec, variants):
    """While the block runs, `rec` records the use cases' run, and the
    use-cases variant among `variants`, t3_scenario.VARIANTS, boots its
    guest's displays at the recorder's size. Both are as they were after."""
    name = t3_use_cases.VARIANT
    plain = variants[name]
    variants[name] = t3_use_cases.variant(rec.size)
    # The TUI queries the console for kitty graphics before drawing previews.
    variants[name]["tree_features"].append("images")
    t3_use_cases.RECORDER = rec
    try:
        yield
    finally:
        t3_use_cases.RECORDER = None
        variants[name] = plain


def run(args, log):
    """Plays the case with a recorder and writes its videos."""
    import t3
    import t3_impl
    import t3_runner
    import t3_scenario
    variant = t3_use_cases.VARIANT
    if args.case not in t3_use_cases.case_names():
        raise SystemExit("no use case %s; the cases are under %s" % (
            args.case, rel(t3_use_cases.CASES_DIR)))
    if shutil.which("ffmpeg") is None:
        raise SystemExit("ffmpeg is not installed; the videos are encoded with it")
    base, target = t3_scenario.base_of(variant)
    if not os.path.exists(base):
        raise SystemExit("no base image at %s; run `make %s`" % (rel(base), target))
    name = args.name or args.case.rsplit("/", 1)[-1]
    tree = args.tree or t3_common.TREE
    rec = Recorder(args.case, args.mode, os.path.join(RUNDIR, variant, "demo-video"), log,
                   rate=args.rate, tree=tree, size=args.size)
    t3_runner.raise_on_sigterm(log)
    with t3_runner.run_lock(), recording(rec, t3_scenario.VARIANTS):
        if args.tree:
            impl = t3_impl.tree(tree, features=t3.tree_features(None, [variant]))
        else:
            features = t3.tree_features(None, [variant])
            t3.build_tree(args.tree_target, tree, features, log)
            impl = t3_impl.tree(tree, features=features)
            t3.record_tree(impl)
        impl["features"] = t3.build_features([variant], impl["tree_features"], log)
        impl["fonts"] = t3.build_fonts([variant], log)
        impl["text_fonts"] = t3.text_fonts([variant], log)
        log("demo: the guest's displays at %dx%d" % args.size)
        t3_scenario.variant_job(variant, impl, log)
    if rec.result is not None:
        log("demo: %s did not pass, so no video is written: %s" % (args.case, rec.result))
        return 1
    written = rec.encode(args.out, name)
    if args.mode == "live":
        log("demo: the live mode captured %.1f frames a second, asked for %d"
            % (rec.captured_rate(), args.rate))
    for path, frames, seconds in written:
        if path.endswith(".webm"):
            print("%s: %d B, %d distinct frames, %.1f s at %d frames a second"
                  % (shown(path), os.path.getsize(path), frames, seconds, rec.video_rate()))
        else:
            print("%s: %d B, the poster" % (shown(path), os.path.getsize(path)))
    return 0


def parse_args(argv=None):
    """The command line `argv`, parsed."""
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--case", required=True,
                    help="the use case, such as looks/make-a-look-and-use-it-on-the-console")
    ap.add_argument("--mode", choices=MODES, default="steps",
                    help="steps: a settled frame after each step; live: frames at --rate")
    ap.add_argument("--rate", type=int, default=RATE, metavar="N",
                    help="the live mode's frames a second (default %d)" % RATE)
    ap.add_argument("--size", default="%dx%d" % SIZE, metavar="WxH",
                    help="the guest's displays' size (default %dx%d)" % SIZE)
    ap.add_argument("--out", default=os.path.join(t3_common.ROOT, "target", "demo-video"),
                    metavar="DIR", help="where NAME.webm and NAME.png go")
    ap.add_argument("--name", help="the files' name (default the case's last part)")
    ap.add_argument("--tree-target", default="install-tree", metavar="TARGET",
                    help="the make target that builds the install tree")
    ap.add_argument("--tree", metavar="DIR", help="an install tree built already")
    args = ap.parse_args(argv)
    if args.rate < 1:
        ap.error("--rate must be at least 1")
    try:
        args.size = parse_size(args.size)
    except ValueError as e:
        ap.error("--size: %s" % e)
    return args


def main(argv=None):
    return run(parse_args(argv), Logger())


if __name__ == "__main__":
    sys.exit(main())
