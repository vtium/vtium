"""Tier 3's checks of the frame clock (ADR-1305) on the GPU path.

A spatial filter whose header declares that it reads the time makes each
display that shows it draw on the frame clock: under `look-clock = refresh`
it draws its next frame as soon as the last one's flip completes, so an idle
screen redraws at the display's refresh rate. The clock stops while the
displays are blank and while the VT is another's, and `look-clock = off`
stops it, so a time-reading look then draws one still picture (ADR-1305 D3,
D4). The render timer counts the flips: under `render-timer = log` vtium
logs one line a second for each display that flipped, and one more for the
first quiet second (t3_bench.timer_lines).

The variant gl-1280x800-clock is gl-1280x800's machine and configuration,
on a console built with filters too, which draws the vtlooks guest/looks
holds (guest/setup installs them into /etc/vtium/looks). It logs in under
the built-in vtlook, so the scenario's screens settle as in any variant,
and switches no VT in the scenario. Then it runs its checks in order, each
on the same idle screen, the screen `clock` with the shell's prompt below
it. The agent sets the vtlook, look-clock and dpms-timeout in vtium.conf and
reloads vtium (`clock-conf`):

- clock-off: draws the screen, then sets the vtlook t3-roll-afterglow, the
  shaders roll and afterglow, under `look-clock = off`. No render-timer
  line of a second inside a 4 s window reports a flip, and two screenshots
  taken a second apart are identical. The render timer must have logged
  lines before the window, so it is known to log. The second screenshot is
  the case's capture, which its baseline judges: roll's bar at time 0 and
  afterglow with no frame before (ADR-1305 D5, "Tier 3 judges a
  time-reading or feedback look under `look-clock=off`").
- clock-refresh: sets the vtlook t3-roll, roll alone, under
  `look-clock = refresh`. The median render-timer second inside a 5 s
  window reports flips at the refresh rate of the mode the display shows,
  which the agent reads from the kernel's DRM state (`planes`), within the
  band RATE_BAND. Two screenshots a second apart differ, since the bar
  moves.
- clock-blank: the agent sets `dpms-timeout = 3`. Once the displays are
  blank, no line of tty2's vtium in a 4 s window reports a flip. Then the
  agent sets `dpms-timeout = 0` again and a key wakes the displays: the
  flips come back, and roll's bar is near the top of the screen, where the
  time since the wake puts it, since the head's clock starts again from 0
  when the displays wake (D3). t3-roll's period is 60 s, so the bar moves
  13 rows a second, and a clock that kept its time across the blank puts
  it far further down.
- clock-switch: a switch to tty3 starts a second vtium there, which reads
  the same vtium.conf and so draws on its own clock. No line of tty2's
  vtium, told apart from tty3's by its process id, reports a flip in a 4 s
  window while tty3 is shown. Back on tty2, its flips come back, and roll's
  bar is near the top as after the blank.

  While the VT is another's or the displays are blank, vtium draws nothing
  and its render timer logs no line (crates/vtium/src/app/blanking.rs,
  App::deactivate), so the window with no flip holds whatever the clock
  does. A clock that runs on across the switch or the blank shows only
  when it comes back, as a time that did not start again from 0, which
  the bar's place reads.
- clock-cost: a clock frame's CPU time on the idle screen, under roll at
  the refresh rate. The agent reads, at each end of a 6 s window, the CPU
  time each thread of vtium's unit has run (/proc/PID/task/TID/schedstat,
  in nanoseconds), and again over a 6 s window under `look-clock = off`,
  when the idle screen draws nothing. The difference of the two rates,
  divided by the frames a second the render timer counted, is a clock
  frame's CPU time, split by thread: the loop, the thread whose id is the
  drawing process's, which takes the screen's snapshot for each frame
  (crates/vtium/src/head/view.rs, View::prepare); the render thread, which
  composes and presents; the drawing process's other threads, Mesa's among
  them; and the other processes of the unit, the root process among them.
  The loop's share bounds the snapshot's share from above, since the
  snapshot is one part of the loop's work for a frame. The figures go into
  the variant's records under "bench" and into the run's output. They are a
  measurement, not a pass bar: ADR-1305 D4 and D6 set none. The check fails
  only when it cannot measure.

gl-1280x800-clock-1cpu runs the same machine with one vCPU and runs
clock-cost alone, which draws the screen first (ADR-1305 D4's note of
2026-12-01: once more at 1 vCPU, where the harness can set the count).

Seen red: a clock that keeps running after a VT switch fails clock-switch
on the bar's place, a clock that runs under `look-clock = off` fails
clock-off, and the evaluation's self-tests plant their own faults
(test_t3.ClockTest).
"""

