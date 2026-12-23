"""Tier 3's run of a shader written for Ghostty on the GPU path (ADR-1304
D20).

The variant gl-1280x800-ghostty is gl-1280x800's machine and
configuration on a console built with filters too, whose vtium.conf names
the vtlook t3-ghostty-crt (guest/looks). That vtlook holds one spatial
filter, `[spatial crt]`, and the guest's /etc/vtium/shaders holds crt.glsl,
the author's file of Ghostty's CRT shader as tier 2 keeps it
(tools/tier2/ghostty/crt.glsl), byte for byte. guest/setup installs it
there as root, and the batch file lists it (t3_batch), as an administrator
would install a Ghostty shader. vtium finds crt.glsl in place of the crt
filter it declares itself, reads it in Ghostty's dialect by its suffix,
and the render thread translates it for virgl's desktop OpenGL context.

The variant draws SCREENS, two of the GL variant's screens, under the
shader, and judges each capture against its own baseline, which stays
unapproved until the maintainer reviews it. The VT switch starts a second
vtium on tty3 under the same vtlook, and the switch back sets tty2's
pipeline up again, which translates the file again.

The check `ghostty-loaded` reads the console's log once the screens are
drawn. It passes when the console logged, for crt.glsl, the line that says
the shader loaded in Ghostty's dialect on the desktop OpenGL context, and
no other line that names the file, which at the default log level is a
warning. A GPU that offers no desktop OpenGL, a file the
driver refuses and a display too large for one tile each log a warning
that names the file, and the display draws the built-in vtlook instead.
The check's capture is the screen when it read the log, judged by no
baseline.
"""

import os

from t3_qemu import wait_stable

# The shader's name, its file in the guest, and where the run takes the
# author's file from.
SHADER = "crt"
GUEST_FILE = "/etc/vtium/shaders/%s.glsl" % SHADER
SOURCE = os.path.join(os.path.dirname(os.path.abspath(__file__)), os.pardir, "tier2",
                      "ghostty", SHADER + ".glsl")

# The vtlook that names the shader (guest/looks), which vtium.conf names.
LOOK = "t3-ghostty-crt"

# The screens the variant draws under the shader: colors and styles, then
# CJK, which vt-restore compares with.
SCREENS = ["sgr", "cjk"]

# What the console logs once the shader loads (crates/vtium/src/gpu/words.rs,
# ghostty_loaded), after the shader's name and file.
LOADED = "loaded in Ghostty's dialect on the desktop OpenGL context"

CASE = "ghostty-loaded"

CHECKS = {
    CASE: "The console's log, once the screens are drawn under the vtlook t3-ghostty-crt: "
          "for %s, the line that says the shader loaded in Ghostty's dialect on the "
          "desktop OpenGL context, and no warning about it. Correct: the cjk screen under "
          "the CRT shader, as the cjk case shows it." % GUEST_FILE,
}


def verdict(serial):
    """Why the ghostty-loaded check fails on the console's log `serial`
    (text), or None when it passes: some line names the shader's file, and
    each line that names it says that it loaded. The log carries no level,
    and at the default level the console names the file only in that line
    and in a warning, so any other line that names it is a warning."""
    named = [line.strip() for line in serial.splitlines()
             if "%s (%s)" % (SHADER, GUEST_FILE) in line]
    if not named:
        return "the console's log never names %s" % GUEST_FILE
    warned = [line for line in named if LOADED not in line]
    if warned:
        return "the console warned about %s: %s" % (GUEST_FILE, warned[0])
    return None


def check_loaded(_v, vm, work, caps, errors, log):
    """The ghostty-loaded check (CHECKS), on the console's log once the
    screens are drawn. As with every check without a baseline, the case keeps
    its capture only when it passes."""
    path = os.path.join(work, CASE + ".ppm")
    try:
        wait_stable(vm, path)
        with open(vm.serial, "rb") as f:
            why = verdict(f.read().decode(errors="replace"))
        log("%s: %s" % (CASE, why or "as wanted"))
        if why:
            raise RuntimeError(why)
        caps[CASE] = path
    except RuntimeError as e:
        errors[CASE] = str(e)


CHECK_RUNS = {CASE: check_loaded}
