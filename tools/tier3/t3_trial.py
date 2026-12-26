"""Tier 3's check of the trial of an installed configuration, end to end.

`sudo vtium-config apply` on a running vtium tries the new vtium.conf on the
console first, through the live reload, and writes /etc/vtium only once a
person presses k there within vtium's count of 10 s, which vtium counts
itself while apply waits for its outcome. Without k, when
apply ends early, or when the connection to vtium closes, vtium goes back
to the configuration it ran before. A candidate that closes an open policy
goes back by a restart: vtium exits with status 100 and its supervisor
starts it again, with the sessions kept.

The variant trial runs vtium as the packages build it: a console built with
session-processes, which builds split too, so vtium runs as a root process,
a compositor and a session process for each console (ADR-1400 D4). Its
guest is heads-survive's, with the head file guest/heads/trial.conf: one
head with two consoles under an open policy. The scenario logs in on the
first console, so a shell runs there, and the variant's checks follow
in order. Each check runs one trial through the agent's requests
trial-start, trial-key, trial-reload, trial-signal and trial-end
(guest/t3-agent). The agent runs /usr/bin/vtium-config apply as root on a
bundle that writes vtium.conf alone, and makes a keyboard of its own
through uinput before apply starts. The trial runs on VT 2, the VT shown.

vtium-config has a repository of its own, so nothing here builds it. The run
puts the program that VTIUM_CONFIG_BIN names on make's command line at
/usr/bin/vtium-config in the guest, and t3.py refuses the variant without one.
The program only asks for each trial: the checks judge what the console does
with it. trial-look needs no vtium-config, so the variant trial-look runs that
check alone, with no program named.

- trial-kept tries palette = nord. While the trial's notice shows, the
  screen's background must be nord's. The agent then presses k on its
  keyboard. apply must exit 0, say that the trial was kept and write
  vtium.conf, so /etc/vtium changed and vtium.conf sets palette = nord.
  The same vtium must still run, the screen must settle with nord's
  background once the notice is gone, and a line typed in the shell must
  reach it.
- trial-revert tries palette = solarized and presses no key. While the
  notice shows, the background must be solarized's. Once vtium's count
  runs out, apply must exit with a failure, say that the trial timed out
  and that nothing was installed, and leave /etc/vtium as it was, file for
  file. vtium must log why it went back: its own count of 10 s ended. The
  same vtium must run, the background must be what it was before the
  trial, and the shell must answer.
- trial-killed tries palette = solarized and kills apply with SIGKILL
  while the notice shows, so apply can say nothing more and send nothing.
  vtium must go back by itself once the connection closes: its root
  process must log that the connection closed, the background must be
  what it was before, /etc/vtium unchanged, the same vtium running and
  the shell answering.
- trial-reload tries palette = solarized and runs vtium reload --vt=tty2
  while the notice shows. The reload must fail and say that a trial runs,
  and the background must still be solarized's, so the reload changed
  nothing. The agent then sends apply SIGINT, as Ctrl-C does: apply must
  say that the trial was stopped and that nothing was installed, vtium's
  root process must log that the trial's connection closed, since apply
  closes it to end the trial, and /etc/vtium,
  the background and the shell must be as in trial-revert.
- trial-restart tries the installed vtium.conf with policy = closed and
  presses no key. While the notice shows, the closed policy's marker
  /run/vtium/tty2.closed must exist. Once the count runs out, apply must
  say that the trial timed out and leave /etc/vtium as it was. vtium must
  log that it goes back by a restart, and systemd must start a new vtium,
  counting one restart of the unit (RestartForceExitStatus=100), and its
  journal must show the restart and name no failure of the unit. The new
  vtium must run the open configuration, so the marker is gone, and take
  back the sessions as heads-survive's check judges them: the same shell
  and login prompt on the same ptys at the same sizes, their masters held
  by the new vtium, and the shell answering a line typed.

- trial-away runs after trial-restart. The agent runs apply as root on a
  bundle that tries palette = base16-light, with the manifest's line away,
  as a Save away from the console writes it, so apply runs no trial. apply
  must exit 0, say that it installs with no trial and write vtium.conf,
  and vtium's root process must log that the new vtium.conf waits for the
  next session. The running sessions keep what they run: the background
  must stay nord's. The agent then ends the login prompt nobody used on
  the second console, as a logout there ends a session, and a new login
  prompt starts. vtium must then draw display group console with
  base16-light, which /etc/vtium now sets.
- trial-look runs after trial-away, since the look it keeps lasts
  while the shell's session runs. The logged-in shell, as the user tester, prints OSC 50's
  `trial:look:` with a look of palette = solarized, the request any program in
  the session may send with no root (the UI spec's rules on every screen,
  rules 4 and 5). It crosses from the console's session process to the
  compositor. While the trial's notice shows, the background must be
  solarized's, since trial-away installed base16-light. k typed on the console's
  keyboard keeps the look, so the background stays solarized's, and
  `trial:?` from the shell must then read
  `trial:kept:warm`, which crosses back to the session process: the
  shell writes the reply where the agent reads it.
- trial-preview runs after trial-look, since it ends the shell's session.
  The shell writes its own VTIUM_HEAD and VTIUM_CONSOLE where the agent
  reads them, and the agent runs apply as root on the preview of a route:
  a bundle whose vtium.conf sends every display to a new display group
  route, whose look draws solarized-white, while the rules still send the
  keyboards to console, with the manifest's preview line naming that
  session. While the preview's notice shows, the background must be
  solarized-white's.
  The agent presses k: apply must exit 0, say that the preview was kept,
  and leave /etc/vtium as it was. The background must stay
  solarized-white's, and stay so through vtium reload --vt=tty2, which
  must succeed, since a reload keeps a kept preview. The keyboards then
  type into route, since vtium's anti-lockout sends them where a display
  is lit, so the agent logs the shell out by its request trial-logout,
  which hangs the shell up. Its session ends, and vtium must log that it
  runs the installed configuration again, and then draw display group
  console with base16-light, which /etc/vtium sets, since the session's end drops
  the kept route and the kept look alike. The display stays with route
  while route's own login prompt runs, as a display group that a reload
  removes stays for its sessions.

vtium counts the trial's countdown of 10 s itself, and goes back by itself
when it ends with no key pressed. So in the three palette checks that act
before the count ends vtium must not log that the trial's time ran out,
and a trial that went back must have gone back for the reason its check
drove, as the root process logs it.

Each check keeps the screen after the shell answered, judged by no baseline.

References:
- ADR-1401 D12, with its note of 2026-12-03: the trial, k, the count, the revert when the connection closes, `trial-running`, and the restart with exit status 100 for a closed candidate under an open policy.
- ADR-1401 D13: the sessions that survive a restart of vtium.
- ADR-1406 D2, D7: a reload during a trial answers `trial-running` and changes nothing.
- ADR-1400 D4: the privilege split with a session process for each console.
- The UI spec's rules on every screen, rule 5 (https://github.com/vtium/vtium-config/blob/main/docs/design-notes/vtium-config/ui-spec/every-screen.md): vtium counts the countdown, and apply reads the outcome, kept, reverted or timed out, on the control socket.
- The UI spec's rules on every screen, rule 4: a confirmed route lasts as long as a confirmed look, through a reload, until the person logs out of that VT.
- The UI spec's Fonts and looks, decision 2 (https://github.com/vtium/vtium-config/blob/main/docs/design-notes/vtium-config/ui-spec/fonts-and-looks.md): a Save away from the console installs with no trial, leaves the running sessions, and the next login on a VT takes the change.
"""

