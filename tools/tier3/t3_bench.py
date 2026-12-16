"""Tier 3's benchmark scenarios (S1 to S6 and the acceptance
scenarios that play video): kmscon's render-timer lines on the guest's
console, and the figures of one scenario's window.

A benchmark screen script reports its window on the event port as
"T3-BENCH NAME start=S end=E KEY=N...", the keys in any order, S and E on
the guest's monotonic clock (/proc/uptime), the clock that also stamps
kmscon's console lines. The other keys are the screen's own counts: "lines"
for text it printed, or for a screen that plays video through mpv
"mpv_frames" and "mpv_dropped" (mpv-stats.lua) and "console_cpu_ms",
kmscon's CPU time over the window from /proc, and for the tmux grids
"tmux_sixels", the sixel pictures tmux sent to kmscon while it played. The
images variant's tmux screen (img-tmux-pane) also reports "pane_px", the
pixels of the one pane that changes, which the console's damage per frame
must stay within (pane_verdict).
kmscon, run with render-timer=log, writes one line per display per second,
each covering the second before its stamp; the scenario's figures come from
the lines whose seconds overlap the window.

The key-echo check's screen (t3_keyecho) reports "keys", the keys the
driver typed, and "read", the keys its echoing program read. Its figures
come from vtium's frame-times lines (figure_lines), which give the time
from each key vtium sent to the program until a display queued the frame
that shows the program's echo.
"""

import re
import statistics

# "[   12.345678] kmscon[505]: terminal: render-timer: display=... key=value ...",
# or vtium[505] for vtium's process. A console line can follow other output
# on the same line, such as a prompt.
_TIMER = re.compile(r"\[\s*(\d+\.\d+)\] (?:kmscon|vtium)\[(\d+)\]: terminal: render-timer: (.*)$")
_BENCH = re.compile(r"T3-BENCH (\S+)((?: \w+=\S+)+)\s*$")

# "[   12.345678] vtium[505]: render: display-group NAME: F frames, compose mean C max M us",
# the frame-times line vtium logs at debug level, under the render target,
# once a second while a head draws. When a display of the head queued the
# frame that shows a key's echo in that second, the line goes on
# ", K key echoes, key to present mean A max B us". The times are whole
# microseconds.
_FIGURES = re.compile(r"\[\s*(\d+\.\d+)\] vtium\[(\d+)\]: render: display-group (.+?): (\d+) frames, "
                      r"compose mean (\d+) max (\d+) us"
                      r"(?:, (\d+) key echoes, key to present mean (\d+) max (\d+) us)?$")
# The start of a frame-times line, and its key-echo part: a console line
# that holds either but does not match _FIGURES is one another writer broke.
_FIGURES_START = re.compile(r"(?:\[\s*(\d+\.\d+)\] )?vtium\[\d+\]: render: display-group ")
_FIGURES_ECHOES = re.compile(r"\d+ key echoes, key to present mean ")

# The key-echo check's screen (t3_keyecho.CASE), whose window measure reads
# as key-echo figures whatever counts it reports.
KEY_ECHO = "key-echo"

# A console without a render timer logs this when its configuration names
# render-timer. vtium reads render-timer in every build, so the line comes
# only from another console's log.
_UNKNOWN = "unknown config option 'render-timer'"


def timer_lines(text):
    """The render-timer lines in console text, in order, as dicts: "t" (the
    stamp, in seconds), "pid", "display", and each number by its key. A line
    another writer broke into on the serial console, such as the getty's
    terminal queries at boot, is left out."""
    out = []
    for line in text.splitlines():
        m = _TIMER.search(line.strip())
        if not m:
            continue
        entry = {"t": float(m.group(1)), "pid": int(m.group(2))}
        try:
            for field in m.group(3).split():
                key, _, value = field.partition("=")
                entry[key] = value if key == "display" else float(value)
        except ValueError:
            continue
        out.append(entry)
    return out


def figure_lines(text):
    """The frame-times lines in console text, in order, as dicts: "t" (the
    stamp, in seconds), "pid", "head", "frames", "compose_us_mean",
    "compose_us_max", and "echoes", "echo_us_mean" and "echo_us_max", which
    are 0 on a line that measured no key echo. A line another writer broke
    into on the serial console is left out, and unread_figure_lines counts
    it."""
    out = []
    for line in text.splitlines():
        m = _FIGURES.search(line.strip())
        if not m:
            continue
        g = m.groups()
        out.append({"t": float(g[0]), "pid": int(g[1]), "head": g[2], "frames": int(g[3]),
                    "compose_us_mean": int(g[4]), "compose_us_max": int(g[5]),
                    "echoes": int(g[6] or 0), "echo_us_mean": int(g[7] or 0),
                    "echo_us_max": int(g[8] or 0)})
    return out


