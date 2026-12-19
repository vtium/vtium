"""Tier 3's runner of vtium-config's use cases: every acceptance test case
under crates/vtium-config/tests/acceptance/ played against a real vtium
console in the guest, with the real install, and checked after each step
against the console's own account of itself, the screen vtium-config drew,
what the case's commands printed and the real files.

The variant use-cases runs only when named, as `make tier3
VARIANTS=use-cases`. The use-case reader, tools/use-cases, writes each
case's plan onto the run's disc before the guest boots (`use-cases plan`),
its devices mapped onto the guest's (GUEST, `--guest`), so the guest runs
no Rust of the tests. The guest boots once. The driver switches to VT 5,
where the cases' head `console` runs, logs in as tester there, and starts
the session's script guest/t3-use-cases at the shell. Then, for each case:

1. The agent installs the case's machine as root, clears the person's
   drafts, makes the draft `mine` and restarts vtium's unit on VT 5
   (`uc-machine`). The logged-in session outlives the restart (ADR-1401
   D13). The stand-in runner runs vtium-config on a pty of the case's
   terminal size; on the real console the displays decide the grid, so the
   driver asks every display, over VNC, for the size at which the console's
   grid is the case's terminal in the cell it draws (Run.fit). The agent
   then copies out /etc/vtium and the draft as they are at the start
   (`uc-files`).
2. For each step, the agent hands the session the step by its number
   (`uc-step`). The session plays the step's macro lines in vtium-config's
   TUI, `vtium-config --no-banner tui --macro - --live --macro-debug DIR`,
   whose first line is `Set Live`, and runs its commands at the shell as
   the person. A case starts where its plan's `starts` record says: a task
   done at the shell starts there with no vtium-config open, and a case
   whose first step is in the TUI has vtium-config opened before step 1.
   A later step in the TUI opens vtium-config where it does not run. Before the key of a `Press` step that names a label, the
   session reads the latest screen the player wrote and presses the key
   only when the screen offers it with that label, `[KEY] Label`;
   otherwise the step fails, naming the key and the label. The driver asks `uc-wait` until the step has played. A
   restart of vtium is the agent's (`uc-restart`). A program's request for
   a grid is the session's: it writes XTWINOPS 8 on the console with
   printf. An edit of vtium.conf in another editor is the agent's, as
   root (`uc-edit`), which saves /etc/vtium/vtium.conf with the plan's text
   while vtium-config runs on. An edit as text is the session's: its
   vtium-config runs with a `$VISUAL` of the session's, which saves the file
   it is given with the step's text, `edits/N`, as the person's editor
   would.
3. A Save or an Install tries the new configuration on the console first,
   and writes /etc/vtium only once k is pressed on the console (ADR-1401
   D12). The case keeps the trial through a step of its own, `Press k on the
   console to keep the new configuration.`: the step that saves plays on,
   and the driver waits until vtium logs that the trial's countdown shows,
   presses the case's key on the console's keyboard, and waits for the save
   to end. The driver presses no key of its own, so a trial that no step
   answers goes back, as it does for a person who presses nothing.
4. After the step, each check reads its fact (ADR-1516 D4): the console's
   font set, cell, grid and palette from the lines vtium logs since the
   case began, the head line of ADR-1516 D5 among them; the grid also from
   the session's pty, which the agent's `ptys` reports; the text on screen,
   and the top row's count of the changes not saved, from the player's step
   file; a field from the fields file the player writes beside it, which
   the session keeps and the agent's `uc-evidence` copies out; what the
   commands printed, each command's exit status and vtium-config's exit
   status from the session; and the files under /etc/vtium and the draft,
   which the agent copies out and `use-cases judge` judges. A check
   that a fact holds reads it again until it holds, for up to 10 s; a check
   that something is absent reads once. A check of the bytes vtium-config
   sent the console, and a check of the whole screen against the case's
   state baseline, are the stand-in runner's alone: each is skipped here,
   and the log says so. This runner maps the case's devices onto the
   guest's, so its screens differ from the stand-in's.

After a step with a `look-for` line, the driver keeps the real screen as
look-N.png beside the words, for the maintainer's verdict (ADR-1516 D8).

A case stops at its first mismatch, or at the first step that cannot play.
Its folder, run/use-cases/use-cases/ID/, then keeps the evidence (ADR-1516
D7): the real screen as screen.png, the screen vtium-config drew as
screen.txt, the failure report with the keys from the start in failure.txt,
the console's log since the case began in console.log, the session's
folder with the player's step files and vtium-config's live.log in session/,
and the files under /etc/vtium and the draft in files/. The next case
starts from its own machine. A case that passes keeps the real screen at
its end as its capture, judged by no baseline. A case whose plan has a
`waits-for` line passes while it fails, and fails once it passes, as the
stand-in runner reports it.

References:
- ADR-1516 D1, D2: one set of cases, two runners, and the plan both play.
- ADR-1516 D4: what each check reads, and how tier 3's runner reads it.
- ADR-1516 D5: the head line.
- ADR-1516 D6: how tier 3 plays a case.
- ADR-1516 D7: a case stops at its first mismatch, and the runner keeps the
  evidence.
- ADR-1516 D8: the `look-for` line, which keeps the real screen.
- ADR-1516, the second probe: the cases' devices map onto the guest's.
- ADR-1401 D12: the trial of a saved configuration, which k keeps.
- ADR-1516, its note of 2026-12-08: the cases name their console's display
  by its connector, and keep a trial through a step of their own.
- ADR-1518 D2: the acceptance test cases' folder.
- ADR-1518 D3: the runner checks a `Press` step's label before the key,
  and a step plays a macro by its name, whose lines the plan carries.
- ADR-1518 D2, D4: a field read by its label from the fields file, the top
  row's count of the changes not saved, and a command's exit status.
- ADR-1518 D2, "The whole screen": the stand-in runner alone judges a
  screen against its baseline, so this runner skips the check.
"""

import base64
import glob
import io
import os
import re
import shutil
import subprocess
import tarfile
import time

import t3_heads
import t3img
from t3_common import ROOT, rel
from t3_qemu import char_qcodes as t3_qemu_char_qcodes, not_blank, vnc_set_size, wait_stable

