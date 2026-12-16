"""Tier 3's pointer case: the pointer moved with QMP, the arrow read from
the screen, and the guest's DRM state read to show that no plane other than
the primary carries it.

vtium draws the mouse arrow into the frame on every display and sets up no
cursor plane (ADR-1304 D7), so QEMU's screendump shows the arrow. The case
moves the pointer with QMP's input-send-event, which q35's VMware mouse
(vmport) takes and the guest's vmmouse driver reports as absolute axes, a
virtual mouse to vtium. After each move it has the guest print the atomic
state the kernel keeps in debugfs (/sys/kernel/debug/dri/N/state) on the
event port, where no plane besides the primary may show a framebuffer, and
reads the screen, where the arrow's white fill lies in the box of the
arrow's image. Once the pointer hides, 20 s after its last move, no white
pixel is left in the boxes it showed in.

The arrow's box is worked out as vtium works it out (vtium-platform's
absolute axis, vtium's grid and the renderer's arrow): the mouse's axis
scaled to the grid's pixels, the grid placed on the display as `origin`
places it, and the arrow's corner its hotspot up and left of the pointer,
the arrow a cell tall.

The showcase shows the pointer in a scene's picture the same way. A scene
asks for the pointer on a cell (`pointed`), and the driver moves it there
with QMP (`aim`) and captures the screen once the arrow shows in it.
"""

import re

import t3_heads

CASE = "pointer-frame"

CHECKS = {
    CASE: "The pointer moved twice with QMP's input-send-event, the screen and the guest's "
          "DRM state read after each move, and again once the pointer hid, with keys typed "
          "meanwhile. Correct: after each move the screen shows the arrow's white fill in the "
          "arrow's box, its corner the hotspot up and left of the pixel the mouse points at, "
          "and no plane other than the primary shows a framebuffer; once hidden, no white "
          "pixel is left in the boxes the arrow showed in.",
}

# QMP's absolute axes run from 0 to 0x7fff (INPUT_EVENT_ABS_MAX); the VMware
# mouse doubles each value, and the guest's vmmouse driver gives each axis
# the range 0 to 0xffff.
ABS_MAX = 0x7FFF
DEVICE_MAX = 0xFFFF
# The two places the pointer is moved to, in QMP's units: a quarter and
# three quarters across, a quarter and a half down.
MOVES = [(0x2000, 0x2000), (0x6000, 0x4000)]
# The pointer hides this long after its last move (vtium's
# pointer-hide-timeout default), and the case waits this long more for it.
HIDE_S = 20
HIDE_SLACK_S = 25

# The guest's dump on the event port, between these lines (screens/pointer.sh).
BEGIN, END, ERROR = "T3-PLANE-BEGIN", "T3-PLANE-END", "T3-PLANE-ERROR"

_PLANE = re.compile(r"^plane\[(\d+)\]: (.*)$")
_POS = re.compile(r"^crtc-pos=(\d+)x(\d+)([+-]\d+)([+-]\d+)$")


def move_events(x, y):
    """QMP input-send-event's events putting the tablet at `x`, `y`."""
    return [{"type": "abs", "data": {"axis": "x", "value": x}},
            {"type": "abs", "data": {"axis": "y", "value": y}}]


def hotspot(cell_h):
    """The arrow's hotspot on an unturned display: its outline's width each
    way, one pixel and one more for each 32 of its height, which is the
    cell's, kept from 8 to 64 (crates/vtium-render/src/arrow.rs)."""
    h = min(max(cell_h, 8), 64)
    return h // 32 + 1