def unread_figure_lines(text):
    """The stamps, in seconds, of the frame-times lines in console text
    that another writer broke into on the serial console, so that
    figure_lines cannot read them. Such a line holds the start of a
    frame-times line, or its key-echo part, and does not read as a whole
    line. A line cut right after its compose times still reads as a line
    with no echo, and its key-echo part then stands on a line of its own,
    after the other writer's output. That part counts as unread, under the
    stamp of the frame-times line begun before it. A broken line whose stamp
    is lost also takes that stamp, or None when no frame-times line came
    before it."""
    out, last = [], None
    for line in text.splitlines():
        line = line.strip()
        m = _FIGURES.search(line)
        if m:
            last = float(m.group(1))
            continue
        start = _FIGURES_START.search(line)
        if start and start.group(1):
            last = float(start.group(1))
            out.append(last)
        elif start or _FIGURES_ECHOES.search(line):
            out.append(last)
    return out


def key_echoes(lines, start, end):
    """The key-to-present figures of the window [start, end], from the
    frame-times lines stamped inside it: how many lines and frames, how many
    key echoes, and the key-to-present time's mean, weighted by each line's
    echoes, and its largest, in microseconds.

    A head logs its line once a second after the first frame the line
    counts, so the line covers that frame and the ones after it. The
    key-echo screen stays idle for longer than a second before and after
    its window, so the lines stamped inside the window count its frames
    and no other."""
    window = [x for x in lines if start < x["t"] <= end]
    echoes = sum(x["echoes"] for x in window)
    out = {"figure_lines": len(window), "frames": sum(x["frames"] for x in window),
           "key_echoes": echoes}
    if echoes:
        out["key_to_present_us_mean"] = round(
            sum(x["echo_us_mean"] * x["echoes"] for x in window) / echoes)
        out["key_to_present_us_max"] = max(x["echo_us_max"] for x in window)
    return out


def echo_figures(serial_text, start, end, counts, config):
    """The report entry of the key-echo screen (t3_keyecho), whose window
    reports "keys", the keys the driver typed, and "read", the keys the
    echoing program read. "error", which fails the case, is set when the
    window does not report "keys", when the program read fewer keys than
    were typed, when a frame-times line stamped in the window cannot be read
    (unread_figure_lines), when vtium measured more echoes than keys, and
    when no line in the window gives an echo while debug logging is on.
    measure sends a window here by the screen's name, KEY_ECHO."""
    out = {"seconds": round(end - start, 2), "keys": counts.get("keys"),
           "keys_read": counts.get("read", 0)}
    out.update(key_echoes(figure_lines(serial_text), start, end))
    out["figure_lines_unread"] = sum(
        1 for t in unread_figure_lines(serial_text) if t is not None and start < t <= end)
    unread = out["figure_lines_unread"]
    if out["keys"] is None:
        out["error"] = ("the key-echo screen reported no keys= count, so the check cannot tell "
                        "how many keys were typed")
    elif out["keys_read"] < out["keys"]:
        out["error"] = ("the echoing program read %d of the %d keys typed"
                        % (out["keys_read"], out["keys"]))
    elif unread:
        out["error"] = ("%d frame-times line%s stamped in the window %.2f to %.2f s cannot be "
                        "read, because another writer broke into %s on the serial console"
                        % (unread, "" if unread == 1 else "s", start, end,
                           "it" if unread == 1 else "them"))
    elif out["key_echoes"] > out["keys"]:
        out["error"] = ("vtium measured %d key echoes in the window, more than the %d keys "
                        "typed" % (out["key_echoes"], out["keys"]))
    elif not out["key_echoes"] and "debug" not in config:
        out["note"] = "debug is off for this variant, so vtium logs no frame-times line"
    elif not out["key_echoes"]:
        out["error"] = ("no frame-times line stamped in the window %.2f to %.2f s gives a key "
                        "echo" % (start, end))
    return out


def bench_window(line):
    """(name, start, end, {key: count}) from a T3-BENCH event line, or None
    when it has no start and end or a count is not a whole number."""
    m = _BENCH.search(line.strip())
    if not m:
        return None
    fields = dict(f.split("=", 1) for f in m.group(2).split())
    try:
        start, end = float(fields.pop("start")), float(fields.pop("end"))
        counts = {k: int(v) for k, v in fields.items()}
    except (KeyError, ValueError):
        return None
    return m.group(1), start, end, counts