VARIANT = "use-cases"
CASES_DIR = os.path.join(ROOT, "crates", "vtium-config", "tests", "acceptance")
# The VT the cases' head runs on: each case's vtium.conf names VT 5 for the
# head `console`, and the driver logs in there.
VT = 5
UNIT_READY = "Started vtium on tty%d." % VT
# The guest's devices as the guest reports them (`uc-devices`), in the form
# of a case's `device` lines. Each device a case names maps onto one of these
# of its kind, in order (`use-cases plan --guest`). The machine is the
# variant's: virtio-vga's three outputs, on the card at PCI 0000:00:01.0 that
# the cases' rules name (vtium_use_cases::CARD), the PS/2 keyboard, the USB
# keyboard in the hub's port 3.2 (t3_devices.USB), the virtio keyboard and the
# PS/2 mice. A case names its console's own display last, so the displays a
# case sets up come first; the guest offers three, for a case with two of
# its own. It offers no display on a card with no path. The guest's report
# also gives each keyboard and mouse the keys udev gives it, its path and its
# USB serial, which GUEST leaves out (plain).
GUEST = [
    "display Virtual-1 RHT:0x1234:",
    "display Virtual-2 RHT:0x1234:",
    "display Virtual-3 RHT:0x1234:",
    "keyboard 0001:0001 AT Translated Set 2 keyboard",
    "keyboard 0627:0001 QEMU QEMU USB Keyboard",
    "keyboard 0627:0001 QEMU Virtio Keyboard",
]
# The file in the run's use-cases folder that keeps the guest's devices as
# the guest reports them, with the keys udev gives each input, which the
# judge places by the draft's rules. vtium-config names a device by the
# strongest key it has, such as the USB keyboard's serial where the virtio
# keyboard shares its id.
REPORTED = "reported.devices"
# How long a check waits for a fact to hold, and how long a check of
# something absent waits before it reads, the time a log line takes to
# reach the serial console.
HOLD_TIMEOUT = 10
ABSENT_WAIT = 1.0
# The displays' size at the guest's boot, and the largest a case may ask
# for: a cell in points grows with the display (Run.fit), so a larger one
# would not fit the case's terminal either.
FIRST = (800, 480)
LARGEST = (3840, 2400)
# How long vtium may take to log a display's new mode once asked for it.
RESIZE_TIMEOUT = 5
# How often a case's start asks the displays for its terminal's size, when the
# cell changes with their size.
FIT_TRIES = 3
# How long one step may take to play, a Save's trial of 10 s included.
STEP_TIMEOUT = 180
# How long a key on the console waits for vtium to show the trial it
# answers, once the step before started the Save or the Install.
TRIAL_TIMEOUT = 60
# How long vtium may take to log its head line once its unit restarted.
HEAD_TIMEOUT = 30
# What vtium logs once the trial's countdown shows on the console
# (crates/vtium/src/app/words.rs, TRIAL_SHOWN).
TRIAL_SHOWN = ("The countdown of the live trial is on screen. k keeps the new configuration, "
               "and any other key puts back the configuration that ran before.")
# The built-in font's name, as vtium logs it (vtium_term's BUILTIN_NAME).
BUILTIN = "vtium-builtin"
# The part of what vtium logs when the font helper cannot draw a font set's
# font, and the built-in font draws in its place, that the line of vtium in
# one process (crates/vtium/src/app/words.rs) and the line of its drawing
# process under the privilege split (crates/vtium/src/helper/words.rs)
# share, and the line each vtium logs first, its Revision.
FELL_BACK = "vtium uses its built-in font"
REVISION = "log: vtium Revision "
# The recorder of a demonstration video (t3_demo.Recorder), while one runs:
# the run plays its case alone, at the recorder's size, and the recorder
# captures the case's screens as it plays.
RECORDER = None


def first_size():
    """The displays' size at the guest's boot: the recorder's size while a
    demonstration video records, else FIRST."""
    return RECORDER.size if RECORDER is not None else FIRST


def case_names(cases_dir=CASES_DIR):
    """Every case's name, such as looks/create-a-new-look, in order."""
    return sorted(os.path.relpath(p, cases_dir)[:-len(".case")]
                  for p in glob.glob(os.path.join(cases_dir, "*", "*.case")))


def case_id(name):
    """The case's name in tier 3's report, its / as --."""
    return name.replace("/", "--")


def title_of(name, cases_dir=CASES_DIR):
    with open(os.path.join(cases_dir, name + ".case")) as f:
        for line in f:
            if line.startswith("title "):
                return line[len("title "):].strip()
    return name


NAMES = {case_id(n): n for n in case_names()}
CASES = list(NAMES)
CHECKS = {case: ("Use case %s: %s Correct: each step plays in vtium-config on the real console, "
                 "and each check after it holds against the console's log, the screen "
                 "vtium-config drew, the commands' output and the files under /etc/vtium."
                 % (name, title_of(name)))
          for case, name in NAMES.items()}


def variant(size=FIRST):
    """The variant: one guest at `size`, 800x480 by default, on three
    outputs, so the cases' 100 by 30 cells of the built-in font's 8x16 fill
    one, with three keyboards, the agent, and no login on VT 2: the cases
    run on VT 5. A demonstration video records at a size of its own
    (t3_demo.SIZE)."""
    import t3_devices
    return {
        "device": "virtio-vga,id=video0,max_outputs=3,xres=%d,yres=%d,edid=on" % size,
        "display": "none",
        "conf": "vtium-use-cases.conf",
        "renderer": "cpu",
        "cpus": 2,
        "memory_mb": 2048,
        "images": False,
        # vtium as the packages build it draws a look's vtlook
        "tree_features": ["filters"],
        "screens": [],
        "agent": True,
        "login": False,
        "first_switch": False,
        "use_cases": True,
        "qemu": t3_devices.USB + ["-device", "virtio-keyboard-pci"],
        "outputs": [{"suffix": "@1", "device": "video0", "head": 1, "size": size},
                    {"suffix": "@2", "device": "video0", "head": 2, "size": size}],
        # the first output's size too is asked over a VNC server of its own,
        # so each case can ask both for the size of its terminal (Run.fit)
        "sized": [{"device": "video0", "head": 0, "size": size}],
        "checks": list(CASES),
    }


# The plan, as tools/use-cases/README.md describes plan.tsv.

def read_plan(path):
    """The plan at `path` as a dict: case, waits_for, terminal, head,
    starts, devices, the checks at the start, and each step with its number,
    line, sentence, actions (kind, text), checks and look-for lines. A check
    is {"line", "at", "text"}. A label check's text is what the screen must
    offer, `[KEY] Label`. starts is where the case starts, "tui" or "shell":
    a runner opens vtium-config before the first step only where the plan
    says "tui", so a plan that names no start starts at the shell."""
    plan = {"case": None, "waits_for": None, "terminal": (100, 30), "head": "console",
            "starts": "shell", "devices": [], "start": [], "steps": []}
    steps = {}
    with open(path) as f:
        for row in f:
            fields = row.rstrip("\n").split("\t")
            kind = fields[0]
            if kind == "case":
                plan["case"] = fields[1]
            elif kind == "waits-for":
                plan["waits_for"] = fields[1]
            elif kind == "terminal":
                cols, rows = fields[1].split("x")
                plan["terminal"] = (int(cols), int(rows))
            elif kind == "head":
                plan["head"] = fields[1]
            elif kind == "starts":
                plan["starts"] = fields[1]
            elif kind == "device":
                plan["devices"].append(fields[1])
            elif kind == "step":
                step = {"number": int(fields[1]), "line": int(fields[2]),
                        "sentence": fields[3], "actions": [], "checks": [], "look_for": []}
                steps[step["number"]] = step
                plan["steps"].append(step)
            elif kind in ("macro", "command"):
                steps[int(fields[1])]["actions"].append((kind, fields[2]))
            elif kind == "offered":
                steps[int(fields[1])]["actions"].append(
                    ("offered", "[%s] %s" % (fields[2], fields[3])))
            elif kind == "restart":
                steps[int(fields[1])]["actions"].append(("restart", None))
            elif kind in ("grid", "edit"):
                steps[int(fields[1])]["actions"].append((kind, fields[2]))
            elif kind == "editor":
                steps[int(fields[1])]["actions"].append(("editor", None))
            elif kind == "trial":
                steps[int(fields[1])]["actions"].append(("trial", None))
            elif kind == "console":
                steps[int(fields[1])]["actions"].append(("console", fields[2]))
            elif kind == "check":
                check = {"line": int(fields[2]), "at": fields[3], "text": fields[4]}
                if fields[1] == "0":
                    plan["start"].append(check)
                else:
                    steps[int(fields[1])]["checks"].append(check)
            elif kind == "look-for":
                steps[int(fields[1])]["look_for"].append(fields[2])
    return plan