def origin(display, cell, smooth=False):
    """The display pixel where the grid's top left lies on an unturned
    `display` (w, h) of `cell` (w, h) cells. The grid fills as many whole
    cells as the display holds. With smooth scrolling off, the grid is
    centred on both axes: the top gets half the spare lines, rounded down,
    and the left half the spare columns, so an odd spare pixel goes to the
    bottom or the right. With smooth scrolling on (`smooth`), the grid's
    last row touches the display's bottom edge, so every spare line lies
    above it, and across it stays centred.

    References:
    - ADR-1310 D10: the grid flush to the bottom edge while smooth
      scrolling is on, and centred across.
    - ADR-1310 D12, "With smooth scrolling off": the grid centred on both
      axes."""
    (w, h), (cw, ch) = display, cell
    spare_x, spare_y = w - w // cw * cw, h - h // ch * ch
    return (spare_x // 2, spare_y if smooth else spare_y // 2)


_SECTION = re.compile(r"^\[(\S+)(?:\s+(\S+))?\]$")
_KEY = re.compile(r"^([a-z0-9-]+)\s*=\s*(.*?)\s*$")
# A display group's heading, [display-group NAME], and its old spelling
# [head NAME], which vtium reads as the new one for one release
# (ADR-1520 D8).
_DISPLAY_GROUP = ("display-group", "head")


def smooth_scrolls(conf, features):
    """Whether smooth scrolling is on for the first head of the vtium.conf
    text `conf`, in a console built with `features`. The value that wins
    is the head's own `smooth-scroll`, else its look's, else the top
    level's, and it is off when none sets it. The head's look is the one
    its `look` names, or `default` when it names none; a configuration
    with no [look default] section takes the settings above its first
    section. Smooth scrolling is on only where that value is `on` and the
    console is built with the feature `smooth-scroll`.

    References:
    - ADR-1310 D7: the key at the top level, in a look and in a head, the
      head's value winning over its look's.
    - ADR-1310 D10, "Every build": smooth scrolling on only in a build
      with the feature `smooth-scroll`.
    - ADR-1520 D8: the heading [display-group NAME], and [head NAME] read
      as it for one release."""
    top, looks, heads = {}, {}, []
    keys = top
    for line in conf.splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        m = _SECTION.match(line)
        if m:
            keys = {}
            if m.group(1) == "look" and m.group(2):
                looks[m.group(2)] = keys
            elif m.group(1) in _DISPLAY_GROUP and m.group(2):
                heads.append(keys)
            continue
        m = _KEY.match(line)
        if m:
            keys[m.group(1)] = m.group(2)
    head = heads[0] if heads else {}
    look = looks.get(head.get("look", "default"), {})
    value = head.get("smooth-scroll") or look.get("smooth-scroll") or top.get("smooth-scroll")
    return value == "on" and "smooth-scroll" in features


def variant_smooth(variant):
    """Whether smooth scrolling is on for the console of the tier 3 variant
    `variant` (a variant's dict): `smooth_scrolls` on the vtium.conf the
    variant installs and the features it names, "features" for a console
    built for the variant alone, else "tree_features"."""
    features = variant.get("features")
    features = (features.replace(",", " ").split() if features is not None
                else variant.get("tree_features", ()))
    return smooth_scrolls(t3_heads.guest_conf(variant), features)


def corner(at, display, cell, smooth=False):
    """Where the arrow's top left goes for the pointer moved to `at`
    (x, y in QMP's units) on a `display` (w, h) of `cell` (w, h) cells: the
    mouse's axis scaled to the grid's pixels and kept on its last one, from
    the grid's origin on the display, which `smooth` places as `origin`
    says, less the hotspot."""
    out = []
    hot = hotspot(cell[1])
    for v, side, c, o in zip(at, display, cell, origin(display, cell, smooth)):
        grid = side // c * c
        p = min(2 * v * grid // DEVICE_MAX, grid - 1)
        out.append(o + p - hot)
    return tuple(out)


def aim(target, display, cell):
    """QMP's absolute axis values that put the pointer on the middle pixel
    of the character cell `target` (column, row from 0) of a `display` (w,
    h) in `cell` (w, h) cells: corner's scaling run backwards, each value
    the smallest that reaches the pixel."""
    out = []
    for n, side, c in zip(target, display, cell):
        grid = side // c * c
        p = n * c + c // 2
        out.append(-(-p * DEVICE_MAX // (2 * grid)))
    return tuple(out)


# A showcase scene that wants the pointer reports, on the event port, the
# cell to point at and its cell size (screens/showcase.inc, point_at).
_POINT = re.compile(r"^T3-POINT (\d+) (\d+) cell=(\d+)x(\d+)$")


def pointed(events, name):
    """((column, row), (cell w, cell h)) that screen `name` asked the
    pointer onto, from the event port's lines `events` after the screen
    before it ended and up to its own T3-DONE; None when it asked for
    none."""
    seen = None
    for e in events:
        if e == "T3-DONE %s" % name:
            return seen
        if e.startswith("T3-DONE "):
            seen = None
        m = _POINT.match(e)
        if m:
            g = [int(v) for v in m.groups()]
            seen = ((g[0], g[1]), (g[2], g[3]))
    return None


def arrow_pixels(img, at, cell_h):
    """The white pixels of `img` in the box of an arrow whose top left is
    `at` (x, y): a square a cell tall, `cell_h`, kept from 8 to 64 pixels as
    the arrow is, which holds the arrow, a cell tall and narrower than it is
    tall. The arrow's fill is white, and vtium's default palette draws no
    text in white."""
    side = min(max(cell_h, 8), 64)
    x0, y0 = at
    out = 0
    for y in range(max(0, y0), min(img.height, y0 + side)):
        row = img.row(y)
        for x in range(max(0, x0), min(img.width, x0 + side)):
            out += row[x * 3:x * 3 + 3] == b"\xff\xff\xff"
    return out


def planes(state):
    """The planes of a DRM atomic state dump: [{"id", "name", "crtc", "fb",
    "pos"}], "pos" as (w, h, x, y) or None. A plane's properties are the
    lines indented once under its "plane[N]: NAME" line; its framebuffer's
    details, indented further, are passed over."""
    out, cur = [], None
    for raw in state.splitlines():
        m = _PLANE.match(raw)
        if m:
            cur = {"id": int(m.group(1)), "name": m.group(2), "crtc": None, "fb": 0,
                   "pos": None}
            out.append(cur)
            continue
        if not raw.startswith("\t"):
            cur = None
        if cur is None or raw.startswith("\t\t"):
            continue
        line = raw.strip()
        key, _, value = line.partition("=")
        if key == "crtc":
            cur["crtc"] = value
        elif key == "fb":
            cur["fb"] = int(value) if value.isdigit() else 0
        elif key == "crtc-pos":
            p = _POS.match(line)
            cur["pos"] = tuple(int(g) for g in p.groups()) if p else None
    return out


def shown(state, display):
    """The planes of `state` other than one covering the whole `display`
    that show a framebuffer on a CRTC, which vtium never uses: it draws the
    arrow into the frame."""
    return [p for p in planes(state)
            if p["fb"] and p["crtc"] not in (None, "(null)") and p["pos"]
            and p["pos"][:2] != tuple(display)]


def dump(events, since=0):
    """The guest's state dump in the event port's text `events` after offset
    `since`: (the state, None), or (None, why) when the guest printed none or
    could not read it."""
    text = events[since:]
    if ERROR in text:
        line = text[text.index(ERROR):].splitlines()[0]
        return None, "the guest could not read the DRM state: %s" % line
    if BEGIN not in text or END not in text:
        return None, "the guest printed no DRM state"
    body = text[text.index(BEGIN) + len(BEGIN):text.index(END)]
    return body.split("\n", 1)[-1], None


def judge(state, img, display, cell_h, want, seen):
    """Why a reading failed: `state` the guest's DRM state, `img` the
    screen, `want` the arrow's corner, or None for the pointer hidden, and
    `seen` the corners the arrow showed at before. None when it passed."""
    planes_on = shown(state, display)
    if planes_on:
        return ("plane %s shows framebuffer %d at %s, and vtium draws the arrow into the "
                "frame alone" % (planes_on[0]["name"], planes_on[0]["fb"], planes_on[0]["pos"]))
    if want is None:
        for at in seen:
            n = arrow_pixels(img, at, cell_h)
            if n:
                return "the pointer hid, but %d white pixels are left in its box at %s" % (n, at)
        return None
    if not arrow_pixels(img, want, cell_h):
        return "the screen shows no arrow in its box at %s" % (tuple(want),)
    return None
