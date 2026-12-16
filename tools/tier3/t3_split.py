"""Tier 3's checks of vtium's privilege split (ADR-1400 D4, the first slice).

A console built with the feature split starts as root and runs everything
but the jobs that need root as its drawing process, under the account vtium
that the tree's sysusers file makes. The variant split-direct runs such a
tree in direct mode on the minspec machine, logs in, draws its screens and
switches VTs as 2d-potato-min does, and is judged by its baselines
(t3_evaluate.BASELINES_OF). Then its checks ask the agent (guest/t3-agent),
which runs as root, about the two processes:

- drawer-status reads the drawing process's /proc/PID/status: it runs as
  the account vtium, with every capability set empty, NoNewPrivs set, and
  not dumpable, as the root process's child.
- split-switch switches to VT 1. A graphical program run as root, t3-probe
  take-master, must then become the card's master, so vtium has let the
  card go. A line typed on VT 1 must not reach the session on vtium's
  console, so vtium no longer reads the keyboard. Back on VT 2, once the
  drawing process logs that its input is open again, a line typed in the
  session must reach it, and vtium must draw the console again. A key typed
  before that line is lost, as with any compositor on a seat manager
  (ADR-1400 D4, the note of 2026-12-01), so the check waits for it and
  types once.
- split-reload adds `palette = nord` to vtium.conf and runs
  `vtium reload --vt=tty2` as root. That asks vtium's root process over its
  control socket and waits for the answer. vtium reload must exit 0 and say
  that vtium reloaded vtium.conf, and the root process must log the drawing
  process's answer, which the journal holds. The screen must change to the
  new colors, the unit must be active again rather than reloading, both
  processes must keep running, and a line typed in the session must reach
  it, so the session was kept (ADR-1406 D1, D7, D8). The check then puts
  `mode = 1024x768` at the top of vtium.conf and reloads again. That starts
  vtium's head again in place: the display must take the new mode, both
  processes must keep running, and a line typed in the session must still
  reach it (ADR-1406 D3). Last, it adds `no-backspace-delete` to vtium.conf
  and runs `systemctl reload` on vtium's unit, which under
  `Type=notify-reload` sends vtium SIGHUP and waits for its RELOADING=1 and
  READY=1. systemctl must exit 0, vtium must log the reload, the unit must
  be active again and both processes must keep running. Backspace must
  still send DEL in the session logged in, which keeps its value; once that
  session ends and vtium starts the login again, and the check logs in
  again, Backspace must send BS (ADR-1406 D1, D3, its edit of 2026-12-02).
- drawer-kill holds the unit so that systemd neither restarts it nor resets
  the VT, sends SIGKILL to the drawing process, and reads the VT once the
  unit stopped: the root process must have put the VT back in text mode,
  with the kernel switching VTs and a keyboard mode that is not K_OFF, and
  must have exited with a failure. Then the agent starts vtium again.

The variant split-seatd runs the same tree, built with libseat and logind
too as the packages build it, under the guest's own seatd, its distribution's
seatd.service, with the account vtium in seatd's group as vtium's Arch
package puts it (guest/setup). The drawing process takes its cards and input
devices from seatd there, and the root process holds the VT only to switch
it (ADR-1400 D4, "Seat mode under the split"). Its checks are the three
above, read for seat mode, and one more:

- seat-devices asks the agent which device nodes each process holds: the
  root process must hold none, and the drawing process the card and an input
  device, while seatd.service runs.
- drawer-status lets the drawing process keep one supplementary group,
  the group of seatd's socket.
- drawer-kill then finds the VT as seatd leaves it when its client goes:
  text mode and K_UNICODE, whatever mode the VT had before. seatd leaves the
  VT's switching in VT_PROCESS, under which the kernel still switches VTs
  (ADR-1400 D4, checks 1 and 2).

The variants split-logind and split-logind-survive run the same tree under
logind, on seat mode's second unit, vtium-seat-split@.service, which opens no
PAM session and names logind as libseat's backend (guest/setup's mode
"seat-split"). vtium's root process has a worker open a logind greeter
session for the account vtium on the VT, and the drawing process takes its
cards and input devices from that session (ADR-1400 D4, "Seat mode under the
split"). Their checks are the three above, read as in direct mode, since
logind gives the VT back as vtium's root process does, seat-devices with
logind's session in place of seatd.service, and one more:

- greeter-session asks the agent about the processes and logind's sessions:
  logind lists a session of the account vtium with the class greeter on
  seat0 and VT 2, active; its leader is the worker, a root process that is
  not the unit's main process and runs in that session's scope; the root
  process stays in the unit's own control group, outside every session; and
  the drawing process names that session in XDG_SESSION_ID, with libseat
  held to logind.

The variant reload-direct runs the minspec tree, built without split, in
direct mode, so vtium runs as one process as root. Its one check, reload,
is split-reload read for one process: vtium itself listens on the control
socket and logs the reload, and the unit's main process must keep running
(ADR-1406 D8, "In one process").

The fallback to a getty after the drawing process is killed is the
getty-fallback check's failure "drawer-kill" (t3_heads), which the variant
split-fallback runs.
"""

