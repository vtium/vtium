"""Tier 3's checks of vtium's session processes (ADR-1400 D4, the third
slice).

A console built with the feature session-processes runs, beside its root
process and its drawing process, one session process for each console whose
session is open, as the account vtium-session. Each confines itself: it is
not dumpable, holds no capability, sets NoNewPrivs, enters a landlock domain
of its own, then installs a seccomp filter, whose answer to every call it
leaves out is ENOSYS. Its pty master comes from the root process.

The variant split-sessions runs the minspec machine's direct mode with
vtium built with session-processes (t3.build_features), logs in on tty2,
draws its screens and switches to tty3 and back as 2d-potato-min does,
judged by its baselines. The switch starts vtium on tty3 too, so two
consoles, each with a root process and a session process, run on two VTs.
Then its checks ask the agent (guest/t3-agent), which runs as root:

- session-status reads, from /proc, each session process of vtium on tty2
  and on tty3: one for each, the root process's child, running as the
  account vtium-session with all four user ids and group ids the account's
  and no other group, every capability set empty, NoNewPrivs 1, Seccomp 2
  (a filter), /proc/PID/status root's, which the kernel does for a process
  that is not dumpable, and holding the master of the pty that its
  console's session runs on, a different pty for each; and the drawing
  process of each holds no pty at all, since the root process keeps every
  console's master for its session process. Only the files
  inside /proc/PID change owner: the directory keeps the process's own ids
  (proc_pid(5); Linux's fs/proc/base.c, task_dump_owner), so the check
  reads the status file, as drawer-status does.
- session-screen runs on tty2's shell, through its session process. A line
  typed but not yet entered must change the screen, so the typed keys
  echo, and once entered it must reach the shell. A sixel picture, a red
  block of 240×120 pixels that the agent writes to a file and the shell
  prints with cat, must draw. A kitty animation that the agent writes the
  same way, a square that turns from red to blue and back every 3 s, must
  play: the screen must show its red frame, then its blue one. Then the
  shell fills the screen, the agent kills tty2's session process, and the
  root process must start another within 5 s. The screen must then show
  nothing below its top rows, where the program's redraw may print its
  prompt: the new process starts from an empty terminal. A line typed
  after must reach the shell again. The check then waits past a quick
  death's 2 s, so session-restart's first kill is not a quick one.
- session-reach has t3-probe attach to tty2's session process with ptrace
  and make it call, as itself, getpid, which must return its own pid, so
  the calls run in it; kill on tty3's session process with signal 0; and
  socket and connect to an abstract unix socket that the probe bound
  outside the process's domain. kill, socket and connect must each fail
  with ENOSYS, the seccomp filter's answer, since the filter leaves them
  out and is asked before landlock (B3's finding). EPERM would be
  landlock's: the call passed the filter, so the check fails on it too.
  The probe's socket must see no connection, and tty3's session process
  must still run. If the kernel refuses the attach, the check fails and
  says so, and stops at session-status's facts.
- session-restart has t3-probe kill tty2's session process with SIGKILL,
  wait for the root process to start a new one, and kill that one as soon
  as it sees it, 7 times. The first kill ends a process that has run since
  vtium started, so its death is not quick (ADR-1401 D1), and the root
  process starts it again. Each of the next 5 dies within 2 s of its start,
  and each is replaced too. The sixth quick death leaves no replacement.
  Each replacement must hold the same pty master, each kill come within 2 s
  of the replacement's start, the console's log must hold vtium's line for
  each restart and its line that it does not start the process again, and
  tty3's session process must run on throughout.
"""

import os
import re
import time

import t3_heads
from t3_qemu import not_blank, wait_stable

STATUS = "session-status"
SCREEN = "session-screen"
REACH = "session-reach"
RESTART = "session-restart"

