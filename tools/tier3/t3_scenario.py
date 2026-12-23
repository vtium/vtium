"""Tier 3's variants and the scenario each one runs: install the tree, log
in, draw the screens, switch VTs, then evaluate every case. A power variant
presses the power keys on the console instead (t3_power)."""

import os
import re
import shutil
import subprocess
import time

import t3_apply
import t3_batch
import t3_bench
import t3_builtin
import t3_clock
import t3_devices
import t3_fonts
import t3_legacy
import t3_ghostty
import t3_handover
import t3_heads
import t3_identify
import t3_images
import t3_keyecho
import t3_pointer
import t3_pictures
import t3_power
import t3_qemu
import t3_seat
import t3_sessions
import t3_showcase
import t3_split
import t3_testcases
import t3_trial
import t3_use_cases
import t3img
from t3_common import BASE, BASE_SYSVINIT, GUEST, GUEST_SYSVINIT, ROOT, RUNDIR, rel
from t3_evaluate import (BENCHMARKS, CASES, DRAWS_PICTURES, IMAGE_SCREENS, KEYED, KEYS_AFTER,
                         NO_BASELINE, PICTURE_SCREENS, REPLIES, SCREENS, SHOWS, SMALL_SCREENS,
                         cases, evaluate, not_shown)
from t3_qemu import Qemu, char_qcodes, make_iso, not_blank, wait_stable

# Display variants. Each boots its own guest from the base image, with its
# own vCPUs and memory, and names the text renderer its console must log
# (ADR-1303 D10): cpu for the 2D variants, and gpu for the two that draw on
# the GPU path under virgl, gl-1280x800 and gpu-1280x800. Each draws every
# screen, the image ones included (t3_evaluate.IMAGE_SCREENS), so its
# console is built with images ("tree_features"). The five default variants
# build it with scroll-pan and split too, as the packages do, so their
# baselines show the rows of history above the screen in the spare lines above
# the grid, and their console runs as a root process and a drawing process
# that runs as the account vtium.
# Every variant's cases are judged by the baselines in baselines/VARIANT/, but
# those of a variant judged by another's baselines (t3_evaluate.BASELINES_OF)
# and those of a variant judged another way ("verdict").
#
# References:
# - ADR-1310, Verification, "scroll-draw": the default variants build with
#   scroll-pan, as the packages do.
# - ADR-1400 D4, "The slices", the note on the build: the packaged builds
#   name split.
# The screens the frit variants draw: Latin text the frit's font holds, and
# CJK it lacks, which the built-in unifont draws in its place (#141); cjk
# last, as vt-restore compares with it.
FRIT_SCREENS = ["small-console", "cjk"]

# tier 3's text font set (ADR-1503 D9), the frit tier3-text
# (guest/frits/tier3-text.vtfrit): DejaVu Sans Mono with its bold and oblique
# faces, Noto Sans CJK SC, then Noto Color Emoji, then the tree's GNU
# Unifont. The default 2D variants and the GPU variants draw from it
# (TEXT_SET). guest/setup installs the frit with no set built
# ("deferred_frits"), so the helper generates its glyphs at run time. Tier 2
# draws the test cases that tier 3 judges by in this font set (its
# configurations tier3-text-19 and tier3-text-38), so both tiers draw the
# same font files: those tools/tier2/src/fonts.rs pins (TEXT_FONTS), which
# t3.py fetches into the showcase's cache, the run's disc carries
# ("text_fonts"), and guest/setup installs into TEXT_FONTS_DIR, where the
# frit names them. The guest image's own DejaVu Sans Mono and Noto Color
# Emoji are other versions, and the frit names neither.
TEXT_FRIT = "tier3-text.vtfrit"
TEXT_FONTS = [t3_showcase.tier2_pinned(f) for f in (
    "DejaVuSansMono.ttf", "DejaVuSansMono-Bold.ttf", "DejaVuSansMono-Oblique.ttf",
    "DejaVuSansMono-BoldOblique.ttf", "NotoSansCJKsc-Regular.otf", "NotoColorEmoji.ttf")]
TEXT_FONTS_DIR = "/usr/local/share/fonts/vtium-tier3"
TEXT_SET = {"deferred_frits": [TEXT_FRIT], "text_fonts": True}

# The screens of a 2D variant that plays the test repository's test cases
# (t3_testcases): SCREENS less those the test cases replace
# (t3_testcases.REPLACED). 2d-1280x800 draws every screen still, since
# gl-1280x800 is judged by its baselines (t3_evaluate.BASELINES_OF) and
# gpu-1280x800 by its captures (SAME_AS_CAPTURE), and neither plays the
# test cases.
#
# References:
# - ADR-1503 D11: tier 3 keeps no image baseline of its own and compares
#   its capture with tier 2's.
PLAYING_SCREENS = [s for s in SCREENS if s not in t3_testcases.REPLACED]

VARIANTS = {
    "2d-1280x800": {
        **TEXT_SET,
        "device": "virtio-vga,xres=1280,yres=800,edid=on",
        "display": "none",
        "conf": "vtium.conf",
        "renderer": "cpu",
        "cpus": 4,
        "memory_mb": 4096,
        "tree_features": ["bidi", "images", "scroll-pan", "split"],
    },
    # The minspec machine: one vCPU and 512 MB at a common laptop size.
    # The vCPU is a core of the host, so it bounds parallelism and memory
    # rather than reproducing slow hardware.
    "2d-1366x768-potato": {
        **TEXT_SET,
        "screens": PLAYING_SCREENS,
        "device": "virtio-vga,xres=1366,yres=768,edid=on",
        "display": "none",
        "conf": "vtium.conf",
        "renderer": "cpu",
        "cpus": 1,
        "memory_mb": 512,
        "tree_features": ["bidi", "images", "scroll-pan", "split"],
    },
    # The same machine with the minimal configuration: unifont, and a PSF
    # console font, which make tier3-minimal runs. Their image screens draw
    # no picture ("images": False), so the keys those screens take, which act
    # on pictures, are not sent and their cases are not in the variant's
    # report.
    "2d-potato-min": {
        "device": "virtio-vga,xres=1366,yres=768,edid=on",
        "display": "none",
        "conf": "vtium-minimal.conf",
        "renderer": "cpu",
        "cpus": 1,
        "memory_mb": 512,
        "images": False,
        "pointer": True,
        "conf_extra": ["debug"],
        "checks": [t3_keyecho.CASE],
    },
    "2d-potato-min-psf": {
        "device": "virtio-vga,xres=1366,yres=768,edid=on",
        "display": "none",
        "conf": "vtium-minimal-psf.conf",
        "renderer": "cpu",
        "cpus": 1,
        "memory_mb": 512,
        "images": False,
        "frits": ["default8x16.vtfrit"],
    },
    # 2d-potato-min also runs the pointer case ("pointer"): after the VT
    # switch it moves the pointer with QMP and reads the arrow from the
    # screen and the planes from the guest (t3_pointer). Then its check key-echo types keys
    # into a program that echoes them, and records vtium's key-to-present
    # time (t3_keyecho), which vtium logs at debug level, so the variant's
    # configuration turns debug logging on ("conf_extra").
    # A variant drawing a PSF font names the frits the guest builds into the
    # store before the console starts ("frits", guest/frits), since vtium
    # draws only sets (ADR-1200).
    # The small displays (vtium/vtium#75) on the minspec machine: minspec's
    # floor, 320x240 in an 8x8 PSF font as 40 by 30 cells, and 640x480 in an
    # 8x16 one as 80 by 30, both fonts tools/testfont's ("fonts"), each with
    # a built-in set filling what it lacks. They draw
    # SMALL_SCREENS ("screens").
    "2d-320x240-psf8": {
        "device": "virtio-vga,xres=320,yres=240,edid=on",
        "display": "none",
        "conf": "vtium-small-8x8.conf",
        "renderer": "cpu",
        "cpus": 1,
        "memory_mb": 512,
        "images": False,
        "fonts": True,
        "frits": ["vtium-test-8x8.vtfrit"],
        "screens": SMALL_SCREENS,
    },
    "2d-640x480-psf16": {
        "device": "virtio-vga,xres=640,yres=480,edid=on",
        "display": "none",
        "conf": "vtium-small-8x16.conf",
        "renderer": "cpu",
        "cpus": 1,
        "memory_mb": 512,
        "images": False,
        "fonts": True,
        "frits": ["vtium-test-8x16.vtfrit"],
        "screens": SMALL_SCREENS,
    },
    # A configured frit, generated at run time by the helper (ADR-1301 D2):
    # 640x480 on the minspec machine, its font the guest's DejaVu Sans Mono
    # named by a frit installed with no set built ("deferred_frits"). The
    # first draws the font once the helper's glyphs arrive; the second holds
    # the helper so it never answers ("helper": "held"), which shows what the
    # screen draws before any answer, the built-in unifont, until the console
    # gives the helper up.
    "2d-640x480-frit": {
        "device": "virtio-vga,xres=640,yres=480,edid=on",
        "display": "none",
        "conf": "vtium-frit.conf",
        "renderer": "cpu",
        "cpus": 1,
        "memory_mb": 512,
        "images": False,
        "deferred_frits": ["dejavu-mono.vtfrit"],
        "screens": FRIT_SCREENS,
    },
    "2d-640x480-frit-held": {
        "device": "virtio-vga,xres=640,yres=480,edid=on",
        "display": "none",
        "conf": "vtium-frit.conf",
        "renderer": "cpu",
        "cpus": 1,
        "memory_mb": 512,
        "images": False,
        "deferred_frits": ["dejavu-mono.vtfrit"],
        "helper": "held",
        "screens": FRIT_SCREENS,
    },
    "2d-7680x2160": {
        **TEXT_SET,
        "screens": PLAYING_SCREENS,
        # Each 7680x2160 XRGB buffer is 63 MiB; the console, two terminal
        # instances and their double buffers exceed the 256 MiB default.
        "device": "virtio-vga,xres=7680,yres=2160,edid=on,max_hostmem=1G",
        "display": "none",
        "conf": "vtium.conf",
        "renderer": "cpu",
        "cpus": 4,
        "memory_mb": 4096,
        "tree_features": ["bidi", "images", "scroll-pan", "split"],
    },
    # The 7680x2160 display with DejaVu Sans Mono at 32 points, a 20x38 cell
    # near the 20x40 of Monoid at 30 the
    # operator runs: pictures sized from the cell (sixel) are checked at a
    # cell other than the 10x19 of the rest.
    "2d-7680x2160-font32": {
        **TEXT_SET,
        "screens": PLAYING_SCREENS,
        "device": "virtio-vga,xres=7680,yres=2160,edid=on,max_hostmem=1G",
        "display": "none",
        "conf": "vtium-font32.conf",
        "renderer": "cpu",
        "cpus": 4,
        "memory_mb": 4096,
        "tree_features": ["bidi", "images", "scroll-pan", "split"],
    },
    # The GL variant, run on vtium's GPU path: 2d-1280x800's
    # display on virtio-gpu with virgl, with hwaccel on (vtium-gl.conf).
    # The log must name the gpu renderer for every display, and each case
    # is judged by 2d-1280x800's baseline of it, exactly
    # (t3_evaluate.BASELINES_OF), since the GPU path draws the CPU path's
    # bytes (ADR-1303 D1, D11), so the variant has no baselines of its own.
    "gl-1280x800": {
        **TEXT_SET,
        "device": "virtio-vga-gl,xres=1280,yres=800,edid=on",
        "display": "egl-headless,rendernode=%s"
                   % os.environ.get("T3_RENDERNODE", "/dev/dri/renderD128"),
        "conf": "vtium-gl.conf",
        "renderer": "gpu",
        "capture": "vnc",
        "cpus": 4,
        "memory_mb": 4096,
        "tree_features": ["gpu", "images", "scroll-pan", "split"],
    },
    # The GPU path on the installed console (ADR-1303): 2d-1280x800's
    # display on virtio-gpu with virgl, whose render node in the guest the
    # head makes its GL context on, with hwaccel on (vtium-hwaccel.conf).
    # The log must name the gpu renderer for every display, and each case
    # is judged by 2d-1280x800's capture of it in the same run, byte for
    # byte (SAME_AS_CAPTURE), since the GPU path draws the CPU path's bytes
    # (ADR-1303 D1), as tier 2 judges it; no baseline judges it.
    "gpu-1280x800": {
        **TEXT_SET,
        "device": "virtio-vga-gl,xres=1280,yres=800,edid=on",
        "display": "egl-headless,rendernode=%s"
                   % os.environ.get("T3_RENDERNODE", "/dev/dri/renderD128"),
        "conf": "vtium-hwaccel.conf",
        "renderer": "gpu",
        "capture": "vnc",
        "cpus": 4,
        "memory_mb": 4096,
        "tree_features": ["gpu", "images"],
        "verdict": "capture",
    },
}

# The frame clock (ADR-1305) on the GPU path, gl-1280x800's machine and
# configuration on a console built with filters too, which draws tier 3's
# vtlooks (guest/looks, "looks"). It logs in under the built-in vtlook and
# switches no VT in the scenario. Then its checks (t3_clock.CHECKS) draw an
# idle screen and have the agent change the vtlook, look-clock and
# dpms-timeout through vtium reload. They read the render timer's flips
# under off, whose capture of t3-roll-afterglow its baseline judges, under
# refresh, while the displays are blank and while tty3 is shown, and
# measure a clock frame's CPU time. The second runs the same machine with
# one vCPU and measures the cost alone (ADR-1305 D4's note of 2026-12-01).
# Both run only when named.
CLOCK = dict(VARIANTS["gl-1280x800"],
             tree_features=["filters", "gpu", "images", "scroll-pan", "split"],
             looks=True, screens=[], vt_switch=False, agent=True,
             checks=[t3_clock.OFF, t3_clock.REFRESH, t3_clock.BLANK, t3_clock.SWITCH,
                     t3_clock.COST])
VARIANTS["gl-1280x800-clock"] = CLOCK
VARIANTS["gl-1280x800-clock-1cpu"] = dict(CLOCK, cpus=1, checks=[t3_clock.COST])
CLOCK_VARIANTS = ["gl-1280x800-clock", "gl-1280x800-clock-1cpu"]

# A shader written for Ghostty on the GPU path (ADR-1304 D20, t3_ghostty):
# gl-1280x800's machine on a console built with filters too, whose
# vtium.conf names the vtlook t3-ghostty-crt (guest/looks, "looks"). The
# guest's /etc/vtium/shaders holds crt.glsl, the author's file, which the
# batch file lists ("ghostty_shaders"). It draws two screens under the
# shader, each judged by its own baseline, switches VT and back, and reads
# the console's log for the line that says the shader loaded. It runs only
# when named.
VARIANTS["gl-1280x800-ghostty"] = dict(
    VARIANTS["gl-1280x800"], conf="vtium-gl-ghostty.conf",
    tree_features=["filters", "gpu", "images", "scroll-pan", "split"],
    looks=True, ghostty_shaders=[t3_ghostty.SHADER], screens=t3_ghostty.SCREENS,
    checks=[t3_ghostty.CASE])

# A variant judged by another's captures of the same run, case by case and
# byte for byte, in place of baselines: the GPU path's console by the CPU
# path's (ADR-1303 D1). Its cases carry the status capture until
# judge_by_capture judges them, which a run that leaves the other variant
# out refuses to do.
SAME_AS_CAPTURE = {"gpu-1280x800": "2d-1280x800"}