import os
import re
import time

import t3_heads
from t3_qemu import not_blank, wait_stable

STATUS = "drawer-status"
SWITCH = "split-switch"
KILL = "drawer-kill"
RELOAD = "split-reload"
RELOAD_ONE = "reload"
DEVICES = "seat-devices"
GREETER = "greeter-session"

CHECKS = {
    STATUS: "vtium's drawing process runs as the account vtium, the child of vtium's root "
            "process, with no capabilities, NoNewPrivs set and not dumpable (ADR-1400 D4, "
            "\"The drawer's setup\")",
    SWITCH: "At a switch to another VT, vtium lets go of the card, so a graphical program "
            "run as root becomes its master, and a line typed there never reaches vtium's "
            "session; back on vtium's VT, the session reads what is typed and vtium draws "
            "again (ADR-1400 D4, \"What the broker does\")",
    RELOAD: "vtium reload --vt=tty2, run as root, asks vtium's root process over its "
            "control socket to read vtium.conf again, and its drawing process draws the new color "
            "scheme, while both processes and the session logged in keep running; vtium reload "
            "exits 0 with the answer, the journal holds it, and the unit is active again; a "
            "second reload with a new mode starts the head again in place, the display takes "
            "the mode, and the processes and the session keep running; systemctl reload sends "
            "SIGHUP and waits for vtium's answer, and a next-session key, backspace-delete, "
            "reaches the login started again and not the running session "
            "(ADR-1406 D1, D3, D7, D8)",
    RELOAD_ONE: "vtium reload --vt=tty2, run as root, asks vtium, running as one process, "
                "over its control socket to read vtium.conf again, and it draws the new color "
                "scheme while its process and the session logged in keep running; vtium reload "
                "exits 0 with the answer, vtium logs the reload, and the unit is active again; "
                "a second reload with a new mode starts the head again in place, the display "
                "takes the mode, and the process and the session keep running; systemctl reload "
                "sends SIGHUP and waits for vtium's answer, and a next-session key, "
                "backspace-delete, reaches the login started again and not the running session "
                "(ADR-1406 D1, D3, D7, D8)",
    KILL: "When vtium's drawing process is killed, vtium's root process puts the VT back in "
          "text mode, lets the kernel switch VTs again, gives back a keyboard mode other than "
          "K_OFF, and exits with a failure; under seatd, seatd puts the VT back in text mode "
          "and K_UNICODE (ADR-1400 D4, \"When the drawer dies\")",
    DEVICES: "In seat mode, vtium's root process holds no card and no input device, and its "
             "drawing process holds the card and an input device, which the distribution's "
             "seatd.service, or logind, gave it (ADR-1400 D4, \"Seat mode under the split\")",
    GREETER: "Under logind on vtium-seat-split@.service, logind lists a greeter session of "
             "the account vtium on seat0 and vtium's VT, active, led by a worker of vtium's "
             "root process that runs as root in the session's scope; the root process stays "
             "in its unit's control group; and the drawing process takes that session, "
             "XDG_SESSION_ID, through libseat's logind backend (ADR-1400 D4, \"Seat mode "
             "under the split\")",
}