def edid_id(data):
    """An EDID's maker, product and serial as a case writes them,
    `MAKER:0xPRODUCT:SERIAL`, as vtium reads them
    (crates/vtium-platform/src/display/edid.rs): the serial string of a
    display descriptor, else the base block's serial number in eight hex
    digits, else nothing. None for no EDID."""
    if len(data) < 128:
        return None
    code = (data[8] << 8) | data[9]
    maker = "".join(chr(((code >> shift) & 31) + 64) for shift in (10, 5, 0))
    product = data[10] | (data[11] << 8)
    number = int.from_bytes(data[12:16], "little")
    serial = ""
    for at in (54, 72, 90, 108):
        d = data[at:at + 18]
        if d[:4] == bytes([0, 0, 0, 0xff]):
            serial = d[5:18].split(b"\n")[0].decode("ascii", "replace").rstrip()
            break
    else:
        if number:
            serial = "0x%08X" % number
    return "%s:0x%04X:%s" % (maker, product, serial)


def guest_devices(lines):
    """The agent's answer to `uc-devices` as a case's `device` lines: each
    display by its connector and EDID, each keyboard and mouse by its id,
    the keys udev gives it (`path:` and `serial:`) and its name."""
    out = []
    for line in lines:
        words = line.split(" ", 2)
        if words[0] == "display":
            edid = edid_id(bytes.fromhex(words[2])) if len(words) > 2 and words[2] else None
            out.append("display %s%s" % (words[1], " " + edid if edid else ""))
        elif words[0] in ("keyboard", "mouse") and len(words) == 3:
            out.append(line)
    return out


def plain(device):
    """The `device` line `device` without the keys udev gives an input,
    `path:` and `serial:`, as GUEST names the device."""
    words = device.split(" ")
    rest = words[2:]
    while rest and rest[0].startswith(("path:", "serial:")):
        rest = rest[1:]
    return " ".join(words[:2] + rest)


def for_session(step):
    """Whether the session plays something of `step`: a label check, a
    macro line, a command, a program's request for a grid, or the text an
    edit as text leaves in the person's editor. A restart of vtium and an
    edit of vtium.conf in another editor are the agent's, as root, and a
    key on the console the driver's."""
    return any(kind in ("offered", "macro", "command", "grid", "editor")
               for kind, _ in step["actions"])


def on_console(step):
    """Whether `step` is a key on the console's keyboard, which answers the
    trial of the new configuration that a Save or an Install in the step
    before started: the step before goes on until the key ends the trial."""
    return any(kind in ("trial", "console") for kind, _ in step["actions"])


# The qcodes of the keys a case names on the console beyond a letter.
CONSOLE_KEYS = {"Esc": "esc", "Enter": "ret", "Space": "spc", "Tab": "tab"}


def console_qcodes(key):
    """The QEMU qcodes that press `key`, as a case names a key on the
    console: a letter or digit as it is, or a key by its name."""
    if key in CONSOLE_KEYS:
        return [CONSOLE_KEYS[key]]
    return list(t3_qemu_char_qcodes(key))


def keys_so_far(plan, number):
    """The keys from the start to step `number`, which played as a macro
    reach the same screen (ADR-1208 D6): `Set Live` where vtium-config
    opens, each macro line in order, and each command after a `$ `.
    vtium-config opens before the first step when the plan starts in the
    TUI, and otherwise at the first label check or macro line. A command
    runs once vtium-config has left, so it opens again at the next one."""
    out = []
    open_ = plan["starts"] == "tui"
    if open_:
        out.append("Set Live")
    for step in plan["steps"]:
        if step["number"] > number:
            break
        for kind, text in step["actions"]:
            if kind in ("offered", "macro") and not open_:
                out.append("Set Live")
                open_ = True
            if kind == "macro":
                out.append(text)
            elif kind == "command":
                out.append("$ " + text)
                open_ = False
            elif kind == "console":
                out.append("# %s on the console" % text)
            elif kind == "restart":
                out.append("# restart vtium")
            elif kind == "grid":
                out.append("# a program asks for a grid of %s" % text)
            elif kind == "edit":
                out.append("# %s saved in another editor" % text)
            elif kind == "editor":
                out.append("# the editor saves the text of step %d" % step["number"])
    return out


# What the agent answers.

def parse_wait(lines):
    """The agent's answer to `uc-wait` (guest/t3-use-cases-agent): {"done":
    False} while the step plays; then whether it played ("ok", and "why"
    when not), the screen vtium-config drew, its exit status ("exited", no
    while it runs), what the commands printed ("said") and their statuses
    ("commands")."""
    if lines[:1] == ["running"]:
        return {"done": False}
    played, screen, said, commands, exited = [], [], [], [], "no"
    for line in lines:
        word, _, rest = line.partition(" ")
        if word == "played":
            played.append(rest)
        elif word == "screen":
            screen.append(rest)
        elif word == "said":
            said.append(rest)
        elif word == "command":
            commands.append(rest)
        elif word == "exited":
            exited = rest.strip()
    ok = played[:1] == ["ok"]
    out = {"done": True, "ok": ok, "screen": "".join(s + "\n" for s in screen),
           "exited": exited, "said": "".join(s + "\n" for s in said), "commands": commands}
    if not ok:
        out["why"] = "\n".join(played[1:]) or "the session says nothing of the step"
    return out


def unpack(lines, dest):
    """Unpacks the agent's answer to `uc-files` or `uc-evidence`, a tar
    archive in base64 behind the word `files`, into `dest`."""
    data = "".join(line[len("files "):] for line in lines if line.startswith("files "))
    if not data:
        raise RuntimeError("the agent sent no files: %s" % "; ".join(lines))
    shutil.rmtree(dest, ignore_errors=True)
    os.makedirs(dest)
    with tarfile.open(fileobj=io.BytesIO(base64.b64decode(data)), mode="r:gz") as tar:
        tar.extractall(dest, filter="data")


# The checks.

# The check of the whole screen against the case's state baseline. Only the
# stand-in runner judges it: this runner maps the case's devices onto the
# guest's, so its screens differ from the stand-in's, and one baseline cannot
# serve both (ADR-1518 D2).
BASELINE = "the screen matches its baseline"