# The power keys (vtium/vtium#21) on the minspec machine, with the
# minimal configuration and the keys bound (guest/vtium-power.conf). Each
# variant's "power" lists its cases (t3_power), pressed in order on the
# console's login prompt. A reboot or a power-off ends the VM, so each
# has a variant of its own, and only a suspend comes before another case.
# power-off-after-s3 shows a power-off after each suspend path, a known
# failure of the guest's (t3_power.KNOWN). The hard reboot's guest sets
# "sysctl" before vtium starts, and the suspending guests log the kernel at
# info level, so its ACPI lines reach the console. QEMU offers S3,
# so the guest suspends to RAM, which QMP reports. A variant naming
# "features" runs vtium built with them (t3.build_features) in place of
# the tree's binary. power-suspend-off names none, so it runs the minspec
# console, which suspends through /sys/power/state, even when another
# variant in the run builds the tree's console with logind.
S3 = ["-global", "ICH9-LPC.disable_s3=0"]
VERBOSE = "kernel.printk = 7 4 1 7\n"
POWER = {
    "device": "virtio-vga,xres=1366,yres=768,edid=on",
    "display": "none",
    "conf": "vtium-power.conf",
    "renderer": "cpu",
    "cpus": 1,
    "memory_mb": 512,
    "images": False,
}
VARIANTS.update({
    "power-reboot": dict(POWER, power=["reboot"]),
    "power-reboot-hard": dict(POWER, power=["reboot-hard"], sysctl="kernel.ctrl-alt-del = 1\n"),
    "power-off": dict(POWER, power=["power-off"]),
    "power-suspend-off": dict(POWER, power=["suspend-sysfs", "power-off-after-s3"], qemu=S3,
                              sysctl=VERBOSE, features=""),
    "power-suspend-logind": dict(POWER, power=["suspend", "power-off-after-s3"], qemu=S3,
                                 sysctl=VERBOSE, features="logind"),
})
POWER_VARIANTS = ["power-reboot", "power-reboot-hard", "power-off", "power-suspend-off",
                  "power-suspend-logind"]

# The seat variants (t3_seat): a tree built with libseat and logind on the
# minspec machine, the build the vtium package ships, with seat mode's unit
# vtium-seat@.service and the PAM file /etc/pam.d/vtium that make
# install-tree stages with it, on the seat manager "seat" names, which
# guest/setup holds libseat to. The logind variants turn seat mode on with
# vtium console enable --seat --all ("mode"); the others run in direct mode,
# vtium@.service, as the package's install turns it on. direct-logind runs
# the same tree in direct mode under logind with no LIBSEAT_BACKEND, and
# checks that vtium leaves libseat's logind backend alone there and runs on
# the kernel's VT (t3_seat.CHECKS "direct"). Each logs in, draws two screens and switches VTs through the seat as
# 2d-potato-min does, judged by its baselines (t3_evaluate.BASELINES_OF), and
# checks the console's log for the seat and the keyboards opened through it
# (t3_seat.CHECKS "seat"). The panic variant crashes the kernel while vtium
# shows its login prompt and keeps the screen the panic leaves
# (t3_seat.CHECKS "kernel-panic"). The kernel-message variant makes the
# kernel log an error while vtium shows its login prompt, and judges the
# screen by its baseline (t3_seat.CAPTIONS "kernel-message").
SEAT = {
    "device": "virtio-vga,xres=1366,yres=768,edid=on",
    "display": "none",
    "conf": "vtium-minimal.conf",
    # 2d-potato-min's baselines show terminus, the font the minspec console
    # draws with no font named. A console built with features draws
    # cullet-mono then (ADR-1204 D2), so these variants name terminus to
    # draw what those baselines show on any tree.
    "conf_extra": ["font-name=terminus"],
    "renderer": "cpu",
    "cpus": 1,
    "memory_mb": 512,
    "images": False,
    "tree_features": ["libseat", "logind"],
    "screens": ["sgr", "cjk"],
    "checks": ["seat"],
}
VARIANTS.update({
    "seat-seatd": dict(SEAT, seat="seatd"),
    "seat-logind": dict(SEAT, seat="logind", mode="seat", agent=True,
                        checks=["seat", "login-session"]),
    "direct-logind": dict(SEAT, checks=["direct"]),
    # The two waits of a vtium that opens the seat through seatd
    # (t3_seat.CHECKS "seat-shown" and "seat-busy"), after seat-seatd's
    # screens and its seat check.
    "seat-seatd-wait": dict(SEAT, seat="seatd", agent=True,
                            checks=["seat", "seat-shown", "seat-busy"]),
    # The seat manager stopped while vtium runs (t3_seat.CHECKS "seat-stop"),
    # after seat-seatd's screens and its seat check.
    "seat-seatd-stop": dict(SEAT, seat="seatd", agent=True, checks=["seat", "seat-stop"]),
    "panic-sysrq": dict(POWER, conf="vtium-minimal.conf", panic=True, agent=True),
    "kmsg-notice": dict(POWER, conf="vtium-minimal.conf", kmsg=True, agent=True),
})
# hand-over hands the display to a graphical program and takes it back with
# no VT switch, on the minspec tree in direct mode (ADR-1401 D16): its check
# (t3_handover.CHECKS "hand-over") has the agent run the probe as root,
# which takes the card once vtium lets it go, and judges the focus reports
# the session received. The variant runs only when named.
VARIANTS["hand-over"] = dict(SEAT, tree_features=[], checks=["hand-over"], agent=True,
                             probe=True)
# split-direct runs the minspec machine's direct mode on a tree built with
# split, whose console runs as a root process and a drawing process under
# the account vtium (ADR-1400 D4). It logs in, draws its screens and
# switches VTs as 2d-potato-min does, judged by its baselines, then its checks
# (t3_split.CHECKS) read the drawing process's status, switch away while a
# graphical program run as root takes the card, reload vtium.conf with a new
# color scheme through vtium reload, and kill the drawing process. The
# agent runs the probe as root for the switch and the kill.
VARIANTS["split-direct"] = dict(SEAT, tree_features=["split"],
                                checks=["drawer-status", "split-switch", "split-reload",
                                        "drawer-kill"],
                                agent=True, probe=True)
# split-sessions runs split-direct's machine on a console built with
# session-processes and images too (t3.build_features, "features"), which
# runs one session process for each console as the account vtium-session
# and draws each console from it (ADR-1400 D4, the third slice). It logs
# in, draws its screens and switches to tty3 and back as 2d-potato-min
# does, judged by its baselines; the switch starts vtium on tty3 too, so two
# consoles run on two VTs. Its checks (t3_sessions.CHECKS) read each session
# process's confinement and the drawing process's descriptors from /proc,
# type into tty2's shell, draw a sixel picture and play a kitty animation
# there and kill its session process once, have the probe make tty2's
# session process call kill on tty3's and connect outside its domain
# through ptrace, and kill tty2's session process until vtium stops
# starting it again. The variant runs only when named.
VARIANTS["split-sessions"] = dict(SEAT, tree_features=["split"],
                                  features="images,session-processes,split",
                                  checks=[t3_sessions.STATUS, t3_sessions.SCREEN,
                                          t3_sessions.REACH, t3_sessions.RESTART],
                                  agent=True, probe=True)
# reload-direct runs the minspec tree, built without split, in direct mode,
# so vtium runs as one process as root and listens on its control socket
# itself. After seat-seatd's screens, its check (t3_split.CHECKS "reload")
# reloads vtium.conf with a new color scheme through vtium reload. The
# variant runs only when named.
VARIANTS["reload-direct"] = dict(SEAT, tree_features=[], checks=["reload"], agent=True)
# split-seatd runs the split under the guest's own seatd, on a tree built as
# the packages build it, with libseat, logind and split. Its drawing process
# takes its cards and input devices from seatd's own unit, seatd.service,
# through seatd's group, which setup adds the account vtium to as vtium's
# Arch package does ("seat_group"). Its checks are seat's, which reads the
# console's log for the seat, and split-direct's read for seat mode, with
# seat-devices, which finds that the root process holds no device
# (t3_split.CHECKS).
VARIANTS["split-seatd"] = dict(SEAT, seat="seatd", seat_group=True,
                               tree_features=["libseat", "logind", "split"],
                               checks=["seat", "drawer-status", "seat-devices", "split-switch",
                                       "split-reload", "drawer-kill"],
                               agent=True, probe=True)
# split-logind runs the split under logind, on the same tree as split-seatd,
# on seat mode's second unit, vtium-seat-split@.service, which vtium console
# enable --seat --all chooses on that tree and guest/setup checks it chose
# ("mode" seat-split). vtium's root
# process has a worker open a logind greeter session of the account vtium
# on tty2, whose drawing process takes its devices from that session. Its
# checks are seat's, the session's (greeter-session), split-direct's three
# with seat-devices, and login-session, which finds the login in a logind
# session of its own (t3_split.CHECKS, t3_seat.CHECKS).
VARIANTS["split-logind"] = dict(SEAT, seat="logind", mode="seat-split",
                                tree_features=["libseat", "logind", "split"],
                                checks=["seat", "greeter-session", "drawer-status", "seat-devices",
                                        "login-session", "split-switch", "split-reload",
                                        "drawer-kill"],
                                agent=True, probe=True)
SEAT_VARIANTS = ["seat-seatd", "seat-logind", "direct-logind", "seat-seatd-wait",
                 "seat-seatd-stop", "panic-sysrq", "kmsg-notice"]

# builtin-font checks vtium with nothing installed (ADR-1204 D1, t3_builtin)
# on the minspec machine, in make tier3-minimal. vtium starts with the
# minimal configuration; once it shows its login prompt, the agent stops it,
# removes /etc/vtium, the font files tier 3 installs for vtium and the font
# helper, and starts it again. Its cases are the new vtium's login prompt and
# the notice of a kernel message, both judged by their baselines.
VARIANTS["builtin-font"] = dict(POWER, conf="vtium-minimal.conf", builtin=True, agent=True)

# apply-root checks vtium-config's privileged step as root (t3_apply) on
# the minspec machine with the minimal configuration, in make
# tier3-minimal. Once vtium shows its login prompt, the agent installs a
# bundle with a new font set and a vtium.conf that names it through
# /usr/bin/vtium-config apply, and presses k on the trial from a keyboard
# of its own, so the install is kept. It then tries a second bundle into a
# frits' directory at mode 0777, which apply must refuse, and starts vtium
# again. Before that, the case apply-revert runs a trial that no key
# answers, which must go back and leave /etc/vtium as it was. Each case is
# a check without a baseline: the login prompt after the trial went back,
# and the new vtium's screen, each kept when its check passes.
#
# References:
# - ADR-1403 D8: apply's check reads root's copies of the font sets under
#   /run, and apply checks the frits' directory with the console's walk.
# - ADR-1401 D12: apply tries vtium.conf on the running vtium first, and
#   writes /etc/vtium only once k is pressed.
VARIANTS["apply-root"] = dict(POWER, conf="vtium-minimal.conf", login=False, agent=True,
                              checks=[t3_apply.REVERT_CASE, t3_apply.CASE])

# The built-in look default (ADR-1204 D16, t3_fonts), with no font named at
# a cell N pixels high on the minspec machine: default-font-N runs the
# minspec console and draws Terminus, cullet-mono-N runs a console built
# with features and draws Cullet Mono from 24 pixels and Terminus at 16, and
# cullet-mono-removed-16 runs that console without the catalog's cullet-mono
# set and draws what cullet-mono-16 draws. Each logs in and runs the check
# font-sources, which draws a row of probe characters and works out from the
# pixels which font drew each one.
VARIANTS.update(t3_fonts.variants())

# legacy-computing draws every character of Unicode's Symbols for Legacy
# Computing and its Supplement, and rectangles built from their pieces, in
# the look default at an 11x24 cell, where Cullet Mono lacks them, and its
# check finds that each draws from vtium's sprites or the unifont layer and
# none as the missing glyph (t3_legacy, vtium/vtium#521).
VARIANTS.update(t3_legacy.variants())

# boot-claim checks that vtium console enable --direct --all starts vtium at
# boot on each VT it claims (ADR-1500 D7, "Each claimed VT starts at boot").
# Its setup makes the claim, then starts the guest's userspace again with
# systemctl soft-reboot ("soft_reboot"), so systemd starts vtium from the
# links the claim made, as a boot after the claim does. Nobody switches VTs
# ("first_switch": False): its check (t3_seat.CHECKS "boot-claim") asks the
# agent which processes hold VTs 1 to 6 open and which VT the kernel's
# VT_OPENQRY gives, and logs each vtium's resident memory. It draws no
# screen and logs no one in.
VARIANTS["boot-claim"] = dict(SEAT, checks=["boot-claim"], login=False, first_switch=False,
                              agent=True, soft_reboot=True, screens=[])
SEAT_VARIANTS.append("boot-claim")

# The guest without systemd (guest-sysvinit/, "guest": "sysvinit"): Debian
# with sysvinit as PID 1, on the minspec machine, judging docs/systemd.md's
# column for a host without systemd. Its inittab runs vtium on tty2 from the
# boot, where it ran a getty, and nothing spawns a console on a switch; tty3
# keeps its getty, but for a variant with "two_vts", whose guest runs a
# second vtium there from the boot, as an inittab does for each VT it runs
# vtium on. Its udev daemon runs unless the variant says "udev": False,
# whose guest stops it and removes its database before vtium starts.
# sysvinit-no-udev also plugs a USB keyboard in and pulls it out
# (keyboard-hotplug), which vtium hears from the kernel's own events, so its
# display has the id QMP types on and it has usb-keyboards' USB devices. The
# drawing variants draw at 640x480 in the 8x16 test font, cjk last for
# vt-restore, judged by vtium's own baselines. sysvinit-two-vts starts
# two consoles at the boot that open the card at the same time, and
# checks that each draws its own login (vtium/vtium#139). The power variants press one
# key each, as each ends the VM: key-reboot, whose SIGINT runs the
# inittab's ctrlaltdel entry; key-reboot with kernel.ctrl-alt-del at 1,
# the kernel's own restart; and key-power-off, whose SIGRTMIN+4 sysvinit
# takes as a power-off.
SYSVINIT = {
    "guest": "sysvinit",
    "device": "virtio-vga,xres=640,yres=480,edid=on",
    "display": "none",
    "conf": "vtium-small-8x16.conf",
    "renderer": "cpu",
    "cpus": 1,
    "memory_mb": 512,
    "images": False,
    "fonts": True,
    "frits": ["vtium-test-8x16.vtfrit"],
    "screens": ["sgr", "cjk"],
}
VARIANTS.update({
    "sysvinit-640x480": SYSVINIT,
    "sysvinit-no-udev": dict(SYSVINIT, udev=False,
                             device="virtio-vga,id=video0,xres=640,yres=480,edid=on",
                             qemu=t3_devices.USB, checks=["keyboard-hotplug"]),
    "sysvinit-two-vts": dict(SYSVINIT, two_vts=True, screens=["cjk"]),
    "sysvinit-reboot": dict(POWER, guest="sysvinit", power=["reboot-sysvinit"]),
    "sysvinit-restart": dict(POWER, guest="sysvinit", power=["reboot-hard"],
                             sysctl="kernel.ctrl-alt-del = 1\n"),
    "sysvinit-power-off": dict(POWER, guest="sysvinit", power=["power-off-sysvinit"]),
})
SYSVINIT_VARIANTS = ["sysvinit-640x480", "sysvinit-two-vts", "sysvinit-no-udev", "sysvinit-reboot",
                     "sysvinit-restart", "sysvinit-power-off"]

# The guest without systemd booted with busybox init as PID 1 ("init":
# "busybox"): grub's second entry, t3-busybox, which the grub.cfg on the
# variant's disc picks (guest-sysvinit/grub-busybox.cfg). busybox init
# neither catches nor blocks SIGRTMIN+4, so busybox-power-off judges
# docs/systemd.md's case for such an init: vtium warns at its start, sends
# the signal on key-power-off, the kernel drops it, and the guest stays up
# (t3_power.STAYS_UP).
VARIANTS["busybox-power-off"] = dict(POWER, guest="sysvinit", init="busybox",
                                     power=["power-off-busybox"])
SYSVINIT_VARIANTS.append("busybox-power-off")