# An empty capability set as /proc/PID/status prints it.
NO_CAPS = "0000000000000000"
CAP_SETS = ("CapInh", "CapPrm", "CapEff", "CapBnd", "CapAmb")
# The keyboard modes the VT may come back in: the mode vtium found at start,
# which the guest's systemd-vconsole-setup leaves as K_UNICODE, or the
# kernel's K_XLATE. K_OFF is vtium's own while it runs.
KEYBOARD_BACK = ("K_UNICODE", "K_XLATE")
# The line split-switch types on VT 1, which writes to the event port if it
# reaches vtium's session, and the one it types back on VT 2.
LEAKED = "T3-LEAKED"
BACK = "T3-BACK"
# The line vtium's drawing process logs once a wake-up has opened its input
# devices, after vtium's VT is shown again (vtium-platform's input.rs,
# OPEN_LINE).
INPUT_OPEN = "the input is awake, and its devices are open"
# The line vtium's root process logs once its drawing process has applied a
# reload (crates/vtium/src/broker/reload.rs, Reloads::answered), the line
# vtium in one process logs once it has applied one (crates/vtium/src/app/
# words.rs, RELOADED), the end of the line vtium reload prints for the
# answer ok (crates/vtium/src/control/words.rs, reloaded), and the line the
# reload checks type in the session afterwards.
RELOADED = "vtium reloaded vtium.conf; its answer is: ok"
RELOADED_ONE = "vtium reloaded vtium.conf."
REPLIED = "reloaded vtium.conf."
RELOADED_BACK = "T3-RELOADED"
# The lines reload-look and reload-mode add to vtium.conf, and the mode the
# second one asks for, which the guest's display lists. A change of mode
# starts vtium's head again in place.
LOOK = "palette = nord"
MODE = "mode = 1024x768"
MODE_SIZE = (1024, 768)
RELOADED_MODE_BACK = "T3-REHEADED"
# The line reload-next adds to vtium.conf, a key that waits for a console's
# next session, and the bytes Backspace sends before and after it reaches a
# session, as od -An -tx1 prints them: DEL, vtium's default, then BS.
NEXT = "no-backspace-delete"
BACKSPACE_RUNNING = "7f"
BACKSPACE_NEXT = "08"


def parse_drawer(lines):
    """The agent's answer to `drawer` as {"root": (PID, [uids]),
    "drawer": PID or None, "parent": PID, "status": {key: [values]},
    "proc_owner": the owner of /proc/PID/status as "UID:GID",
    "account": (uid, gid), "seatd_group": the group of seatd's socket or
    None}."""
    out = {"root": None, "drawer": None, "parent": None, "status": {},
           "proc_owner": None, "account": None, "seatd_group": None}
    for line in lines:
        f = line.split()
        if f[:1] == ["root"] and len(f) >= 2:
            out["root"] = (f[1], f[2:])
        elif f[:1] == ["drawer"] and len(f) == 4 and f[2] == "parent":
            out["drawer"], out["parent"] = f[1], f[3]
        elif f[:1] == ["status"] and len(f) >= 2:
            out["status"][f[1].rstrip(":")] = f[2:]
        elif f[:1] == ["proc-owner"] and len(f) == 2:
            out["proc_owner"] = f[1]
        elif f[:2] == ["account", "vtium"] and len(f) == 4:
            out["account"] = (f[2], f[3])
        elif f[:1] == ["seatd-socket"] and len(f) == 2:
            out["seatd_group"] = f[1]
    return out


def judge_drawer(d, seatd=False):
    """Why the parsed answer `d` (parse_drawer) shows a drawing process that
    is not the one ADR-1400 D4 sets up; None when it is. Under seatd
    (`seatd`), the drawing process keeps the group of seatd's socket, which
    it reaches the socket through."""
    if d["root"] is None or d["root"][1] != ["0"] * 4:
        return "vtium's root process on tty2 does not run as root: %s" % (d["root"],)
    if d["drawer"] is None:
        return "vtium on tty2 runs no drawing process, so it runs as one process"
    if d["parent"] != d["root"][0]:
        return "the drawing process %s is the child of %s, not of the root process %s" % (
            d["drawer"], d["parent"], d["root"][0])
    if d["account"] is None or not all(x.isdigit() and x != "0" for x in d["account"]):
        return "the guest has no account vtium of its own ids: %s" % (d["account"],)
    uid, gid = d["account"]
    st = d["status"]
    if st.get("Uid") != [uid] * 4:
        return "the drawing process's user ids are %s, not the account vtium's %s" % (
            st.get("Uid"), uid)
    if st.get("Gid") != [gid] * 4:
        return "the drawing process's group ids are %s, not the account vtium's %s" % (
            st.get("Gid"), gid)
    allowed = {gid}
    if seatd:
        if d["seatd_group"] is None:
            return "the guest has no socket of seatd"
        if d["seatd_group"] not in (st.get("Groups") or ()):
            return ("the drawing process is not in the group %s of seatd's socket: its groups "
                    "are %s" % (d["seatd_group"], st.get("Groups")))
        allowed.add(d["seatd_group"])
    if set(st.get("Groups") or ()) - allowed:
        return "the drawing process keeps the supplementary groups %s" % st.get("Groups")
    held = ["%s %s" % (c, " ".join(st.get(c) or ["missing"])) for c in CAP_SETS
            if st.get(c) != [NO_CAPS]]
    if held:
        return "the drawing process holds capabilities: %s" % ", ".join(held)
    if st.get("NoNewPrivs") != ["1"]:
        return "the drawing process's NoNewPrivs is %s, not 1" % st.get("NoNewPrivs")
    if d["proc_owner"] != "0:0":
        return ("/proc/%s/status belongs to %s, so the drawing process is dumpable; the kernel "
                "gives the files under /proc/PID of a process that is not dumpable to root"
                % (d["drawer"], d["proc_owner"]))
    return None