def kind_of(text):
    """Who judges the check `text`: "files", the use-case reader's judge of
    the files; "stand-in", a check that only the stand-in runner judges, of
    the bytes vtium-config sent or of the screen against its baseline; or
    "runner", this runner."""
    word = text.split(" ", 1)[0]
    if word in ("draft", "installed", "batch") or text == "nothing changed":
        return "files"
    if text.startswith(("console received ", "console never-received ")) or text == BASELINE:
        return "stand-in"
    return "runner"


def stand_in_only(text):
    """Why this runner skips the check `text`, which only the stand-in runner
    judges."""
    if text == BASELINE:
        return "only the stand-in runner judges a screen against its baseline"
    return "only the stand-in runner reads the bytes vtium-config sent"


def reads_once(text):
    """Whether the check `text` says something is absent, and so reads once."""
    return " lacks " in " %s " % text


def judged(lines):
    """`use-cases judge`'s lines as {the check's line in the case, 0 for a
    check the plan adds: None when it holds, else what it found}."""
    out = {}
    last = None
    for line in lines:
        m = re.match(r"(ok|FAIL|runner) \S+?(?::(\d+))? at ", line)
        if m:
            last = int(m.group(2) or 0)
            if m.group(1) == "ok":
                out[last] = None
            elif m.group(1) == "FAIL":
                out[last] = ""
            else:
                last = None
        elif line.startswith("    ") and last is not None and out.get(last) is not None:
            out[last] = (out[last] + "\n" + line.strip()).strip()
    return out


# What vtium logs for a display no rule gives a head (crates/vtium/src).
OFF = re.compile(r"display \S+ stays off: [^\n]*")
HEAD_LINE = re.compile(r"display-group (\S+): font set (.+?), cell (\d+x\d+), grid (\d+x\d+), "
                       r"palette (\S+)\s*$")
SWITCHED = re.compile(r"OSC 50: the font is now (\S+)")
REFUSED = re.compile(r"OSC 50 asked for the font (.+?): ")


def asked_name(name):
    """The font set an OSC 50 name asks for: the name without a trial's
    size, `trial:N:`, or `back:`."""
    name = re.sub(r"^trial:\d+:", "", name)
    return re.sub(r"^back:", "", name)


def facts(log, head):
    """The facts of the head `head` that the console's log `log` gives: the
    font set it was last asked for, the one it draws, whether it fell back
    to the built-in font, its cell, grid and palette, and the display
    groups the console runs, one a word: each that the current vtium has
    logged a head line for. A fact the log gives no line for is None."""
    out = {"font": None, "draws": None, "fell-back": None, "cell": None, "grid": None,
           "palette": None, "runs": None}
    runs = []
    asked = None
    # where the font the head draws now was last taken: the current vtium's
    # start, or the last switch OSC 50 made
    taken = 0
    for n, line in enumerate(log.splitlines()):
        m = HEAD_LINE.search(line)
        if m and m.group(1) not in runs:
            runs.append(m.group(1))
        if m and m.group(1) == head:
            out["draws"], out["cell"], out["grid"], out["palette"] = m.group(2, 3, 4, 5)
            continue
        if REVISION in line:
            taken = n
            runs = []
            continue
        m = SWITCHED.search(line)
        if m:
            asked = asked_name(m.group(1))
            taken = n
            continue
        m = REFUSED.search(line)
        if m:
            asked = asked_name(m.group(1))
    out["runs"] = " ".join(runs) or None
    if out["draws"] is None:
        return out
    out["font"] = asked or out["draws"]
    fell = out["draws"] != BUILTIN and any(FELL_BACK in line
                                           for line in log.splitlines()[taken:])
    out["fell-back"] = "yes" if fell else "no"
    if fell:
        out["draws"] = BUILTIN
    return out


def quoted(text):
    """The text between a check's quotes."""
    m = re.search(r'"(.*)"\s*$', text)
    return m.group(1) if m else text


def flat(text):
    return " ".join(text.split())


FIELD = re.compile(r'^field "([^"]+)" shows "([^"]*)"$')
COMMAND_STATUS = re.compile(r"^status (\d+) of `(.*)`$")


def shown(value):
    """A field's value, its words one space apart. The player writes it
    without the marks the screen draws beside it, such as the ◂ ▸ of a
    highlighted line, so the whole value counts."""
    return " ".join(value.split())


def waiting(top):
    """Whether the top row `top` says that changes wait to be saved, or None
    when its end is not the document's facts as the frame draws them, or a
    ● or a count stands before them, as when the count moved. The frame
    draws the facts in the first of its forms that fits
    (crates/vtium-config-widgets/src/frame/top.rs, layout and facts): the
    mode of the macro's run, LIVE or scratch copy, then, when changes wait,
    `● 3 not saved`, `3 not saved` without ●, `● 3`, or ● alone where the
    count cannot be opened, then the problems, `2 problems` or the number
    alone, after ` · `, or after `, ` where a number of changes stands
    before them. Where even the numbers do not fit, the mode goes. The
    use-case reader's own reads.rs reads it the same way for the stand-in
    runner, and both read the rows of tools/use-cases/tests/top-rows."""
    def number(s):
        return s.isdigit() and s.isascii() and s.strip("0") != ""

    rest = top.rstrip()
    # the problems, last: with their word or the number alone
    joined = None
    for sep in (" · ", ", "):
        before, found, last = rest.rpartition(sep)
        if found:
            n = last.removesuffix(" problems").removesuffix(" problem")
            if number(n):
                rest, joined = before, sep
                break
    # the changes not saved
    head, dot, n = rest.rpartition("● ")
    if rest.endswith(" not saved"):
        before, _, n = rest.removesuffix(" not saved").rpartition(" ")
        if not number(n):
            return None
        if before.endswith(" ●"):
            rest, changes = before.removesuffix(" ●"), "dot"
        else:
            rest, changes = before, "words"
    elif dot and number(n) and (head == "" or head.endswith(" ")):
        rest, changes = head.rstrip(), "number"
    elif rest.endswith(" ●"):
        rest, changes = rest.removesuffix(" ●"), "dot"
    else:
        changes = None
    counted = changes in ("words", "number")
    if (joined == ", " and not counted) or (joined == " · " and counted):
        return None
    # the mode, which goes only where ● and the numbers do not fit beside
    # it, and before it no other ● or count, and no name where a count
    # stands without ● or without its words
    for mode in ("LIVE", "scratch copy"):
        before = rest.removesuffix(mode)
        if before != rest and (before == "" or before.endswith(" ")):
            break
    else:
        if changes != "number":
            return None
        before = rest
    if "●" in before or "not saved" in before or (counted and before.rstrip().endswith("·")):
        return None
    return changes is not None