import json
import os
import re
import statistics
import time

import t3_bench
import t3_heads
import t3_split

# The idle screen, which each check draws on (guest/screens/clock.sh), and
# the checks. clock-off's capture is judged by its baseline; the others are
# checks without one (t3_evaluate.NO_BASELINE).
SCREEN = "clock"
OFF = "clock-off"
REFRESH = "clock-refresh"
BLANK = "clock-blank"
SWITCH = "clock-switch"
COST = "clock-cost"

CHECKS = {
    OFF: "Under look-clock = off, the vtlook t3-roll-afterglow (the shaders roll and "
         "afterglow) on an idle screen: no render-timer line reports a flip, and two "
         "screenshots a second apart are identical (ADR-1305's second observable). The "
         "screen holds text in the 16 palette colours and a gray ramp. Correct: roll's bar "
         "at time 0, which brightens the rows near the screen's top edge, and near its "
         "bottom edge, where the bar wraps, by up to 15 levels at the edge and less further "
         "in; no trail or fade, since afterglow reads the frame it draws.",
    REFRESH: "Under look-clock = refresh, the vtlook t3-roll on an idle screen: each "
             "render-timer second reports about as many flips as the refresh rate of the "
             "display's mode, and two screenshots a second apart differ (ADR-1305's first "
             "observable). Correct: the clock screen with roll's faint bright bar somewhere "
             "down the screen.",
    BLANK: "Under look-clock = refresh with roll, once dpms-timeout blanks the displays, no "
           "render-timer line of tty2's vtium reports a flip; a key wakes them, the flips "
           "come back and roll's bar starts again from the top, since the clock starts "
           "again from 0 (ADR-1305 D3, condition 4). Correct: the screen while blank.",
    SWITCH: "Under look-clock = refresh with roll, while tty3 is shown no render-timer line "
            "of tty2's vtium reports a flip; back on tty2 its flips come back and roll's bar "
            "starts again from the top, since the clock starts again from 0 (ADR-1305 D3, "
            "condition 3). Correct: tty3's login prompt, which its own vtium draws under "
            "roll.",
    COST: "A clock frame's CPU time on the idle screen under roll at the refresh rate, split "
          "by thread, against the same screen under look-clock = off, with the loop's "
          "share, which bounds the snapshot's (ADR-1305 D4, D6). A measurement, not a pass "
          "bar: the figures are in the report under bench. Correct: the clock screen with "
          "roll's bar.",
}

# The vtlooks guest/looks holds, which guest/setup installs into
# /etc/vtium/looks: roll alone, and roll then afterglow.
ROLL = "t3-roll"
ROLL_AFTERGLOW = "t3-roll-afterglow"

# The agent's requests (guest/t3-agent).
CONF = "clock-conf"
CPU = "clock-cpu"
PLANES = "planes"