def parse_vt(lines):
    """The fields of t3-probe vt-state's answer in `lines`, as {name: value}
    with kd, kb and switch; and the unit's line as "unit": [words]."""
    out = {}
    for line in lines:
        if line.startswith("unit "):
            out["unit"] = line.split()[1:]
        m = re.search(r"ROOTCHECK vt tty2: (.*)$", line)
        if m:
            out.update(dict(re.findall(r"(\w+)=(\S+)", m.group(1))))
    return out


def judge_vt_running(vt):
    """Why the VT `vt` (parse_vt) while vtium runs is not the VT a running
    vtium holds; None when it is. This is the reference the state after the
    kill is read against."""
    got = (vt.get("kd"), vt.get("kb"), vt.get("switch"))
    if got != ("KD_GRAPHICS", "K_OFF", "VT_PROCESS"):
        return "while vtium runs, tty2 is %s, not KD_GRAPHICS, K_OFF and VT_PROCESS" % (got,)
    return None


def judge_vt_after(vt, seatd=False):
    """Why the unit and the VT after the drawing process's kill (parse_vt)
    are not what ADR-1400 D4's "When the drawer dies" says; None when they
    are. systemctl prints ExecMainCode 1 for a process that exited, so the
    root process must have exited, with a status other than 0. Under seatd
    (`seatd`), seatd puts the VT back: text mode and K_UNICODE, and its own
    VT_PROCESS stays, under which the kernel still switches VTs."""
    unit = vt.get("unit") or []
    if len(unit) != 5 or unit[0] not in ("failed", "inactive") or unit[3] != "1" or unit[4] == "0":
        return ("after the drawing process's kill vtium's unit is %s; its root process must "
                "exit with a failure" % " ".join(unit or ["not reported"]))
    if vt.get("kd") != "KD_TEXT":
        return "after the drawing process's kill tty2's display mode is %s, not KD_TEXT" % (
            vt.get("kd"))
    if seatd:
        if vt.get("kb") != "K_UNICODE":
            return ("after the drawing process's kill tty2's keyboard mode is %s, not the "
                    "K_UNICODE seatd sets" % vt.get("kb"))
        if vt.get("switch") not in ("VT_AUTO", "VT_PROCESS"):
            return "after the drawing process's kill tty2's switch mode is %s" % vt.get("switch")
        return None
    if vt.get("switch") != "VT_AUTO":
        return "after the drawing process's kill tty2's switch mode is %s, not VT_AUTO" % (
            vt.get("switch"))
    if vt.get("kb") not in KEYBOARD_BACK:
        return ("after the drawing process's kill tty2's keyboard mode is %s, not the mode "
                "vtium found at start" % vt.get("kb"))
    return None


def seatd(v):
    """Whether the variant `v` runs its drawing process under seatd."""
    return v.get("seat") == "seatd"


def check_status(v, vm, work, caps, errors, log):
    """The drawer-status check (CHECKS)."""
    answer = vm.ask("drawer")
    for line in answer:
        log("%s: %s" % (STATUS, line))
    why = judge_drawer(parse_drawer(answer), seatd(v))
    if why:
        errors[STATUS] = why
        return
    caps[STATUS] = None