CHECKS = {
    STATUS: "vtium's session processes, one for each console, on tty2 and on tty3, run as "
            "the account vtium-session, the child of their console's root process, with no "
            "capabilities, NoNewPrivs set, a seccomp filter, not dumpable, each holding its "
            "own console's pty master, while the drawing process holds no pty (ADR-1400 D4, "
            "\"One process for each session\")",
    SCREEN: "Through its session process, a console echoes a typed line, draws a sixel picture, "
            "plays a kitty animation (ADR-1102 D3), and comes back to an empty screen that "
            "takes input when its session process is killed (ADR-1400 D4, \"One process for "
            "each session\" and \"When the drawer dies\")",
    REACH: "A session process, made to call kill on the other console's session process and "
           "to connect to an abstract unix socket outside its domain through ptrace, gets "
           "ENOSYS from its seccomp filter for kill, socket and connect; nothing reaches the "
           "socket, and the other session process runs on (ADR-1400 D4, \"One process for "
           "each session\", check 8)",
    RESTART: "A session process killed again and again starts again on the same pty after a "
             "death that is not quick and after 5 quick ones; after the sixth quick death "
             "vtium does not start it again and says so, while the other console's session "
             "process runs on (ADR-1400 D4, \"When the drawer dies\"; ADR-1401 D1)",
}

# The VTs of the two consoles, and the account of the session processes
# (crates/vtium/src/broker/start.rs, SESSION_ACCOUNT).
VTS = ("tty2", "tty3")
ACCOUNT = "vtium-session"
# An empty capability set as /proc/PID/status prints it.
NO_CAPS = "0000000000000000"
CAP_SETS = ("CapInh", "CapPrm", "CapEff", "CapBnd", "CapAmb")
# /proc/PID/status's Seccomp for a process under a seccomp filter
# (proc(5), SECCOMP_MODE_FILTER).
SECCOMP_FILTER = "2"
# The seccomp filter's answer to every call it leaves out
# (crates/vtium/src/session_process.rs, seccomp::program).
ENOSYS = 38
# The kills session-restart makes: the first, of the process that has run
# since vtium started, then QUICK_RESTARTS + 1 quick ones (crates/vtium/src/
# respawn.rs, QUICK and QUICK_RESTARTS).
QUICK_MS = 2000
QUICK_RESTARTS = 5
KILLS = QUICK_RESTARTS + 2
# vtium's root process's journal lines (crates/vtium/src/broker/words.rs,
# session_process_restarted and session_process_too_quick).
RESTARTED = "the session process ended (Signal(9)), so vtium starts it again with a blank screen"
TOO_QUICK = ("vtium does not start the session process again. The session process ended "
             "within %d s of its start %d times in a row." % (QUICK_MS // 1000,
                                                             QUICK_RESTARTS + 1))


def parse_sessions(lines):
    """The agent's answer to `sessions` as {"units": {vt: (unit, PID)},
    "sessions": {vt: [{"pid", "parent", "status": {key: [values]},
    "owners": [UID:GID of /proc/PID/status], "ptys": [index]}]}, "consoles": {vt: [pty path]},
    "drawers": {vt: {PID: [pty paths it holds]}}, "account": (uid, gid) or None}."""
    out = {"units": {}, "sessions": {}, "consoles": {}, "drawers": {}, "account": None}
    by_pid = {}
    drawers = {}
    for line in lines:
        f = line.split()
        if f[:1] == ["drawer"] and len(f) == 3:
            drawers[f[2]] = out["drawers"].setdefault(f[1], {}).setdefault(f[2], [])
        elif f[:1] == ["drawer-pty"] and len(f) == 3 and f[1] in drawers:
            drawers[f[1]].append(f[2])
        elif f[:1] == ["unit"] and len(f) == 4:
            out["units"][f[1]] = (f[2], f[3])
        elif f[:1] == ["session"] and len(f) == 5 and f[3] == "parent":
            s = {"pid": f[2], "parent": f[4], "status": {}, "owners": [], "ptys": []}
            out["sessions"].setdefault(f[1], []).append(s)
            by_pid[f[2]] = s
        elif f[:1] == ["status"] and len(f) >= 3 and f[1] in by_pid:
            by_pid[f[1]]["status"][f[2].rstrip(":")] = f[3:]
        elif f[:1] == ["proc-owner"] and len(f) >= 3 and f[1] in by_pid:
            by_pid[f[1]]["owners"] = f[2:]
        elif f[:1] == ["pty"] and len(f) == 3 and f[1] in by_pid:
            by_pid[f[1]]["ptys"].append(f[2])
        elif f[:1] == ["console"] and len(f) == 4:
            out["consoles"].setdefault(f[1], []).append(f[3])
        elif f[:2] == ["account", ACCOUNT] and len(f) == 4:
            out["account"] = (f[2], f[3])
    return out