# Displays and keyboards beyond one of each (t3_devices), on the minspec
# machine at 640x480 in the 8x16 test font, judged by vtium's own baselines,
# each run only when named. two-outputs-mirror is one card with two outputs
# and two-cards-mirror two cards with one each: each screen is captured
# from every output ("outputs"), and the mirror check holds every output's
# capture to the first's, the one grid vtium draws on every display today.
# two-cards-mirror-hotplug is two-cards-mirror with a second card that QEMU
# can hotplug (t3_devices.SECOND_CARD), judged by two-cards-mirror's baselines
# (t3_evaluate.BASELINES_OF): it pulls the card out and plugs it back in
# through QMP ("checks").
# usb-keyboards puts a keyboard in the USB port ADR-1401's example rule
# names, has the guest's udev read the example files the tree installs, and
# plugs a second keyboard in and pulls it out through QMP ("checks").
DEVICES = {
    "device": "virtio-vga,id=video0,xres=640,yres=480,edid=on",
    "display": "none",
    "conf": "vtium-small-8x16.conf",
    "renderer": "cpu",
    "cpus": 1,
    "memory_mb": 512,
    "images": False,
    "fonts": True,
    "frits": ["vtium-test-8x16.vtfrit"],
    "screens": ["sgr", "cjk"],
}
VARIANTS.update({
    "two-outputs-mirror": dict(DEVICES, device="virtio-vga,id=video0,max_outputs=2,xres=640,"
                                               "yres=480,edid=on",
                               outputs=[{"suffix": "@1", "device": "video0", "head": 1,
                                         "size": (640, 480)}],
                               mirror=True),
    "two-cards-mirror": dict(DEVICES, qemu=["-device", "virtio-gpu-pci,id=video1,xres=640,"
                                                       "yres=480,edid=on"],
                             outputs=[{"suffix": "@card1", "device": "video1"}],
                             mirror=True),
    "two-cards-mirror-hotplug": dict(DEVICES, qemu=t3_devices.TWO_CARDS,
                                     outputs=[{"suffix": "@card1", "device": "video1"}],
                                     mirror=True, checks=["display-unplug", "display-replug"]),
    "usb-keyboards": dict(DEVICES, qemu=t3_devices.USB, screens=["cjk"],
                          checks=["vtium-status", t3_identify.CASE, "udev-examples",
                                  "keyboard-hotplug"]),
})
DEVICE_VARIANTS = ["two-outputs-mirror", "two-cards-mirror", "two-cards-mirror-hotplug",
                   "usb-keyboards"]

# vtium's pictures on the minspec machine at 640x480 in the 8x16 test font,
# judged by vtium's own baselines, run by make tier3-images. The tree's
# console must be built with images ("tree_features"), which puts the image
# helper and its sysusers file in the tree (ADR-1101 D1, D2), and the disc
# carries the test pictures t3_pictures.py writes ("pictures"). It draws
# PICTURE_SCREENS, whose last, img-png, vt-restore is compared with
# (t3_evaluate.RESTORED). Before login, the agent (guest/t3-agent) writes
# pictures to the login prompt's pty ("prelogin", t3_images). Its guest
# mounts rpc_pipefs for img-png, which reads a file there ("rpc_pipefs"). Its configuration keeps two display buffers, so
# img-tmux-pane's damage per frame counts two frames' changes, not three
# (t3_bench.pane_verdict).
VARIANTS["images-640x480"] = dict(DEVICES, device="virtio-vga,xres=640,yres=480,edid=on",
                                  conf="vtium-images.conf",
                                  images=True, tree_features=["images"], pictures=True,
                                  screens=PICTURE_SCREENS, agent=True, prelogin=True,
                                  rpc_pipefs=True)
# The same machine and tree with the account vtium-image removed after
# systemd-sysusers made it ("image_account": "nobody"), so the image helper
# runs as nobody before login (ADR-1101 D2, D10). Its one case is the check
# before login, so the driver never logs in ("login": False).
VARIANTS["images-640x480-nobody"] = dict(VARIANTS["images-640x480"], image_account="nobody",
                                         login=False, screens=[], rpc_pipefs=False)
# The login picture: the images machine and tree, whose configuration
# names the test disc picture as the login picture under cover. The login
# prompt is captured as the case "login-image" ("login_shot"), and the
# driver never logs in.
#
# References:
# - ADR-1100 D17: the login picture this variant shows.
VARIANTS["images-login-640x480"] = dict(VARIANTS["images-640x480"],
                                        conf="vtium-login-image.conf",
                                        login_shot="login-image", login=False,
                                        screens=[], prelogin=False, rpc_pipefs=False)
IMAGE_VARIANTS = ["images-640x480", "images-640x480-nobody", "images-login-640x480"]
# The setting helper-sandbox=off on the images machine and tree: the frit
# dejavu-mono, which the font helper generates at run time ("deferred_frits"),
# draws the login prompt, and img-png's pictures start the image helper, so
# both helpers run without their seccomp filters and landlock domains. The
# check sandbox-off (t3_images) reads each helper's line about the setting on
# the console's log. Its cases judge nothing but the check ("verdict"), since
# images-640x480 judges img-png's pictures, and it switches no VT. It runs
# only when named.
#
# References:
# - ADR-1200 D15, "A setting turns the sandbox off" and "Nothing on screen,
#   and the log says why": the setting and the line each helper's log gets.
# - ADR-1101 D9, "The sandbox setting": what the image helper leaves out.
VARIANTS["sandbox-off-640x480"] = {
    "device": "virtio-vga,xres=640,yres=480,edid=on",
    "display": "none",
    "conf": "vtium-sandbox-off.conf",
    "renderer": "cpu",
    "cpus": 1,
    "memory_mb": 512,
    "images": True,
    "tree_features": ["images"],
    "pictures": True,
    "rpc_pipefs": True,
    "deferred_frits": ["dejavu-mono.vtfrit"],
    "screens": ["img-png"],
    "verdict": "capture",
    "vt_switch": False,
    "checks": [t3_images.SANDBOX_OFF],
}

# The showcase (ADR-1502 D6, t3_showcase): the default machine at 1920x1080,
# its console built with images and bidi, so the scripts scene's Arabic and
# Hebrew run right to left (ADR-1004), and drawing on the CPU renderer, with
# the scenes the documentation shows ("screens") in Iosevka Term and the fonts
# t3_showcase pins, which the disc carries ("showcase"), named by frits the
# helper generates at run time ("deferred_frits"). The fonts scene
# switches the console to each of the other frits with OSC 50. Its cases
# carry the status capture ("verdict"): each passes once it is captured and
# judges nothing, and no baseline judges it. It switches no VT, and runs only
# when named, by tools/tier3/showcase.sh. A scene that asks for the mouse
# pointer (t3_pointer.pointed) gets it moved onto the cell it names, and its
# capture shows the arrow, which vtium draws into the frame.
VARIANTS["showcase-1920x1080"] = {
    "device": "virtio-vga,xres=1920,yres=1080,edid=on",
    "display": "none",
    "conf": "vtium-showcase.conf",
    "renderer": "cpu",
    "cpus": 4,
    "memory_mb": 4096,
    "tree_features": ["bidi", "images"],
    "deferred_frits": ["showcase-iosevka.vtfrit", "showcase-shell.vtfrit",
                       "showcase-jetbrains.vtfrit", "showcase-terminus.vtfrit",
                       "showcase-unifont.vtfrit"],
    "screens": t3_showcase.SCREENS,
    "showcase": True,
    "verdict": "capture",
    "vt_switch": False,
}

# The head file (ADR-1401) on the guest's real KMS device and systemd
# (t3_heads), on the device variants' machine, each run only when named.
# A variant names its head file ("heads", from the repository's root), the
# policy its checks expect ("policy"), and the case of the console's first
# screen, judged by vtium's unapproved baseline ("first"). One whose console
# gives no login ("login": False) draws no screen and switches no VT; its
# checks follow the first screen. Each runs the agent (t3_heads), and the
# getty-fallback check fails vtium in the ways "failures" names; the
# start-limit check kills it past its unit's start limit.
# heads-partly-open is the open control of the closed variants' fallback:
# there the getty does start. heads-closed-unmatched's one head names a
# connector the card does not have, and the file is valid and closed, so
# vtium leaves the guest's display off and sets up no display (ADR-1401 D3,
# D9). Its getty-fallback check requires the vtium started again after each
# failure to log that the display it names ("off") stays off, since no rule
# matches the display. The two without a display device ("device":
# None) wait for vtium on tty2 with no screen to capture, one under each
# policy, at a display-wait of 5 s (guest/vtium-nodisplay.conf).
# heads-open-away is the open one at a display-wait of 15 s
# (guest/vtium-nodisplay-away.conf), whose agent takes vtium's VT away
# before the wait runs out and gives it back (t3_heads CHECKS
# "display-away"): with no display, vtium's first frame never comes, so
# the switch always falls before it. The kiosk
# switches no VT ("vt_switch": False): its claimed keyboard's VT keys reach
# its session, and the kiosk check presses them itself. heads-policy-typo's
# file holds a policy line vtium cannot read ("policy_line"), which makes
# it closed and broken (ADR-1401 D7), so its checks expect the closed
# policy. heads-survive logs in and draws no screen, then restarts vtium and
# kills it, and its shell must answer after each (ADR-1401 D13).
HEAD_VARIANT = dict(DEVICES, agent=True, screens=[])
NO_DISPLAY = dict({k: v for k, v in HEAD_VARIANT.items() if k not in ("fonts", "frits")},
                  device=None, conf="vtium-nodisplay.conf", renderer=None, login=False)
VARIANTS.update({
    "heads-partly-open": dict(HEAD_VARIANT, heads="tools/tier3/guest/heads/partly-open.conf",
                              policy="open", first="partly-notice", screens=["cjk"],
                              checks=["getty-fallback", "start-limit"],
                              failures=["kill", "crash", "hangup"]),
    "heads-closed-broken": dict(HEAD_VARIANT, heads="tools/tier3/guest/heads/broken-closed.conf",
                                policy="closed", first="panic", login=False,
                                checks=["no-login", "getty-fallback", "start-limit"],
                                failures=["kill", "crash", "hangup"]),
    "heads-policy-typo": dict(HEAD_VARIANT, heads="tools/tier3/guest/heads/policy-typo.conf",
                              policy="closed", policy_line="policy = opne",
                              first="policy-panic", login=False,
                              checks=["policy-line", "no-login", "getty-fallback"],
                              failures=["kill"]),
    "heads-closed-unmatched": dict(HEAD_VARIANT,
                                   heads="tools/tier3/guest/heads/closed-unmatched.conf",
                                   policy="closed", renderer=None, login=False,
                                   off="Virtual-1",
                                   checks=["no-login", "getty-fallback"],
                                   failures=["kill"]),
    "heads-two-heads": dict(HEAD_VARIANT, agent=False,
                            device="virtio-vga,id=video0,max_outputs=2,xres=640,yres=480,"
                                   "edid=on",
                            second={"device": "video0", "head": 1, "size": (640, 480)},
                            heads="tools/tier3/guest/heads/two-heads.conf", policy="open",
                            frits=["vtium-test-8x16.vtfrit", "desk.vtfrit", "panel.vtfrit"],
                            screens=["cjk"], checks=["two-heads"]),
    "heads-off": dict(HEAD_VARIANT, heads="docs/heads/off.conf", policy="closed",
                      renderer=None, login=False, checks=["no-login", "getty-fallback"],
                      failures=["kill"]),
    "heads-kiosk": dict(HEAD_VARIANT, qemu=t3_devices.USB,
                        heads="tools/tier3/guest/heads/kiosk.conf", policy="closed",
                        screens=["cjk"], vt_switch=False, checks=["kiosk"]),
    "heads-closed-nodisplay": dict(NO_DISPLAY, heads="tools/tier3/guest/heads/closed-valid.conf",
                                   policy="closed", checks=["display-held", "getty-fallback"],
                                   failures=["kill"]),
    "heads-open-nodisplay": dict(NO_DISPLAY, heads="docs/heads/default.conf", policy="open",
                                 checks=["display-exit"]),
    "heads-open-away": dict(NO_DISPLAY, heads="docs/heads/default.conf", policy="open",
                            conf="vtium-nodisplay-away.conf", checks=["display-away"]),
    "heads-survive": dict(HEAD_VARIANT, heads="tools/tier3/guest/heads/survive.conf",
                          policy="closed", vt_switch=False, checks=["session-survives"]),
})
# heads-survive's check on the libseat tree on logind: the sessions that
# survive a restart and a crash of vtium (ADR-1401 D13) under
# seat mode's KillMode=mixed (ADR-1400 D3), with the seat check beside it.
# Each login there runs in a systemd scope of its own (ADR-1400 D3), which
# the login-session check judges before the restart. seat-logind-two logs
# the same user in again on the head's second console, on the same VT
# (t3_seat CHECKS "two-logins").
VARIANTS["seat-logind-survive"] = dict(VARIANTS["heads-survive"],
                                       tree_features=["libseat", "logind"], seat="logind",
                                       mode="seat",
                                       checks=["seat", "login-session", "seat-cgroup",
                                               "session-survives"])
# heads-partly-open's fallback on a tree built with split (ADR-1400 D4,
# "When the drawer dies"): a kill of the root process, as before the split,
# and a kill of the drawing process alone, after which the root process puts
# the VT back and exits with a failure, so systemd starts the getty fallback
# under the open policy as ADR-1401 D9 says.
VARIANTS["split-fallback"] = dict(VARIANTS["heads-partly-open"], tree_features=["split"],
                                  checks=["getty-fallback"], failures=["kill", "drawer-kill"])
# heads-survive on a tree built with split, under an open policy, which
# lets key-console-open open a console. Its check opened-survives logs in on
# a console that the head does not open at its start, beside console 1, and
# finds both sessions back after a restart: the root process keeps the
# masters and names their consoles to the drawing process (ADR-1400 D4,
# "What the broker does").
VARIANTS["split-survive"] = dict(VARIANTS["heads-survive"], tree_features=["split"],
                                 heads="tools/tier3/guest/heads/survive-open.conf",
                                 policy="open", checks=["opened-survives"])
# Run the same restart with a process for each session. The second
# console stays hidden, so it must get its grid before anyone shows it.
VARIANTS["split-sessions-survive"] = dict(VARIANTS["split-survive"],
                                          tree_features=["split", "session-processes"])
# trial runs vtium as the packages build it, a console built with
# session-processes, which builds split too, on heads-survive's machine with
# the head file trial.conf, under an open policy. The scenario logs in on
# its first console, and each of its checks (t3_trial) runs one trial of
# vtium-config apply as root on the running vtium, which the agent keeps
# with k from a keyboard of its own, lets run out, kills, interrupts after a
# reload, or lets go back by a restart. The variant runs only when named.
#
# References:
# - ADR-1401 D12: the trial of an installed configuration, and its revert.
# - ADR-1401 D13: the sessions that survive vtium's restart.
VARIANTS["trial"] = dict(HEAD_VARIANT, tree_features=["split", "session-processes"],
                         heads="tools/tier3/guest/heads/trial.conf", policy="open",
                         vt_switch=False, checks=list(t3_trial.CASES))
# use-cases plays every use case of vtium-config against the real console
# on VT 5, and checks what really happened after each step (t3_use_cases).
# It runs only when named.
#
# References:
# - ADR-1516: the use cases as live macros in tier 3's VM.
VARIANTS[t3_use_cases.VARIANT] = t3_use_cases.variant()
VARIANTS["seat-logind-two"] = dict(VARIANTS["seat-logind-survive"],
                                   checks=["seat", "login-session", "two-logins"])
# seat-logind-survive's checks under the split in seat mode under logind, on
# vtium-seat-split@.service (split-logind): the login runs in a logind
# session of its own, and survives a restart and a crash of vtium, whose
# new root process opens a new greeter session for its drawing process.
VARIANTS["split-logind-survive"] = dict(VARIANTS["seat-logind-survive"],
                                        tree_features=["libseat", "logind", "split"],
                                        mode="seat-split",
                                        checks=["seat", "greeter-session", "login-session",
                                                "session-survives"])
SEAT_VARIANTS += ["seat-logind-survive", "seat-logind-two"]
HEAD_VARIANTS = ["heads-two-heads", "heads-partly-open", "heads-closed-broken",
                 "heads-policy-typo", "heads-closed-unmatched", "heads-off", "heads-kiosk",
                 "heads-closed-nodisplay", "heads-open-nodisplay", "heads-open-away",
                 "heads-survive"]