# How long, in seconds, each window lasts, how long the console has after a
# change before a window opens, and how long a render-timer line takes from
# its stamp to the serial log.
OFF_WINDOW = 4.0
RATE_WINDOW = 5.0
STOP_WINDOW = 4.0
BACK_WINDOW = 3.0
COST_WINDOW = 6.0
SETTLE = 2.0
LOG_LAG = 1.5
# The blank's timeout, in seconds (dpms-timeout).
BLANK_AFTER = 3
# roll's period in t3-roll (guest/looks/t3-roll.vtlook), in seconds, the
# brightest the bar makes a pixel of the bare background, roll's strength
# 0.06 of 255 and a level for rounding, and the seconds a capture may take
# beyond the time the driver measured.
ROLL_PERIOD = 60.0
BAR_MAX = 16
RESTART_SLACK = 1.0

# The band of flips a second, as shares of the mode's refresh rate, that
# reads as "about the refresh rate" (ADR-1305's first observable). Under
# `refresh` a display draws its next frame when the last one's flip
# completes, one frame on its way at a time (D4), so it flips once each
# refresh while the GPU keeps up: 75 a second on the variant's 75 Hz mode,
# which QEMU's EDID gives. A render-timer second can hold one flip more or
# fewer than its share of refreshes, since its edges fall between flips,
# and the guest's vCPUs share the host, so on a busy host a frame now and
# then misses its refresh: seconds of 64 flips were seen beside 75. So the
# median second of the window must lie within the band. Its floor, 85%,
# lies above a clock paced by a 60 Hz timer of its own (80% of 75 Hz) and
# one that waits for two flips (50%), and its ceiling, 105%, below a device
# that completes flips without waiting for a refresh.
RATE_BAND = (0.85, 1.05)
# The fewest render-timer seconds a window must hold for its rate to count.
MIN_SECONDS = 3

# The kernel's DRM state, as `planes` prints it (drm_atomic_print_new_state):
# each block starts "KIND[ID]: NAME", as "plane[31]: ..." or "crtc[39]:
# crtc-0", and the agent's answer drops the tab before each line inside it.
# A CRTC's block holds "active=1" while it shows a mode, and its mode as
# DRM_MODE_FMT: name, refresh, clock in kHz,
# hdisplay, hsync_start, hsync_end, htotal, vdisplay, vsync_start,
# vsync_end, vtotal, type, flags.
_BLOCK = re.compile(r"^[a-z_]+\[\d+\]:")
_CRTC = re.compile(r"^crtc\[\d+\]:")
_MODE = re.compile(r'^mode: "([^"]*)": (\d+) (\d+) (\d+) (\d+) (\d+) (\d+) (\d+) (\d+) (\d+) '
                   r'(\d+)')


def mode_hz(lines):
    """(the active CRTC's mode name, its refresh rate in Hz from its clock
    and totals) in the agent's answer to `planes`, or None when no CRTC is
    active."""
    crtcs, crtc = [], None
    for line in lines:
        line = line.strip()
        if _BLOCK.match(line):
            crtc = {"active": False, "mode": None} if _CRTC.match(line) else None
            if crtc is not None:
                crtcs.append(crtc)
        elif crtc is None:
            continue
        elif line == "active=1":
            crtc["active"] = True
        else:
            m = _MODE.match(line)
            if m:
                g = [int(x) for x in m.groups()[1:]]
                clock_khz, htotal, vtotal = g[1], g[5], g[9]
                if htotal and vtotal:
                    crtc["mode"] = (m.group(1), clock_khz * 1000.0 / (htotal * vtotal))
    return next((c["mode"] for c in crtcs if c["active"] and c["mode"]), None)


def parse_cpu(lines):
    """The agent's answer to `clock-cpu` as {"uptime": seconds, "threads":
    {tid: (pid, run_ns, comm)}}: the guest's uptime, the clock that stamps
    the console's lines, and each thread of vtium's unit on tty2 with the
    nanoseconds it has run."""
    out = {"uptime": None, "threads": {}}
    for line in lines:
        f = line.split(None, 4)
        if f[:1] == ["uptime"] and len(f) == 2:
            try:
                out["uptime"] = float(f[1])
            except ValueError:
                pass
        elif f[:1] == ["thread"] and len(f) >= 4 and all(x.isdigit() for x in f[1:4]):
            out["threads"][int(f[2])] = (int(f[1]), int(f[3]), f[4] if len(f) > 4 else "")
    return out