def judge_master(answer):
    """Why the agent's answer to `take-master` shows no graphical program
    that became the card's master while VT 1 was shown; None when it did."""
    lines = [line.partition("ROOTCHECK split-switch ")[2] or line for line in answer]
    if not any(line.startswith("master: yes") for line in lines):
        return "the graphical program never became the card's master: %s" % "; ".join(lines)
    if "shown 1" not in lines:
        return "the VT shown changed while the graphical program ran: %s" % "; ".join(lines)
    return None


def check_switch(v, vm, work, caps, errors, log):
    """The split-switch check (CHECKS)."""
    try:
        first = t3_heads.ask_state(vm)
        switch = t3_heads.parse_switch(vm.ask("chvt 1"))
        why = t3_heads.judge_switch(first, switch, 1)
        if why:
            raise RuntimeError(why)
        answer = vm.ask("take-master", timeout=60)
        for line in answer:
            log("%s: %s" % (SWITCH, line))
        why = judge_master(answer)
        if why:
            raise RuntimeError(why)
        vm.type("echo %s > /dev/ttyS1\n" % LEAKED)
        since = t3_heads.serial_size(vm)
        switch = t3_heads.parse_switch(vm.ask("chvt 2"))
        why = t3_heads.judge_switch(first, switch, 2)
        if why:
            raise RuntimeError(why)
        type_back(vm, since)
        with open(vm.events, errors="replace") as f:
            if LEAKED in f.read():
                raise RuntimeError("the line typed on VT 1 reached vtium's session")
        path = os.path.join(work, SWITCH + ".ppm")
        wait_stable(vm, path, settle=2.0, timeout=60, want=not_blank)
    except RuntimeError as e:
        errors[SWITCH] = str(e)
        return
    caps[SWITCH] = path


def type_back(vm, since):
    """Types split-switch's line back on VT 2 once, after the drawing
    process logged from byte `since` of the console log on that its input is
    open again (INPUT_OPEN), and waits for the session to report it. A key
    typed before that line reaches no process, since the seat manager has
    not yet handed the keyboard back (ADR-1400 D4, the note of
    2026-12-01)."""
    vm.wait_serial(INPUT_OPEN, timeout=30, since=since)
    vm.type("echo %s > /dev/ttyS1\n" % BACK)
    vm.wait_event(BACK, timeout=30)


def check_kill(v, vm, work, caps, errors, log):
    """The drawer-kill check (CHECKS). Whatever the check finds, the agent
    takes its drop-in away again and starts vtium; once the VT passed, the
    new vtium must run as two processes again."""
    held = False
    try:
        running = parse_vt(vm.ask("vt-now"))
        log("%s: while vtium runs: %s" % (KILL, running))
        why = judge_vt_running(running)
        if why:
            raise RuntimeError(why)
        log("%s: %s" % (KILL, " ".join(vm.ask("hold-vt"))))
        held = True
        answer = vm.ask("kill-drawer KILL")
        log("%s: %s" % (KILL, " ".join(answer)))
        if not any(line.startswith("sent KILL") for line in answer):
            raise RuntimeError("the agent killed no drawing process: %s" % " ".join(answer))
        after = vm.ask("vt-after", timeout=60)
        for line in after:
            log("%s: %s" % (KILL, line))
        why = judge_vt_after(parse_vt(after), seatd(v))
        if why:
            raise RuntimeError(why)
        since = t3_heads.serial_size(vm)
        held = False
        log("%s: %s" % (KILL, " ".join(vm.ask("unhold-vt"))))
        deadline = time.time() + t3_heads.STATE_TIMEOUT
        while "vtium runs as two processes" not in t3_heads.serial_after(vm, since):
            if time.time() > deadline:
                raise RuntimeError("vtium did not start again as two processes after the kill")
            time.sleep(0.2)
    except RuntimeError as e:
        errors[KILL] = str(e)
        return
    finally:
        if held:
            log("%s: %s" % (KILL, " ".join(vm.ask("unhold-vt"))))
    caps[KILL] = None


