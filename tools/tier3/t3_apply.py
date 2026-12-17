"""Tier 3's check of vtium-config's privileged step, run as root.

`vtium-config apply DIR` is the step that installs an install bundle into
the system's directories, run as root through sudo. Its check copies each
font set the bundle writes into a private folder under /run, and it writes
font sets only into a frits' directory that passes the console's own
ownership walk. Unit tests run apply as an ordinary user, so only a guest
shows the root path.

The variant apply-root runs on the minspec machine with the minimal
configuration, as 2d-potato-min does. Once vtium shows its login prompt,
the agent's request `apply-root` (guest/t3-agent) builds a bundle in a
folder of root's own. Its MANIFEST writes the new font set
fonts/t3-apply.vtfrit, the built-in Unscii-8 alone in its 8x8 cell, and a
vtium.conf that names the set at its top level, with the installed
vtium.conf's SHA-256. The agent runs /usr/bin/vtium-config apply on it with
no options, so the targets are the system's. apply's check runs
/usr/bin/vtium, and root may not name another console, so for this one
install the agent moves the console aside and puts a small program in its
place. The program writes down each copy of a font set the check is given,
with the owner and mode of the folder that holds the copy, and then runs the
console with the same arguments. The agent then puts the console back.
Next it builds a second bundle for the set t3-open, opens the frits'
directory to every user with chmod 0777, runs apply again, and gives the
directory its mode back. Last it stops vtium's unit on tty2 and starts it
again, so the new vtium reads the new vtium.conf.

apply tries an install that writes vtium.conf on the running vtium first,
and writes /etc/vtium only once a person presses k on the trial's VT
(ADR-1401 D12). The agent plays that person: before the first apply it
makes a keyboard of its own through uinput, and once apply says the trial
shows, it presses k there, again if apply does not say within 3 s that the
trial is kept. The check needs apply to say that the trial was kept.

The check passes when the first apply exits 0 and wrote both files, the set
is root's with mode 644, and vtium.conf names it. Its check must have read
one copy of the set, in a folder /run/vtium-config-apply-* that is root's
with mode 700, and /run must hold none of apply's private folders
afterwards. So the check tells a folder made under /run and removed apart
from one never made there. The console must be back as it was. The second
apply must exit with a failure in the walk's words, say that nothing was
installed, write neither file and leave nothing in /run, and the directory
must have its mode back.

The new vtium must log that its font is the frit t3-apply, that its cell
is 8x8, and that the font helper generated the set's glyphs at 8x8. It must
log no warning about the frit and no failure of the font helper, which
would leave it drawing its built-in font. Last it must draw a screen that
is not blank. The capture is that screen, judged by no baseline.

The variant's first case, apply-revert, comes before apply-root and runs
the trial no key answers. The agent's request `apply-revert` runs apply on
a bundle that writes the font set t3-revert and a vtium.conf that names it,
and presses no key, so the trial's count runs out. apply must exit with a
failure, say that the trial on VT 2 went back and that nothing was
installed, and leave /etc/vtium as it was, file for file, with nothing left
in /run. vtium must be the same process before and after, and log that
it went back to the configuration it ran before the trial, and why: its
own count of 10 s ended, or apply asked it to revert. vtium counts the
trial's countdown itself, and apply counts the same 10 s and sends
`revert` at their end, so either may come first. Then
the login prompt must still answer: a letter typed on the console shows,
and BackSpace takes it away again, so the keys reach the session once
more. The capture is the login prompt once the letter is gone, judged by
no baseline.

References:
- ADR-1403 D8, "What `install` does": apply's check reads root's copies of the bundle's font sets from a private folder under /run, and apply checks the frits' directory with the console's walk before it writes there.
- ADR-1401 D10: the ownership check that every installed font set and the folders above it pass.
- ADR-1401 D12: apply tries vtium.conf on the running vtium, writes /etc/vtium once k is pressed, and goes back when no key or another key answers the trial.
"""

import os
import re

from t3_qemu import not_blank, wait_stable

CASE = "apply-root"
REVERT_CASE = "apply-revert"