def inside(lines, t0, t1):
    """The render-timer lines (t3_bench.timer_lines) whose second lies wholly
    inside the window from `t0` to `t1`, seconds of the guest's uptime."""
    return [x for x in lines
            if x["t"] - x.get("interval_ms", 1000.0) / 1000.0 >= t0 and x["t"] <= t1]


def rate(lines, key="flips"):
    """`key` a second over `lines`: their sum over their intervals."""
    seconds = sum(x.get("interval_ms", 1000.0) for x in lines) / 1000.0
    return sum(x.get(key, 0) for x in lines) / seconds if seconds else 0.0


def judge_still(lines, before, same):
    """Why a window under `look-clock = off` shows the clock running; None
    when it does not. `lines` are the window's render-timer lines, `before`
    the count of lines logged before it, and `same` whether two screenshots
    a second apart were identical."""
    if not before:
        return ("the render timer logged no line before the window, so no line in it says "
                "nothing about the flips")
    flipped = [x for x in lines if x.get("flips", 0) > 0]
    if flipped:
        return ("under look-clock = off, the render timer reports %d flips in %d of the "
                "window's seconds" % (sum(x["flips"] for x in flipped), len(flipped)))
    if not same:
        return "under look-clock = off, two screenshots a second apart differ"
    return None


def judge_refresh(lines, hz, moved):
    """Why a window under `look-clock = refresh` shows flips that are not
    about `hz` a second (RATE_BAND), or a screen that did not move between
    two screenshots a second apart (`moved`); None when the clock runs at
    the refresh rate."""
    if hz is None:
        return "the guest's DRM state shows no active mode, so no refresh rate to compare with"
    if len(lines) < MIN_SECONDS:
        return ("the render timer logged %d whole seconds in the window, fewer than %d"
                % (len(lines), MIN_SECONDS))
    pids = sorted({x["pid"] for x in lines})
    if len(pids) != 1:
        return "the window's render-timer lines come from more than one vtium: %s" % pids
    got = statistics.median(rate([x]) for x in lines)
    low, high = RATE_BAND[0] * hz, RATE_BAND[1] * hz
    if not low <= got <= high:
        return ("the idle screen flips %.1f times in its median second, outside %.1f to %.1f, "
                "the band around the mode's %.2f Hz (seconds: %s)"
                % (got, low, high, hz, ", ".join("%g" % x["flips"] for x in lines)))
    if not moved:
        return "two screenshots a second apart are identical, so roll's bar did not move"
    return None


def judge_stopped(lines, pids, why):
    """Why tty2's vtium, whose render-timer lines carry a process id of
    `pids`, flipped in a window in which `why` stopped its clock; None when
    none of its lines reports a flip."""
    if not pids:
        return "the clock did not run before %s, so its stop says nothing" % why
    flipped = [x for x in lines if x["pid"] in pids and x.get("flips", 0) > 0]
    if flipped:
        return ("tty2's vtium flipped %d times in %d seconds after %s"
                % (sum(x["flips"] for x in flipped), len(flipped), why))
    return None


def running(lines):
    """The process ids of the vtium whose render-timer lines in `lines`
    report flips."""
    return {x["pid"] for x in lines if x.get("flips", 0) > 0}


def judge_back(lines, pids, why):
    """Why tty2's vtium (`pids`) did not flip again in a window after `why`;
    None when it did."""
    if not running([x for x in lines if x["pid"] in pids]):
        return "tty2's clock did not run again after %s" % why
    return None