def judge(text, state):
    """Why the runner's check `text` does not hold in `state`, or None.
    `state` holds the screen vtium-config drew ("screen"), the fields of
    that screen ("fields", None when the player wrote none), what the
    commands printed ("said") and each command's status ("commands"),
    vtium-config's exit status ("exited"), the console's log since the case
    began ("log"), the case's head ("head") and the session's pty's size
    ("grid")."""
    words = text.split()
    if words[0] == "field":
        m = FIELD.match(text)
        if m is None:
            return "tier 3's runner cannot read the check %r" % text
        label, want = m.groups()
        if state.get("fields") is None:
            return "the player wrote no fields file beside the screen"
        pairs = [line.split("\t", 1) for line in state["fields"].splitlines() if "\t" in line]
        values = [value for name, value in pairs if name == label]
        if not values:
            labels = ", ".join('"%s"' % name for name, _ in pairs)
            if not labels:
                return 'the screen has no field "%s", and no field at all' % label
            return 'the screen has no field "%s"; its fields are %s' % (label, labels)
        if shown(values[0]) != " ".join(want.split()):
            return 'the field "%s" shows "%s", not "%s"' % (label, values[0], want)
        return None
    if text in ("changes wait to be saved", "no change waits to be saved"):
        top = state["screen"].split("\n", 1)[0]
        got = waiting(top)
        if got is None:
            return ("the top row does not end with the document's facts as the frame draws "
                    "them, the mode LIVE or scratch copy, then ● and the count not saved when "
                    "changes wait: \"%s\"" % top.strip())
        if got != (words[0] == "changes"):
            return "the top row says that %s to be saved: \"%s\"" % (
                "changes wait" if got else "no change waits", top.strip())
        return None
    if words[:2] == ["command", "exited"]:
        last = state.get("commands") or []
        m = COMMAND_STATUS.match(last[-1]) if last else None
        if m is None:
            return "the case has run no command"
        if m.group(1) != words[2]:
            return "the command `%s` exited %s, not %s" % (m.group(2), m.group(1), words[2])
        return None
    if words[0] == "screen":
        if not state["screen"].strip():
            return "vtium-config has drawn no screen yet"
        want = quoted(text)
        shows = want in flat(state["screen"])
        if shows != (words[1] == "shows"):
            verb = "does not show" if words[1] == "shows" else "shows"
            return "the screen %s \"%s\":\n%s" % (verb, want, state["screen"])
        return None
    if words[0] == "said":
        want = quoted(text)
        shows = want in flat(state["said"])
        if shows != (words[1] == "shows"):
            verb = "never said" if words[1] == "shows" else "said"
            return "the commands %s \"%s\":\n%s" % (verb, want, state["said"])
        return None
    if words[0] == "exited":
        if state["exited"] != words[1]:
            return "vtium-config exited %s, not %s" % (state["exited"], words[1])
        return None
    if words[0] == "console":
        fact, want = words[1], " ".join(words[2:])
        got = facts(state["log"], state["head"])
        if got["cell"] is None:
            return "the console logged no line for the head %s since the case began" % (
                state["head"])
        holds = (want in (got.get(fact) or "").split() if fact == "runs"
                 else got.get(fact) == want)
        if not holds:
            return "the console's %s is %s, not %s" % (fact, got.get(fact), want)
        if fact == "grid" and state.get("grid") != want:
            return ("the session's pty is %s, where the console's head line says %s"
                    % (state.get("grid"), want))
        return None
    return "tier 3's runner cannot read the check %r" % text


def verdict(waits_for, why):
    """(passes, what to say) for a case that failed with `why`, or passed
    with None, as the stand-in runner reports it: a case that waits for a
    fix passes while it fails, and fails once it passes."""
    if waits_for is None:
        return (why is None, why)
    if why is not None:
        return (True, "fails as expected, waiting for %s: %s" % (waits_for, why))
    return (False, "passes now, so the defect it waits for is fixed: take out its line "
                   "waits-for %s" % waits_for)


# The disc and the run.

def build_program(log):
    """Builds the use-case reader's program and returns its path."""
    log("building the use-case reader")
    subprocess.run(["cargo", "build", "-q", "-p", "vtium-use-cases", "--bin", "use-cases"],
                   cwd=ROOT, check=True)
    target = os.environ.get("CARGO_TARGET_DIR") or os.path.join(ROOT, "target")
    return os.path.join(target, "debug", "use-cases")


def write_disc(disc, work, log=lambda _line: None):
    """Puts the use cases on the run's disc: each case's plan, its devices
    mapped onto GUEST, in use-cases/plans, and the session's and the agent's
    scripts. While a demonstration video records, its recorder prepares the
    plans first (t3_demo.Recorder.prepare). The program and the guest's
    devices stay in `work`, where the run's judge finds them."""
    from t3_common import GUEST as GUEST_DIR
    if RECORDER is None and not any(map(chosen, NAMES.values())):
        raise RuntimeError("T3_USE_CASE matches no use case: %s" % os.environ.get("T3_USE_CASE", ""))
    program = build_program(log)
    here = os.path.join(work, "use-cases")
    os.makedirs(here, exist_ok=True)
    shutil.copy(program, os.path.join(here, "use-cases"))
    guest = os.path.join(here, "guest.devices")
    with open(guest, "w") as f:
        f.write("".join(d + "\n" for d in GUEST))
    out = os.path.join(disc, "use-cases")
    unplanned = plan_cases(program, os.path.join(out, "plans"), guest, case_names())
    for name, (_, why) in unplanned.items():
        log("%s: no plan on this guest: %s" % (name, why))
    save_unplanned(work, unplanned)
    if RECORDER is not None:
        RECORDER.prepare(os.path.join(out, "plans"))
    for name in ("t3-use-cases", "t3-use-cases-agent"):
        shutil.copy(os.path.join(GUEST_DIR, name), out)


# What `use-cases plan` exits with when the guest has fewer devices of a
# kind than a case names, so the case cannot run on this guest.
LACKS = 3


# Why this runner skips a case that logs out of the console: it plays each
# case in the person's session on the console, which a logout would end.
# The trial variant's check trial-away (t3_trial) logs in after a Save away
# from the console instead.
LOGS_OUT = ("the case logs out of the console, and this runner plays each case in the session "
            "that the logout would end; the trial variant's trial-away checks that login")


def logs_out(path):
    """Whether the plan at `path` has a step that logs out of the console
    and logs in again, its record `login`."""
    with open(path) as f:
        return any(line.split("\t", 1)[0] == "login" for line in f)