def judge_sessions(d):
    """Why the parsed answer `d` (parse_sessions) shows session processes
    that are not the ones ADR-1400 D4 sets up; None when they are."""
    if d["account"] is None or not all(x.isdigit() and x != "0" for x in d["account"]):
        return "the guest has no account %s of its own ids: %s" % (ACCOUNT, d["account"])
    uid, gid = d["account"]
    ptys = {}
    for vt in VTS:
        unit, main = d["units"].get(vt, (None, "0"))
        if main in ("", "0"):
            return "vtium does not run on %s: %s" % (vt, unit)
        found = d["sessions"].get(vt, [])
        if len(found) != 1:
            return "vtium on %s runs %d session processes, not 1: %s" % (
                vt, len(found), [s["pid"] for s in found])
        s = found[0]
        who = "the session process %s on %s" % (s["pid"], vt)
        st = s["status"]
        if s["parent"] != main:
            return "%s is the child of %s, not of the root process %s" % (who, s["parent"], main)
        if st.get("Uid") != [uid] * 4:
            return "%s's user ids are %s, not the account %s's %s" % (
                who, st.get("Uid"), ACCOUNT, uid)
        if st.get("Gid") != [gid] * 4:
            return "%s's group ids are %s, not the account %s's %s" % (
                who, st.get("Gid"), ACCOUNT, gid)
        if set(st.get("Groups") or ()) - {gid}:
            return "%s keeps the supplementary groups %s" % (who, st.get("Groups"))
        held = ["%s %s" % (c, " ".join(st.get(c) or ["missing"])) for c in CAP_SETS
                if st.get(c) != [NO_CAPS]]
        if held:
            return "%s holds capabilities: %s" % (who, ", ".join(held))
        if st.get("NoNewPrivs") != ["1"]:
            return "%s's NoNewPrivs is %s, not 1" % (who, st.get("NoNewPrivs"))
        if st.get("Seccomp") != [SECCOMP_FILTER]:
            return "%s's Seccomp is %s, not %s, a filter" % (who, st.get("Seccomp"),
                                                            SECCOMP_FILTER)
        if s["owners"] != ["0:0"]:
            return ("/proc/%s/status belongs to %s, so %s is dumpable; the kernel gives the files "
                    "under /proc/PID of a process that is not dumpable to root"
                    % (s["pid"], " ".join(s["owners"]) or "no one reported", who))
        if len(s["ptys"]) != 1 or not s["ptys"][0].isdigit():
            return "%s holds the pty masters %s, not one" % (who, s["ptys"])
        pty = "/dev/pts/%s" % s["ptys"][0]
        if pty not in d["consoles"].get(vt, []):
            return "%s holds the master of %s, and the console's session on %s runs on %s" % (
                who, pty, vt, d["consoles"].get(vt) or "no pty")
        ptys[vt] = pty
        drawers = d["drawers"].get(vt, {})
        if len(drawers) != 1:
            return "vtium on %s runs %d drawing processes, not 1: %s" % (vt, len(drawers),
                                                                        sorted(drawers))
        (drawer, open_ptys), = drawers.items()
        if open_ptys:
            return ("the drawing process %s on %s holds the ptys %s; each console's master "
                    "stays with its session process" % (drawer, vt, " ".join(open_ptys)))
    if ptys["tty2"] == ptys["tty3"]:
        return "the session processes on tty2 and tty3 hold the same pty, %s" % ptys["tty2"]
    return None


def check_status(v, vm, work, caps, errors, log):
    """The session-status check (CHECKS)."""
    answer = vm.ask("sessions")
    for line in answer:
        log("%s: %s" % (STATUS, line))
    why = judge_sessions(parse_sessions(answer))
    if why:
        errors[STATUS] = why
        return
    caps[STATUS] = None


