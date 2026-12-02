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
judged by its goldens. The switch starts vtium on tty3 too, so two
consoles, each with a root process and a session process, run on two VTs.
Then its checks ask the agent (guest/t3-agent), which runs as root:

- session-status reads, from /proc, each session process of vtium on tty2
  and on tty3: one for each, the root process's child, running as the
  account vtium-session with all four user ids and group ids the account's
  and no other group, every capability set empty, NoNewPrivs 1, Seccomp 2
  (a filter), /proc/PID/status root's, which the kernel does for a process
  that is not dumpable, and holding the master of the pty that its
  console's session runs on, a different pty for each. Only the files
  inside /proc/PID change owner: the directory keeps the process's own ids
  (proc_pid(5); Linux's fs/proc/base.c, task_dump_owner), so the check
  reads the status file, as drawer-status does.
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

import re

import t3_heads

STATUS = "session-status"
REACH = "session-reach"
RESTART = "session-restart"

CHECKS = {
    STATUS: "vtium's session processes, one for each console, on tty2 and on tty3, run as "
            "the account vtium-session, the child of their console's root process, with no "
            "capabilities, NoNewPrivs set, a seccomp filter, not dumpable, each holding its "
            "own console's pty master (ADR-1400 D4, \"One process for each session\")",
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
TOO_QUICK = ("the session process ended within %d s of its start %d times running, so vtium "
             "does not start it again" % (QUICK_MS // 1000, QUICK_RESTARTS + 1))


def parse_sessions(lines):
    """The agent's answer to `sessions` as {"units": {vt: (unit, PID)},
    "sessions": {vt: [{"pid", "parent", "status": {key: [values]},
    "owners": [UID:GID of /proc/PID/status], "ptys": [index]}]}, "consoles": {vt: [pty path]},
    "account": (uid, gid) or None}."""
    out = {"units": {}, "sessions": {}, "consoles": {}, "account": None}
    by_pid = {}
    for line in lines:
        f = line.split()
        if f[:1] == ["unit"] and len(f) == 4:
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
    allows."""
    got = dict(probe_lines(answer, RESTART))
    start = re.fullmatch(r"pid (\d+) pty (\d+)", got.get("start", ""))
    if not start:
        return "the probe found no session process of vtium on tty2: %s" % got.get("start")
    pty = start.group(2)
    other = got.get("other at the start", "")
    if not other.startswith("runs, pid "):
        return "the session process of vtium on tty3 did not run at the start: %s" % (other or None)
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
            return ("the session process killed by kill %d, after %d quick deaths running, was "
                    "started again: %s" % (n, QUICK_RESTARTS + 1, replaced))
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


CHECK_RUNS = {STATUS: check_status, REACH: check_reach, RESTART: check_restart}
