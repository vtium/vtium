"""Tier 3's check of the live trial of a look, end to end.

A program in a session can ask vtium to try a look on its console with
OSC 50, and vtium keeps the look only once a person presses k there within
vtium's count of 10 s.

The variant trial runs vtium as the packages build it: a console built with
session-processes, which builds split too, so vtium runs as a root process,
a compositor and a session process for each console. Its guest is
heads-survive's, with the head file guest/heads/trial.conf: one head with
two consoles under an open policy. The scenario logs in on the first
console, so a shell runs there.

- trial-look: the logged-in shell, as the user tester, prints OSC 50's
  `trial:look:` with a look of palette = solarized, the request any program
  in the session may send with no root. It crosses from the console's
  session process to the compositor. While the trial's notice shows, the
  background must be solarized's. k typed on the console's keyboard keeps
  the look, so the background stays solarized's, and `trial:?` from the
  shell must then read `trial:kept:warm`, which crosses back to the session
  process: the shell writes the reply where the agent reads it.

The check keeps the last screen, judged by no baseline. The trial of an
installed vtium.conf, which vtium-config asks for on the control socket, is
checked in vtium-config's own repository.

References:
- ADR-1400 D4: the privilege split with a session process for each console.
- The UI spec's rules on every screen, rules 4 and 5 (docs/design-notes/vtium-config/ui-spec/every-screen.md): any program in the session may ask for the trial of a look, and vtium counts the countdown.
"""

import base64
import collections
import os
import time

import t3_heads
import t3_sessions
from t3_qemu import not_blank, wait_stable

LOOK = "trial-look"
CASES = [LOOK]

CHECKS = {
    LOOK: "a program in the logged-in shell asks with OSC 50's trial:look: for the trial of a "
          "look with palette = solarized, as its user with no root: the console draws solarized "
          "while the "
          "trial's notice shows, k typed on the console keeps it, and the shell's trial:? reads "
          "trial:kept:warm, each crossing between the session process and the compositor (the "
          "UI spec's rules on every screen, rules 4 and 5; ADR-1400 D4)",
}

# The look trial-look asks for, and the shell's lines that ask for its trial
# and write the reply to `trial:?` where the agent reads it as the answer
# `look`, with ESC and BEL taken out. The terminal holds the reply back
# from no read, so the shell reads it with a time limit of 2 s.
LOOK_TEXT = "[look warm]\npalette = solarized\n"
LOOK_ASK = "printf '\\033]50;trial:look:%s\\007'\n" % base64.b64encode(
    LOOK_TEXT.encode()).decode()
LOOK_QUERY = ("stty -echo -icanon min 0 time 20; printf '\\033]50;trial:?\\007'; "
              "r=$(dd bs=64 count=1 2>/dev/null | tr -d '\\033\\007'); stty sane; "
              "echo \"$r\" > /tmp/t3-answer-look\n")
# What the agent reads of that reply once k kept the look.
LOOK_KEPT = "]50;trial:kept:warm"

# The background of the palette the look names
# (crates/vtium-term/src/palette.rs).
SOLARIZED = (7, 54, 66)

# How long the screen may take to show the look's palette once the shell
# asked, well within the count of 10 s, and the shell to answer.
SHOWN_TIMEOUT = 6
ANSWER_TIMEOUT = 30


def judge_shape(sessions):
    """Why the agent's answer to `sessions` (t3_sessions.parse_sessions)
    shows vtium on tty2 not running as the packages build it, a root
    process with a drawing process and a session process of its own, or
    None."""
    unit = sessions["units"].get("tty2")
    if unit is None or unit[1] in ("", "0"):
        return "vtium's unit on tty2 runs no process"
    if not sessions["drawers"].get("tty2"):
        return "vtium on tty2 runs no drawing process, so it runs as one process"
    own = [s for s in sessions["sessions"].get("tty2", []) if s["parent"] == unit[1]]
    if not own:
        return "vtium on tty2 runs no session process of its own, so it does not run as the " \
               "packages build it"
    return None


def background(img):
    """The color most of the screen `img` shows, as (r, g, b)."""
    data = img.data
    counts = collections.Counter(data[i:i + 3] for i in range(0, len(data), 3))
    return tuple(counts.most_common(1)[0][0])


def wait_background(vm, path, want, timeout, what):
    """The screen once its background (background) is `want`, captured to
    `path` until then, or a RuntimeError that says `what` it should show
    and what it showed."""
    deadline = time.time() + timeout
    while True:
        img = vm.screendump(path)
        seen = background(img)
        if seen == want:
            return img
        if time.time() > deadline:
            raise RuntimeError("the screen's background is %s, not %s, %s" % (
                "#%02x%02x%02x" % seen, "#%02x%02x%02x" % want, what))
        time.sleep(0.2)


def packaged(vm, when):
    """Raises a RuntimeError when vtium on tty2 does not run as the
    packages build it (judge_shape), `when` it should."""
    why = judge_shape(t3_sessions.parse_sessions(vm.ask("sessions")))
    if why:
        raise RuntimeError("%s: %s" % (when, why))


def check_look(v, vm, work, caps, errors, log):
    """trial-look (CHECKS): the trial of a look that a program in the
    logged-in shell asks for, the screen read while it shows, k typed on
    the console, the screen once the look is kept, and the shell's
    `trial:?`."""
    case = LOOK
    path = os.path.join(work, case + ".ppm")
    want = SOLARIZED
    try:
        packaged(vm, "before the trial")
        old = background(wait_stable(vm, path, want=not_blank))
        if old == want:
            raise RuntimeError("the screen's background is solarized's before the trial, so "
                               "the look's palette cannot be told from it")
        vm.type(LOOK_ASK)
        wait_background(vm, os.path.join(work, case + "-trial.ppm"), want, SHOWN_TIMEOUT,
                        "while the trial of the look a program asked for shows")
        # the count starts once the notice is drawn, in the frames that
        # follow the look's, and only then does k answer the trial
        time.sleep(1)
        vm.type("k")
        wait_stable(vm, path, settle=1.0, timeout=60, want=lambda img: background(img) == want)
        vm.type(LOOK_QUERY)
        deadline = time.time() + ANSWER_TIMEOUT
        while True:
            answer = t3_heads.ask_ptys(vm)["answers"].get("look")
            if answer == LOOK_KEPT:
                break
            if time.time() > deadline:
                raise RuntimeError("the shell's trial:? read %r, not %r, once k kept the look"
                                   % (answer, LOOK_KEPT))
            time.sleep(0.5)
        log("%s: trial:? read %s" % (case, answer))
        wait_stable(vm, path, settle=1.0, timeout=60, want=lambda img: background(img) == want)
        packaged(vm, "after the trial")
    except (RuntimeError, OSError) as e:
        errors[case] = str(e)
        return
    caps[case] = path


CHECK_RUNS = {LOOK: check_look}