# session-screen's lines, which the shell writes to the event port.
ECHOED = "T3-SESSION-ECHO"
BACK = "T3-SESSION-BACK"
# The sixel picture the agent writes (guest/t3-agent, sixel-file): a red
# block, and the share of its pixels the screen must show.
SIXEL_RGB = (255, 0, 0)
SIXEL_PIXELS = 240 * 120
SHOWN = 0.9
# The kitty animation the agent writes (guest/t3-agent, anim-file): a square
# fitted into 20 by 4 cells, red, then blue, 3 s each, for ever. The square
# keeps its shape, so it is as tall as the 4 rows, and each frame must show
# at least the 64 by 64 pixels it covers at a cell 16 pixels tall or more.
ANIM_FRAMES = (("anim-red", (255, 0, 0)), ("anim-blue", (0, 0, 255)))
ANIM_PIXELS = 64 * 64
# The rows at the top of an empty screen where a program's redraw may print
# its prompt, in pixels: two rows of the minimal configuration's cell.
TOP = 64
# A pixel within this of a color, on each channel, counts as that color.
NEAR = 40


def pixels_of(img, rgb):
    """How many pixels of `img` are within NEAR of `rgb`."""
    data = img.data
    n = 0
    for i in range(0, len(data), 3):
        if (abs(data[i] - rgb[0]) <= NEAR and abs(data[i + 1] - rgb[1]) <= NEAR
                and abs(data[i + 2] - rgb[2]) <= NEAR):
            n += 1
    return n


def drawn_below(img, top):
    """How many pixels of `img` below its first `top` rows differ from the
    color most of the screen has, its background."""
    data = img.data
    counts = {}
    for i in range(0, len(data), 3 * 7):
        px = data[i:i + 3]
        counts[px] = counts.get(px, 0) + 1
    background = max(counts, key=counts.get)
    below = data[img.width * 3 * top:]
    return sum(1 for i in range(0, len(below), 3) if below[i:i + 3] != background)


def judge_kill(answer):
    """Why the agent's answer to `kill-session` shows no kill of tty2's
    session process, or no new one in its place; None when the root process
    started another."""
    got = dict(line.split(" ", 1) for line in answer if " " in line)
    old, new = got.get("killed"), got.get("replaced")
    if not (old or "").isdigit():
        return "the agent killed no session process on tty2: %s" % "; ".join(answer)
    if not (new or "").isdigit():
        return ("the root process started no session process on tty2 within 5 s of the kill of "
                "%s: %s" % (old, new))
    if new == old:
        return "the session process %s on tty2 still runs after its kill" % old
    return None


def check_screen(v, vm, work, caps, errors, log):
    """The session-screen check (CHECKS)."""
    def shot(name, why, want):
        path = os.path.join(work, "%s-%s.ppm" % (SCREEN, name))
        try:
            return wait_stable(vm, path, settle=1.0, timeout=60, want=want), path
        except RuntimeError as e:
            raise RuntimeError("%s: %s" % (why, e))

    try:
        vm.type("clear\n")
        before, _ = shot("before", "the shell's screen did not settle", not_blank)
        vm.type("echo %s > /dev/ttyS1" % ECHOED)
        shot("typed", "the typed line did not echo", lambda img: img.data != before.data)
        vm.type("\n")
        vm.wait_event(ECHOED, timeout=30)
        for line in vm.ask("sixel-file"):
            log("%s: %s" % (SCREEN, line))
        vm.type("clear; cat /tmp/t3-sixel.six\n")
        shot("sixel", "the sixel picture did not draw: fewer than %d%% of its %d red pixels"
             % (SHOWN * 100, SIXEL_PIXELS),
             lambda img: pixels_of(img, SIXEL_RGB) >= SHOWN * SIXEL_PIXELS)
        for line in vm.ask("anim-file"):
            log("%s: %s" % (SCREEN, line))
        vm.type("clear; cat /tmp/t3-anim.kitty\n")
        for name, rgb in ANIM_FRAMES:
            shot(name, "the kitty animation did not play: its %s frame never showed %d pixels"
                 % (name, ANIM_PIXELS),
                 lambda img, rgb=rgb: pixels_of(img, rgb) >= ANIM_PIXELS)
        vm.type("clear; seq 1 200\n")
        shot("filled", "the shell did not fill the screen",
             lambda img: drawn_below(img, TOP) > 0)
        answer = vm.ask("kill-session")
        for line in answer:
            log("%s: %s" % (SCREEN, line))
        why = judge_kill(answer)
        if why:
            raise RuntimeError(why)
        _, path = shot("after-kill", "the screen did not come back empty after the kill: it "
                       "shows more than its top %d rows" % TOP,
                       lambda img: drawn_below(img, TOP) == 0)
        vm.type("echo %s > /dev/ttyS1\n" % BACK)
        vm.wait_event(BACK, timeout=30)
        # session-restart counts its first kill as one that is not quick.
        time.sleep(QUICK_MS / 1000 + 1)
    except RuntimeError as e:
        errors[SCREEN] = str(e)
        return
    caps[SCREEN] = path