# The head variants on a machine without kernel VTs (ADR-1401 D3, D9): the
# stock guest, with /dev/tty0 hidden from vtium alone ("novt"). guest/setup
# gives vtium@.service a drop-in that starts vtium through guest/t3-novt,
# which runs vtium in a mount namespace whose /dev holds every entry of the
# guest's /dev but tty0. The drop-in starts vtium with none of the unit's
# options, as a machine without VTs runs it: without --vt=%I, which names
# the VT, vtium looks for /dev/tty0 itself, finds none, and runs on a fake
# VT (t3_heads CHECKS "no-vt"), which it shows at once without
# --no-switchvt. Each runs the machine, configuration and head
# file of a variant on a VT, and the screens it shares with that variant are
# judged by that variant's baselines (t3_evaluate.BASELINES_OF).
# novt-closed-unmatched is heads-closed-unmatched without VTs: vtium turns
# the display's output off, sets up no display and draws no notice (t3_heads
# CHECKS "display-off"). novt-closed-broken is
# heads-closed-broken without VTs: the panic screen on the boot display.
# novt-open runs the shipped open file, whose rule places the display in its
# one head: the head draws its login prompt, the driver logs in and draws
# cjk, as 2d-640x480-psf16 does on a VT. None switches VTs, since vtium holds
# no kernel VT to switch from. The driver waits after its switch to tty2 for
# vtium's display ("shown"), as vtium logs no kernel VT, and for nothing more
# where vtium sets up no display.
NOVT = dict(HEAD_VARIANT, novt=True, vt_switch=False)
VARIANTS.update({
    "novt-closed-unmatched": dict(NOVT, heads=VARIANTS["heads-closed-unmatched"]["heads"],
                                  policy="closed", renderer=None, login=False,
                                  off=VARIANTS["heads-closed-unmatched"]["off"], shown=None,
                                  checks=["no-vt", "display-off"]),
    "novt-closed-broken": dict(NOVT, heads=VARIANTS["heads-closed-broken"]["heads"],
                               policy="closed", first="panic", login=False,
                               shown="text renderer [", checks=["no-vt"]),
    "novt-open": dict(NOVT, heads="docs/heads/default.conf", policy="open", screens=["cjk"],
                      shown="text renderer [", checks=["no-vt"]),
})
NOVT_VARIANTS = ["novt-closed-unmatched", "novt-closed-broken", "novt-open"]

# The features a variant cannot run under ("tree_without"): one run builds
# one tree with every feature any of its variants needs, and these variants'
# checks rest on the console lacking the feature. A run whose tree has one of
# them is refused before a VM boots (check_tree_without). Each entry has its
# reason, which the refusal prints.
SINGLE_PROCESS = ("split", "session-processes")
TREE_WITHOUT = {
    "apply-root": (SINGLE_PROCESS, "the process that replies to apply also logs the trial"),
    "reload-direct": (SINGLE_PROCESS, "vtium runs as one process and listens on its control "
                      "socket itself"),
    "hand-over": (SINGLE_PROCESS, "one process holds the card and hands it over"),
    "boot-claim": (SINGLE_PROCESS, "it reads one vtium's resident memory and the VTs that one "
                   "process holds, where the drawing process holds them under split"),
    "heads-open-away": (SINGLE_PROCESS, "its check reads the root process's lines, which the "
                        "drawing process logs under split"),
    "use-cases": (SINGLE_PROCESS, "it judges one console process's state"),
    "split-survive": (("session-processes",), "it checks the split's root process alone, "
                      "which session processes change"),
}
TREE_WITHOUT.update({v: (SINGLE_PROCESS, "the broker refuses to start with no VT, and under "
                         "split it logs through the drawing process")
                     for v in NOVT_VARIANTS})
TREE_WITHOUT.update({v: (("libseat",), "the guest without systemd lacks libseat.so.1")
                     for v in SYSVINIT_VARIANTS})
# Adding a console feature changes the built-in look's font order
# (ADR-1204 D16, crates/vtium/src/video.rs FEATURES_ON_TOP).
ON_TOP = ("bidi", "filters", "gpu", "images", "libseat", "logind", "scroll-pan",
          "session-processes", "smooth-scroll", "split")
for _name in ("2d-potato-min", "2d-potato-min-psf", "kmsg-notice",
              *("default-font-%s" % size for size in t3_fonts.SIZES)):
    TREE_WITHOUT[_name] = (ON_TOP, "its screens and font probes assume the minspec build")
for _name, (_features, _why) in TREE_WITHOUT.items():
    VARIANTS[_name]["tree_without"] = list(_features)

# The variants that are only test configurations: each draws screens in a
# display, font and build of its own, and its cases are those screens,
# judged by its baselines. The screens' `# covers:` lines link them to the
# requirements they verify (t3_requirements).
CONFIGURATIONS = {"2d-1280x800", "2d-1366x768-potato", "2d-7680x2160", "2d-7680x2160-font32",
                  "2d-potato-min-psf", "2d-320x240-psf8", "2d-640x480-psf16",
                  "showcase-1920x1080"}
# Every other variant is an end-to-end system test (ADR-1503 D11): it
# checks what the installed vtium does on the guest beyond drawing screens,
# such as a seat, a power key, a hand-over or a session that survives a
# restart. Each names the requirements its checks verify, in the form of a
# screen's `# covers:` line: rows of ADR-1000's tables and decisions of
# records, separated by commas. An empty entry is an orphan test, which no
# record or row its checks cite covers yet: the power keys, which no
# decision describes. 2d-potato-min's pointer case is linked, and its
# key-echo check, a measurement, is not. An end-to-end variant draws few
# screens or none, often sgr and cjk: its checks judge the system, and the
# test configurations draw every screen.
REQUIREMENTS = {
    "2d-potato-min": "ADR-1304 D7",
    "2d-640x480-frit": "ADR-1301 D2, ADR-1204 D5",
    "2d-640x480-frit-held": "ADR-1301 D2",
    "gl-1280x800": "ADR-1303 D1",
    "gpu-1280x800": "ADR-1303 D1",
    "gl-1280x800-clock": "ADR-1305 D3, ADR-1305 D4, ADR-1305 D5",
    "gl-1280x800-clock-1cpu": "ADR-1305 D4",
    "gl-1280x800-ghostty": "ADR-1304 D20",
    "power-reboot": "",
    "power-reboot-hard": "",
    "power-off": "",
    "power-suspend-off": "",
    "power-suspend-logind": "",
    "seat-seatd": "platform.libseat",
    "seat-logind": "platform.libseat, ADR-1400 D3",
    "direct-logind": "ADR-1400 D3",
    "seat-seatd-wait": "platform.libseat",
    "seat-seatd-stop": "platform.libseat",
    "panic-sysrq": "ADR-1401 D15",
    "kmsg-notice": "ADR-1401 D15",
    "hand-over": "ADR-1401 D16, platform.hand-back",
    "split-direct": "ADR-1400 D4, ADR-1406 D1, ADR-1406 D8",
    "split-sessions": "ADR-1400 D4",
    "reload-direct": "ADR-1406 D1, ADR-1406 D8",
    "split-seatd": "platform.libseat, ADR-1400 D4, ADR-1406 D1, ADR-1406 D8",
    "split-logind": "platform.libseat, ADR-1400 D3, ADR-1400 D4, ADR-1406 D1, ADR-1406 D8",
    "builtin-font": "ADR-1204 D1, ADR-1401 D15",
    "apply-root": "ADR-1401 D12, ADR-1403 D8",
    **{name: "ADR-1204 D16" for name in t3_fonts.variants()},
    "legacy-computing": "ADR-1204 D16, ADR-1209 D5",
    "boot-claim": "ADR-1500 D7",
    "sysvinit-640x480": "ADR-1500 D7",
    "sysvinit-no-udev": "ADR-1500 D7, ADR-1401 D8",
    "sysvinit-two-vts": "ADR-1500 D7",
    "sysvinit-reboot": "",
    "sysvinit-restart": "",
    "sysvinit-power-off": "",
    "busybox-power-off": "",
    "two-outputs-mirror": "platform.heads",
    "two-cards-mirror": "platform.heads",
    "two-cards-mirror-hotplug": "ADR-1401 D8",
    "usb-keyboards": "ADR-1401 D4, ADR-1401 D8, ADR-1401 D10, ADR-1401 D12",
    "images-640x480": "ADR-1101 D2",
    "images-640x480-nobody": "ADR-1101 D2, ADR-1101 D10",
    "images-login-640x480": "image.login, ADR-1100 D17",
    "sandbox-off-640x480": "ADR-1200 D15, ADR-1101 D9",
    "heads-partly-open": "ADR-1401 D7, ADR-1401 D9",
    "heads-closed-broken": "ADR-1401 D7, ADR-1401 D9",
    "heads-policy-typo": "ADR-1401 D7, ADR-1401 D9",
    "heads-closed-unmatched": "ADR-1401 D3, ADR-1401 D9",
    "heads-two-heads": "platform.heads, ADR-1401 D1",
    "heads-off": "ADR-1401 D9",
    "heads-kiosk": "ADR-1401 D3",
    "heads-closed-nodisplay": "ADR-1401 D8, ADR-1401 D9",
    "heads-open-nodisplay": "ADR-1401 D8",
    "heads-open-away": "ADR-1401 D8",
    "heads-survive": "ADR-1401 D13",
    "seat-logind-survive": "platform.libseat, ADR-1400 D3, ADR-1401 D13",
    "seat-logind-two": "platform.libseat, ADR-1400 D3",
    "split-logind-survive": "platform.libseat, ADR-1400 D3, ADR-1400 D4, ADR-1401 D13",
    "split-fallback": "ADR-1400 D4, ADR-1401 D9",
    "split-survive": "ADR-1400 D4, ADR-1401 D13",
    "split-sessions-survive": "ADR-1400 D4, ADR-1401 D13",
    "trial": "ADR-1401 D12, ADR-1401 D13",
    t3_use_cases.VARIANT: "ADR-1516 D6",
    "novt-closed-unmatched": "ADR-1401 D3, ADR-1401 D9",
    "novt-closed-broken": "ADR-1401 D3, ADR-1401 D7",
    "novt-open": "ADR-1401 D3",
}

# Each guest's base image, the make target that provisions it, the console
# lines its boot ends with before the driver presses Ctrl+Alt+F2, and the
# line that shows the switch took, which no boot logs: under systemd, logind
# up and the login prompts reached, then the console the switch spawns
# logging its VT; under sysvinit, the console the inittab started on tty2
# logging its VT, then its display set up once the VT is shown.
# The lines systemd logs once vtium's unit on tty2 is active: with
# Type=notify, only after vtium has sent READY=1 (ADR-1500 D7, "Ready
# before the display manager"). A unit that never sends it stays
# activating, and its variant fails.
READY_LINES = ("Started vtium on tty2.", "Started vtium in seat mode on tty2.",
               "Started vtium in seat mode, split, on tty2.")


def wait_ready(vm, lines, timeout=60):
    """The first of `lines` on the console log, once systemd has logged
    one, or a RuntimeError when none comes within `timeout` seconds."""
    deadline = time.time() + timeout
    while True:
        for line in lines:
            try:
                return vm.wait_serial(line, timeout=0)
            except RuntimeError:
                pass
        if time.time() > deadline:
            raise RuntimeError("vtium's unit on tty2 never became active: systemd logged no %r "
                               "within %d s" % (lines[0], timeout))
        time.sleep(0.2)


GUESTS = {
    "arch": {"base": BASE, "image": "tier3-image",
             "boot": ["Started User Login Management", "Reached target Login Prompts"],
             "shown": "vt: using tty /dev/tty2",
             "ready": READY_LINES},
    "sysvinit": {"base": BASE_SYSVINIT, "image": "tier3-image-nosystemd",
                 "boot": ["vt: using tty /dev/tty2"], "shown": "text renderer ["},
}

# What `t3.py run` runs when no variant is named, in the order workers take
# them: with JOBS=2 the longest, 2d-7680x2160, starts at once, the potato
# and then 2d-7680x2160-font32 follow 2d-1280x800 as workers free, and
# gl-1280x800 follows the potato, so the worker that runs three variants
# runs the three shortest.
DEFAULT_VARIANTS = ["2d-1280x800", "2d-7680x2160", "2d-1366x768-potato",
                    "2d-7680x2160-font32", "gl-1280x800"]

# Seconds a screen may take to draw; a benchmark scrolls for longer.
SCREEN_TIMEOUT = 60
BENCH_TIMEOUT = 300


def guest_of(variant):
    """The guest `variant` boots (GUESTS)."""
    return GUESTS[VARIANTS[variant].get("guest", "arch")]


def shown_of(variant):
    """The console line the driver waits for after its switch to tty2: the
    variant's own ("shown"), or its guest's (GUESTS). None waits for no
    line."""
    return VARIANTS[variant].get("shown", guest_of(variant)["shown"])


def base_of(variant):
    """(the base image `variant` boots, the make target that provisions
    it)."""
    guest = guest_of(variant)
    return guest["base"], guest["image"]


def uses_virgl(variant):
    return (VARIANTS[variant]["device"] or "").startswith("virtio-vga-gl")


def screens_of(variant):
    """The screens `variant` draws: its own list, or SCREENS."""
    return VARIANTS[variant].get("screens", SCREENS)


def variant_cases(variant):
    """The cases of `variant`'s report: a power variant's own; otherwise
    every case of its screens, but for a variant without images the keyed
    cases of the image screens, whose keys act on pictures, each case with
    a baseline followed by the same case on each of its other outputs, then
    the mirror check for a variant that runs it, the pointer case for one
    that runs it, and its other checks (t3_devices.CHECKS, t3_heads.CHECKS).
    A head-file variant's first screen comes first, as does an images
    variant's check before login (t3_images), and one whose console gives
    no login has no case but those and its checks."""
    v = VARIANTS[variant]
    if "power" in v:
        return list(v["power"])
    if v.get("panic"):
        return ["kernel-panic"]
    if v.get("kmsg"):
        return ["kernel-message"]
    if v.get("builtin"):
        return list(t3_builtin.CASES)
    first = ([v["first"]] if "first" in v else []) + (
        [t3_images.CASE] if v.get("prelogin") else []) + (
        [v["login_shot"]] if "login_shot" in v else [])
    if not v.get("login", True):
        return first + list(v.get("checks", []))
    out = first + (CASES if "screens" not in v else cases(screens_of(variant)))
    if not v.get("vt_switch", True):
        out = [c for c in out if c not in ("vt-switch", "vt-restore")]
    if not v.get("images", True):
        skipped = {case for screen, case, _ in KEYED if screen in DRAWS_PICTURES}
        out = [c for c in out if c not in skipped]
    outputs = v.get("outputs", [])
    out = [c for case in out for c in [case] + (
        t3_devices.output_cases(case, outputs) if case not in NO_BASELINE else [])]
    if v.get("mirror"):
        out = out + ["mirror"]
    if v.get("pointer"):
        out = out + [t3_pointer.CASE]
    return out + list(v.get("checks", []))


def check_tree_features(variants, impl):
    """Every reason the tree `impl` (t3_impl.tree) cannot run `variants`: a
    variant whose screens need the console built with features
    ("tree_features") the tree's console was built without."""
    errors = []
    for variant in variants:
        lacking = sorted(set(VARIANTS[variant].get("tree_features", ()))
                         - set(impl["tree_features"]))
        if lacking:
            errors.append("%s needs a tree whose console is built with %s, and the tree's was "
                          "built with %s; make tier3 and make tier3-images build one"
                          % (variant, " ".join(lacking),
                             " ".join(impl["tree_features"]) or "no features"))
    return errors


def forbidden(variant):
    """The features `variant` cannot run under ("tree_without")."""
    return set(VARIANTS[variant].get("tree_without", ()))


def run_features(variant, declared=()):
    """The features `variant` runs under when a run names `declared` in
    FEATURES: those it needs ("tree_features"), and those of `declared` it
    does not forbid."""
    return set(VARIANTS[variant].get("tree_features", ())) | (set(declared) - forbidden(variant))


def tree_groups(variants, declared=()):
    """`variants` in order as groups that can share one tree, each variant
    in the first group whose features no member forbids and whose members'
    features it does not forbid. A variant's features are its run_features
    under `declared`."""
    groups = []
    for v in variants:
        need = run_features(v, declared)
        for g in groups:
            have = set().union(*(run_features(m, declared) for m in g))
            if not (need & set().union(*(forbidden(m) for m in g))) and not (forbidden(v) & have):
                g.append(v)
                break
        else:
            groups.append([v])
    return groups