def judge_reload(sent, before, after, state, split=True, conf=LOOK):
    """Why the reload checks' answers show a reload that vtium reload
    could not ask for, whose answer it did not print, that ended a process
    or left the unit reloading; None when vtium answered, its processes kept
    running and the unit is active again. `sent` is the agent's answer to
    `reload-look` or `reload-mode`, which added the line `conf` to
    vtium.conf, `before` and `after` its answers to `drawer`, parsed, and
    `state` its answer to `unit-state`. With `split`, vtium runs as a root
    process and a drawing process, and otherwise as one process."""
    if not any(line.startswith("reloaded ") for line in sent):
        return "vtium reload did not exit 0: %s" % "; ".join(sent)
    if not any(line == "conf " + conf for line in sent):
        return "vtium.conf did not take the line %s: %s" % (conf, "; ".join(sent))
    if not any(line.startswith("said ") and line.endswith(REPLIED) for line in sent):
        return "vtium reload did not say that vtium reloaded vtium.conf: %s" % "; ".join(sent)
    if before["root"] is None:
        return "vtium did not run before the reload"
    if not split:
        if before["drawer"] is not None:
            return "vtium ran as two processes, not one"
        if after["root"] is None or after["root"][0] != before["root"][0]:
            return "vtium's process changed from %s to %s across the reload" % (
                before["root"][0], after["root"] and after["root"][0])
        if state != ["unit active running"]:
            return "the unit is not active and running after the reload: %s" % "; ".join(state)
        return None
    if before["drawer"] is None:
        return "vtium did not run as two processes before the reload"
    for who in ("root", "drawer"):
        was = before[who][0] if who == "root" else before[who]
        now = after[who][0] if who == "root" and after[who] else after[who]
        if now != was:
            return "the %s process changed from %s to %s across the reload" % (who, was, now)
    if state != ["unit active running"]:
        return "the unit is not active and running after the reload: %s" % "; ".join(state)
    return None


def judge_systemctl_reload(sent, before, after, state, split=True):
    """Why reload-next's answer `sent` shows a systemctl reload that failed,
    a vtium.conf that did not take NEXT, or a reload that ended a process or
    left the unit reloading; None when it does not. `before`, `after` and
    `state` are as judge_reload reads them."""
    if not any(line.startswith("systemctl-reloaded ") for line in sent):
        return "systemctl reload did not exit 0: %s" % "; ".join(sent)
    if not any(line == "conf " + NEXT for line in sent):
        return "vtium.conf did not take the line %s: %s" % (NEXT, "; ".join(sent))
    # systemctl prints nothing, so the processes and the unit are judged
    # as for vtium reload's answer
    replied = ["reloaded x", "conf " + NEXT, "said " + REPLIED]
    return judge_reload(replied, before, after, state, split=split, conf=NEXT)


def events_size(vm):
    """The bytes the guest has written on its event port so far."""
    with open(vm.events, "rb") as f:
        return len(f.read())


def backspace_sends(vm, tag):
    """The bytes Backspace sends to the session logged in on tty2, as
    od -An -tx1 prints them: the session reads one byte in raw mode, says
    it is ready on the event port, then reports the byte read, each under
    the marker `tag`, which is new for each call."""
    since = events_size(vm)
    vm.type("stty raw -echo; echo T3-RAW-%s > /dev/ttyS1; echo T3-BS-%s $(head -c1 | od -An "
            "-tx1) > /dev/ttyS1; stty sane\n" % (tag, tag))
    vm.wait_serial("T3-RAW-" + tag, timeout=30, log_path=vm.events, since=since)
    vm.keys("backspace")
    line = vm.wait_serial("T3-BS-" + tag, timeout=30, log_path=vm.events, since=since)
    return line.split("T3-BS-" + tag, 1)[1].split()


def log_in_again(vm, log):
    """Logs in as tester at the login prompt vtium started again, and waits
    for the login shell's T3-LOGIN line, which must name a pty. A password
    typed before login asks for it is lost, so it is typed again once when
    no login came."""
    since = events_size(vm)
    vm.type("tester\n")
    time.sleep(2)
    vm.type("tester\n")
    try:
        line = vm.wait_serial("T3-LOGIN", timeout=20, log_path=vm.events, since=since)
    except RuntimeError:
        log("no login yet; typing the password again")
        vm.type("tester\n")
        line = vm.wait_serial("T3-LOGIN", timeout=60, log_path=vm.events, since=since)
    if not re.search(r"T3-LOGIN /dev/pts/\d+$", line.strip()):
        raise RuntimeError("the login after the session ended was not vtium's: %r" % line.strip())