def summarize(lines, count, start, end):
    """The figures of the window [start, end] in which `count` lines of text
    were printed (None for a screen that prints none to measure), from the
    render-timer lines that overlap it.

    Flips and frames are counted over the overlapping seconds and divided by
    the window's length; the screen script pauses before and after the
    window, so those seconds hold no other frames. CPU time and damage are
    means per frame over the window; the median is the median of the
    seconds' medians and the 95th percentile the largest second's, as the
    lines carry no single frames.
    """
    seconds = end - start
    window = [x for x in lines if x["t"] > start and x["t"] - x["interval_ms"] / 1000 < end]
    out = {"seconds": round(seconds, 2), "intervals": len(window),
           "displays": sorted({x["display"] for x in window})}
    if count is not None:
        out["lines"] = count
        out["lines_per_s"] = round(count / seconds) if seconds > 0 else None
    if not window or seconds <= 0:
        return out
    flips = sum(x["flips"] for x in window)
    frames = sum(x["frames"] for x in window)
    busy = [x for x in window if x["frames"]]
    # the seconds wholly inside the window, while the screen's output flowed
    inside = [x for x in window if x["t"] - x["interval_ms"] / 1000 >= start and x["t"] <= end]
    skipped = sum(x["skipped"] for x in window)
    out.update({
        "flips": int(flips), "frames": int(frames),
        "presented_per_s": round(flips / seconds, 1),
        "skipped": int(skipped), "skipped_per_s": round(skipped / seconds, 1),
        # Redraws that found nothing to present, and what they cost.
        "skipped_cpu_ms": round(sum(x["skipped_cpu_ms"] for x in window), 1),
        "skipped_cpu_pct": round(sum(x["skipped_cpu_ms"] for x in window) / (seconds * 10), 1),
        "intervals_inside": len(inside), "flips_inside": int(sum(x["flips"] for x in inside)),
    })
    if frames:
        out.update({
            "cpu_ms_mean": round(sum(x["cpu_ms_mean"] * x["frames"] for x in busy) / frames, 3),
            "cpu_ms_median": round(statistics.median(x["cpu_ms_median"] for x in busy), 3),
            "cpu_ms_p95": max(x["cpu_ms_p95"] for x in busy),
            "cpu_ms_max": max(x["cpu_ms_max"] for x in busy),
            "damage_px_mean": round(sum(x["damage_px_mean"] * x["frames"] for x in busy) / frames),
            "damage_pct": round(sum(x["damage_pct"] * x["frames"] for x in busy) / frames, 2),
        })
    return out


def program(counts, seconds):
    """The figures of a screen that plays video through mpv: mpv's frames
    and their rate over the window, and kmscon's CPU time over the window,
    in all and per frame mpv sent (its parsing included, which the render
    timer does not count), and as a share of one CPU."""
    if "mpv_frames" not in counts or seconds <= 0:
        return {}
    frames, ms = counts["mpv_frames"], counts.get("console_cpu_ms")
    out = {"mpv_frames": frames, "mpv_dropped": counts.get("mpv_dropped", 0),
           "mpv_per_s": round(frames / seconds, 1)}
    if ms is not None:
        out["console_cpu_ms"] = ms
        out["console_cpu_pct"] = round(ms / (seconds * 10), 1)
        if frames:
            out["console_cpu_ms_per_mpv_frame"] = round(ms / frames, 3)
    return out


# The clip mpv plays (acceptance.inc) runs at 30 frames per second.
CLIP_FRAME_MS = 1000 / 30


def bottleneck(figures):
    """Why the console held a program's video back, as A2 is judged: its
    CPU time per frame the program sent (parsing included) above the clip's
    frame interval, or fewer frames presented than the program sent; or
    that the program showed nothing. An empty list when it kept up or the
    screen runs no program."""
    if "mpv_frames" not in figures:
        return []
    if not figures["mpv_frames"]:
        return ["mpv showed no frame, so nothing was played to judge"]
    out = []
    per = figures.get("console_cpu_ms_per_mpv_frame")
    if per is not None and per > CLIP_FRAME_MS:
        out.append("kmscon's CPU time per frame mpv sent, %.1f ms, is over the clip's "
                   "%.1f ms frame interval" % (per, CLIP_FRAME_MS))
    shown = figures.get("presented_per_s")
    if shown is not None and shown < 0.9 * figures["mpv_per_s"]:
        out.append("kmscon presented %.1f frames a second, fewer frames than mpv's %.1f"
                   % (shown, figures["mpv_per_s"]))
    return out


# The flood screen's bounds (#147). A stream of sixel pictures changes the
# screen only at each picture's end, so a draw tried after every pty read
# finds nothing to draw and counts as skipped (#139); kmscon draws once per
# loop turn, and only a screen that changed.
FLOOD_MAX_SKIPPED_PER_S = 20