import base64
import collections
import os
import time

import t3_heads
import t3_sessions
from t3_qemu import not_blank, wait_stable

KEPT = "trial-kept"
REVERT = "trial-revert"
KILLED = "trial-killed"
RELOAD = "trial-reload"
RESTART = "trial-restart"
AWAY = "trial-away"
LOOK = "trial-look"
PREVIEW = "trial-preview"
CASES = [KEPT, REVERT, KILLED, RELOAD, RESTART, AWAY, LOOK, PREVIEW]

CHECKS = {
    KEPT: "sudo vtium-config apply tries palette = nord on vtium as the packages build it: "
          "while the trial's notice shows the console draws nord, the agent presses k, apply "
          "writes vtium.conf, the same vtium keeps drawing nord and the shell answers "
          "(ADR-1401 D12)",
    REVERT: "apply tries palette = solarized and no key answers: the console draws solarized "
            "during the trial, then apply says the trial timed out and nothing was installed, "
            "vtium logs that its count ended, "
            "/etc/vtium is as it was, the old palette is back and the shell answers "
            "(ADR-1401 D12; the UI spec's rules on every screen, rule 5)",
    KILLED: "apply is killed with SIGKILL while the trial runs: vtium logs that the connection "
            "closed and not that the trial's time ran out, and goes back by itself, /etc/vtium "
            "is as it was, the old palette is back and the shell answers (ADR-1401 D12)",
    RELOAD: "vtium reload during a trial fails with trial-running and changes nothing; Ctrl-C "
            "then stops apply, which closes the trial's connection and installs nothing, vtium "
            "logs that the connection closed and not that the trial's time ran out, and the "
            "old palette is back (ADR-1401 D12, ADR-1406 D7)",
    RESTART: "apply tries a vtium.conf that closes the open policy and no key answers: vtium "
             "goes back by exiting with status 100, systemd starts it again, the sessions are "
             "kept, the open configuration runs and the shell answers (ADR-1401 D12, D13)",
    AWAY: "apply installs palette = base16-light saved away from the console with no trial, "
          "vtium logs that the new file waits for the next session and keeps drawing nord, and "
          "once the unused login prompt's session ends, the new login draws base16-light (the "
          "UI spec's Fonts and looks, decision 2)",
    LOOK: "a program in the logged-in shell asks with OSC 50's trial:look: for the trial of a "
          "look with palette = solarized, as its user with no root: the console draws solarized "
          "while the "
          "trial's notice shows, k typed on the console keeps it, and the shell's trial:? reads "
          "trial:kept:warm, each crossing between the session process and the compositor (the "
          "UI spec's rules on every screen, rules 4 and 5; ADR-1400 D4)",
    PREVIEW: "sudo vtium-config apply previews a route of every display to a display group "
             "whose look draws solarized-white, for the logged-in shell's session: k keeps it, "
             "apply exits 0 and installs nothing, the route stays through vtium reload, and the "
             "session's logout drops it, so the installed base16-light is back (the UI spec's "
             "rules on "
             "every screen, rule 4)",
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

# Each check's trial, as the agent names it, and the candidate it tries.
TRIALS = {KEPT: ("kept", "nord"), REVERT: ("revert", "solarized"),
          KILLED: ("killed", "solarized"), RELOAD: ("reload", "solarized"),
          RESTART: ("restart", "closed"), AWAY: ("away", "away")}

# The backgrounds of the palettes the candidates name
# (crates/vtium-term/src/palette.rs).
BACKGROUNDS = {"nord": (46, 52, 64), "solarized": (7, 54, 66),
               "solarized-white": (238, 232, 213), "base16-light": (216, 216, 216)}

# The shell's line that writes its session's display group and console
# where the agent reads them for trial-preview's manifest.
SESSION_ASK = "echo \"$VTIUM_HEAD $VTIUM_CONSOLE\" > /tmp/t3-answer-session\n"
# The lines the preview's candidate adds, and the start of apply's line
# when k kept the preview.
PREVIEW_ADDS = ["display * -> route", "[display-group route]", "look = route", "[look route]",
                "palette = solarized-white"]
PREVIEW_KEPT = "preview kept "
# What vtium logs once the session that kept the route ended
# (crates/vtium/src/app/words.rs, preview_dropped), and once it draws
# display group console with the palette that /etc/vtium sets, as trial-away
# installed it.
DROPPED = ("The session in console %s of display group console ended. vtium runs the installed "
           "configuration again, without the route that session kept.")
CONSOLE_DRAWS = ("display-group console: font set vtium-test-8x16, cell 8x16, grid 80x30, "
                 "palette %s")
# What apply says when it installs with no trial, saved away from the
# console, and what vtium's root process logs when it hears that the new file
# waits for the next session (crates/vtium/src/app/words.rs, RELOAD_WAITS).
TRIAL_AWAY = "trial away"
WAITS = ("A new vtium.conf is installed. vtium reloads it when a session ends, before the "
         "console's next session starts.")

# How long the agent may take for each request: trial-start waits up to
# 60 s for the trial to show, and trial-end up to 70 s for apply to end.
START_TIMEOUT = 90
END_TIMEOUT = 100
# How long the screen may take to show the candidate's palette once apply
# says the trial shows, well within the count of 10 s, and the old one
# once the trial ended.
SHOWN_TIMEOUT = 6
BACK_TIMEOUT = 30
# How long the shell may take to answer a line typed, a new vtium to run
# after the restart, and vtium to log why a trial went back once apply ended.
ANSWER_TIMEOUT = 30
RESTART_TIMEOUT = 60
LOG_TIMEOUT = 10

# The start of the lines apply prints for the trial, and the line it ends
# with when it installed nothing. They are vtium-config's words, from
# apply/trial.rs and apply/words.rs in its repository, so a vtium-config that
# says them otherwise fails the checks.
TRIAL_KEPT = "trial kept "
TRIAL_REVERTED = "trial reverted "
TRIAL_TIMED_OUT = "trial timed-out "
TRIAL_STOPPED = "trial stopped "
NOTHING_INSTALLED = "vtium-config did not install anything."
WROTE_CONF = "wrote /etc/vtium/vtium.conf"
# What vtium reload says for the answer error trial-running
# (crates/vtium/src/control/words.rs, trial_running).
RELOAD_REFUSED = "during a live trial. Try again when the trial ends."
# The start of what vtium logs when a trial goes back by a restart
# (crates/vtium/src/app/words.rs and crates/vtium/src/broker/words.rs,
# back_by_restart).
BY_RESTART = ("vtium restarts to go back to the configuration from before the live trial. The "
              "new configuration closed the policy")
# A line of vtium's root process, PID and line: the root process logs
# under the target broker (crates/vtium/src/broker/reload/trial.rs).
ROOT_LINE = "vtium[%d]: broker: %s"
# Why a trial went back, as vtium logs it before it goes back: the
# connection that asked for the trial closed, as when apply was stopped, or
# the trial's own count ran out (crates/vtium/src/app/words.rs, and for the
# first under the privilege split the root process's
# crates/vtium/src/broker/words.rs: TRIAL_CLOSED and TRIAL_TIMED_OUT).
CLOSED_LOGGED = ("vtium goes back to the configuration from before the live trial. The "
                 "connection that asked for the live trial closed before vtium-config "
                 "installed the new configuration.")
TIMED_OUT_LOGGED = ("vtium goes back to the configuration that ran before because the time for "
                    "the live trial ran out.")
# Why each trial that a connection's end sends back must go back, as the
# root process logs it, and how the check says
# it did not log it: apply killed, or apply stopped by Ctrl-C, which
# closes its side of the trial's connection.
WHY_BACK = {KILLED: (CLOSED_LOGGED, "the connection closed"),
            RELOAD: (CLOSED_LOGGED, "the connection closed when Ctrl-C stopped apply")}
# The checks whose trial no key answers: vtium's own count ends the trial,
# and vtium logs that the trial's time ran out.
COUNT_ENDS = {REVERT}
# Exit status of a process that SIGKILL ended, as the shell reports it.
KILLED_STATUS = 128 + 9


def parse(lines, name):
    """The agent's answer to one of trial `name`'s requests as a dict:
    "candidate" (each line the candidate changes, "< LINE" or "> LINE"),
    "said" (apply's output), "keyboard" (what the keyboard said),
    "reload" (what vtium reload printed), "etc" ("same", or the lines
    that differ), "conf" (vtium.conf's palette and policy lines), "sent"
    (the signals sent); "before" and "after" (vtium's PID, None for
    none), "status", "reload_status", "left" and "staged" (numbers);
    "state" ("shown",
    "waiting" or "ended"), and "kept" (True or False after trial-key);
    each None or empty when the answer lacks it."""
    out = {"candidate": [], "said": [], "keyboard": [], "reload": [], "etc": None, "conf": [],
           "sent": [], "before": None, "after": None, "status": None,
           "reload_status": None, "left": None, "staged": None, "state": None, "kept": None}
    changed = []
    for line in lines:
        words = line.split(None, 2)
        if len(words) < 2 or words[0] != name:
            continue
        key, rest = words[1], words[2] if len(words) > 2 else ""
        if key in ("candidate", "said", "keyboard", "conf"):
            out[key].append(rest)
        elif key in ("before", "after") and rest.isdigit():
            out[key] = int(rest) or None
        elif key in ("status", "left", "staged") and rest.isdigit():
            out[key] = int(rest)
        elif key == "reload":
            what, _, text = rest.partition(" ")
            if what == "said":
                out["reload"].append(text)
            elif what == "status" and text.isdigit():
                out["reload_status"] = int(text)
        elif key == "etc" and rest == "same":
            out["etc"] = "same"
        elif key == "etc" and rest.startswith("changed "):
            changed.append(rest[len("changed "):])
        elif key in ("shown", "waiting") and not rest:
            out["state"] = key
        elif key == "ended" and rest.isdigit():
            out["state"], out["status"] = "ended", int(rest)
        elif key == "kept" and not rest:
            out["kept"] = True
        elif key == "not" and rest == "kept":
            out["kept"] = False
        elif key == "sent":
            out["sent"].append(rest)
    if changed:
        out["etc"] = changed
    return out


def said_of(answer):
    return "; ".join(answer["said"]) or "nothing"


def start_verdict(start, kind):
    """Why the answer to trial-start, `start` (parse), shows no trial of the
    candidate `kind` on screen, or None."""
    added = [line[2:] for line in start["candidate"] if line.startswith("> ")]
    removed = [line[2:] for line in start["candidate"] if line.startswith("< ")]
    if kind == "closed":
        want = (["policy = closed"], ["policy = open"])
        if (added, removed) != want:
            return "the candidate does not turn policy = open into policy = closed: %s" % (
                start["candidate"] or "no change")
    elif added != ["palette = %s" % kind] or any(not line.startswith("palette")
                                                 for line in removed):
        return "the candidate does not set palette = %s alone: %s" % (
            kind, start["candidate"] or "no change")
    if start["before"] is None:
        return "vtium's unit ran no process before the trial"
    if start["keyboard"] != ["made"]:
        return "the agent made no keyboard: %s" % ("; ".join(start["keyboard"]) or "nothing")
    if start["state"] != "shown":
        return "apply did not say that the trial shows (%s): %s" % (
            "exit %s" % start["status"] if start["state"] == "ended" else start["state"],
            said_of(start))
    return None


def end_verdict(case, start, end, key=None, reload=None):
    """Why trial-end's answer `end`, after trial-start's `start` and, for
    trial-kept, trial-key's `key`, or for trial-reload, trial-reload's
    `reload`, shows that the trial of check `case` did not end as the check
    wants, or None. The vtium that ran before must run after, but after a
    restart."""
    said = said_of(end)
    if case == KEPT:
        if not key or "pressed k" not in key["keyboard"]:
            return "the agent's keyboard pressed no k: %s" % (
                "; ".join((key or {}).get("keyboard", [])) or "nothing")
        if key["kept"] is not True:
            return "apply did not say the trial was kept after the agent pressed k (its " \
                   "keyboard said %s): %s" % ("; ".join((key or {}).get("keyboard", []))
                                              or "nothing", said)
        if end["status"] != 0:
            return "apply exited %s after the trial was kept: %s" % (end["status"], said)
        if not any(line.startswith(TRIAL_KEPT) for line in end["said"]):
            return "apply did not say that the trial was kept: %s" % said
        if WROTE_CONF not in [" ".join(line.split()) for line in end["said"]]:
            return "apply did not write /etc/vtium/vtium.conf: %s" % said
        if not isinstance(end["etc"], list) or not any("./vtium.conf" in line
                                                       for line in end["etc"]):
            return "the kept trial left /etc/vtium/vtium.conf as it was: %s" % end["etc"]
        if "palette = nord" not in end["conf"]:
            return "the installed vtium.conf does not set palette = nord: %s" % (
                end["conf"] or "no palette line")
    else:
        if end["status"] in (None, 0):
            return "apply installed with no k pressed on the trial (exit %s): %s" % (
                end["status"], said)
        if end["etc"] != "same":
            return "the trial that went back changed /etc/vtium: %s" % (
                "; ".join(end["etc"] or []) or "no answer")
    if case == KILLED:
        if end["status"] != KILLED_STATUS:
            return "apply was not ended by SIGKILL: it exited %s: %s" % (end["status"], said)
        if any(line.startswith(TRIAL_REVERTED) or line.startswith(TRIAL_STOPPED)
               or line.startswith(TRIAL_TIMED_OUT) for line in end["said"]):
            return "apply, killed, still said how the trial ended: %s" % said
    if case in (REVERT, RESTART):
        if not any(line.startswith(TRIAL_TIMED_OUT) for line in end["said"]):
            return "apply did not say that the trial no key answered timed out: %s" % said
    if case == RELOAD:
        if reload is None or reload["reload_status"] in (None, 0):
            return "vtium reload during the trial exited %s: %s" % (
                None if reload is None else reload["reload_status"],
                "; ".join((reload or {}).get("reload", [])) or "nothing")
        if not any(RELOAD_REFUSED in line for line in reload["reload"]):
            return "vtium reload during the trial did not say that a trial runs: %s" % (
                "; ".join(reload["reload"]) or "nothing")
        if not any(line.startswith(TRIAL_STOPPED) for line in end["said"]):
            return "apply did not say that Ctrl-C stopped the trial: %s" % said
    if case in (REVERT, RELOAD, RESTART) and NOTHING_INSTALLED not in end["said"]:
        return "the trial that went back does not say that nothing was installed: %s" % said
    if case in (KEPT, REVERT, RELOAD) and end["left"] != 0:
        return "apply left %s private folders in /run" % end["left"]
    if case in (KEPT, REVERT, RELOAD) and end["staged"] != 0:
        return "apply left %s files staged in vtium's trial folder" % end["staged"]
    if case == RESTART:
        if "policy = open" not in end["conf"]:
            return "the installed vtium.conf does not keep policy = open: %s" % (
                end["conf"] or "no policy line")
        return None
    if end["after"] is None or end["after"] != start["before"]:
        return "vtium's PID was %s before the trial and is %s after, so vtium did not go " \
               "back in the same process" % (start["before"], end["after"])
    return None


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


def shell_answers(vm, shell, what):
    """A line typed on the console reaches the shell `shell`, which writes
    its own process id where the agent reads it as answer `what`."""
    vm.type("echo $$ > /tmp/t3-answer-%s\n" % what)
    deadline = time.time() + ANSWER_TIMEOUT
    while True:
        answers = t3_heads.ask_ptys(vm)["answers"]
        if answers.get(what) == str(shell):
            return
        if time.time() > deadline:
            raise RuntimeError("the shell %s did not answer a line typed after the trial: %s" % (
                shell, answers))
        time.sleep(0.5)


def judge_restart(first, state):
    """Why the agent's states before the trial, `first`, and once a new
    vtium ran, `state` (t3_heads.parse_state), show no restart of vtium's
    unit that systemd made itself after an exit it does not count as a
    failure, or None: the unit's restarts must be one more, and the
    journal's words since `first`'s must show the restart or the new
    start, so that the journal was read, and name no failure of the
    unit."""
    was = t3_heads.unit(first, t3_heads.VTIUM_UNIT).get("restarts")
    now = t3_heads.unit(state, t3_heads.VTIUM_UNIT).get("restarts")
    if was is None or now != was + 1:
        return ("systemd counted %s restarts of vtium's unit after the trial, not one more than "
                "the %s before, so it did not start vtium again after its exit status 100"
                % (now, was))
    words = t3_heads.journal_since(state, first)
    if words is None:
        return ("the journal of vtium's unit after the trial does not begin with its journal "
                "before: %s, then %s" % (" ".join(first["journal"] or []) or "nothing",
                                         " ".join(state["journal"] or []) or "nothing"))
    if not any(w == "started" or w.startswith("restart:") for w in words):
        return ("the journal of vtium's unit shows no restart or start after the trial (%s), so "
                "it cannot show that systemd counted no failure" % (" ".join(words) or "nothing"))
    failed = [w for w in words if w.startswith("failed:")]
    if failed:
        return "systemd logged a failure of vtium's unit after the trial: %s" % failed[-1]
    return None


def timed_out(vm, since):
    """Why the console log from byte `since` on shows a trial that vtium
    ended by its own time limit, whatever the way back the check drove, or
    None."""
    with open(vm.serial, "rb") as f:
        f.seek(since)
        if TIMED_OUT_LOGGED in f.read().decode(errors="replace"):
            return ("vtium logged that the trial's time ran out, so it went back by its own "
                    "limit: %s" % TIMED_OUT_LOGGED)
    return None


def ask(vm, request, name, log, case, timeout=30):
    lines = vm.ask(request, timeout=timeout)
    for line in lines:
        log("%s: %s" % (case, line))
    return parse(lines, name)


def signal(vm, name, sig, log, case):
    """Has the agent send apply the signal `sig` during trial `name`, or
    raises a RuntimeError when apply no longer ran."""
    sent = ask(vm, "trial-signal %s %s" % (name, sig), name, log, case)["sent"]
    if sent != [sig]:
        raise RuntimeError("the agent could not send apply SIG%s during the trial: apply had "
                           "already ended" % sig)


def end_failed(vm, name, log, case):
    """Asks trial-end for trial `name`, whose check failed while the trial
    ran, so that whatever apply does next, the trial ends before the next
    check. The request's own error is only logged, since the check's error
    says why it failed."""
    try:
        ask(vm, "trial-end " + name, name, log, case, END_TIMEOUT)
    except (RuntimeError, OSError) as e:
        log("%s: trial-end %s after the check failed: %s" % (case, name, e))


def packaged(vm, when):
    """Raises a RuntimeError when vtium on tty2 does not run as the
    packages build it (judge_shape), `when` it should."""
    why = judge_shape(t3_sessions.parse_sessions(vm.ask("sessions")))
    if why:
        raise RuntimeError("%s: %s" % (when, why))


def check_palette(v, vm, work, caps, errors, log, case):
    """trial-kept, trial-revert, trial-killed or trial-reload (CHECKS): one
    trial of a palette, the screen read while it shows and after it ended,
    vtium's root process's line that says why the trial went back (WHY_BACK),
    and vtium's line that its count ended for a check whose trial no key
    answers (COUNT_ENDS), then a line typed in the shell, and for the other
    checks no line of vtium's that the trial's time ran out. Once the trial
    started, a check that fails before it asked trial-end asks it
    (end_failed)."""
    name, kind = TRIALS[case]
    path = os.path.join(work, case + ".ppm")
    try:
        packaged(vm, "before the trial")
        shell = t3_heads.shell_of(t3_heads.ask_ptys(vm))
        if shell is None:
            raise RuntimeError("no one shell leads a session before the trial: %s" % (
                t3_heads.ask_ptys(vm)["ptys"]))
        old = background(wait_stable(vm, path, want=not_blank))
        if old == BACKGROUNDS[kind]:
            raise RuntimeError("the screen's background is %s's before the trial, so the "
                               "trial's palette cannot be told from it" % kind)
        since = t3_heads.serial_size(vm)
        ended = False
        try:
            start = ask(vm, "trial-start %s %s" % (name, kind), name, log, case, START_TIMEOUT)
            why = start_verdict(start, kind)
            if why:
                raise RuntimeError(why)
            wait_background(vm, os.path.join(work, case + "-trial.ppm"), BACKGROUNDS[kind],
                            SHOWN_TIMEOUT, "while the trial of palette = %s shows" % kind)
            key = reload = None
            if case == KEPT:
                key = ask(vm, "trial-key " + name, name, log, case)
            elif case == KILLED:
                signal(vm, name, "KILL", log, case)
            elif case == RELOAD:
                reload = ask(vm, "trial-reload " + name, name, log, case)
                wait_background(vm, os.path.join(work, case + "-reload.ppm"), BACKGROUNDS[kind],
                                SHOWN_TIMEOUT, "after a reload during the trial")
                signal(vm, name, "INT", log, case)
            ended = True
            end = ask(vm, "trial-end " + name, name, log, case, END_TIMEOUT)
        finally:
            if not ended:
                end_failed(vm, name, log, case)
        why = end_verdict(case, start, end, key=key, reload=reload)
        if why:
            raise RuntimeError(why)
        if case in COUNT_ENDS and not timed_out(vm, since):
            raise RuntimeError("vtium did not log that the trial's count ended: %s"
                               % TIMED_OUT_LOGGED)
        if case in WHY_BACK:
            line, what = WHY_BACK[case]
            try:
                vm.wait_serial(ROOT_LINE % (start["before"], line), timeout=LOG_TIMEOUT,
                               since=since)
            except RuntimeError as e:
                raise RuntimeError("vtium did not log that %s: %s" % (what, e)) from None
        want = BACKGROUNDS[kind] if case == KEPT else old
        wait_background(vm, path, want, BACK_TIMEOUT,
                        "once the trial was kept" if case == KEPT else
                        "the background before the trial, once the trial went back")
        wait_stable(vm, path, settle=1.0, timeout=60, want=lambda img: background(img) == want)
        shell_answers(vm, shell, name)
        wait_stable(vm, path, settle=1.0, timeout=60, want=lambda img: background(img) == want)
        why = timed_out(vm, since)
        if why and case not in COUNT_ENDS:
            raise RuntimeError(why)
    except (RuntimeError, OSError) as e:
        errors[case] = str(e)
        return
    caps[case] = path


def login_prompt(vm):
    sessions = t3_heads.ask_ptys(vm)
    prompt = t3_heads.prompt_of(sessions)
    if prompt is None:
        raise RuntimeError("expected one login prompt, got %s" % sessions["ptys"])
    return prompt, sessions["ptys"][prompt][1]


def logout(vm, prompt, case, log):
    sent = vm.ask("trial-logout %d" % prompt, timeout=30)
    for line in sent:
        log("%s: %s" % (case, line))
    if "logout %d sent" % prompt not in sent:
        raise RuntimeError("the agent did not end the login prompt %d: %s" % (prompt, sent))


def check_restart(v, vm, work, caps, errors, log):
    """trial-restart (CHECKS): the trial of a closed candidate under the open
    policy, which no key answers, then the new vtium systemd starts, the
    sessions it takes back, and a line typed in the shell."""
    case = RESTART
    name, kind = TRIALS[case]
    path = os.path.join(work, case + ".ppm")
    try:
        first = t3_heads.wait_state(vm, lambda s: t3_heads.judge_running(s, False) is None,
                                    "vtium running on tty2")
        packaged(vm, "before the trial")
        if first["marker"] is not False:
            raise RuntimeError("the closed policy's marker exists before the trial, so the "
                               "open policy does not run")
        # The guest's idle login expires after 60 seconds. Start a fresh
        # prompt so it survives the restart and the deferred install in
        # trial-away, which ends the session itself.
        prompt, size = login_prompt(vm)
        logout(vm, prompt, case, log)

        def fresh(sessions):
            pid = t3_heads.prompt_of(sessions)
            if pid in (None, prompt):
                return "no new login prompt after ending %d" % prompt
            # A new pty briefly runs one row short to trigger a redraw.
            if sessions["ptys"][pid][1] != size:
                return "the new login prompt did not reach %s" % size

        before = t3_heads.ask_ptys_settled(vm, fresh)
        why = fresh(before)
        if why:
            raise RuntimeError(why)
        since = t3_heads.serial_size(vm)
        start = ask(vm, "trial-start %s %s" % (name, kind), name, log, case, START_TIMEOUT)
        why = start_verdict(start, kind)
        if why:
            ask(vm, "trial-end " + name, name, log, case, END_TIMEOUT)
            raise RuntimeError(why)
        during = t3_heads.ask_state(vm)
        if during["marker"] is not True:
            ask(vm, "trial-end " + name, name, log, case, END_TIMEOUT)
            raise RuntimeError("the closed policy's marker /run/vtium/tty2.closed is missing "
                               "while the closed candidate is on trial")
        end = ask(vm, "trial-end " + name, name, log, case, END_TIMEOUT)
        why = end_verdict(case, start, end)
        if why:
            raise RuntimeError(why)
        state = t3_heads.wait_state(vm, lambda s: t3_heads.judge_running(s, False) is None
                                    and s["vtium"][0] != first["vtium"][0],
                                    "a new vtium on tty2 after the trial went back",
                                    timeout=RESTART_TIMEOUT)
        pid = state["vtium"][0]
        if state["marker"] is not False:
            raise RuntimeError("the new vtium runs the closed policy: its marker exists")
        logged = t3_heads.serial_after(vm, since)
        if BY_RESTART not in logged:
            raise RuntimeError("vtium did not log that it goes back by a restart")
        why = judge_restart(first, state)
        if why:
            raise RuntimeError(why)
        line = "vtium[%d]: display-group console: console 1 takes back the session" % pid
        deadline = time.time() + t3_heads.STATE_TIMEOUT
        while line not in t3_heads.serial_after(vm, since) and time.time() < deadline:
            time.sleep(0.2)
        after = t3_heads.ask_ptys(vm)
        why = t3_heads.judge_survived(before, after, pid,
                                      line in t3_heads.serial_after(vm, since))
        log("%s: %s" % (case, why or "the sessions survived"))
        if why:
            raise RuntimeError("after the restart: %s" % why)
        packaged(vm, "after the restart")
        shell_answers(vm, t3_heads.shell_of(before), name)
        wait_stable(vm, path, settle=1.0, timeout=60, want=not_blank)
    except (RuntimeError, OSError) as e:
        errors[case] = str(e)
        return
    caps[case] = path


def check_away(v, vm, work, caps, errors, log):
    """trial-away (CHECKS): an install saved away from the console, which
    runs no trial and leaves the running sessions, and the login that
    takes it."""
    case = AWAY
    name, kind = TRIALS[case]
    path = os.path.join(work, case + ".ppm")
    nord, want = BACKGROUNDS["nord"], BACKGROUNDS["base16-light"]
    try:
        packaged(vm, "before the install")
        old = background(wait_stable(vm, path, want=not_blank))
        if old != nord:
            raise RuntimeError("the screen's background is %s before the install, not the "
                               "installed nord's" % (old,))
        prompt, _ = login_prompt(vm)
        since = t3_heads.serial_size(vm)
        start = ask(vm, "trial-start %s %s" % (name, kind), name, log, case, START_TIMEOUT)
        end = ask(vm, "trial-end " + name, name, log, case, END_TIMEOUT)
        said = said_of(end)
        if start["state"] != "ended" or end["status"] != 0:
            raise RuntimeError("apply did not install with no trial (%s, exit %s): %s" % (
                start["state"], end["status"], said))
        if TRIAL_AWAY not in end["said"] or any(
                line.startswith("trial shown") for line in end["said"]):
            raise RuntimeError("apply did not say that it installs with no trial: %s" % said)
        if "palette = base16-light" not in end["conf"]:
            raise RuntimeError("the installed vtium.conf does not set palette = base16-light: "
                               "%s" % (end["conf"],))
        try:
            vm.wait_serial(WAITS, timeout=BACK_TIMEOUT, since=since)
        except RuntimeError as e:
            raise RuntimeError("vtium did not log that the new vtium.conf waits for the next "
                               "session: %s" % e) from None
        # the running sessions keep what they run
        time.sleep(SHOWN_TIMEOUT)
        if background(vm.screendump(path)) != nord:
            raise RuntimeError("the install changed the running sessions' palette before a "
                               "session ended")
        since = t3_heads.serial_size(vm)
        logout(vm, prompt, case, log)
        try:
            vm.wait_serial(CONSOLE_DRAWS % "base16-light", timeout=BACK_TIMEOUT, since=since)
        except RuntimeError as e:
            raise RuntimeError("vtium did not draw base16-light once a session ended after "
                               "the install: %s" % e) from None
        wait_background(vm, path, want, BACK_TIMEOUT, "after the next login")
        packaged(vm, "after the next login")
    except (RuntimeError, OSError) as e:
        errors[case] = str(e)
        return
    caps[case] = path


def check_look(v, vm, work, caps, errors, log):
    """trial-look (CHECKS): the trial of a look that a program in the
    logged-in shell asks for, the screen read while it shows, k typed on
    the console, the screen once the look is kept, and the shell's
    `trial:?`."""
    case = LOOK
    path = os.path.join(work, case + ".ppm")
    # solarized is neither base16-light, which trial-away installed, nor the
    # default palette, which the variant trial-look runs
    want = BACKGROUNDS["solarized"]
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


CHECK_RUNS = {case: (lambda v, vm, work, caps, errors, log, case=case:
                     check_palette(v, vm, work, caps, errors, log, case))
              for case in (KEPT, REVERT, KILLED, RELOAD)}
CHECK_RUNS[RESTART] = check_restart
CHECK_RUNS[AWAY] = check_away
CHECK_RUNS[LOOK] = check_look


def check_preview(v, vm, work, caps, errors, log):
    """trial-preview (CHECKS): a preview that the logged-in shell's session
    keeps, the screen while it shows, after k, after a reload, and after
    that session logged out."""
    case = PREVIEW
    name = "preview"
    path = os.path.join(work, case + ".ppm")
    want = BACKGROUNDS["solarized-white"]
    try:
        packaged(vm, "before the preview")
        old = background(wait_stable(vm, path, want=not_blank))
        if old == want:
            raise RuntimeError("the screen's background is solarized-white's before the "
                               "preview, so the preview cannot be told from it")
        shell = t3_heads.shell_of(t3_heads.ask_ptys(vm))
        if shell is None:
            raise RuntimeError("no one shell leads a session before the preview: %s" % (
                t3_heads.ask_ptys(vm)["ptys"]))
        vm.type(SESSION_ASK)
        deadline = time.time() + ANSWER_TIMEOUT
        while not t3_heads.ask_ptys(vm)["answers"].get("session"):
            if time.time() > deadline:
                raise RuntimeError("the shell did not write its VTIUM_HEAD and VTIUM_CONSOLE")
            time.sleep(0.5)
        ended = False
        try:
            start = ask(vm, "trial-start %s preview" % name, name, log, case, START_TIMEOUT)
            added = [line[2:] for line in start["candidate"] if line.startswith("> ")]
            if added != PREVIEW_ADDS or start["state"] != "shown":
                raise RuntimeError("the preview did not show (%s), or its candidate does not "
                                   "add the route alone (%s): %s" % (start["state"],
                                                                     start["candidate"],
                                                                     said_of(start)))
            wait_background(vm, os.path.join(work, case + "-trial.ppm"), want, SHOWN_TIMEOUT,
                            "while the preview shows")
            key = ask(vm, "trial-key " + name, name, log, case)
            ended = True
            end = ask(vm, "trial-end " + name, name, log, case, END_TIMEOUT)
        finally:
            if not ended:
                end_failed(vm, name, log, case)
        said = said_of(end)
        if key["kept"] is not True or end["status"] != 0:
            raise RuntimeError("apply did not keep the preview at k (exit %s): %s" % (
                end["status"], said))
        if not any(line.startswith(PREVIEW_KEPT) for line in end["said"]):
            raise RuntimeError("apply did not say that the preview was kept: %s" % said)
        if end["etc"] != "same":
            raise RuntimeError("the kept preview changed /etc/vtium: %s" % end["etc"])
        if end["left"] != 0 or end["staged"] != 0:
            raise RuntimeError("apply left %s private folders and %s staged files" % (
                end["left"], end["staged"]))
        wait_stable(vm, path, settle=1.0, timeout=60, want=lambda img: background(img) == want)
        reload = ask(vm, "trial-reload " + name, name, log, case)
        if reload["reload_status"] != 0:
            raise RuntimeError("vtium reload after the kept preview exited %s: %s" % (
                reload["reload_status"], "; ".join(reload["reload"]) or "nothing"))
        wait_stable(vm, os.path.join(work, case + "-reload.ppm"), settle=1.0, timeout=60,
                    want=lambda img: background(img) == want)
        if background(vm.screendump(path)) != want:
            raise RuntimeError("the reload dropped the kept preview")
        shell_console = t3_heads.ask_ptys(vm)["answers"]["session"].split()[-1]
        since = t3_heads.serial_size(vm)
        sent = vm.ask("trial-logout %d" % shell, timeout=30)
        for line in sent:
            log("%s: %s" % (case, line))
        if "logout %d sent" % shell not in sent:
            raise RuntimeError("the agent did not log the shell %d out: %s" % (shell, sent))
        for line in (DROPPED % shell_console, CONSOLE_DRAWS % "base16-light"):
            try:
                vm.wait_serial(line, timeout=BACK_TIMEOUT, since=since)
            except RuntimeError as e:
                raise RuntimeError("vtium did not log, once the session that kept the route "
                                   "logged out, %r: %s" % (line, e)) from None
        packaged(vm, "after the logout")
    except (RuntimeError, OSError) as e:
        errors[case] = str(e)
        return
    caps[case] = path


CHECK_RUNS[PREVIEW] = check_preview