def bar_offset(img):
    """Where roll's bar is in `img`, in rows from the top edge, negative
    where it wraps above it: the middle of the rows at which the rightmost
    column is brightest among those no brighter than the bar can make the
    background (BAR_MAX), which leaves text and the ramp out. None where the
    column shows no bar."""
    x, best, rows = img.width - 1, 0, []
    for y in range(img.height):
        v = img.data[(y * img.width + x) * 3]
        if v > BAR_MAX:
            continue
        if v > best:
            best, rows = v, [y]
        elif v == best:
            rows.append(y)
    if not best:
        return None
    offsets = [y if y < img.height / 2 else y - img.height for y in rows]
    return sum(offsets) / len(offsets)


def judge_restart(img, seconds, why):
    """Why the screen `img`, captured `seconds` after `why` let the clock run
    again, shows roll's bar further down than a clock that started again at
    0 then puts it (ADR-1305 D3: the head's clock starts again from zero);
    None when it does not."""
    offset = bar_offset(img)
    if offset is None:
        return "no roll bar in the screen's rightmost column after %s" % why
    limit = img.height * (seconds + RESTART_SLACK) / ROLL_PERIOD
    if abs(offset) > limit:
        return ("roll's bar is %.0f rows from the top %.1f s after %s, where a clock that "
                "started again at 0 puts it within %.0f: the clock kept its time"
                % (offset, seconds, why, limit))
    return None


def classify(threads):
    """{tid: the part of vtium it is}: "loop" for the drawing process's own
    thread, the one whose id is the process's, "render" for its render
    threads (crates/vtium/src/painter.rs names each "render HEAD"), "other"
    for its other threads, and "rest" for every thread of the unit's other
    processes. The drawing process is the one that holds a render thread."""
    drawing = {pid for pid, _, comm in threads.values() if comm.startswith("render")}
    out = {}
    for tid, (pid, _, comm) in threads.items():
        if pid not in drawing:
            out[tid] = "rest"
        elif tid == pid:
            out[tid] = "loop"
        elif comm.startswith("render"):
            out[tid] = "render"
        else:
            out[tid] = "other"
    return out


PARTS = ("loop", "render", "other", "rest")


def thread_rates(a, b):
    """{(part, name): nanoseconds of CPU a second} from two `clock-cpu`
    readings, over the threads in both, by part (classify) and thread
    name."""
    seconds = b["uptime"] - a["uptime"]
    parts = classify(b["threads"])
    out = {}
    for tid, (_, ns, comm) in b["threads"].items():
        if tid in a["threads"]:
            key = (parts[tid], comm)
            out[key] = out.get(key, 0.0) + (ns - a["threads"][tid][1]) / seconds
    return out


def cpu_rates(a, b):
    """{part: nanoseconds of CPU a second} from two `clock-cpu` readings, over
    the threads in both, by part (classify)."""
    out = dict.fromkeys(PARTS, 0.0)
    for (part, _), ns in thread_rates(a, b).items():
        out[part] += ns
    return out