CHECKS = {
    CASE: "As root, vtium-config apply installs a bundle that writes the font set t3-apply and "
          "a vtium.conf naming it: the set is root's with mode 644, no private folder of "
          "apply's is left in /run, and vtium started again draws with the set. A second "
          "bundle into the frits' directory at mode 0777 is refused, writes nothing and "
          "leaves nothing in /run (ADR-1403 D8). The agent presses k on the trial, so the "
          "install is kept (ADR-1401 D12)",
    REVERT_CASE: "As root, vtium-config apply tries a vtium.conf that names a new font set, and "
                 "no key answers the trial: apply says the trial went back and nothing was "
                 "installed, /etc/vtium holds what it held before, the same vtium logs that "
                 "its count ended or apply asked it to revert, and goes back to its "
                 "configuration, and the login prompt still answers the keys (ADR-1401 D12)",
}

# How long the agent may take for both installs, each of which runs the
# console's check, and for stopping and starting vtium's unit.
APPLY_TIMEOUT = 180
# The line the new vtium logs once it has chosen the installed set
# (crates/vtium/src/app/fonts.rs).
FONT_LINE = "the font is the frit t3-apply"
# The line the new vtium logs once the font helper has generated the set's
# glyphs in the set's own 8x8 cell (crates/vtium/src/helper/answers.rs), and the
# cell its display line names (crates/vtium/src/app/drawing.rs).
GLYPHS_LINE = "the font's glyphs at 8x8 are generated"
CELL = "cell size 8x8"
# The start of the line vtium logs when the font helper cannot draw the set
# and vtium falls back to its built-in font (crates/vtium/src/helper/process.rs).
HELPER_FAILED = "the font helper could not draw the font"
# The parts of vtium's lines about the font helper that name it after the
# line's first sentence (crates/vtium/src/helper/words.rs): the font helper
# sent more warnings than vtium logs, and a restart that added the set's
# fonts one at a time found none that makes it fail.
HELPER_TROUBLE = ("The font helper sent more than", "and goes on with the font helper")
# A copy of the set that apply's check reads: its path, and the owner and
# mode of the folder that holds it, as the agent's program writes them down.
CHECKED_COPY = re.compile(r"/run/vtium-config-apply-[^/ ]+/t3-apply\.vtfrit root 700")
# Terminal escape sequences, left out of the console log before it is read.
ESCAPES = re.compile(r"\x1b\[[0-9;?!]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)")
# The middle of apply's refusal of a frits' directory the console would
# refuse, after the directory's path (crates/vtium-config-core/src/apply/
# words.rs, writes_none_there).
OPEN_REFUSAL = "because vtium reads no font set there:"
# The frits' directory in the guest.
FRITS = "/etc/vtium/fonts"
# How long the agent may take for the trial no key answers: apply's check,
# the trial's count of 10 s and its going back.
REVERT_TIMEOUT = 120
# The line vtium logs when a trial goes back (crates/vtium/src/app/words.rs,
# WENT_BACK), and the start of apply's lines that say the trial was kept or
# went back (crates/vtium-config-core/src/apply/trial.rs).
WENT_BACK = "vtium restored the configuration that was active before the live trial."
# Why a trial went back, as vtium logs it before it goes back: apply asked
# it to revert, the connection that asked for the trial closed, or the
# trial's own time limit ran out (crates/vtium/src/app/words.rs, and for
# the first two under the privilege split the root process's
# crates/vtium/src/broker/words.rs: REVERT_ASKED, TRIAL_CLOSED and
# TRIAL_TIMED_OUT).
REVERT_ASKED = "A request asked vtium to revert the new configuration of the live trial."
TRIAL_CLOSED = ("vtium goes back to the configuration from before the live trial. The connection "
                "that asked for the live trial closed before vtium-config installed the new "
                "configuration.")
TRIAL_TIMED_OUT = ("vtium goes back to the configuration that ran before because the time for "
                   "the live trial ran out.")
# How long vtium may take to log why a trial went back once apply ended.
LOG_TIMEOUT = 10
TRIAL_KEPT = "trial kept "
# The line apply says when it installed nothing
# (crates/vtium-config-core/src/apply/words.rs, NOTHING_INSTALLED).
NOTHING_INSTALLED = "vtium-config did not install anything."
TRIAL_REVERTED = "trial reverted "
# The letter typed on the login prompt after the trial went back.
TYPED = "t"


