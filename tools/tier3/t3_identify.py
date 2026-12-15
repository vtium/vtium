"""Tier 3's check of `vtium identify` on real DRM (ADR-1401 D12).

The check CASE runs after the usb-keyboards variant's other checks of the
running console, with tty2's vtium on screen and the second vtium that the
VT switch left on tty3 behind it. The session's user, who is logged in on
tty2's console and is not root, runs `vtium identify` with no --vt
(guest/screens/identify.sh). The command reads the VT on screen from tty0's
`active` and asks that VT's vtium over its control socket, whose root
process passes the request to its drawing process, which labels each lit
display with its name and its head's for 5 s.

The check judges the script's account and two captures of the display:
the one while the label shows, which is the case's capture and is judged
by its baseline, and the one after the label has gone. The two must differ,
and only in the top quarter of the display, where vtium draws its box.
"""

import os

import t3_devices
from t3_qemu import wait_stable

CASE = "identify"

CHECKS = {
    CASE: "vtium identify, run with no --vt by the session's user, who is not root, while "
          "tty2's vtium is on screen and a second vtium runs on tty3. Correct: the command "
          "exits 0 and says the vtium on VT 2 labels its displays; the display shows a box "
          "at its top that names the display, by its connector, and its head; and the box "
          "goes by itself a few seconds later, leaving the rest of the screen as it was.",
}

# How long the label may take to go: its 5 s from its first frame, and
# room for a loaded host.
GONE_WITHIN = 30


def parse(lines):
    """The guest's account (screens/identify.sh): (vtium identify's exit
    status, what it said), each None when the script did not report it."""
    code = said = None
    for line in lines:
        if line.startswith("T3-IDENTIFY-EXIT "):
            code = line.split()[1] if len(line.split()) > 1 else ""
        elif line.startswith("T3-IDENTIFY-SAID "):
            said = line[len("T3-IDENTIFY-SAID "):].strip()
    return code, said


def judge_said(code, said):
    """None when vtium identify exited 0 and said that the vtium on VT 2,
    the VT on screen, labels its displays; else why."""
    if code != "0":
        return "vtium identify exited %r and said %r" % (code, said)
    if not said or not said.startswith("The vtium on VT 2 "):
        return "vtium identify asked another vtium than VT 2's, the VT on screen: %r" % said
    return None


def changed_rows(a, b):
    """The rows in which images `a` and `b`, of one size, differ."""
    return [y for y in range(a.height) if a.row(y) != b.row(y)]


def judge_label(shown, gone):
    """None when capture `shown`, with the label, and capture `gone`, after
    it, differ in the top quarter of the display alone; else why."""
    if (shown.width, shown.height) != (gone.width, gone.height):
        return "the captures differ in size: %dx%d and %dx%d" % (
            shown.width, shown.height, gone.width, gone.height)
    rows = changed_rows(shown, gone)
    if not rows:
        return "the display showed no label: the screen while it should show and after are the same"
    if rows[-1] >= shown.height // 4:
        return ("the label's change reaches row %d, below the top quarter of the %d rows"
                % (rows[-1], shown.height))
    return None


def run(_v, vm, work, caps, errors, log, timeout=60):
    """The check CASE: runs screens/identify.sh, judges its account, then
    captures the display once it has settled showing the label, the case's
    capture, and again once it has settled without it."""
    try:
        before = wait_stable(vm, os.path.join(work, "wait.ppm"))
        code, said = parse(t3_devices.run_screen(vm, CASE, timeout))
        log("%s: vtium identify exited %s and said %r" % (CASE, code, said))
        why = judge_said(code, said)
        if why:
            raise RuntimeError(why)
        path = os.path.join(work, CASE + ".ppm")
        shown = wait_stable(vm, path, want=lambda img: img.data != before.data)
        try:
            gone = wait_stable(vm, os.path.join(work, CASE + "-gone.ppm"), timeout=GONE_WITHIN,
                               want=lambda img: img.data != shown.data)
        except RuntimeError as e:
            raise RuntimeError("the display showed no label, or the label did not go within "
                               "%d s: %s" % (GONE_WITHIN, e)) from None
        why = judge_label(shown, gone)
        if why:
            raise RuntimeError(why)
        rows = changed_rows(shown, gone)
        log("%s: the label showed in rows %d to %d and went" % (CASE, rows[0], rows[-1]))
        caps[CASE] = path
    except RuntimeError as e:
        errors[CASE] = str(e)
        log("%s: %s" % (CASE, e))