def check_tree_without(variants, features):
    """Every reason a tree built with `features` cannot run `variants`: a
    variant that names one of them in "tree_without". The message names the
    variants that clash and the separate runs that avoid it. A feature that
    no variant needs came from FEATURES, so each suggested run names it in
    FEATURES where its variants can run under it, and leaves it out where
    they cannot."""
    errors = []
    for v in variants:
        clash = sorted(forbidden(v) & set(features))
        if clash:
            reason = TREE_WITHOUT.get(v, ((), "its checks assume a console without them"))[1]
            errors.append("%s cannot run on a tree built with %s (%s)"
                          % (v, " ".join(clash), reason))
    if errors:
        declared = set(features) - set().union(*(VARIANTS[v].get("tree_features", ())
                                                 for v in variants))
        runs = []
        for g in tree_groups(variants, declared):
            named = sorted(declared & set().union(*(run_features(m, declared) for m in g)))
            runs.append('make tier3 %sVARIANTS="%s"'
                        % ('FEATURES="%s" ' % " ".join(named) if named else "", " ".join(g)))
        errors.append("Run the variants that clash in separate make tier3 calls, such as: "
                      + "; ".join(runs))
    return errors


def baseline_cases():
    """{variant: its cases} for every variant whose cases baselines judge: all
    but those given a verdict of their own ("verdict")."""
    return {v: variant_cases(v) for v in VARIANTS if not VARIANTS[v].get("verdict")}


def judge_by_capture(variants, results):
    """Judges each case of each variant of `variants` that SAME_AS_CAPTURE
    names by the other variant's capture of the same case in this run, in
    `results` ({variant: (cases, meta)}): pass where the two captures are
    byte-identical, fail where they differ or either is missing, and fail
    every case when the run did not draw the other variant. A case the
    scenario already failed, or passed on the guest's state with no
    capture, keeps its status."""
    for variant in variants:
        other = SAME_AS_CAPTURE.get(variant)
        if other is None:
            continue
        theirs = None
        if other in variants:
            theirs = {c["name"].split("/", 1)[1]: c for c in results[other][0]}
        for entry in results[variant][0]:
            if entry["status"] != "capture":
                continue
            case = entry["name"].split("/", 1)[1]
            entry["status"] = "fail"
            if theirs is None:
                entry["error"] = ("judged by %s's capture in the same run, which this run "
                                  "did not draw" % other)
                continue
            mine = os.path.join(RUNDIR, variant, case + ".ppm")
            other_ppm = os.path.join(RUNDIR, other, case + ".ppm")
            if case not in theirs or not os.path.exists(other_ppm):
                entry["error"] = "%s drew no capture of %s" % (other, case)
                continue
            a, b = t3img.read(mine), t3img.read(other_ppm)
            entry["baseline"] = rel(other_ppm)
            if (a.width, a.height) != (b.width, b.height):
                entry["error"] = ("%dx%d, where %s's is %dx%d"
                                  % (a.width, a.height, other, b.width, b.height))
            elif a.data != b.data:
                differ = sum(1 for i in range(0, len(a.data), 3)
                             if a.data[i:i + 3] != b.data[i:i + 3])
                entry["error"] = "%d pixel(s) differ from %s's capture" % (differ, other)
            else:
                entry["status"] = "pass"
                entry["note"] = "byte-identical to %s's capture in the same run" % other


def evaluate_variant(variant, caps, meta, log, features=()):
    """The report entries of `variant`'s cases from their captures, each
    judged by its baseline for a tree whose console is built with `features`
    (t3_evaluate.baseline_for), or given the variant's own verdict
    ("verdict"), which no baseline decides, then the test cases of the
    test repository it plays, each judged by tier 2's baseline
    (t3_testcases.evaluate)."""
    out = [evaluate(variant, case, caps.get(case), meta, log,
                    verdict=VARIANTS[variant].get("verdict"), features=features)
           for case in variant_cases(variant)]
    if t3_testcases.configuration_of(variant):
        out += t3_testcases.evaluate(variant, caps, meta)
    return out


def wait_install(vm):
    """The guest's TIER3-INSTALL-OK line, which its setup writes once the
    install is done. A setup step that fails writes a TIER3-INSTALL-FAIL
    line instead and stops, so that line ends the wait at once with its
    text, where waiting on would only time out."""
    return vm.wait_serial("TIER3-INSTALL-OK", timeout=180, fail="TIER3-INSTALL-FAIL")


def check_install(line, impl):
    """The guest's account of what it installed (the TIER3-INSTALL-OK line
    of guest/setup or guest-sysvinit/setup), as metadata: the tree, the
    kernel the guest runs (`uname -r`), and any other field the guest
    reports, such as guest-sysvinit's init, systemd and udev. Raises when
    the guest holds a kmscon, libtsm or vtium package, which the base image
    never installs, or unpacked a tree other than the run's: either would
    let another build's results stand for this one's. Raises too when the
    guest names no kernel, as the result would not say which kernel it ran
    on."""
    m = re.search(r"TIER3-INSTALL-OK packages: (.*?);((?: \w+: [^;]*;)*) tree: (\S+)", line)
    if not m:
        raise RuntimeError("cannot read the installed tree from %r" % line)
    if m.group(1).strip():
        raise RuntimeError("the guest has packages installed that are not the run's tree: %s"
                           % m.group(1).strip())
    if m.group(3) != impl["tree_sha256"]:
        raise RuntimeError("the guest installed tree %s, the run's is %s"
                           % (m.group(3), impl["tree_sha256"]))
    fields = dict(re.findall(r" (\w+): ([^;]*);", m.group(2)), tree=m.group(3))
    if not fields.get("kernel", "").strip():
        raise RuntimeError("the guest reported no kernel version in %r" % line)
    return fields


# guest/setup's account of the image helper (its "images" field) once
# systemd-sysusers has made the helper's account from the tree's sysusers
# file: the helper, its mode, and the account's ids, neither of them 0, or,
# in a variant whose pre-login account is nobody ("image_account"), that
# setup removed the account again.
IMAGE_HELPER = {
    "vtium-image": re.compile(r"helper /usr/bin/vtium-image mode 755, account vtium-image "
                              r"uid [1-9]\d* gid [1-9]\d*"),
    "nobody": re.compile(r"helper /usr/bin/vtium-image mode 755, account vtium-image "
                         r"removed"),
}

# guest/setup's account of the privilege split's accounts (its "split"
# field) once systemd-sysusers has made them from the tree's sysusers file:
# each account's ids, none of them 0 (ADR-1400 D4, "The accounts").
SPLIT_ACCOUNTS = re.compile(r"account vtium uid [1-9]\d* gid [1-9]\d* groups [1-9][\d,]*, "
                            r"account vtium-session uid [1-9]\d* gid [1-9]\d*")


def check_guest(variant, installed):
    """Raises when the guest's account (check_install) shows it is not the
    guest `variant` names: a variant whose console is built with images
    needs the image helper installed and its account made, or removed in
    one whose pre-login account is nobody (IMAGE_HELPER); one built with
    split needs the accounts of the privilege split (SPLIT_ACCOUNTS);
    on the guest without systemd, PID 1 must be the init the variant boots,
    sysvinit's init or busybox, systemd's /run/systemd/system must be
    absent, and a udev daemon must run, or none in a variant without
    udev."""
    v = VARIANTS[variant]
    if "images" in v.get("tree_features", ()):
        helper = installed.get("images", "not reported")
        account = v.get("image_account", "vtium-image")
        if not IMAGE_HELPER[account].fullmatch(helper):
            raise RuntimeError("the guest's image helper is %r; the variant needs "
                               "/usr/bin/vtium-image and the account vtium-image%s "
                               "(ADR-1101 D2)" % (helper, " removed" if account == "nobody"
                                                   else ""))
    if "split" in v.get("tree_features", ()):
        accounts = installed.get("split", "not reported")
        if not SPLIT_ACCOUNTS.fullmatch(accounts):
            raise RuntimeError("the guest's accounts of the privilege split are %r; the "
                               "variant needs the accounts vtium and vtium-session, neither "
                               "of them root's (ADR-1400 D4)" % accounts)
    if v.get("guest") != "sysvinit":
        return
    init, comm = {"sysvinit": ("sysvinit", "init"),
                  "busybox": ("busybox init", "busybox")}[v.get("init", "sysvinit")]
    if installed.get("init", "").split()[:1] != [comm] or installed.get("systemd") != "no":
        raise RuntimeError("the guest's PID 1 is %r and systemd's directory %s; the variant "
                           "runs %s" % (installed.get("init"),
                                        {"yes": "exists", "no": "is absent"}.get(
                                            installed.get("systemd"), "is not reported"),
                                        init))
    udev = installed.get("udev")
    if udev is None or (udev == "none") == v.get("udev", True):
        raise RuntimeError("the guest's udev daemon is %r; the variant runs %s" % (
            udev, "one" if v.get("udev", True) else "none"))


def build_disc(variant, work, impl):
    """The T3PKG disc: the tree as tree.tar, the variant's vtium.conf, its
    config with its head file below it if it names one (t3_heads.guest_conf),
    the batch file batch.conf if the variant draws a font beyond the list of a
    fresh install (t3_batch), the screens, its guest's setup, and t3-console on the guest without
    systemd, the variant's sysctl settings if it has any, vtium built with
    its features if it names any, the test fonts if it draws with them, the
    frits it builds, the frits it installs to be generated at run time, the
    fonts of tier 3's text font set that the guest image lacks in text-fonts
    if it draws from that set (TEXT_FONTS), a
    `helper-held` file if its helper never answers, tier 3's vtlooks
    (guest/looks) in looks if it draws them, a `removed-frits` file that
    names the shipped frits its guest removes if it removes any, a
    `vconsole-font` file that names the console font its guest's
    vconsole.conf names if it names one, a `pointer` file if it
    reads the DRM state for the pointer case, the showcase's fonts in showcase-fonts and its
    pictures and palettes in screens/showcase (t3_showcase) if it draws the
    showcase, a `no-udev` file if it runs without a udev daemon, the
    grub.cfg that picks the busybox boot if it boots busybox init, a
    `trace-pid1-signals` file if a case judges the kernel's trace of the
    signals sent to PID 1 (t3_power), a `no-serial-getty` file if it
    presses the power keys on systemd's guest (guest/setup), the test pictures
    (t3_pictures) in screens/pictures if it draws them, a `two-vts` file
    if it runs a second vtium on tty3 from the boot, the shaders written for
    Ghostty that it installs in /etc/vtium/shaders in ghostty-shaders
    (t3_ghostty), a `udev-examples`
    file if it runs that check, whose guest installs the example hwdb
    fragment, a `soft-reboot` file if its guest starts its userspace again
    once the claim is made, the agent and its unit if it runs it,
    t3-novt, the script that hides /dev/tty0 from vtium, if vtium runs as on
    a machine without kernel VTs, the probe t3-probe if the agent runs
    it (t3_handover), and the use cases' plans and scripts in use-cases if
    it plays them (t3_use_cases), and the screens of the test repository's
    test cases if it plays them, with their plan in `work` (t3_testcases)."""
    disc = os.path.join(work, "disc")
    shutil.rmtree(disc, ignore_errors=True)
    os.makedirs(disc)
    shutil.copy(impl["tar"], os.path.join(disc, "tree.tar"))
    conf = t3_heads.guest_conf(VARIANTS[variant])
    with open(os.path.join(disc, "vtium.conf"), "w") as f:
        f.write(conf)
    batch = t3_batch.batch(VARIANTS[variant], conf, impl["tar"], impl.get("tree_features", ()))
    if batch is not None:
        with open(os.path.join(disc, "batch.conf"), "w") as f:
            f.write(batch)
    shutil.copytree(os.path.join(GUEST, "screens"), os.path.join(disc, "screens"))
    shutil.copy(os.path.join(GUEST, "t3"), disc)
    if VARIANTS[variant].get("pictures"):
        t3_pictures.write(os.path.join(disc, "screens", "pictures"))
    if VARIANTS[variant].get("showcase"):
        t3_showcase.disc_fonts(disc)
        t3_showcase.disc_screens(os.path.join(disc, "screens"))
    if t3_testcases.configuration_of(variant):
        t3_testcases.disc(variant, os.path.join(disc, "screens"), work, display_size(variant),
                          t3_pointer.variant_smooth(VARIANTS[variant]))
    if VARIANTS[variant].get("image_account") == "nobody":
        open(os.path.join(disc, "no-image-account"), "w").close()
    if VARIANTS[variant].get("rpc_pipefs"):
        open(os.path.join(disc, "rpc-pipefs"), "w").close()
    if VARIANTS[variant].get("guest") == "sysvinit":
        shutil.copy(os.path.join(GUEST_SYSVINIT, "setup"), disc)
        shutil.copy(os.path.join(GUEST_SYSVINIT, "t3-console"), disc)
        if VARIANTS[variant].get("init") == "busybox":
            shutil.copy(os.path.join(GUEST_SYSVINIT, "grub-busybox.cfg"),
                        os.path.join(disc, "grub.cfg"))
    else:
        shutil.copy(os.path.join(GUEST, "setup"), disc)
    if not VARIANTS[variant].get("udev", True):
        open(os.path.join(disc, "no-udev"), "w").close()
    if VARIANTS[variant].get("two_vts"):
        open(os.path.join(disc, "two-vts"), "w").close()
    if any(t3_power.EXPECT[case].get("dropped") for case in VARIANTS[variant].get("power", ())):
        open(os.path.join(disc, "trace-pid1-signals"), "w").close()
    if VARIANTS[variant].get("power") and VARIANTS[variant].get("guest") != "sysvinit":
        open(os.path.join(disc, "no-serial-getty"), "w").close()
    if "sysctl" in VARIANTS[variant]:
        with open(os.path.join(disc, "sysctl.conf"), "w") as f:
            f.write(VARIANTS[variant]["sysctl"])
    # A console built for the variant alone goes on the disc, and setup
    # installs it over the tree's. None means the tree's console is already
    # that build (t3.build_features).
    if "features" in VARIANTS[variant]:
        binary = impl["features"][VARIANTS[variant]["features"]]
        if binary is not None:
            shutil.copy(binary, os.path.join(disc, "vtium"))
    if VARIANTS[variant].get("fonts"):
        shutil.copytree(impl["fonts"], os.path.join(disc, "fonts"))
    if VARIANTS[variant].get("frits"):
        os.makedirs(os.path.join(disc, "frits"))
        for frit in VARIANTS[variant]["frits"]:
            shutil.copy(os.path.join(GUEST, "frits", frit), os.path.join(disc, "frits"))
    if VARIANTS[variant].get("text_fonts"):
        os.makedirs(os.path.join(disc, "text-fonts"))
        for font in TEXT_FONTS:
            shutil.copy(os.path.join(impl["text_fonts"], font.file),
                        os.path.join(disc, "text-fonts"))
    if VARIANTS[variant].get("deferred_frits"):
        os.makedirs(os.path.join(disc, "deferred-frits"))
        for frit in VARIANTS[variant]["deferred_frits"]:
            shutil.copy(os.path.join(GUEST, "frits", frit),
                        os.path.join(disc, "deferred-frits"))
    if VARIANTS[variant].get("looks"):
        shutil.copytree(os.path.join(GUEST, "looks"), os.path.join(disc, "looks"))
    if VARIANTS[variant].get("ghostty_shaders"):
        os.makedirs(os.path.join(disc, "ghostty-shaders"))
        for name in VARIANTS[variant]["ghostty_shaders"]:
            shutil.copy(os.path.join(os.path.dirname(t3_ghostty.SOURCE), name + ".glsl"),
                        os.path.join(disc, "ghostty-shaders"))
    if VARIANTS[variant].get("removed_frits"):
        with open(os.path.join(disc, "removed-frits"), "w") as f:
            f.write("".join(name + "\n" for name in VARIANTS[variant]["removed_frits"]))
    if VARIANTS[variant].get("vconsole_font"):
        with open(os.path.join(disc, "vconsole-font"), "w") as f:
            f.write(VARIANTS[variant]["vconsole_font"] + "\n")
    if VARIANTS[variant].get("helper") == "held":
        open(os.path.join(disc, "helper-held"), "w").close()
    if VARIANTS[variant].get("pointer"):
        open(os.path.join(disc, "pointer"), "w").close()
    if "udev-examples" in VARIANTS[variant].get("checks", []):
        open(os.path.join(disc, "udev-examples"), "w").close()
    if "seat" in VARIANTS[variant]:
        with open(os.path.join(disc, "seat"), "w") as f:
            f.write(VARIANTS[variant]["seat"])
    if "mode" in VARIANTS[variant]:
        with open(os.path.join(disc, "mode"), "w") as f:
            f.write(VARIANTS[variant]["mode"])
    if VARIANTS[variant].get("seat_group"):
        open(os.path.join(disc, "seat-group"), "w").close()
    if VARIANTS[variant].get("soft_reboot"):
        open(os.path.join(disc, "soft-reboot"), "w").close()
    if VARIANTS[variant].get("agent"):
        for name in ("t3-agent", "t3-agent.service"):
            shutil.copy(os.path.join(GUEST, name), disc)
    if VARIANTS[variant].get("novt"):
        shutil.copy(os.path.join(GUEST, "t3-novt"), disc)
    if VARIANTS[variant].get("probe"):
        shutil.copy(t3_handover.build_probe(), os.path.join(disc, "t3-probe"))
    if VARIANTS[variant].get("use_cases"):
        t3_use_cases.write_disc(disc, work)
    iso = os.path.join(work, "t3pkg.iso")
    make_iso(disc, "T3PKG", iso)
    return iso