def parse_apply(lines):
    """The agent's answer to `apply-root` as a dict: for each of the two
    runs, "apply" and "open", a dict of "said" (apply's output lines),
    "checked" (each copy apply's check read, as "PATH OWNER MODE"),
    "keyboard" (what the agent's keyboard said: "made", then "pressed k"
    for each press),
    "console" ("kept" when the console is back as it was), "status",
    "frit" ("OWNER MODE" or "none"), "left" and "conf" (counts),
    each None when the answer lacks it; then "was" and "mode" (the frits'
    directory's mode before and once restored), "before", "started", "state" and
    "after", as t3_builtin.parse_bare reads them."""
    runs = {k: {"said": [], "checked": [], "keyboard": [], "console": None, "status": None,
                "frit": None, "left": None, "conf": None}
            for k in ("apply", "open")}
    out = {"apply": runs["apply"], "open": runs["open"], "was": None, "mode": None, "before": None,
           "started": False, "state": None, "after": None}
    for line in lines:
        words = line.split()
        if len(words) >= 2 and words[0] in runs:
            run, key, rest = runs[words[0]], words[1], line.split(None, 2)[2:]
            rest = rest[0] if rest else ""
            if key == "said":
                run["said"].append(rest)
            elif key in ("checked", "keyboard"):
                run[key].append(rest)
            elif key in ("status", "left", "conf") and rest.isdigit():
                run[key] = int(rest)
            elif key in ("frit", "console"):
                run[key] = rest
            elif key in ("was", "mode") and words[0] == "open":
                out[key] = rest
        elif len(words) == 2 and words[0] == "before" and words[1].isdigit():
            out["before"] = int(words[1]) or None
        elif words[:1] == ["started"]:
            out["started"] = True
        elif len(words) == 3 and words[0] == "unit":
            out["state"] = words[2]
        elif len(words) == 3 and words[0] == "vtium" and words[1].isdigit():
            out["after"] = int(words[1])
    return out


def apply_verdict(answer):
    """Why the agent's parsed answer to `apply-root` (parse_apply) shows an
    install as root that failed or left something behind, a refusal that
    did not happen, or no new vtium, or None."""
    ok, bad = answer["apply"], answer["open"]
    said = "; ".join(ok["said"]) or "nothing"
    pressed = ok["keyboard"].count("pressed k")
    if ok["status"] != 0:
        return "apply as root exited %s, the agent having pressed k %d times (its keyboard " \
            "said %s): %s" % (ok["status"], pressed, "; ".join(ok["keyboard"]) or "nothing", said)
    if not any(line.startswith(TRIAL_KEPT) for line in ok["said"]):
        return "apply as root did not say that the trial was kept: %s" % said
    lines = [" ".join(line.split()) for line in ok["said"]]
    for path in (FRITS + "/t3-apply.vtfrit", "/etc/vtium/vtium.conf"):
        if "wrote %s" % path not in lines:
            return "apply as root did not write %s: %s" % (path, said)
    if ok["frit"] != "root 644":
        return "the installed font set is %s, not root's with mode 644" % ok["frit"]
    if ok["conf"] != 1:
        return "the installed vtium.conf names t3-apply on %s lines, not 1" % ok["conf"]
    if len(ok["checked"]) != 1 or not CHECKED_COPY.fullmatch(ok["checked"][0]):
        return ("apply's check did not read one copy of t3-apply in a folder of root's "
                "under /run with mode 700: it read %s" % ("; ".join(ok["checked"]) or "none"))
    if ok["left"] != 0:
        return "apply as root left %s private folders in /run" % ok["left"]
    if ok["console"] != "kept":
        return "the agent did not put the console back as it was after apply: %s" % ok["console"]
    said = "; ".join(bad["said"]) or "nothing"
    if bad["status"] in (None, 0):
        return ("apply wrote into a frits' directory at mode 0777 (exit %s): %s"
                % (bad["status"], said))
    if not any(OPEN_REFUSAL in line for line in bad["said"]):
        return "apply's refusal of a frits' directory at mode 0777 is not the walk's: %s" % said
    if NOTHING_INSTALLED not in bad["said"]:
        return "the refused install does not say that nothing was installed: %s" % said
    if bad["frit"] != "none":
        return "the refused install left the font set t3-open, %s" % bad["frit"]
    if bad["conf"] != 0:
        return "the refused install changed vtium.conf to name t3-open"
    if bad["left"] != 0:
        return "the refused install left %s private folders in /run" % bad["left"]
    if answer["was"] is None or answer["mode"] != answer["was"]:
        return "the frits' directory has mode %s afterwards, not its mode before, %s" % (
            answer["mode"], answer["was"])
    if not answer["started"] or answer["state"] != "active":
        return "vtium's unit did not start again: its state is %s" % answer["state"]
    if answer["after"] is None:
        return "vtium's unit runs no process after its start"
    if answer["after"] == answer["before"]:
        return "vtium's PID is %d before and after, so the agent started no new vtium" % (
            answer["after"])
    return None