def check_reload(v, vm, work, caps, errors, log, split=True):
    """The split-reload check, or with `split` false the reload check
    (CHECKS)."""
    name = RELOAD if split else RELOAD_ONE
    try:
        first = wait_stable(vm, os.path.join(work, name + "-before.ppm"), settle=1.0,
                            timeout=60, want=not_blank)
        before = parse_drawer(vm.ask("drawer"))
        since = t3_heads.serial_size(vm)
        sent = vm.ask("reload-look")
        for line in sent:
            log("%s: %s" % (name, line))
        vm.wait_serial(RELOADED if split else RELOADED_ONE, timeout=30, since=since,
                       fail="did not reload vtium.conf")
        path = os.path.join(work, name + ".ppm")
        wait_stable(vm, path, settle=1.0, timeout=60,
                    want=lambda img: not_blank(img) and img.data != first.data)
        after = parse_drawer(vm.ask("drawer"))
        state = vm.ask("unit-state")
        for line in state:
            log("%s: %s" % (name, line))
        why = judge_reload(sent, before, after, state, split=split)
        if why:
            raise RuntimeError(why)
        vm.type("echo %s > /dev/ttyS1\n" % RELOADED_BACK)
        vm.wait_event(RELOADED_BACK, timeout=30)
        # A change of mode starts the head again in place: the display
        # takes the new mode, and the same processes and the session run on.
        since = t3_heads.serial_size(vm)
        sent = vm.ask("reload-mode")
        for line in sent:
            log("%s: %s" % (name, line))
        vm.wait_serial(RELOADED if split else RELOADED_ONE, timeout=30, since=since,
                       fail="did not reload vtium.conf")
        wait_stable(vm, os.path.join(work, name + "-mode.ppm"), settle=1.0, timeout=60,
                    want=lambda img: not_blank(img) and (img.width, img.height) == MODE_SIZE)
        moded = parse_drawer(vm.ask("drawer"))
        state = vm.ask("unit-state")
        why = judge_reload(sent, before, moded, state, split=split, conf=MODE)
        if why:
            raise RuntimeError("after the new mode: " + why)
        vm.type("echo %s > /dev/ttyS1\n" % RELOADED_MODE_BACK)
        vm.wait_event(RELOADED_MODE_BACK, timeout=30)
        # systemctl reload sends SIGHUP under Type=notify-reload and waits
        # for vtium's RELOADING=1 and READY=1. backspace-delete waits for a
        # console's next session: the session logged in keeps DEL, and the
        # login vtium starts once that session ends takes BS.
        since = t3_heads.serial_size(vm)
        sent = vm.ask("reload-next", timeout=90)
        for line in sent:
            log("%s: %s" % (name, line))
        vm.wait_serial(RELOADED if split else RELOADED_ONE, timeout=30, since=since,
                       fail="did not reload vtium.conf")
        nexted = parse_drawer(vm.ask("drawer"))
        state = vm.ask("unit-state")
        why = judge_systemctl_reload(sent, before, nexted, state, split=split)
        if why:
            raise RuntimeError("after systemctl reload: " + why)
        running = backspace_sends(vm, "A")
        log("%s: Backspace in the running session sends %s" % (name, running))
        if running != [BACKSPACE_RUNNING]:
            raise RuntimeError("after the reload Backspace in the running session sent %s, not "
                               "the %s it started with" % (running, BACKSPACE_RUNNING))
        vm.type("exit\n")
        log_in_again(vm, log)
        started = backspace_sends(vm, "B")
        log("%s: Backspace in the next session sends %s" % (name, started))
        if started != [BACKSPACE_NEXT]:
            raise RuntimeError("Backspace in the session started after the reload sent %s, not "
                               "the %s that no-backspace-delete gives" % (started, BACKSPACE_NEXT))
    except RuntimeError as e:
        errors[name] = str(e)
        return
    caps[name] = path


def check_reload_one(v, vm, work, caps, errors, log):
    """The reload check (CHECKS), for vtium in one process."""
    check_reload(v, vm, work, caps, errors, log, split=False)


def parse_devices(lines):
    """The agent's answer to `seat-devices` as {"root": [nodes],
    "drawer": [nodes], "seatd": (state, PID) or None}."""
    out = {"root": [], "drawer": [], "seatd": None}
    for line in lines:
        f = line.split()
        if f[:1] in (["root"], ["drawer"]) and len(f) == 2:
            out[f[0]].append(f[1])
        elif f[:1] == ["seatd"] and len(f) == 3:
            out["seatd"] = (f[1], f[2])
    return out