def cost(on, off, lines, hz, cpus):
    """A clock frame's figures from two readings `on` (a pair under
    refresh) and `off` (a pair under off), the render-timer `lines` of the
    window under refresh, the mode's `hz`, and the guest's `cpus`; "error"
    when they cannot give it."""
    for a, b in (on, off):
        if a["uptime"] is None or b["uptime"] is None or b["uptime"] <= a["uptime"]:
            return {"error": "the agent's readings carry no uptime"}
        if not a["threads"] or not b["threads"]:
            return {"error": "the agent found no thread of vtium's unit"}
    if "loop" not in classify(on[1]["threads"]).values():
        return {"error": "no process of vtium's unit holds a render thread"}
    if len(lines) < MIN_SECONDS:
        return {"error": "the render timer logged %d whole seconds in the window under "
                         "refresh, fewer than %d" % (len(lines), MIN_SECONDS)}
    frames = rate(lines, "frames")
    if not frames:
        return {"error": "the render timer counted no frame under refresh"}
    busy, idle = cpu_rates(*on), cpu_rates(*off)
    per = {p: (busy[p] - idle[p]) / frames / 1e6 for p in PARTS}
    busy_threads, idle_threads = thread_rates(*on), thread_rates(*off)
    threads = {"%s %s" % key: round((ns - idle_threads.get(key, 0.0)) / frames / 1e6, 4)
               for key, ns in sorted(busy_threads.items())}
    total = sum(per.values())
    weight = sum(x["frames"] for x in lines)
    mean = sum(x["cpu_ms_mean"] * x["frames"] for x in lines) / weight if weight else 0.0
    return {
        "cpus": cpus,
        "mode_hz": round(hz, 2) if hz else None,
        "frames_per_s": round(frames, 1),
        "flips_per_s": round(rate(lines), 1),
        "frame_cpu_ms": round(total, 3),
        "loop_cpu_ms": round(per["loop"], 3),
        "render_cpu_ms": round(per["render"], 3),
        "other_cpu_ms": round(per["other"], 3),
        "rest_cpu_ms": round(per["rest"], 3),
        "timer_cpu_ms_mean": round(mean, 3),
        "timer_cpu_ms_p95_max": max(x["cpu_ms_p95"] for x in lines),
        "snapshot_share_max": round(per["loop"] / total, 3) if total > 0 else None,
        "busy_cpu_ms_per_s": round(sum(busy.values()) / 1e6, 1),
        "idle_cpu_ms_per_s": round(sum(idle.values()) / 1e6, 1),
        "threads_cpu_ms": threads,
    }


def summary(figures):
    """The cost check's figures as one line of the run's output."""
    if "error" in figures:
        return "a clock frame's cost was not measured: %s" % figures["error"]
    share = figures["snapshot_share_max"]
    return ("a clock frame on the idle screen, %s vCPU(s), %.1f frames a second at %s Hz: "
            "%.3f ms of CPU, the loop %.3f ms (the snapshot's share at most %s), the render "
            "thread %.3f ms, other threads %.3f ms, other processes %.3f ms; the render "
            "timer's compose mean %.3f ms"
            % (figures["cpus"], figures["frames_per_s"], figures["mode_hz"],
               figures["frame_cpu_ms"], figures["loop_cpu_ms"],
               "unknown" if share is None else "%.0f%%" % (100 * share),
               figures["render_cpu_ms"], figures["other_cpu_ms"], figures["rest_cpu_ms"],
               figures["timer_cpu_ms_mean"]))


def figures_path(workdir):
    return os.path.join(workdir, COST + ".json")


def saved_figures(workdir):
    """The cost check's figures, once it saved them in the variant's work
    directory `workdir`; None before."""
    try:
        with open(figures_path(workdir)) as f:
            return json.load(f)
    except FileNotFoundError:
        return None


def serial_lines(vm):
    """The render-timer lines on the console so far."""
    with open(vm.serial, "rb") as f:
        return t3_bench.timer_lines(f.read().decode(errors="replace"))


def set_conf(vm, look, clock, dpms, log, case):
    """Has the agent set the vtlook, look-clock and dpms-timeout and reload
    vtium on tty2, and waits for vtium's root process to log that the
    drawing process took the new configuration."""
    since = t3_heads.serial_size(vm)
    answer = vm.ask("%s %s %s %d" % (CONF, look, clock, dpms))
    for line in answer:
        log("%s: %s" % (case, line))
    if not any(line.startswith("reloaded ") for line in answer):
        raise RuntimeError("vtium reload did not exit 0: %s" % "; ".join(answer))
    vm.wait_serial(t3_split.RELOADED, timeout=30, since=since, fail="did not reload vtium.conf")