def console_displays(serial):
    """The console's "Display ... with backend [..] text renderer [..]" log
    lines."""
    with open(serial, "rb") as f:
        text = f.read().decode(errors="replace")
    return sorted({line[line.index("Display "):].strip()
                   for line in text.splitlines()
                   if "Display " in line and "text renderer [" in line})


def read_events(vm):
    """The lines the guest has written to its event port so far."""
    with open(vm.events, "rb") as f:
        return [e.strip() for e in f.read().decode(errors="replace").splitlines()]


def bench_figures(vm, caps, conf, images=True):
    """Each drawn benchmark screen's figures (t3_bench.measure), by name, and
    the key-echo check's once its screen reported its window, whether the
    check passed or not (t3_keyecho). In a variant without images, an image
    screen has no picture stream to measure (not_offered); in one with
    images, an image screen that found them not offered measured none, which
    is an "error"."""
    with open(vm.serial, "rb") as f:
        serial = f.read().decode(errors="replace")
    events = read_events(vm)
    out = {}
    for name in BENCHMARKS:
        if name in caps:
            line = next((e for e in events if e.startswith("T3-BENCH %s " % name)), None)
            refused = name in DRAWS_PICTURES and reported_not_offered(events, name)
            if not images and name in IMAGE_SCREENS:
                out[name] = not_offered(events, name, line)
            elif refused:
                out[name] = {"error": "the screen found images not offered (%s), so no "
                                      "picture stream was measured" % refused}
            else:
                out[name] = t3_bench.measure(serial, line, conf)
    echo = t3_keyecho.figures(vm, conf)
    if echo is not None:
        out[t3_keyecho.CASE] = echo
    return out


def not_offered(events, name, window):
    """The figures of image screen `name` in a variant without images: it
    must have found images not offered (T3-NO-SIXEL or T3-NO-KITTY, from
    sixel-common.inc and kitty-common.inc, after the screen before it ended)
    and sent no picture stream (no T3-BENCH window); either failing is an
    "error", which fails the case."""
    if window is not None:
        return {"error": "a build without images measured a picture stream: %r" % window}
    seen = reported_not_offered(events, name)
    if not seen:
        return {"error": "the screen did not report images as not offered"}
    return {"not_offered": seen}


def reported_not_offered(events, name):
    """The refusal screen `name` reported on the event port, after the screen
    before it ended and before it ended itself: T3-NO-SIXEL or T3-NO-KITTY
    (sixel-common.inc, kitty-common.inc) when the terminal offers no
    pictures, or T3-NO-PICTURES (img-common.inc) when the test pictures are
    not on the disc; None when it reported none."""
    seen = None
    for e in events:
        if e == "T3-DONE %s" % name:
            return seen
        if e.startswith("T3-DONE "):
            seen = None
        elif e in ("T3-NO-SIXEL", "T3-NO-KITTY", "T3-NO-PICTURES"):
            seen = e
    return None


def screen_replies(events, name):
    """What screen `name` reported on the event port (T3-REPLY,
    img-common.inc), in order, after the screen before it ended and before
    it ended itself."""
    seen = []
    for e in events:
        if e == "T3-DONE %s" % name:
            return seen
        if e.startswith("T3-DONE "):
            seen = []
        elif e.startswith("T3-REPLY "):
            seen.append(e[len("T3-REPLY "):])
    return []


def judge_replies(name, got):
    """Why the replies screen `name` reported (`got`) are wrong, against
    t3_evaluate.REPLIES, or None when they are the ones it must get."""
    want = REPLIES[name]
    if got == want:
        return None
    return "the screen reported %s; it must report %s" % (
        ", ".join(got) or "no reply", ", ".join(want))


def resident_kb(vm):
    """The console's resident memory in kB after each screen, by screen: the
    largest VmRSS of the vtium or kmscon processes guest/t3 found (one, on
    tty2, until the VT switch)."""
    out = {}
    for e in read_events(vm):
        fields = e.split()
        if len(fields) >= 3 and fields[0] == "T3-RSS":
            values = [int(v) for v in fields[2:] if v.isdigit()]
            if values:
                out[fields[1]] = max(values)
    return out


def resident(rss_kb, screens=SCREENS):
    """The minspec memory figures from `resident_kb`: the resident set after
    the first of `screens`, and the peak over `screens` with the screen it
    followed (s1-scroll in the minimal build, once its lines fill the
    scrollback); the pointer case's readings are no screen.
    VmRSS is in KiB; None where nothing was read, as for a variant that
    draws no screen."""
    first = screens[0] if screens else None
    drawn = [s for s in screens if s in rss_kb]
    peak = max(drawn, key=rss_kb.get) if drawn else None
    return {"first_screen": first, "first_kib": rss_kb.get(first),
            "peak_kib": rss_kb.get(peak), "peak_screen": peak}


# The line with which a console built with split names its drawing process
# (crates/vtium/src/broker/mod.rs): the root process logs it once the
# drawing process has started (ADR-1400 D4).
DRAWER_LINE = re.compile(r"\] (?:kmscon|vtium)\[(\d+)\]: broker: vtium runs as two processes: "
                         r"this root process, and drawing process (\d+)")


def first_console(text):
    """The first console process in the console log `text`, the one whose
    revision line comes first, as (the kernel's timestamp of that line, its
    name, and its process ids), or None. Under the privilege split the
    console is two processes: the root process, which logs the revision
    first, and the drawing process it names, which sets up the displays and
    draws. Both count as the console."""
    first = re.search(r"\[\s*([0-9.]+)\] (kmscon|vtium)\[(\d+)\]: log: \w+ Revision", text)
    if not first:
        return None
    pids = [first.group(3)]
    pids += [m.group(2) for m in DRAWER_LINE.finditer(text) if m.group(1) == first.group(3)][:1]
    return float(first.group(1)), first.group(2), pids


def console_startup_ms(serial):
    """Milliseconds from the first console process's first log line (its
    revision) to its "Display ... with backend" line, the display set up and
    its terminal drawing, by the kernel's timestamps on the console; None
    without both. The time before the console logs (exec and dynamic
    linking) is not in it. Under the privilege split the display line is
    the drawing process's (first_console)."""
    with open(serial, "rb") as f:
        text = f.read().decode(errors="replace")
    first = first_console(text)
    if not first:
        return None
    at, name, pids = first
    shown = re.search(r"\[\s*([0-9.]+)\] %s\[(?:%s)\]: (?:terminal: )?Display .* with backend"
                      % (name, "|".join(pids)), text)
    if not shown:
        return None
    return round((float(shown.group(1)) - at) * 1000, 1)


def console_cell(serial):
    """The [width, height] of the character cell the console draws in, or
    None when the console logged no "cell size WxH" line. The cell is the one
    the console's last display line names: vtium logs a display line when it
    sets the display up, and again when a cell answer that came after its
    wait moves the display to the font's own cell. Only the lines of the
    first console process count, the one whose revision line comes first,
    with its drawing process under the privilege split (first_console), so
    a console started later on another VT does not change the answer."""
    with open(serial, "rb") as f:
        text = f.read().decode(errors="replace")
    first = first_console(text)
    if first:
        _, name, pids = first
        tags = ["] %s[%s]: " % (name, pid) for pid in pids]
        lines = [l for l in text.splitlines() if any(t in l for t in tags)]
    else:
        lines = text.splitlines()
    cells = [m for m in (re.search(r"cell size (\d+)x(\d+)", l) for l in lines) if m]
    return [int(cells[-1].group(1)), int(cells[-1].group(2))] if cells else None


def run_variant(variant, timing, impl, log):
    """Boot one variant with the tree `impl` (t3_impl) and drive the
    scenario.

    Returns ({case: capture path}, metadata). A scenario that fails part way
    keeps the captures taken before the failure; metadata carries the error,
    per-case errors under "errors", and the cases a check could not run on
    this guest under "skipped", each with why. If the console drew with a renderer
    other than the one the variant tests, no capture is returned: they show
    the wrong path. `timing` gets the seconds from the start of the variant to the
    end of each phase.

    Each step waits for state it can observe, never for a fixed time: lines
    on the console, events the guest reports on its event port (guest/setup),
    and a screen that has changed and then settled. Every wait has a timeout
    that fails the case. On a slow host a capture taken too early can fail
    its case; it cannot pass it.
    """
    start = time.time()

    def phase(name):
        timing[name] = round(time.time() - start, 1)
        log("phase %s done at %.1f s" % (name, timing[name]))

    work = os.path.join(RUNDIR, variant)
    shutil.rmtree(work, ignore_errors=True)
    os.makedirs(work)
    iso = build_disc(variant, work, impl)
    disk = os.path.join(work, "run.qcow2")
    subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", "-F", "qcow2",
                    "-b", base_of(variant)[0], disk], check=True)
    v = VARIANTS[variant]
    guest = guest_of(variant)
    vm = Qemu(work, [(disk, "qcow2", False), (iso, "raw", True)],
              v["device"], log, display=v["display"],
              capture=v.get("capture", "screendump"), cpus=v["cpus"], memory_mb=v["memory_mb"],
              extra=v.get("qemu", ()),
              heads=t3_devices.heads(v.get("outputs", []) + ([v["second"]] if "second" in v
                                                              else []) + v.get("sized", [])),
              agent=v.get("agent", False))
    caps, errors, notes, error, installed = {}, {}, {}, None, None
    # the cases a check finds it cannot run on this guest, each with why
    # (t3_use_cases.run_case)
    vm.skipped = {}
    try:
        line = wait_install(vm)
        log(line)
        installed = check_install(line, impl)
        check_guest(variant, installed)
        phase("install")
        for marker in guest["boot"]:
            vm.wait_serial(marker, timeout=120)
        phase("boot")
        # tty1 runs getty. Under systemd, switching to tty2 makes logind
        # spawn autovt@tty2, which is vtium@tty2 through the template link
        # that the setup's vtium console enable --direct --all makes, and nothing
        # starts it earlier: a boot without the keypress has no console on
        # tty2.
        # Under sysvinit, the console the inittab started on tty2 takes it.
        # A variant that judges the VTs before anyone switches them
        # ("first_switch": False) stays on the VT shown at boot.
        if v.get("first_switch", True):
            vm.keys("ctrl", "alt", "f2")
            if shown_of(variant):
                vm.wait_serial(shown_of(variant), timeout=60)
            if "ready" in guest:
                log(wait_ready(vm, guest["ready"]))
        tmp = os.path.join(work, "wait.ppm")
        prompt = None
        if v["device"] is not None and v["renderer"] is not None:
            prompt = wait_stable(vm, tmp, settle=2.0, timeout=90, want=not_blank)
        if "login_shot" in v and prompt is not None:
            # the login prompt as it first settles, the login picture behind it
            path = os.path.join(work, v["login_shot"] + ".ppm")
            shutil.copyfile(tmp, path)
            caps[v["login_shot"]] = path
        if "second" in v:
            wait_stable(vm, os.path.join(work, "two-heads-start.ppm"), settle=2.0, timeout=90,
                        want=not_blank, output=t3_heads.second_output(v))
        if "first" in v:
            # The first screen is captured once the console has logged the
            # outcome it shows (t3_heads.LINES), and once settled after it.
            line = t3_heads.LINES[v["first"]]
            try:
                vm.wait_serial(line, timeout=10)
            except RuntimeError as e:
                errors[v["first"]] = "the console did not log its outcome: %s" % e
            else:
                path = os.path.join(work, v["first"] + ".ppm")
                wait_stable(vm, path, settle=2.0, timeout=90, want=not_blank)
                caps[v["first"]] = path
        if v.get("prelogin"):
            prompt = check_prelogin(variant, vm, work, prompt, caps, errors, log)
        phase("console")
        if "power" in v:
            press_power_keys(vm, v["power"], work, caps, errors, notes, log, phase)
        elif v.get("panic"):
            t3_seat.crash(vm, work, caps, errors, notes, log)
            phase("panic")
        elif v.get("kmsg"):
            t3_seat.kernel_message(vm, work, caps, errors, log)
            phase("kernel-message")
        elif v.get("builtin"):
            t3_builtin.run(vm, work, caps, errors, log, phase)
        elif not v.get("login", True):
            run_checks(variant, vm, work, caps, errors, log, phase)
        else:
            draw_screens(variant, vm, work, prompt, caps, errors, log, phase)
    except Exception as e:  # reported per case; the captures so far still count
        error = str(e)
        log(error)
    finally:
        vm.stop()
        if os.path.exists(disk):
            os.unlink(disk)
    displays = console_displays(vm.serial)
    conf = t3_heads.conf_lines(v)
    # A check on a guest with no display passes with no capture.
    passed = sorted(case for case, path in caps.items() if path is None)
    caps = {case: path for case, path in caps.items() if path is not None}
    rss = resident_kb(vm)
    meta = {"installed": installed, "kernel": installed and installed["kernel"],
            "passed": passed,
            "displays": displays, "errors": errors, "notes": notes, "skipped": vm.skipped,
            "device": v["device"],
            "qemu": list(v.get("qemu", ())), "config": conf,
            "cell": console_cell(vm.serial), "cpus": v["cpus"], "memory_mb": v["memory_mb"],
            "bench": bench_figures(vm, caps, conf, v.get("images", True)),
            "rss_kb": rss, "resident": resident(rss, screens_of(variant)),
            "startup_ms": console_startup_ms(vm.serial)}
    # the frame clock's cost, once its check saved the figures (t3_clock)
    clock = t3_clock.saved_figures(work)
    if clock is not None:
        meta["bench"][t3_clock.COST] = clock
    if "heads" in v:
        with open(t3_heads.head_file(v)) as f:
            meta["head_file"] = {"path": v["heads"], "policy": v["policy"],
                                 "lines": f.read().splitlines()}
    meta["console"] = console_revision(vm.serial)
    errors_all, drop = variant_errors(error, displays, v["renderer"], caps, rss,
                                      meta["console"], screens_of(variant),
                                      v.get("outputs", ()))
    if drop:
        caps = {}
    if errors_all:
        meta["error"] = "; ".join(errors_all)
    return caps, meta


def check_prelogin(variant, vm, work, prompt, caps, errors, log):
    """The prelogin case (t3_images): the agent writes two pictures to the
    login prompt's pty and reports the pty's owner and the image helpers'
    accounts, and the screen is captured once it differs from `prompt`.
    The capture is kept when t3_images.judge passes it; `errors` gets why
    otherwise. Returns the screen now shown, the login prompt the login
    starts from."""
    case = t3_images.CASE
    path = os.path.join(work, case + ".ppm")
    try:
        answer = vm.ask(t3_images.CASE)
        log("%s: the agent answered %s" % (case, "; ".join(answer)))
        shown = wait_stable(vm, path, want=lambda img: img.data != prompt.data)
    except RuntimeError as e:
        errors[case] = str(e)
        return wait_stable(vm, path)
    why = t3_images.judge(answer, shown, VARIANTS[variant].get("image_account",
                                                              "vtium-image"))
    if why:
        errors[case] = why
    else:
        caps[case] = path
    return shown