def probe_lines(answer, check):
    """The probe's answer lines `ROOTCHECK <check> <key>: <value>` in
    `answer`, as [(key, value)] in order."""
    out = []
    for line in answer:
        m = re.match(r"ROOTCHECK %s (.*?): (.*)$" % re.escape(check), line)
        if m:
            out.append((m.group(1), m.group(2)))
    return out


def errno_of(value):
    """The error number in a probe's answer to an injected call, or None
    for a call that returned a value."""
    m = re.match(r"errno (\d+) ", value)
    return int(m.group(1)) if m else None


def judge_reach(answer):
    """Why the probe's answer to session-reach shows a session process that
    could make one of the calls it was made to make, a call the seccomp
    filter let through, an injection that did not run in the process, or
    an attach the kernel refused; None when each call got ENOSYS and nothing
    was reached."""
    got = dict(probe_lines(answer, REACH))
    if "ptrace" in got:
        return ("the probe could not make the session process call: %s (yama ptrace_scope %s); "
                "the check stops at session-status's facts" % (got["ptrace"],
                                                              got.get("yama ptrace_scope")))
    target = (got.get("target") or "").removeprefix("pid ")
    other = got.get("other") or ""
    if not target.isdigit() or not other.startswith("runs, pid "):
        return "the probe found no session process on tty2 or on tty3: target %s, other %s" % (
            got.get("target"), other or None)
    if got.get("attach") != "ok":
        return "the probe did not attach to the session process: %s" % got.get("attach")
    if got.get("getpid") != "returned %s" % target:
        return ("the injected getpid returned %s, not the session process's pid %s, so the "
                "calls did not run in it" % (got.get("getpid"), target))
    pid = other.removeprefix("runs, pid ")
    calls = [("kill %s 0" % pid, "kill"), ("socket AF_UNIX SOCK_STREAM", "socket")]
    calls += [(k, "connect") for k in got if k.startswith("connect @")] or [("connect", "connect")]
    for key, name in calls:
        value = got.get(key)
        if value is None:
            return "the probe did not inject %s: %s" % (name, "; ".join(answer))
        n = errno_of(value)
        if n is None:
            return "the session process's %s %s; it must fail" % (name, value)
        if n != ENOSYS:
            return ("the session process's %s failed with %s, not ENOSYS, the seccomp filter's "
                    "answer: the filter let %s through" % (name, value, name))
    if got.get("the probe's socket saw") != "no connection":
        return "the probe's socket saw %s" % got.get("the probe's socket saw")
    if got.get("other after") != other:
        return "the other session process %s after the calls: %s" % (pid, got.get("other after"))
    return None


def check_reach(v, vm, work, caps, errors, log):
    """The session-reach check (CHECKS)."""
    answer = vm.ask(REACH, timeout=60)
    for line in answer:
        log("%s: %s" % (REACH, line))
    why = judge_reach(answer)
    if why:
        errors[REACH] = why
        return
    caps[REACH] = None