def flood_verdict(figures):
    """Why the flood screen's figures fail, or an empty list: a frame
    presented in a second wholly inside the window, while the stream flowed,
    and at most FLOOD_MAX_SKIPPED_PER_S passes a second that drew nothing."""
    why = []
    if not figures.get("intervals_inside"):
        why.append("no render-timer second lies wholly inside the window")
    elif not figures.get("flips_inside"):
        why.append("no frame was presented while the stream flowed")
    if figures.get("skipped_per_s", 0) > FLOOD_MAX_SKIPPED_PER_S:
        why.append("%.1f passes a second drew nothing, over %d"
                   % (figures["skipped_per_s"], FLOOD_MAX_SKIPPED_PER_S))
    return why


def pane_verdict(figures):
    """Why a screen that changes one pane damaged more than that pane, or an
    empty list: no frame drawn in the window, which leaves nothing to judge,
    a mean damage per frame over the window larger than the pane's pixels,
    or one render-timer second whose mean damage per frame is larger
    ("damage_px_seconds"), as when a single full-screen redraw falls in the
    window and the window's mean hides it among the pane's frames. Only the
    seconds that lie wholly inside the window count for that second rule:
    a second that straddles the window's start or end also holds frames
    drawn outside it, such as the pane's first frame drawn whole or the
    redraws around tmux's start and end, which are no part of what the
    pane's changes damage. The window's mean counts every second that
    overlaps the window, as summarize takes them. The damage
    the render timer counts is what a frame drew into its buffer, which is
    as many frames old as the display keeps buffers, so the variant keeps
    two and a frame counts the pane's changes of two frames, still within
    the pane; with three, a frame would also count the third."""
    if not figures.get("frames"):
        return ["no frame was drawn while the pane played, so there is no damage to judge"]
    why = []
    if figures["damage_px_mean"] > figures["pane_px"]:
        why.append("the console damaged %d pixels a frame on the mean, more than the playing "
                   "pane's %d" % (figures["damage_px_mean"], figures["pane_px"]))
    over = [d for d in figures.get("damage_px_seconds", []) if d > figures["pane_px"]]
    if over:
        why.append("in %d second(s) of the window the console damaged more than the playing "
                   "pane's %d pixels a frame on the mean, at most %d"
                   % (len(over), figures["pane_px"], max(over)))
    return why


def measure(serial_text, event_line, config):
    """The report entry of one benchmark screen: its figures, or why there
    are none. "error", which fails the case, is set when a build with the
    render timer configured logged no line for the window, when tmux sent
    no sixel picture, when the flood screen's figures are out of bounds
    (flood_verdict), and when a screen that changes one pane damaged more
    than it (pane_verdict)."""
    window = bench_window(event_line or "")
    if window is None:
        return {"error": "the screen reported no benchmark window: %r" % event_line}
    name, start, end, counts = window
    if name == KEY_ECHO:
        return echo_figures(serial_text, start, end, counts, config)
    out = summarize(timer_lines(serial_text), counts.get("lines"), start, end)
    out.update(program(counts, end - start))
    if "tmux_sixels" in counts:
        out["tmux_sixels"] = counts["tmux_sixels"]
        if not counts["tmux_sixels"]:
            out["error"] = ("tmux sent kmscon no sixel picture: it drew placeholders, or "
                            "nothing played")
        elif out.get("console_cpu_ms") is not None:
            # Reported, not judged: A4 is compatibility, and
            # kmscon's streaming is judged apart from tmux (#161).
            out["console_cpu_ms_per_tmux_sixel"] = round(
                out["console_cpu_ms"] / counts["tmux_sixels"], 3)
    if "pane_px" in counts:
        out["pane_px"] = counts["pane_px"]
        # each render-timer second's mean damage per frame, of the seconds
        # that lie wholly inside the window and drew a frame (pane_verdict)
        out["damage_px_seconds"] = [
            int(x["damage_px_mean"]) for x in timer_lines(serial_text)
            if x["frames"] and x["t"] - x["interval_ms"] / 1000 >= start and x["t"] <= end]
        if out.get("damage_px_mean") is not None and counts["pane_px"]:
            out["damage_of_pane_pct"] = round(100 * out["damage_px_mean"] / counts["pane_px"], 1)
    if out["intervals"]:
        why = (flood_verdict(out) if name == "flood"
               else pane_verdict(out) if "pane_px" in counts else [])
        if why:
            out["error"] = "; ".join(why)
        return out
    if _UNKNOWN in serial_text:
        out["note"] = "this build has no render timer"
    elif not any(re.fullmatch(r"render-timer=(log|both)", c) for c in config):
        out["note"] = "render-timer is not configured for this variant"
    else:
        out["error"] = "no render-timer line overlaps the window %.2f to %.2f s" % (start, end)
    return out