def draw_screens(variant, vm, work, prompt, caps, errors, log, phase):
    """Log in at the console's `prompt`, draw every screen and its keyed
    cases, then switch VTs away and back unless the variant switches none,
    play the test cases of the test repository if it plays them
    (t3_testcases), and run its checks, filling `caps` with each case's capture and
    `errors` with each case's error."""
    v = VARIANTS[variant]
    outputs = v.get("outputs", [])
    tmp = os.path.join(work, "wait.ppm")
    log_in(vm, tmp, prompt, log)
    last = wait_stable(vm, tmp)
    # The capture before each output's next, which that one must differ from.
    lasts = {o["suffix"]: wait_stable(vm, tmp, output=t3_devices.capture(o)) for o in outputs}
    phase("login")
    for name in screens_of(variant):
        vm.type("t3 %s\n" % name)
        vm.wait_event("T3-DONE %s" % name,
                      timeout=BENCH_TIMEOUT if name in BENCHMARKS else SCREEN_TIMEOUT)
        path = os.path.join(work, name + ".ppm")
        aimed = v.get("showcase") and t3_pointer.pointed(read_events(vm), name)
        if aimed:
            last, why = capture_pointed(variant, vm, name, path, last, aimed, log)
        else:
            last, why = capture_screen(vm, name, path, last)
        caps[name] = path
        if why:
            errors[name] = why
        capture_outputs(vm, outputs, work, name, caps, lasts)
        phase(name)
        # The keyed cases of this screen, each captured once the screen
        # has changed from the capture before it: a key that changes
        # nothing fails its case. An image screen that found images not
        # offered drew no picture for its keys to act on, so they are
        # not pressed and its keyed cases fail with the refusal; the
        # screens after it still run. In a variant with images, the
        # screen's own case fails with the refusal too, whatever its
        # baseline, unapproved or not.
        events = read_events(vm)
        refused = name in DRAWS_PICTURES and reported_not_offered(events, name)
        if refused and v.get("images", True):
            errors[name] = "drew no picture (%s) in a variant with images" % refused
        elif name in REPLIES and v.get("images", True):
            why = judge_replies(name, screen_replies(events, name))
            if why:
                errors[name] = "; ".join(filter(None, (errors.get(name), why)))
        if v.get("showcase"):
            why = t3_showcase.faults(events, name)
            if why:
                errors[name] = "; ".join(filter(None, [errors.get(name)] + why))
        for screen, case, chords in KEYED:
            if screen != name or case not in variant_cases(variant):
                continue
            if refused:
                errors[case] = ("not pressed: %s drew no picture (%s), and the keys act "
                                "on pictures" % (name, refused))
                continue
            for chord in chords:
                vm.keys(*chord)
            path = os.path.join(work, case + ".ppm")
            last = wait_stable(vm, path, want=lambda img, prev=last: img.data != prev.data)
            caps[case] = path
            capture_outputs(vm, outputs, work, case, caps, lasts)
            phase(case)
        if v.get("images", True) and not refused:
            last = keys_after(vm, name, tmp, last)
    if v.get("vt_switch", True):
        switch_vts(variant, vm, work, last, caps, errors, phase)
    if v.get("mirror"):
        check_mirror(variant, caps, errors)
    if v.get("pointer"):
        check_pointer(variant, vm, work, caps, errors, log)
        phase(t3_pointer.CASE)
    if t3_testcases.configuration_of(variant):
        t3_testcases.play(vm, work, caps, errors, log, phase)
    run_checks(variant, vm, work, caps, errors, log, phase)


def keys_after(vm, name, path, last):
    """Press the chords KEYS_AFTER gives screen `name`, which put the
    terminal back as the screen left it, and return the screen once the
    console has laid its displays out again and the screen has settled,
    captured into `path`; `last` when there are none. The next screen's
    command is typed only then. The zoom out lays every display out again,
    which takes vtium a modeset of up to a second at 7680x2160 on a loaded
    host, and keys typed meanwhile fill the kernel's queue of the
    keyboard's events: the kernel throws the queue away, and the command
    arrives with letters missing. The console logs each display's line,
    "Display ... text renderer [...]", at each new layout, and the screen
    it then draws is the one the wait ends on. The screen alone cannot say
    when the zoom out was taken: the zoomed case's capture may predate the
    zoom in, and then the zoom out leaves the same screen."""
    chords = KEYS_AFTER.get(name, [])
    if not chords:
        return last
    with open(vm.serial, "rb") as f:
        since = len(f.read())
    for chord in chords:
        vm.keys(*chord)
    vm.wait_serial("text renderer [", timeout=SCREEN_TIMEOUT, since=since)
    return wait_stable(vm, path)


def capture_screen(vm, name, path, last):
    """Capture screen `name` into `path` once it has settled, differs from
    `last`, the capture of the screen before it, so that capture is never
    taken for this one, and shows the pictures t3_evaluate.SHOWS lists for
    it, so an animation is captured on the frame it stops on and never on
    one it passes. Returns the capture and why the case fails, or None.

    A screen with pictures to show that settles without them, or never
    settles, gives the capture it ended on and the reason, so its case
    fails whatever its baseline says and the screens after it still run.
    Any other screen that never gets there raises, as before."""
    def want(img):
        return img.data != last.data and not_shown(name, img) is None

    try:
        return wait_stable(vm, path, want=want), None
    except RuntimeError as e:
        if name not in SHOWS:
            raise
        img = t3img.read(path)
        return img, not_shown(name, img) or str(e)


def display_size(variant):
    """The (width, height) of the display that `variant`'s device sets."""
    m = re.search(r"xres=(\d+),yres=(\d+)", VARIANTS[variant]["device"])
    return int(m.group(1)), int(m.group(2))


def capture_pointed(variant, vm, name, path, last, aimed, log):
    """Capture showcase screen `name` into `path` with the mouse pointer on
    the cell it asked for, `aimed` (t3_pointer.pointed). The pointer moves
    there with QMP, and the screen is captured as capture_screen captures
    it once the arrow, which vtium draws into the frame, shows in its box.
    Returns the capture, which the next screen must differ from, and why the
    case fails, or None. A case that fails before its capture is captured
    as the screen shows."""
    target, cell = aimed
    display = display_size(variant)
    at = t3_pointer.corner(t3_pointer.aim(target, display, cell), display, cell)
    vm.cmd("input-send-event",
           events=t3_pointer.move_events(*t3_pointer.aim(target, display, cell)))
    deadline = time.time() + 30
    while True:
        img = vm.screendump(path)
        if t3_pointer.arrow_pixels(img, at, cell[1]):
            break
        if time.time() > deadline:
            return img, "the arrow did not show in its box at %s within 30 s" % (at,)
        time.sleep(0.2)
    img, why = capture_screen(vm, name, path, last)
    if why:
        return img, why
    log("%s: the pointer on cell %s, the arrow's box at %d,%d" % (name, target, at[0], at[1]))
    return img, None


def switch_vts(variant, vm, work, last, caps, errors, phase):
    """The VT switch away from tty2 and back, the vt-switch and vt-restore
    cases, `last` the screen tty2 showed before it."""
    v = VARIANTS[variant]
    outputs = v.get("outputs", [])
    tmp = os.path.join(work, "wait.ppm")
    lasts = {}
    # VT switch away and back. vt-switch: tty3, where logind starts a
    # second console at the switch, or the inittab a second console or a
    # getty at the boot, must show a screen (its login prompt). vt-restore:
    # back on tty2, the screen must be exactly as it was left. A switch
    # that does not visibly happen fails vt-switch, so vt-restore cannot
    # pass alone without testing anything.
    vm.keys("ctrl", "alt", "f3")
    path = os.path.join(work, "vt-switch.ppm")
    try:
        if v.get("guest") != "sysvinit" or v.get("two_vts"):
            vm.wait_serial("vt: using tty /dev/tty3", timeout=60)
        wait_stable(vm, path, settle=2.0, timeout=60,
                    want=lambda img: not_blank(img) and img.data != last.data)
        caps["vt-switch"] = path
    except RuntimeError as e:
        errors["vt-switch"] = "no new console screen on tty3: %s" % e
    phase("vt-switch")
    # The restored screen must differ from the one shown before the
    # switch back, so tty3's screen, drawn or blank, is never taken for
    # tty2's. A switch to tty3 that never happened fails vt-restore too.
    away = vm.screendump(tmp)
    for o in outputs:
        lasts[o["suffix"]] = vm.screendump(tmp, t3_devices.capture(o))
    vm.keys("ctrl", "alt", "f2")
    path = os.path.join(work, "vt-restore.ppm")
    restored = wait_stable(vm, path, want=lambda img: img.data != away.data)
    caps["vt-restore"] = path
    # The restored screen must also be the one tty2 showed before the
    # switch, pixel for pixel, whether or not its baseline is reviewed yet: a
    # console that draws its text again and drops its pictures fails here.
    why = restore_differs(last, restored)
    if why:
        errors["vt-restore"] = why
    capture_outputs(vm, outputs, work, "vt-restore", caps, lasts)
    phase("vt-restore")


def restore_differs(before, after):
    """Why the screen `after` the switch back is not the screen `before` the
    switch, or None when the two are identical."""
    stats, _, _ = t3img.compare(after, before)
    if not stats["pixels"] and "size_mismatch" not in stats:
        return None
    return ("the screen after the switch back differs from the screen before the switch "
            "in %s pixels" % stats.get("pixels", "all"))


def run_checks(variant, vm, work, caps, errors, log, phase):
    """Run each of `variant`'s checks (CHECK_RUNS) in order."""
    v = VARIANTS[variant]
    for check in v.get("checks", []):
        CHECK_RUNS[check](v, vm, work, caps, errors, log)
        phase(check)


def capture_outputs(vm, outputs, work, case, caps, lasts):
    """Capture `case` from each of `outputs` after the first, once its
    screen has settled and differs from its capture before (`lasts`, by
    suffix, which takes the new one)."""
    for o in outputs:
        name = case + o["suffix"]
        path = os.path.join(work, name + ".ppm")
        lasts[o["suffix"]] = wait_stable(
            vm, path, output=t3_devices.capture(o),
            want=lambda img, prev=lasts[o["suffix"]]: img.data != prev.data)
        caps[name] = path


def check_mirror(variant, caps, errors):
    """The mirror check (t3_devices.CHECKS): every case with a baseline that
    the first output drew, against the same case on each other output. Its
    capture is the last screen's on the last output, kept only when every
    capture matched; `errors` gets the cases that differ otherwise."""
    outputs = VARIANTS[variant]["outputs"]
    images, missing = {}, []
    for case in variant_cases(variant):
        if case in NO_BASELINE or t3_devices.split(case)[1] or case not in caps:
            continue
        others = t3_devices.output_cases(case, outputs)
        missing += [c for c in others if c not in caps]
        images[case] = (t3img.read(caps[case]),
                        [(c, t3img.read(caps[c])) for c in others if c in caps])
    why = ("not captured on every output: %s" % ", ".join(missing) if missing
           else None if images else "no screen was captured")
    why = why or t3_devices.judge_mirror(images)
    if why:
        errors["mirror"] = why
    else:
        caps["mirror"] = caps[screens_of(variant)[-1] + outputs[-1]["suffix"]]


def check_udev_examples(_variant, vm, work, caps, errors, log):
    """The udev-examples check (t3_devices.CHECKS): the guest reads the
    example files with its udev (screens/udev-examples.sh), and the account
    it prints is judged. The capture is the screen the script left, kept
    when the account passed."""
    case = "udev-examples"
    try:
        lines = t3_devices.run_screen(vm, case, SCREEN_TIMEOUT)
        why = t3_devices.judge_udev(*t3_devices.parse_udev(lines))
        log("%s: %s" % (case, why or "as wanted"))
        if why:
            raise RuntimeError(why)
        path = os.path.join(work, case + ".ppm")
        wait_stable(vm, path)
        caps[case] = path
    except RuntimeError as e:
        errors[case] = str(e)


def check_vtium_status(_variant, vm, work, caps, errors, log):
    """The vtium-status check (t3_devices.CHECKS): the session's user lists
    the state files and runs vtium status (screens/vtium-status.sh), and the
    account it prints is judged. It keeps no capture, since vtium status
    names process ids, so a pass sets its capture to None."""
    case = "vtium-status"
    try:
        why = t3_devices.judge_status(t3_devices.run_screen(vm, case, SCREEN_TIMEOUT))
        log("%s: %s" % (case, why or "as wanted"))
        if why:
            raise RuntimeError(why)
        caps[case] = None
    except RuntimeError as e:
        errors[case] = str(e)

def check_keyboard_hotplug(_variant, vm, work, caps, errors, log):
    """The keyboard-hotplug check (t3_devices.CHECKS), after udev-examples,
    which reads the boot's USB keyboard. That keyboard is pulled out, so the
    console's keys reach the PS/2 keyboard, and screens/keyboard-hotplug.sh,
    which lists the keyboards and the PS/2 keyboard's interrupt count, runs
    twice on it, the count's control. A USB keyboard is plugged into the hub
    through QMP, bound to the first display's console so QMP's
    input-send-event types on it alone, and the script runs twice on it;
    then it is pulled out and the script runs once more on the console's.
    t3_devices.judge_hotplug judges the runs. The capture is the screen the
    last run left."""
    case = "keyboard-hotplug"
    try:
        vm.cmd("device_del", id=t3_devices.BOOT_ID)
        t3_devices.wait_qmp_event(vm, "DEVICE_DELETED", t3_devices.BOOT_ID, 30)
        control = [t3_devices.run_screen(vm, case, SCREEN_TIMEOUT) for _ in range(2)]
        since = t3_devices.serial_size(vm)
        vm.cmd("device_add", driver="usb-kbd", id=t3_devices.HOT_ID,
               bus=t3_devices.USB_BUS, port=t3_devices.HOT_PORT, display="video0")
        t3_devices.wait_serial_after(vm, t3_devices.KEYBOARD_LINE, since, 30)

        def type_hot(text):
            for ch in text:
                codes = char_qcodes(ch)
                for down in (True, False):
                    vm.cmd("input-send-event", device="video0",
                           events=t3_devices.key_events(codes, down))
                time.sleep(0.05)

        plugged = t3_devices.run_screen(vm, case, SCREEN_TIMEOUT, type_hot)
        typed = t3_devices.run_screen(vm, case, SCREEN_TIMEOUT, type_hot)
        with open(vm.serial, "rb") as f:
            took = [m.group(1) for m in t3_devices.KEYBOARD_LINE.finditer(
                f.read()[since:].decode(errors="replace"))]
        log("%s: vtium took %s after the plug" % (case, ", ".join(took)))
        vm.cmd("device_del", id=t3_devices.HOT_ID)
        t3_devices.wait_qmp_event(vm, "DEVICE_DELETED", t3_devices.HOT_ID, 30)
        pulled = t3_devices.run_screen(vm, case, SCREEN_TIMEOUT)
        why = t3_devices.judge_hotplug(control, plugged, typed, pulled, took)
        if why:
            raise RuntimeError(why)
        path = os.path.join(work, case + ".ppm")
        wait_stable(vm, path)
        caps[case] = path
    except RuntimeError as e:
        errors[case] = str(e)
        log("%s: %s" % (case, e))