def font_verdict(text, pid):
    """Why the console log `text`, from the agent's request on, shows that
    the new vtium, PID `pid`, does not draw with the set t3-apply in its
    8x8 cell, or None. Only that vtium's lines count. A line about the
    frit's text that the font helper sent, or one that says the font helper
    failed or restarts, fails the check, as does a line that says vtium
    draws its built-in font."""
    prefix = "vtium[%d]: " % pid
    said = [line.split(prefix, 1)[1].strip()
            for line in ESCAPES.sub("", text).splitlines() if prefix in line]
    for line in said:
        if (line.startswith("the frit ") or line.startswith("the font helper ")
                or any(part in line for part in HELPER_TROUBLE)
                or "vtium draws its built-in font" in line
                or "vtium uses its built-in font" in line):
            return "the new vtium does not draw with the set t3-apply: %s" % line
    for want, what in ((FONT_LINE, "that its font is the frit t3-apply"),
                       (CELL, "a cell of 8x8"),
                       (GLYPHS_LINE, "that the font helper generated the set's glyphs at 8x8")):
        if not any(want in line for line in said):
            return "the new vtium, PID %d, logged no line saying %s" % (pid, what)
    return None


def check_apply_root(v, vm, work, caps, errors, log):
    """The apply-root check (CHECKS): the agent's `apply-root`, judged by
    apply_verdict, then the new vtium's lines that it draws with the set,
    judged by font_verdict, and its screen once settled."""
    path = os.path.join(work, CASE + ".ppm")
    try:
        with open(vm.serial, "rb") as f:
            since = len(f.read())
        answer = vm.ask(CASE, timeout=APPLY_TIMEOUT)
        for line in answer:
            log("%s: %s" % (CASE, line))
        parsed = parse_apply(answer)
        why = apply_verdict(parsed)
        if why:
            errors[CASE] = why
            return
        vm.wait_serial(FONT_LINE, timeout=60, since=since)
        vm.wait_serial(GLYPHS_LINE, timeout=60, since=since, fail=HELPER_FAILED)
        wait_stable(vm, path, settle=2.0, timeout=90, want=not_blank)
        with open(vm.serial, "rb") as f:
            f.seek(since)
            why = font_verdict(f.read().decode(errors="replace"), parsed["after"])
        if why:
            errors[CASE] = why
            return
    except (RuntimeError, OSError) as e:
        errors[CASE] = str(e)
        return
    caps[CASE] = path


def parse_revert(lines):
    """The agent's answer to `apply-revert` as a dict: "said", "status",
    "frit", "left" and "conf" as parse_apply reads them for one run;
    "etc", "same" when /etc/vtium holds what it held before, else the list
    of lines that differ; and "before" and "after", vtium's PID before and
    after apply, each None when the answer lacks it."""
    out = {"said": [], "status": None, "frit": None, "left": None, "conf": None, "etc": None,
           "before": None, "after": None}
    changed = []
    for line in lines:
        words = line.split(None, 2)
        if len(words) < 2 or words[0] != "revert":
            continue
        key, rest = words[1], words[2] if len(words) > 2 else ""
        if key == "said":
            out["said"].append(rest)
        elif key in ("status", "left", "conf") and rest.isdigit():
            out[key] = int(rest)
        elif key in ("before", "after") and rest.isdigit():
            out[key] = int(rest) or None
        elif key == "frit":
            out["frit"] = rest
        elif key == "etc" and rest == "same":
            out["etc"] = "same"
        elif key == "etc" and rest.startswith("changed "):
            changed.append(rest[len("changed "):])
    if changed:
        out["etc"] = changed
    return out