def window(vm, seconds, shots=None):
    """The agent's `clock-cpu` readings at each end of a window of `seconds`,
    and the render-timer lines of the seconds inside it. With `shots`, a
    pair of paths, takes a screenshot into each a second apart at the
    window's start and returns them too."""
    a = parse_cpu(vm.ask(CPU))
    start = time.time()
    taken = None
    if shots:
        first = vm.screendump(shots[0])
        time.sleep(1.0)
        taken = (first, vm.screendump(shots[1]))
    time.sleep(max(0.0, seconds - (time.time() - start)))
    b = parse_cpu(vm.ask(CPU))
    if a["uptime"] is None or b["uptime"] is None:
        raise RuntimeError("the agent's clock-cpu answer carries no uptime")
    time.sleep(LOG_LAG)
    return a, b, inside(serial_lines(vm), a["uptime"], b["uptime"]), taken


def control(vm, case, log):
    """The process ids of the vtium that flips on tty2 now, from a window of
    BACK_WINDOW seconds."""
    _, _, lines, _ = window(vm, BACK_WINDOW)
    log("%s: before, %s" % (case, describe(lines)))
    return running(lines)


def describe(lines):
    """A window's render-timer lines, for the log."""
    return "; ".join("vtium[%d] %g flips %g frames" % (x["pid"], x.get("flips", 0),
                                                        x.get("frames", 0))
                     for x in lines) or "no render-timer line"


def wake_and_judge(vm, chord, path, pids, why, case, log):
    """Presses `chord`, which lets tty2's clock run again (`why`), then
    judges where roll's bar is in a capture into `path` (judge_restart) and
    whether tty2's vtium (`pids`) flips again (judge_back)."""
    since = time.time()
    vm.keys(*chord)
    time.sleep(SETTLE)
    img = vm.screendump(path)
    seconds = time.time() - since
    log("%s: %.1f s after %s, roll's bar at row %s" % (case, seconds, why, bar_offset(img)))
    _, _, lines, _ = window(vm, BACK_WINDOW)
    log("%s: after %s, %s" % (case, why, describe(lines)))
    return judge_restart(img, seconds, why) or judge_back(lines, pids, why)


def draw_idle(vm):
    """Draws the idle screen, `t3 clock` (guest/screens/clock.sh), and
    waits for the script to finish and the console to draw it."""
    vm.type("t3 %s\n" % SCREEN)
    vm.wait_event("T3-DONE %s" % SCREEN, timeout=60)
    time.sleep(SETTLE)


def check_off(v, vm, work, caps, errors, log):
    """The clock-off check (CHECKS). Its capture is judged by its baseline."""
    shots = (os.path.join(work, OFF + "-a.ppm"), os.path.join(work, OFF + ".ppm"))
    try:
        draw_idle(vm)
        set_conf(vm, ROLL_AFTERGLOW, "off", 0, log, OFF)
        time.sleep(SETTLE)
        a, _, lines, (first, second) = window(vm, OFF_WINDOW, shots)
        before = [x for x in serial_lines(vm) if x["t"] < a["uptime"]]
        log("%s: %s" % (OFF, describe(lines)))
        why = judge_still(lines, len(before), first.data == second.data)
    except RuntimeError as e:
        why = str(e)
    if why:
        errors[OFF] = why
        return
    caps[OFF] = shots[1]


def ask_mode(vm, case, log):
    """(the name, the refresh rate) of the mode tty2's display shows, from
    the kernel's DRM state, or None."""
    answer = vm.ask(PLANES)
    for line in answer:
        if _CRTC.match(line.strip()) or line.strip().startswith(("active=", "mode:", "no ")):
            log("%s: %s" % (case, line.strip()))
    mode = mode_hz(answer)
    log("%s: the display's mode %s" % (case, mode))
    return mode