def plan_cases(program, plans, guest, names):
    """Writes the plan of each case of `names` under `plans`, its devices
    mapped onto the guest's in the file `guest`, one case at a time, so a
    case the reader cannot plan stops alone. Returns {name: (skips, why)}
    for each case the use-case reader could not plan, or that this runner
    cannot play: `skips` is whether the guest lacks a device the case names
    (LACKS), or the case logs out of the console (LOGS_OUT), so the case
    cannot run here, against any other failure, which fails the case."""
    unplanned = {}
    for name in names:
        done = subprocess.run([program, "plan", "--out", plans, "--guest", guest, name],
                              stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
        if done.returncode != 0:
            why = done.stderr.strip().splitlines()[0] if done.stderr.strip() \
                else "use-cases plan exited %d" % done.returncode
            unplanned[name] = (done.returncode == LACKS, why)
        elif logs_out(os.path.join(plans, name, "plan.tsv")):
            unplanned[name] = (True, LOGS_OUT)
    return unplanned


def save_unplanned(work, unplanned):
    """Keeps why each case has no plan, {name: (skips, why)}, in the run's
    folder, where each case's run reads it."""
    with open(os.path.join(work, "use-cases", "unplanned.tsv"), "w") as f:
        f.write("".join("%s\t%s\t%s\n" % (name, "skip" if skips else "fail",
                                           " ".join(why.split()))
                        for name, (skips, why) in sorted(unplanned.items())))


def unplanned_why(work, name):
    """(skips, why) for the case `name` when the use-case reader wrote no
    plan of it for this guest, else None."""
    try:
        with open(os.path.join(work, "use-cases", "unplanned.tsv")) as f:
            for line in f:
                case, kind, why = line.rstrip("\n").split("\t", 2)
                if case == name:
                    return (kind == "skip", why)
    except FileNotFoundError:
        pass
    return None


class Run:
    """One case being played in the guest: its plan, its folder, and what it
    read last."""

    def __init__(self, vm, work, name, log):
        self.vm, self.name, self.log = vm, name, log
        self.here = os.path.join(work, "use-cases")
        self.dir = os.path.join(self.here, case_id(name))
        shutil.rmtree(self.dir, ignore_errors=True)
        os.makedirs(self.dir)
        # a case the reader could not plan fails at its start with the
        # reader's reason; run_case skips one whose devices the guest lacks
        # before it gets here
        unplanned = unplanned_why(work, name)
        self.unplanned = None if unplanned is None else unplanned[1]
        if self.unplanned is None:
            self.plan = read_plan(os.path.join(work, "disc", "use-cases", "plans", name,
                                               "plan.tsv"))
        else:
            self.plan = {"case": name, "waits_for": None, "terminal": (100, 30),
                         "head": "console", "starts": "shell", "devices": [], "start": [],
                         "steps": []}
        self.since = t3_heads.serial_size(vm)
        self.trial_seen = 0
        self.kept = 0
        self.step = 0
        # the step a key on the console ends, which plays on until it does
        self.left = None
        self.wait = {"done": True, "ok": True, "screen": "", "said": "", "exited": "no",
                     "commands": []}
        # the step whose account self.wait holds
        self.waited = 0
        self.start_facts = None

    def log_text(self):
        return t3_heads.serial_after(self.vm, self.since)

    def ask(self, request, timeout=30):
        lines = self.vm.ask(request, timeout=timeout)
        if any(line.startswith("refused ") for line in lines):
            raise RuntimeError("the agent refused %s" % request)
        return lines

    def answer(self, step):
        """Plays the step `step` on the console's keyboard: waits until
        vtium shows the trial that the step before started, then presses the
        case's key there, as the person does, and waits for the step before
        to end. The driver presses no key of its own: a trial no step
        answers runs out and goes back, as it does for a person who presses
        nothing (ADR-1401 D12)."""
        for kind, key in step["actions"]:
            if kind == "trial":
                deadline = time.time() + TRIAL_TIMEOUT
                while self.log_text().count(TRIAL_SHOWN) <= self.trial_seen:
                    if time.time() > deadline:
                        raise RuntimeError(
                            "the console shows no trial of the new configuration within %d s "
                            "of step %s" % (TRIAL_TIMEOUT, self.left))
                    time.sleep(0.2)
                self.trial_seen = self.log_text().count(TRIAL_SHOWN)
            elif kind == "console":
                self.vm.keys(*console_qcodes(key))
                self.kept += key == "k"
                self.log("%s: step %d: pressed %s on the console" % (self.name, self.step, key))
        if self.left is not None:
            self.wait_step(self.left)
            self.left = None

    def wait_step(self, number):
        """Waits until the session has played step `number`, and keeps its
        account of it."""
        deadline = time.time() + STEP_TIMEOUT
        while True:
            self.wait = parse_wait(self.ask("uc-wait %s %d" % (self.name, number)))
            if self.wait["done"]:
                self.waited = number
                break
            if time.time() > deadline:
                raise RuntimeError("the step did not play within %d s" % STEP_TIMEOUT)
            time.sleep(0.3)
        if not self.wait["ok"]:
            raise RuntimeError(self.wait["why"])

    def machine(self):
        if self.unplanned is not None:
            raise RuntimeError("the use-case reader cannot plan the case on this guest: %s"
                               % self.unplanned)
        reported = [plain(d) for d in getattr(self.vm, "use_cases_devices", [])]
        missing = [d for d in self.plan["devices"] if d not in reported]
        if missing:
            raise RuntimeError("the guest does not report %s, which the case's plan maps its "
                               "devices onto (GUEST); it reports %s" % (
                                   "; ".join(missing),
                                   "; ".join(getattr(self.vm, "use_cases_devices", []))))
        answer = self.ask("uc-machine " + self.name, timeout=120)
        if not any(re.match(r"vtium \d+$", line) for line in answer):
            raise RuntimeError("the agent could not install the case's machine: %s"
                               % "; ".join(answer))
        self.since_restart(answer)
        self.fit()
        unpack(self.ask("uc-files"), os.path.join(self.dir, "start"))
        self.start_facts = facts(self.log_text(), self.plan["head"])

    def since_restart(self, answer):
        """Waits for the head line of the vtium the agent's answer names."""
        pid = next(line.split()[1] for line in answer if re.match(r"vtium \d+$", line))
        deadline = time.time() + HEAD_TIMEOUT
        mark = "vtium[%s]:" % pid
        while True:
            text = self.log_text()
            if any(mark in line and HEAD_LINE.search(line) for line in text.splitlines()):
                return
            if time.time() > deadline:
                raise RuntimeError("vtium %s logged no head line within %d s of its start"
                                   % (pid, HEAD_TIMEOUT))
            time.sleep(0.2)

    def head_line(self, since):
        """The last head line of the case's head that vtium logged from byte
        `since` of the serial log, as its match, or None."""
        with open(self.vm.serial, "rb") as f:
            f.seek(since)
            text = f.read().decode(errors="replace")
        found = None
        for line in text.splitlines():
            m = HEAD_LINE.search(line)
            if m and m.group(1) == self.plan["head"]:
                found = m
        return found

    def fit(self):
        """Asks the guest's displays for the size at which the console's grid
        is the case's terminal, in the cell the console draws at the case's
        start, and waits until the head line says so. The stand-in runner
        runs vtium-config on a pty of that size; on the real console, the
        displays decide the grid. A cell that changes with the display's
        size, as one in points does, is fitted again, at most FIT_TRIES
        times; then the case fails at its start, naming the grid it got.

        While a demonstration video records, the displays keep the recorder's
        size, so the console's grid is the one that size gives in the cell
        the console draws."""
        cols, rows = self.plan["terminal"]
        want = "%dx%d" % (cols, rows)
        line = self.head_line(self.since)
        if RECORDER is not None:
            self.log("%s: the displays stay at the recording's %dx%d, so the console's grid "
                     "is %s, not the case's terminal %s" % (
                         self.name, RECORDER.size[0], RECORDER.size[1],
                         line.group(4) if line else "unknown", want))
            return
        resized = False
        for _ in range(FIT_TRIES):
            if line is None:
                raise RuntimeError("vtium logged no head line for the head %s"
                                   % self.plan["head"])
            if line.group(4) == want:
                return
            off = set(re.findall(r"display (\S+) stays off: ", self.log_text()))
            if len(off) >= max(len(self.vm.vnc_heads), 1):
                # with every display off, no size the displays take reaches
                # the head
                break
            w, h = (int(n) for n in line.group(3).split("x"))
            size = (cols * w, rows * h)
            if size[0] > LARGEST[0] or size[1] > LARGEST[1]:
                break
            mark = t3_heads.serial_size(self.vm)
            if not self.resize(size):
                # the displays have that size already, so the grid stays
                break
            resized = True
            self.log("%s: the displays at %dx%d, for a grid of %s in a %s cell"
                     % (self.name, size[0], size[1], want, line.group(3)))
            deadline = time.time() + HEAD_TIMEOUT
            while True:
                line = self.head_line(mark) or line
                if line.group(4) == want or time.time() > deadline:
                    break
                time.sleep(0.2)
        if line.group(4) != want:
            # the next case starts from the displays' first size
            if resized:
                self.resize(first_size())
            off = [m.group(0) for m in OFF.finditer(self.log_text())]
            raise RuntimeError("the console's grid is %s in a %s cell, not the case's terminal "
                               "%s, whatever size the displays take%s" % (
                                   line.group(4), line.group(3), want,
                                   "; vtium logged: " + "; ".join(off) if off else ""))

    def resize(self, size):
        """Asks each display for `size`, one at a time: the guest's driver
        reads every display's size once a request comes, so a request that
        follows another too closely can go unread. Each request but for a
        display at that size already waits, up to RESIZE_TIMEOUT, for vtium
        to log that the display lists the new mode, and is asked once more
        when it does not. Returns whether it asked any display."""
        sizes = self.vm.__dict__.setdefault("use_cases_sizes", {})
        new = "lists new modes: setting %dx%d" % size
        asked = False
        for head, path in sorted(self.vm.vnc_heads.items()):
            if sizes.get(head) == size:
                continue
            asked = True
            for _ in range(2):
                mark = t3_heads.serial_size(self.vm)
                vnc_set_size(path, *size)
                deadline = time.time() + RESIZE_TIMEOUT
                while new not in t3_heads.serial_after(self.vm, mark) \
                        and time.time() < deadline:
                    time.sleep(0.1)
                if new in t3_heads.serial_after(self.vm, mark):
                    sizes[head] = size
                    break
        return asked

    def play(self, step, after=None):
        """Plays `step`, `after` being the step that follows it, if any. A
        step that a key on the console follows plays on while that key
        answers the trial it started, so the runner moves on to the key."""
        self.step = step["number"]
        if on_console(step):
            self.answer(step)
        elif for_session(step):
            self.trial_seen = self.log_text().count(TRIAL_SHOWN)
            answer = self.ask("uc-step %s %d" % (self.name, step["number"]))
            if answer != ["handed"]:
                raise RuntimeError("the session did not take step %d: %s"
                                   % (step["number"], "; ".join(answer)))
            if after is not None and on_console(after):
                self.left = step["number"]
                return
            self.wait_step(step["number"])
        if any(kind == "edit" for kind, _ in step["actions"]):
            answer = self.ask("uc-edit %s %d" % (self.name, step["number"]))
            if answer != ["edited"]:
                raise RuntimeError("the agent did not save vtium.conf at step %d: %s"
                                   % (step["number"], "; ".join(answer)))
        if any(kind == "restart" for kind, _ in step["actions"]):
            self.since_restart(self.ask("uc-restart", timeout=60))

    def refresh(self):
        """The session's account of the step, read again, for vtium-config's
        exit status."""
        if self.step and for_session(self.plan["steps"][self.step - 1]):
            self.wait = parse_wait(self.ask("uc-wait %s %d" % (self.name, self.step)))
            self.waited = self.step

    def fields(self):
        """The fields of the screen vtium-config drew last, which the session
        keeps beside the step's screen, from the session's folder that the
        agent copies out; None when the session kept none."""
        if not self.waited:
            return None
        dest = os.path.join(self.dir, "session")
        unpack(self.ask("uc-evidence " + self.name), dest)
        path = os.path.join(dest, "step-%d" % self.waited, "fields")
        if not os.path.exists(path):
            return None
        with open(path) as f:
            return f.read()

    def state(self, text):
        state = {"screen": self.wait.get("screen", ""), "said": self.wait.get("said", ""),
                 "commands": self.wait.get("commands", []),
                 "exited": self.wait.get("exited", "no"), "log": self.log_text(),
                 "head": self.plan["head"], "grid": None, "fields": None}
        if text.startswith("field "):
            state["fields"] = self.fields()
        if text.startswith("exited "):
            self.refresh()
            state["exited"] = self.wait.get("exited", "no")
        if text.startswith("console grid "):
            ptys = t3_heads.ask_ptys(self.vm)
            shell = t3_heads.shell_of(ptys)
            state["grid"] = ptys["ptys"][shell][1] if shell is not None else None
        return state

    def files(self, number):
        """The file checks of step `number` judged over the files now."""
        dest = os.path.join(self.dir, "files")
        unpack(self.ask("uc-files"), dest)
        out = subprocess.run(
            [os.path.join(self.here, "use-cases"), "judge", "--case", self.name, "--step",
             str(number), "--files", dest, "--start", os.path.join(self.dir, "start"),
             "--guest", os.path.join(self.here, "guest.devices"),
             "--devices", os.path.join(self.here, REPORTED)],
            capture_output=True, text=True)
        if out.returncode not in (0, 1):
            raise RuntimeError("use-cases judge: %s" % (out.stdout + out.stderr).strip())
        return judged(out.stdout.splitlines())

    def check(self, number, check):
        """Why `check` after step `number` (0 for the start) does not hold,
        or None, reading its fact again until it holds or the wait ends."""
        text = check["text"]
        kind = kind_of(text)
        if kind == "stand-in":
            self.log("%s: %s: %s" % (self.name, text, stand_in_only(text)))
            return None
        once = reads_once(text)
        if once:
            time.sleep(ABSENT_WAIT)
        deadline = time.time() + HOLD_TIMEOUT
        while True:
            if kind == "files":
                why = self.files(number).get(check["line"], "the judge did not judge it")
                if why is None and text == "nothing changed":
                    now = facts(self.log_text(), self.plan["head"])
                    if now != self.start_facts:
                        why = "a lookup changed the console: it was %s, it is %s" % (
                            self.start_facts, now)
            else:
                why = judge(text, self.state(text))
            if why is None or once or time.time() > deadline:
                return why
            time.sleep(0.5)

    def look(self, step):
        """Keeps the real screen after `step` as look-N.png, with what a
        person should see there in look-N.txt, for the maintainer's verdict
        (ADR-1516 D8). Neither passes nor fails the case."""
        stem = os.path.join(self.dir, "look-%d" % step["number"])
        try:
            img = wait_stable(self.vm, stem + ".ppm", settle=1.0, timeout=30)
            t3img.write_png(stem + ".png", img)
        except (RuntimeError, OSError) as e:
            self.log("%s: step %d's screen to look at: %s" % (self.name, step["number"], e))
            return
        with open(stem + ".txt", "w") as f:
            f.write("".join(text + "\n" for text in step["look_for"]))
        self.log("%s: step %d: look for %s, in %s" % (
            self.name, step["number"], "; ".join(step["look_for"]), rel(stem + ".png")))

    def evidence(self, step, check, why):
        """Keeps the evidence of the failure (ADR-1516 D7) in the case's
        folder, and returns the failure's report."""
        where = "the start" if step is None else "step %d %r" % (step["number"],
                                                                 step["sentence"])
        line = check["line"] if check else step["line"] if step else 0
        report = "%s:%d, %s%s: %s" % (
            self.name, line, ("at %s (%s), check %s" % (check["at"], where, check["text"]))
            if check else where, "", why)
        number = step["number"] if step else 0
        keys = keys_so_far(self.plan, number)
        with open(os.path.join(self.dir, "failure.txt"), "w") as f:
            f.write(report + "\n\nthe keys from the start:\n" + "".join(k + "\n" for k in keys))
        with open(os.path.join(self.dir, "screen.txt"), "w") as f:
            f.write(self.wait.get("screen", ""))
        with open(os.path.join(self.dir, "console.log"), "w") as f:
            f.write(self.log_text())
        for request, dest in (("uc-files", "files"), ("uc-evidence " + self.name, "session")):
            try:
                unpack(self.ask(request), os.path.join(self.dir, dest))
            except (RuntimeError, OSError) as e:
                self.log("%s: %s: %s" % (self.name, request, e))
        try:
            with open(os.path.join(self.dir, "ptys.txt"), "w") as f:
                f.write("".join(line + "\n" for line in self.vm.ask("ptys")))
            ppm = os.path.join(self.dir, "screen.ppm")
            t3img.write_png(os.path.join(self.dir, "screen.png"), self.vm.screendump(ppm))
        except (RuntimeError, OSError) as e:
            self.log("%s: the real screen: %s" % (self.name, e))
        return "%s; evidence in %s" % (report, rel(self.dir))


def first_case(vm, work, log):
    """Switches to VT 5, logs in there and starts the session's script, once
    for the run; once that failed, each case fails with its reason."""
    import t3_scenario
    if getattr(vm, "use_cases_ready", False):
        return
    if getattr(vm, "use_cases_failed", None):
        raise RuntimeError(vm.use_cases_failed)
    try:
        start_session(vm, work, log, t3_scenario)
    except (RuntimeError, OSError) as e:
        vm.use_cases_failed = str(e)
        raise
    vm.use_cases_ready = True


def start_session(vm, work, log, t3_scenario):
    since = t3_heads.serial_size(vm)
    vm.keys("ctrl", "alt", "f%d" % VT)
    vm.wait_serial("vt: using tty /dev/tty%d" % VT, timeout=60, since=since)
    vm.wait_serial(UNIT_READY, timeout=60, since=since)
    tmp = os.path.join(work, "wait.ppm")
    prompt = wait_stable(vm, tmp, settle=2.0, timeout=90, want=not_blank)
    t3_scenario.log_in(vm, tmp, prompt, log)
    vm.type("t3-use-cases\n")
    vm.wait_event("T3-USE-CASES ready", timeout=30)
    vm.use_cases_sizes = {head: first_size() for head in vm.vnc_heads}
    vm.use_cases_devices = guest_devices(vm.ask("uc-devices"))
    log("the guest's devices: %s" % "; ".join(vm.use_cases_devices))
    with open(os.path.join(work, "use-cases", REPORTED), "w") as f:
        f.write("".join(d + "\n" for d in vm.use_cases_devices))


def chosen(name, only=None):
    """Whether the case `name` plays in this run: the recorder's case alone
    while a demonstration video records; else every case, unless
    T3_USE_CASE names the start of the names of those that do, such as
    looks/create, as VTIUM_USE_CASE does for the stand-in runner."""
    if RECORDER is not None:
        return name == RECORDER.case
    only = os.environ.get("T3_USE_CASE", "") if only is None else only
    return name.startswith(only)


def not_played():
    """Why a case that chosen() leaves out is not played."""
    if RECORDER is not None:
        return "not played: the demonstration video plays only %s" % RECORDER.case
    return "not played: T3_USE_CASE names only the cases that begin with %s" % (
        os.environ["T3_USE_CASE"])


def run_case(name, v, vm, work, caps, errors, log):
    """Plays the case `name`, and gives its verdict to `caps` and `errors`
    under its id."""
    case = case_id(name)
    if not chosen(name):
        vm.skipped[case] = not_played()
        return
    unplanned = unplanned_why(work, name)
    if unplanned is not None and unplanned[0]:
        # the guest lacks a device the case names, which says nothing of
        # vtium: the case is skipped, and the variant's verdict stands on
        # the others
        vm.skipped[case] = "cannot run on this guest: %s" % unplanned[1]
        log("%s: skipped: %s" % (name, vm.skipped[case]))
        return
    try:
        first_case(vm, work, log)
        run = Run(vm, work, name, log)
    except (RuntimeError, OSError) as e:
        errors[case] = "the session could not start: %s" % e
        return
    why = None
    try:
        why = play_case(run, RECORDER)
    finally:
        try:
            run.ask("uc-end " + name)
        except (RuntimeError, OSError) as e:
            log("%s: uc-end: %s" % (name, e))
    if run.kept:
        log("%s: the case pressed k on the console to keep %d trial(s) of a saved "
            "configuration" % (name, run.kept))
    passes, said = verdict(run.plan["waits_for"], why)
    if RECORDER is not None:
        RECORDER.result = None if passes else said
    log("%s: %s" % (name, said or "passes"))
    if not passes:
        errors[case] = said
        return
    path = os.path.join(run.dir, "end.ppm")
    try:
        wait_stable(vm, path, settle=1.0, timeout=30)
    except RuntimeError as e:
        errors[case] = "passed, but the screen at its end did not settle: %s" % e
        return
    caps[case] = path


def play_case(run, recorder=None):
    """Plays `run`'s case to its end or its first mismatch; returns None, or
    the failure's report with where its evidence is. `recorder`, while a
    demonstration video records (t3_demo.Recorder), captures the screen from
    the checks at the start on, after each step, and stops when the case
    does."""
    try:
        return play_steps(run, recorder)
    finally:
        if recorder is not None:
            recorder.end(run)


def play_steps(run, recorder):
    try:
        run.machine()
    except (RuntimeError, OSError) as e:
        return run.evidence(None, None, "its machine: %s" % e)
    for check in run.plan["start"]:
        why = run.check(0, check)
        if why is not None:
            return run.evidence(None, check, why)
    if recorder is not None:
        recorder.begin(run)
    steps = run.plan["steps"]
    for n, step in enumerate(steps):
        try:
            run.play(step, steps[n + 1] if n + 1 < len(steps) else None)
        except (RuntimeError, OSError) as e:
            return run.evidence(step, None, str(e))
        for check in step["checks"]:
            why = run.check(step["number"], check)
            if why is not None:
                return run.evidence(step, check, why)
        if step["look_for"]:
            run.look(step)
        if recorder is not None:
            recorder.after_step(run, step)
    return None


CHECK_RUNS = {case: (lambda v, vm, work, caps, errors, log, name=name:
                     run_case(name, v, vm, work, caps, errors, log))
              for case, name in NAMES.items()}