def revert_verdict(answer):
    """Why the agent's parsed answer to `apply-revert` (parse_revert) shows
    a trial no key answered that installed something, did not say it went
    back, changed /etc/vtium or left vtium another process, or None."""
    said = "; ".join(answer["said"]) or "nothing"
    if answer["status"] in (None, 0):
        return "apply installed with no key pressed on the trial (exit %s): %s" % (
            answer["status"], said)
    if not any(line.startswith(TRIAL_REVERTED) for line in answer["said"]):
        return "apply did not say that the trial no key answered went back: %s" % said
    if NOTHING_INSTALLED not in answer["said"]:
        return "the trial that went back does not say that nothing was installed: %s" % said
    if answer["etc"] != "same":
        return "the trial that went back changed /etc/vtium: %s" % (
            "; ".join(answer["etc"] or []) or "no answer")
    if answer["frit"] != "none":
        return "the trial that went back left the font set t3-revert, %s" % answer["frit"]
    if answer["conf"] != 0:
        return "the trial that went back left vtium.conf naming t3-revert"
    if answer["left"] != 0:
        return "the trial that went back left %s private folders in /run" % answer["left"]
    if answer["before"] is None:
        return "vtium's unit ran no process before the trial"
    if answer["after"] != answer["before"]:
        return "vtium's PID was %d before the trial and is %s after, so vtium did not go " \
            "back in the same process" % (answer["before"], answer["after"])
    return None


def timed_out(vm, since):
    """Why the console log from byte `since` on shows a trial that vtium
    ended by its own time limit, whatever the way back the check drove, or
    None."""
    with open(vm.serial, "rb") as f:
        f.seek(since)
        if TRIAL_TIMED_OUT in f.read().decode(errors="replace"):
            return ("vtium logged that the trial's time ran out, so it went back by its own "
                    "limit: %s" % TRIAL_TIMED_OUT)
    return None


def check_apply_revert(v, vm, work, caps, errors, log):
    """The apply-revert check (CHECKS): the agent's `apply-revert`, judged
    by revert_verdict; then vtium's lines that it went back, from the PID
    that ran before the trial, and why: its count ended, or apply asked it
    to revert; then a letter typed on the login prompt, which must show,
    and BackSpace, which must take the screen back to what it was."""
    path = os.path.join(work, REVERT_CASE + ".ppm")
    try:
        with open(vm.serial, "rb") as f:
            since = len(f.read())
        answer = vm.ask(REVERT_CASE, timeout=REVERT_TIMEOUT)
        for line in answer:
            log("%s: %s" % (REVERT_CASE, line))
        parsed = parse_revert(answer)
        why = revert_verdict(parsed)
        if why:
            errors[REVERT_CASE] = why
            return
        vm.wait_serial("vtium[%d]: %s" % (parsed["before"], WENT_BACK), timeout=30, since=since)
        # vtium logs why before it logs that it went back
        if not timed_out(vm, since):
            try:
                vm.wait_serial("vtium[%d]: %s" % (parsed["before"], REVERT_ASKED),
                               timeout=LOG_TIMEOUT, since=since)
            except RuntimeError as e:
                raise RuntimeError("vtium did not log that apply asked it to revert, or that "
                                   "the trial's count ended: %s" % e) from None
        prompt = wait_stable(vm, path, settle=2.0, timeout=60, want=not_blank)
        vm.type(TYPED)
        try:
            wait_stable(vm, path, want=lambda img: img.data != prompt.data)
        except RuntimeError as e:
            raise RuntimeError("the login prompt did not show %r typed after the trial went "
                               "back: %s" % (TYPED, e)) from None
        vm.keys("backspace")
        try:
            wait_stable(vm, path, want=lambda img: img.data == prompt.data)
        except RuntimeError as e:
            raise RuntimeError("BackSpace did not take the login prompt back to what it was "
                               "after the trial went back: %s" % e) from None
    except (RuntimeError, OSError) as e:
        errors[REVERT_CASE] = str(e)
        return
    caps[REVERT_CASE] = path


CHECK_RUNS = {CASE: check_apply_root, REVERT_CASE: check_apply_revert}