def check_refresh(v, vm, work, caps, errors, log):
    """The clock-refresh check (CHECKS)."""
    shots = (os.path.join(work, REFRESH + "-a.ppm"), os.path.join(work, REFRESH + ".ppm"))
    try:
        mode = ask_mode(vm, REFRESH, log)
        set_conf(vm, ROLL, "refresh", 0, log, REFRESH)
        time.sleep(SETTLE)
        _, _, lines, (first, second) = window(vm, RATE_WINDOW, shots)
        log("%s: %s" % (REFRESH, describe(lines)))
        why = judge_refresh(lines, mode and mode[1], first.data != second.data)
    except RuntimeError as e:
        why = str(e)
    if why:
        errors[REFRESH] = why
        return
    caps[REFRESH] = shots[1]


def check_blank(v, vm, work, caps, errors, log):
    """The clock-blank check (CHECKS)."""
    shots = (os.path.join(work, BLANK + "-a.ppm"), os.path.join(work, BLANK + ".ppm"))
    try:
        pids = control(vm, BLANK, log)
        set_conf(vm, ROLL, "refresh", BLANK_AFTER, log, BLANK)
        time.sleep(BLANK_AFTER + SETTLE)
        _, _, lines, _ = window(vm, STOP_WINDOW, shots)
        log("%s: while blank, %s" % (BLANK, describe(lines)))
        why = judge_stopped(lines, pids, "dpms-timeout blanked the displays")
        set_conf(vm, ROLL, "refresh", 0, log, BLANK)
        why = why or wake_and_judge(vm, ("shift",), os.path.join(work, BLANK + "-back.ppm"),
                                    pids, "a key woke the displays", BLANK, log)
    except RuntimeError as e:
        why = str(e)
    if why:
        errors[BLANK] = why
        return
    caps[BLANK] = shots[1]


def check_switch(v, vm, work, caps, errors, log):
    """The clock-switch check (CHECKS)."""
    shots = (os.path.join(work, SWITCH + "-a.ppm"), os.path.join(work, SWITCH + ".ppm"))
    try:
        pids = control(vm, SWITCH, log)
        since = t3_heads.serial_size(vm)
        vm.keys("ctrl", "alt", "f3")
        vm.wait_serial("vt: using tty /dev/tty3", timeout=60, since=since)
        time.sleep(SETTLE)
        _, _, lines, _ = window(vm, STOP_WINDOW, shots)
        log("%s: while tty3 is shown, %s" % (SWITCH, describe(lines)))
        why = judge_stopped(lines, pids, "the switch to tty3")
        why = why or wake_and_judge(vm, ("ctrl", "alt", "f2"),
                                    os.path.join(work, SWITCH + "-back.ppm"), pids,
                                    "the switch back to tty2", SWITCH, log)
    except RuntimeError as e:
        why = str(e)
    if why:
        errors[SWITCH] = why
        return
    caps[SWITCH] = shots[1]


def check_cost(v, vm, work, caps, errors, log):
    """The clock-cost check (CHECKS)."""
    shots = (os.path.join(work, COST + "-a.ppm"), os.path.join(work, COST + ".ppm"))
    try:
        draw_idle(vm)
        mode = ask_mode(vm, COST, log)
        set_conf(vm, ROLL, "refresh", 0, log, COST)
        time.sleep(SETTLE)
        a, b, lines, _ = window(vm, COST_WINDOW, shots)
        log("%s: under refresh, %s" % (COST, describe(lines)))
        set_conf(vm, ROLL, "off", 0, log, COST)
        time.sleep(SETTLE)
        c, d, quiet, _ = window(vm, COST_WINDOW)
        log("%s: under off, %s" % (COST, describe(quiet)))
        got = cost((a, b), (c, d), lines, mode and mode[1], v["cpus"])
    except RuntimeError as e:
        got = {"error": str(e)}
    with open(figures_path(work), "w") as f:
        json.dump(got, f, indent=1, sort_keys=True)
    log("%s: %s" % (COST, summary(got)))
    if "error" in got:
        errors[COST] = got["error"]
        return
    caps[COST] = shots[1]


CHECK_RUNS = {OFF: check_off, REFRESH: check_refresh, BLANK: check_blank,
              SWITCH: check_switch, COST: check_cost}