def judge_restart(answer, journal):
    """Why the probe's answer to session-restart, and `journal`, the console's
    log from the check's start, whose lines from vtium's root process name
    its pid as `vtium[PID]:`, show a session process that was not started
    again on the same pty after each of its first KILLS - 1 deaths, that was
    started again after the last, or another console's session process that
    did not run on; None when they show the restarts ADR-1401 D1's count
    allows. After the last death a new session process on another pty is the
    console's login started again, which passes."""
    got = dict(probe_lines(answer, RESTART))
    start = re.fullmatch(r"pid (\d+) pty (\d+)", got.get("start", ""))
    if not start:
        return "the probe found no session process of vtium on tty2: %s" % got.get("start")
    pty = start.group(2)
    other = got.get("other at the start", "")
    if not other.startswith("runs, pid "):
        return "the session process of vtium on tty3 did not run at the start: %s" % (other or None)
    # The probe keeps a copy of the first session process's pty master, so
    # the kernel gives no new pty that index: a session process on it holds
    # that master, which is the old session started again, and a login that
    # starts again after the root process gives up holds another pty.
    if got.get("held master") != "pty %s" % pty:
        return ("the probe did not keep the pty master of the session process on pty %s, so a "
                "new login's pty may take the index again: %s" % (pty, got.get("held master")))
    for n in range(1, KILLS + 1):
        kill = re.fullmatch(r"pid (\d+) (\d+) ms after it was seen", got.get("kill %d" % n, ""))
        if not kill:
            return "the probe made no kill %d: %s" % (n, got.get("kill %d" % n))
        if n > 1 and int(kill.group(2)) >= QUICK_MS:
            return ("kill %d came %s ms after its process was seen, not within %d ms of its start"
                    % (n, kill.group(2), QUICK_MS))
        replaced = got.get("replacement %d" % n, "")
        if n < KILLS:
            m = re.fullmatch(r"pid (\d+) pty (\S+) after (\d+) ms", replaced)
            if not m:
                return ("the session process killed by kill %d was not started again: %s; "
                        "vtium starts it again after %d quick deaths running"
                        % (n, replaced or "no answer", QUICK_RESTARTS))
            if m.group(2) != pty:
                return "the session process started after kill %d holds pty %s, not %s" % (
                    n, m.group(2), pty)
        elif not replaced.startswith("none"):
            # Once the root process gives up, the console's session ends and
            # its login starts again on a new pty with a new session process
            # (ADR-1400, open question 5). The probe holds the old master,
            # so only a process on the same pty holds it: that one is the
            # old session started again.
            m = re.fullmatch(r"pid (\d+) pty (\S+) after (\d+) ms", replaced)
            if not m or m.group(2) == pty:
                return ("the session process killed by kill %d, after %d quick deaths running, "
                        "was started again: %s" % (n, QUICK_RESTARTS + 1, replaced))
        if got.get("other after kill %d" % n) != other:
            return "the session process of vtium on tty3 after kill %d: %s, not %s" % (
                n, got.get("other after kill %d" % n), other)
    root = (got.get("root process") or "").removeprefix("pid ")
    lines = [line for line in journal.splitlines() if "vtium[%s]:" % root in line]
    restarts = sum(RESTARTED in line for line in lines)
    if restarts != KILLS - 1:
        return "vtium's root process %s logged %d restarts of its session process, not %d" % (
            root, restarts, KILLS - 1)
    if not any(TOO_QUICK in line for line in lines):
        return "vtium's root process %s did not log: %s" % (root, TOO_QUICK)
    return None


def check_restart(v, vm, work, caps, errors, log):
    """The session-restart check (CHECKS)."""
    since = t3_heads.serial_size(vm)
    answer = vm.ask(RESTART, timeout=120)
    for line in answer:
        log("%s: %s" % (RESTART, line))
    try:
        vm.wait_serial(TOO_QUICK, timeout=10, since=since)
    except RuntimeError:
        pass
    journal = t3_heads.serial_after(vm, since)
    for line in journal.splitlines():
        if "session process" in line:
            log("%s: %s" % (RESTART, line.strip()))
    why = judge_restart(answer, journal)
    if why:
        errors[RESTART] = why
        return
    caps[RESTART] = None


CHECK_RUNS = {STATUS: check_status, SCREEN: check_screen, REACH: check_reach,
              RESTART: check_restart}