def check_display_unplug(_variant, vm, work, caps, errors, log):
    """The display-unplug check (t3_devices.CHECKS), on
    two-cards-mirror-hotplug after the mirror check. The guest lists its cards
    (screens/display-cards.sh), the control, and the first display settles
    on the listing. QMP device_del pulls the second card out. Once QEMU
    reports DEVICE_DELETED, the first display must settle on the screen it
    showed before, and the guest must list every card but one. The guest
    then draws sgr, typed on the console, and the first display must show it
    exactly as this run's capture of sgr shows it. The capture is that
    screen. vm.unplugged gets the cards the control listed and the PCI
    address of the card pulled out, which display-replug plugs back in."""
    case = "display-unplug"
    vm.unplugged = None
    tmp = os.path.join(work, "wait.ppm")
    try:
        if "sgr" not in caps:
            raise RuntimeError("the run has no capture of sgr to compare with")
        want = t3img.read(caps["sgr"])
        control = t3_devices.cards(t3_devices.run_screen(vm, "display-cards", SCREEN_TIMEOUT))
        log("%s: before the unplug the guest lists %s" % (case, control))
        if len(control) != 2:
            raise RuntimeError("before the unplug, the guest lists the cards %s, not two"
                               % sorted(control.values()))
        before = wait_stable(vm, tmp)
        since = t3_devices.serial_size(vm)
        vm.cmd("device_del", id=t3_devices.SECOND_CARD["id"])
        t3_devices.wait_qmp_event(vm, "DEVICE_DELETED", t3_devices.SECOND_CARD["id"], 60)
        try:
            wait_stable(vm, tmp, timeout=30, want=lambda img: img.data == before.data)
        except RuntimeError as e:
            raise RuntimeError("with the second card out, the first display does not keep "
                               "the screen it showed: %s" % e) from None
        listed = t3_devices.cards(t3_devices.run_screen(vm, "display-cards", SCREEN_TIMEOUT))
        log("%s: with the second card out the guest lists %s" % (case, listed))
        pulled = sorted(set(control.values()) - set(listed.values()))
        if len(pulled) != 1 or len(listed) != 1:
            raise RuntimeError("with the second card out, the guest lists the cards at %s, "
                               "where it listed %s before"
                               % (", ".join(sorted(listed.values())) or "no address",
                                  ", ".join(sorted(control.values()))))
        t3_devices.run_screen(vm, "sgr", SCREEN_TIMEOUT)
        path = os.path.join(work, case + ".ppm")
        try:
            wait_stable(vm, path, want=lambda img: img.data == want.data)
        except RuntimeError as e:
            raise RuntimeError("with the second card out, the first display does not draw "
                               "sgr as the run drew it with both cards: %s" % e) from None
        caps[case] = path
        vm.unplugged = (control, pulled[0])
        with open(vm.serial, "rb") as f:
            said = [l for l in f.read()[since:].decode(errors="replace").splitlines()
                    if "vtium[" in l and "render-timer" not in l]
        log("%s: vtium logged after the unplug: %s" % (case, " | ".join(said) or "nothing"))
    except RuntimeError as e:
        errors[case] = str(e)
        log("%s: %s" % (case, e))


def check_display_replug(variant, vm, work, caps, errors, log):
    """The display-replug check (t3_devices.CHECKS), after display-unplug.
    QMP device_add plugs the second card back into the port it left. No key
    is pressed until vtium has logged a display set up after the plug, and
    the second display has settled on the screen the first display shows.
    Then the guest must list the cards the control listed, and draw cjk,
    which each display must show exactly as this run's capture of cjk on it
    shows it. The capture is the second display's screen before any key."""
    case = "display-replug"
    output = variant["outputs"][0]
    second = t3_devices.capture(output)
    tmp = os.path.join(work, "wait.ppm")
    try:
        if not getattr(vm, "unplugged", None):
            raise RuntimeError("not run: display-unplug did not pull the second card out")
        control, pulled = vm.unplugged
        for name in ("cjk", "cjk" + output["suffix"]):
            if name not in caps:
                raise RuntimeError("the run has no capture of %s to compare with" % name)
        shown = vm.screendump(tmp)
        since = t3_devices.serial_size(vm)
        vm.cmd("device_add", **t3_devices.SECOND_CARD)
        try:
            line = t3_devices.wait_serial_after(vm, t3_devices.DISPLAY_LINE, since, 60)
        except RuntimeError as e:
            # Whether the guest found the card tells the guest's part from
            # vtium's, so the guest's view goes into the error.
            seen = t3_devices.run_screen(vm, "display-cards", SCREEN_TIMEOUT)
            raise RuntimeError("plugged back in, vtium set up no display: %s; the guest "
                               "reports %s" % (e, t3_devices.guest_view(seen))) from None
        log("%s: vtium set up display %s after the plug" % (case, line.group(1)))
        path = os.path.join(work, case + ".ppm")
        try:
            wait_stable(vm, path, output=second, want=lambda img: img.data == shown.data)
        except RuntimeError as e:
            raise RuntimeError("plugged back in, the second display does not show the "
                               "screen the first shows, with no key pressed: %s" % e) from None
        seen = t3_devices.run_screen(vm, "display-cards", SCREEN_TIMEOUT)
        listed = t3_devices.cards(seen)
        log("%s: plugged back in, the guest reports %s" % (case, t3_devices.guest_view(seen)))
        why = t3_devices.judge_cards(listed, control.values())
        if why:
            raise RuntimeError("plugged back in, %s" % why)
        t3_devices.run_screen(vm, "cjk", SCREEN_TIMEOUT)
        for shows, name in ((None, "cjk"), (second, "cjk" + output["suffix"])):
            want = t3img.read(caps[name])
            try:
                wait_stable(vm, tmp, output=shows, want=lambda img, w=want: img.data == w.data)
            except RuntimeError as e:
                raise RuntimeError("after the replug, the screen typed next differs from "
                                   "this run's %s: %s" % (name, e)) from None
        caps[case] = path
        log("%s: the card at %s came back" % (case, pulled))
    except RuntimeError as e:
        errors[case] = str(e)
        log("%s: %s" % (case, e))


# The checks a variant names ("checks"), each run after the VT switch, or
# after the first screen when the console gives no login; each takes the
# variant's entry in VARIANTS first.
CHECK_RUNS = {"vtium-status": check_vtium_status,
              t3_identify.CASE: t3_identify.run,
              "udev-examples": check_udev_examples,
              "keyboard-hotplug": check_keyboard_hotplug,
              "display-unplug": check_display_unplug,
              "display-replug": check_display_replug,
              "seat": t3_seat.check_seat,
              "seat-shown": t3_seat.check_seat_shown,
              "seat-busy": t3_seat.check_seat_busy,
              "seat-stop": t3_seat.check_seat_stop,
              "direct": t3_seat.check_direct,
              "seat-cgroup": t3_seat.check_cgroup,
              "boot-claim": t3_seat.check_boot_claim,
              "login-session": t3_seat.check_login_session,
              "two-logins": t3_seat.check_two_logins,
              t3_fonts.CASE: t3_fonts.run,
              t3_legacy.CASE: t3_legacy.run,
              **t3_handover.CHECK_RUNS,
              **t3_split.CHECK_RUNS,
              **t3_sessions.CHECK_RUNS,
              **t3_apply.CHECK_RUNS,
              **t3_trial.CHECK_RUNS,
              **t3_use_cases.CHECK_RUNS,
              **t3_keyecho.CHECK_RUNS,
              **t3_heads.CHECK_RUNS,
              **t3_images.CHECK_RUNS,
              **t3_clock.CHECK_RUNS,
              **t3_ghostty.CHECK_RUNS}


def log_in(vm, tmp, prompt, log):
    """Log in as tester at the console's login `prompt`, the screen shown,
    capturing to `tmp`; returns the guest's T3-LOGIN line once check_login
    has passed it."""
    vm.type("tester\n")
    # The user name echoes; then login asks for the password.
    wait_stable(vm, tmp, want=lambda img: img.data != prompt.data)
    vm.type("tester\n")
    try:
        line = vm.wait_event("T3-LOGIN", timeout=20)
    except RuntimeError:
        # PAM discards typed-ahead input when it turns echo off for the
        # password, so a password typed before the prompt is lost. Typing
        # it again is harmless otherwise: the shell runs it as a command,
        # and every screen clears before it draws.
        log("no login yet; typing the password again")
        vm.type("tester\n")
        line = vm.wait_event("T3-LOGIN", timeout=60)
    check_login(line)
    return line


def check_login(line):
    """Raises unless the login shell reported (T3-LOGIN, guest/setup) a
    pty: vtium's session is on one, and a login on a VT's own tty is a
    getty's, whose screens the kernel's console draws, as when the
    console was not on the VT the keys reached."""
    if not re.search(r"T3-LOGIN /dev/pts/\d+$", line.strip()):
        raise RuntimeError("the login was not vtium's: %r, not a pty" % line.strip())


def check_pointer(variant, vm, work, caps, errors, log):
    """The pointer case (t3_pointer): the pointer moved to each of
    t3_pointer.MOVES with QMP, the screen and the guest's DRM state read
    after each move and once the pointer hid, each reading judged. The
    capture, the screen the last reading read, is kept only when every
    reading passed; `errors` gets the first reason otherwise."""
    case = t3_pointer.CASE
    display = display_size(variant)
    cell = console_cell(vm.serial)
    path = os.path.join(work, case + ".ppm")
    try:
        if cell is None:
            raise RuntimeError("the console logged no cell size")
        smooth = t3_pointer.variant_smooth(VARIANTS[variant])
        seen = []
        for at in t3_pointer.MOVES:
            vm.cmd("input-send-event", events=t3_pointer.move_events(*at))
            want = t3_pointer.corner(at, display, cell, smooth=smooth)
            why = read_pointer(vm, path, display, cell, want, seen, log)
            if why:
                raise RuntimeError("after the move to %s: %s" % (at, why))
            seen.append(want)
        # The pointer hides HIDE_S after its last move; read until it has.
        deadline = time.time() + t3_pointer.HIDE_S + t3_pointer.HIDE_SLACK_S
        why = "not read"
        while why and time.time() < deadline:
            why = read_pointer(vm, path, display, cell, None, seen, log)
        if why:
            raise RuntimeError("once the pointer hid: %s" % why)
        wait_stable(vm, path)
        caps[case] = path
    except RuntimeError as e:
        errors[case] = str(e)
        log("%s: %s" % (case, e))


def read_pointer(vm, path, display, cell, want, seen, log):
    """Has the guest print its DRM state (screens/pointer.sh), captures the
    screen into `path`, and judges both against `want` and `seen`
    (t3_pointer.judge): the reason it failed, or None. The arrow drawn for
    a move may reach the screen after the guest's script ends, so a reading
    that finds no arrow captures again, for up to 10 s."""
    with open(vm.events, errors="replace") as f:
        since = len(f.read())
    vm.type("t3 pointer\n")
    deadline = time.time() + SCREEN_TIMEOUT
    while True:
        with open(vm.events, errors="replace") as f:
            text = f.read()
        if "T3-DONE pointer\n" in text[since:]:
            break
        if time.time() > deadline:
            return "no T3-DONE pointer within %d s; see %s" % (SCREEN_TIMEOUT, rel(vm.events))
        time.sleep(0.2)
    state, why = t3_pointer.dump(text, since)
    if why:
        return why
    deadline = time.time() + 10
    while True:
        img = vm.screendump(path)
        why = t3_pointer.judge(state, img, display, cell[1], want, seen)
        if not why or want is None or time.time() > deadline:
            break
        time.sleep(0.2)
    log("pointer, want %s: %s" % (want, why or "as wanted"))
    return why


# Seconds a power case may take: the shutdown, the suspend, the wake-up.
POWER_TIMEOUT = 180


def press_power_keys(vm, cases, work, caps, errors, notes, log, phase):
    """Press each power case's chord on the console (t3_power), in order.
    A case's capture is the screen before its key, or after the wake-up for
    suspend; it is kept when the console log after the key, and QEMU's
    SHUTDOWN event for a case that ends the VM, pass t3_power.verdict, and
    `errors` gets the reason otherwise; `notes` gets a known failure's
    note. A case the guest stays up after (t3_power.STAYS_UP) waits for
    the guest's lines after the key, then logs in on vtium's console; when
    the verdict passes, a login that failed is the case's error. A case
    that ends the VM is last; a case that fails leaves the next to run."""
    for case in cases:
        path = os.path.join(work, case + ".ppm")
        try:
            prompt = wait_stable(vm, path, want=not_blank)
            with open(vm.serial, "rb") as f:
                since = len(f.read())
            vm.keys(*t3_power.CHORDS[case])
            stayed = None
            if case in t3_power.STAYS_UP:
                try:
                    for marker in t3_power.STAYS_UP[case]:
                        vm.wait_serial(marker, timeout=60, since=since)
                    log_in(vm, os.path.join(work, "wait.ppm"), prompt, log)
                except RuntimeError as e:
                    stayed = e
            elif case in t3_power.SUSPENDS:
                vm.wait_status("suspended", timeout=POWER_TIMEOUT)
                log("the guest is suspended; waking it")
                vm.cmd("system_wakeup")
                vm.wait_status("running", timeout=60)
                if case == "suspend":
                    vm.wait_serial("Finished System Suspend", timeout=POWER_TIMEOUT)
                # Drawn again after the wake-up: a blank screen fails the case.
                wait_stable(vm, path, settle=2.0, timeout=60, want=not_blank)
            shutdown = None
            if case in t3_power.STAYS_UP:
                shutdown = vm.shutdown_so_far()
            elif case not in t3_power.SUSPENDS:
                exited = vm.wait_exit(POWER_TIMEOUT) is not None
                shutdown = vm.shutdown_reason() if exited else "none: still running"
            with open(vm.serial, "rb") as f:
                why, note = t3_power.verdict(case, f.read(), since, shutdown)
            if why:
                raise RuntimeError(why)
            if stayed:
                raise stayed
            caps[case] = path
            if note:
                notes[case] = note
        except (RuntimeError, OSError) as e:  # QMP gone with the VM is an OSError
            errors[case] = str(e)
            log("%s: %s" % (case, e))
        phase(case)


def variant_errors(error, displays, renderer, caps, rss, console, screens=SCREENS,
                   outputs=()):
    """Every reason a variant failed, the scenario's own `error` first, and
    whether its captures must be dropped so every case fails: when a console
    drew with another renderer than the variant tests, the captures show the
    wrong path, and on a guest with no display device (`renderer` None) when
    it set one up; when a variant with `outputs` beyond the first did not set up
    a display for each, one Display line a display, a capture of an output
    may show QEMU's screen rather than vtium's; when a drawn screen has no
    resident-memory reading (`rss`), the run lacks a figure measured on
    every run; and when the console (`console_revision`) is not vtium, the
    captures are another console's."""
    out, drop = [error] if error else [], False
    want = "text renderer [%s]" % renderer
    if renderer is None:
        if displays:
            out.append("the console set up a display on a guest with none: %s" % displays)
            drop = True
    elif not displays or not all(want in d for d in displays):
        out.append("the console did not draw with %s: %s" % (renderer, displays))
        drop = True
    names = sorted({m.group(1) for m in (re.search(r"Display (\S+) with", d) for d in displays)
                    if m})
    if outputs and len(names) != 1 + len(outputs):
        out.append("the console set up %d display(s) (%s), not one for each of the %d outputs"
                   % (len(names), ", ".join(names) or "none", 1 + len(outputs)))
        drop = True
    unread = [s for s in screens if s in caps and s not in rss]
    if unread:
        out.append("no resident memory reading (T3-RSS) after %s" % ", ".join(unread))
        drop = True
    if console is None:
        out.append("the console logged no Revision line, so nothing shows vtium drew")
        drop = True
    elif console["name"] != "vtium":
        out.append("the console that drew logged itself as %s %s, not vtium"
                   % (console["name"], console["revision"]))
        drop = True
    return out, drop


def console_revision(serial):
    """The console that ran, by its own account: the "NAME Revision REV" line
    its log opens with, the first on the console, as {"name", "revision"};
    None when it logged none."""
    with open(serial, "rb") as f:
        m = re.search(rb"\] [\w.-]+\[\d+\]: log: (\S+) Revision (\S+)", f.read())
    return {"name": m.group(1).decode(errors="replace"),
            "revision": m.group(2).decode(errors="replace")} if m else None


def consoles(metas):
    """The distinct consoles the variants' guests logged, as "NAME REVISION"."""
    return sorted({"%s %s" % (m["console"]["name"], m["console"]["revision"])
                   for m in metas.values() if m.get("console")})


def failure_meta(error):
    """A variant's metadata when it produced no captures, in the same shape
    as a variant that ran."""
    return {"installed": None, "displays": [], "errors": {}, "error": error, "timing": {},
            "resident": resident({}), "console": None}


def failed_variant(variant, error, log, features=()):
    log("%s: %s" % (variant, error))
    meta = failure_meta(error)
    return evaluate_variant(variant, {}, meta, log, features), meta


def variant_job(variant, impl, log):
    """Drive and evaluate one variant: (its case entries, its metadata).

    `log` is the run's logger; the variant's lines carry its name. A variant
    that cannot run is reported, not fatal: each of its cases fails with the
    error.
    """
    log = log.labelled(variant)
    timing = {}
    try:
        caps, meta = run_variant(variant, timing, impl, log)
    except Exception as e:
        log(str(e))
        caps, meta = {}, failure_meta(str(e))
    start = time.time()
    cases = evaluate_variant(variant, caps, meta, log, impl["tree_features"])
    timing["evaluate"] = round(time.time() - start, 1)
    log("phase evaluate took %.1f s" % timing["evaluate"])
    meta["timing"] = timing
    return cases, meta