def judge_devices(d, manager="seatd"):
    """Why the parsed answer `d` (parse_devices) shows a root process that
    holds a device, or a drawing process that took no card and no input
    device from its seat manager, `manager`: a running seatd.service, or
    logind; None when it does not. Under logind the greeter-session check
    judges the session the devices came from."""
    if manager == "seatd" and (d["seatd"] is None or d["seatd"][0] != "active"
                               or d["seatd"][1] in ("", "0")):
        return "seatd.service does not run: %s" % (d["seatd"],)
    if d["root"]:
        return "vtium's root process holds %s in seat mode" % ", ".join(d["root"])
    if not any(n.startswith("/dev/dri/card") for n in d["drawer"]):
        return "the drawing process holds no card: %s" % (d["drawer"],)
    if not any(n.startswith("/dev/input/") for n in d["drawer"]):
        return "the drawing process holds no input device: %s" % (d["drawer"],)
    return None


def check_devices(v, vm, work, caps, errors, log):
    """The seat-devices check (CHECKS)."""
    answer = vm.ask("seat-devices")
    for line in answer:
        log("%s: %s" % (DEVICES, line))
    why = judge_devices(parse_devices(answer), v.get("seat", "seatd"))
    if why:
        errors[DEVICES] = why
        return
    caps[DEVICES] = None


def parse_greeter(lines):
    """The agent's answer to `greeter` as {"root": (pid, cgroup), "worker":
    (pid, uid, cgroup), "drawer": (pid, cgroup, {name: value}), "unit":
    unit, "sessions": {id: {property: value}}}, each None or empty when the
    agent did not give it."""
    out = {"root": None, "worker": None, "drawer": None, "unit": None, "sessions": {}}
    for line in lines:
        word, _, rest = line.partition(" ")
        f = rest.split()
        if word == "unit" and len(f) == 1:
            out["unit"] = f[0]
        elif word == "root" and len(f) == 2:
            out["root"] = (f[0], f[1])
        elif word == "worker" and len(f) == 3:
            out["worker"] = (f[0], f[1], f[2])
        elif word == "drawer" and len(f) >= 2:
            out["drawer"] = (f[0], f[1], dict(x.split("=", 1) for x in f[2:] if "=" in x))
        elif word == "session" and f:
            out["sessions"][f[0]] = dict(x.split("=", 1) for x in f[1:] if "=" in x)
    return out


def judge_greeter(g):
    """Why the parsed answer `g` (parse_greeter) is not the drawing process's
    greeter session under logind as ADR-1400 D4 sets it up; None when it is."""
    if not g["root"] or not g["worker"] or not g["drawer"] or not g["unit"]:
        return "the agent found no root process, worker or drawing process: %s" % (g,)
    root, root_cgroup = g["root"]
    worker, worker_uid, worker_cgroup = g["worker"]
    drawer, _, env = g["drawer"]
    if not root_cgroup.endswith("/" + g["unit"]):
        return ("vtium's root process runs in %s, not in its unit %s: it opened a session "
                "itself" % (root_cgroup, g["unit"]))
    if worker == root or worker_uid != "0":
        return "the session's worker is process %s of uid %s, not a root child" % (worker, worker_uid)
    sid = env.get("XDG_SESSION_ID")
    if env.get("LIBSEAT_BACKEND") != "logind" or not sid:
        return "the drawing process %s is not held to a logind session: %s" % (drawer, env)
    session = g["sessions"].get(sid)
    if session is None:
        return "logind lists no session %s, the drawing process's" % sid
    want = {"Name": "vtium", "Class": "greeter", "Seat": "seat0", "VTNr": "2", "Active": "yes",
            "Leader": worker}
    wrong = {k: session.get(k) for k, v in want.items() if session.get(k) != v}
    if wrong:
        return "the drawing process's session %s is not as set up: %s" % (sid, wrong)
    if not worker_cgroup.endswith("/session-%s.scope" % sid):
        return "the session's leader %s runs in %s, not in its scope" % (worker, worker_cgroup)
    return None


def check_greeter(v, vm, work, caps, errors, log):
    """The greeter-session check (CHECKS)."""
    answer = vm.ask("greeter")
    for line in answer:
        log("%s: %s" % (GREETER, line))
    why = judge_greeter(parse_greeter(answer))
    if why:
        errors[GREETER] = why
        return
    caps[GREETER] = None


CHECK_RUNS = {STATUS: check_status, SWITCH: check_switch, RELOAD: check_reload,
              RELOAD_ONE: check_reload_one, KILL: check_kill, DEVICES: check_devices,
              GREETER: check_greeter}
