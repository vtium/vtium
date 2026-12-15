"""Tier 3 plays the test cases of vtium's test repository, tools/testcases/,
on its guest, and judges each one by tier 2's baseline of it.

Tier 2 draws each test case in each of its test configurations, and the
column TIER3 of tools/tier2/configurations.tsv names the tier 3 variants
whose font and cell each configuration draws (`configurations`). Such a
variant plays every test case that runs in its configuration: a test case
whose `configurations` field leaves that configuration out is skipped with
the field's reason (`selection`).

The guest cannot run the specimens tool, so the run lays the test cases out
on the host, as run views on the variant's grid (`layout`), and puts each
screen's bytes on the disc with a screen script that draws them (`disc`,
screens/testcases.inc). The shared test cases fill as few screens as the
grid holds, side by side, and each isolated test case has a screen of its
own, as a run view lays them out: from the grid's left edge, or with its
last column on the grid's last when it judges the right edge. The grid's
last row stays free for the shell's prompt. The driver draws each screen
after the variant's own screens and its VT switch, and captures it once it
has settled (`play`). A test case tier 3 cannot capture is skipped with its
reason (NOT_PLAYED).

Each test case's cells are cropped from its screen's capture
(t3img.compare_cells) and compared with tier 2's baseline of it in the
variant's configuration, under TOLERANCE (`evaluate`). Tier 2 draws each
test case on a grid as wide as the test case, where its first and last
columns are the grid's. An isolated test case on tier 3's wider grid can
reach both edges: a right-edge test case wraps characters to the grid's
first column, and a double-width line or a right-to-left paragraph from the
left edge sends characters to the grid's last. So an isolated test case's
whole rows are folded into the test case's width (t3img.fold) before the
comparison. A test case whose tier 2 baseline is unapproved is compared and
reported, and fails no run.

References:
- ADR-1503 D11: tier 3 runs the installed binary on DRM in its virtual
  machine and draws the fixture after a real boot; it keeps no image
  baseline of its own and compares its capture with tier 2's, within the
  declared tolerance; every test case runs in every test configuration
  unless it narrows them with a stated reason.
- ADR-1503 D10: an unapproved baseline is compared and reported, and fails
  no run.
"""

import json
import os
import re

import t3_pointer
import t3_showcase
import t3img
from t3_common import ROOT, RUNDIR, rel
from t3_qemu import wait_stable

TESTCASES = os.path.join(ROOT, "tools", "testcases")
CASES = os.path.join(TESTCASES, "cases")
BASELINES = os.path.join(TESTCASES, "baselines", "tier2")
UNAPPROVED_FILE = os.path.join(BASELINES, "unapproved.tsv")
CONFIGURATIONS_FILE = os.path.join(ROOT, "tools", "tier2", "configurations.tsv")

# A played test case's case in the report is PREFIX and its id, such as
# testcase:attributes/strike.
PREFIX = "testcase:"
# Screen N's script on the disc is SCREEN % N, and its bytes are
# DIRECTORY/N beside the screens.
SCREEN = "testcases-%d"
DIRECTORY = "testcases"
# The plan of a variant's screens, in its work directory: what `disc`
# laid out, which `play` draws and `evaluate` crops.
PLAN = "testcases.json"

# Seconds a screen of test cases may take to draw.
SCREEN_TIMEOUT = 60

# The tolerance every crop is compared under, in t3img.load_tol's form, or
# None for exact. It is exact: tier 2 draws each test case with vtium's own
# drawing code from the same font set (tier2's tier3-text, the fonts
# tools/tier3/guest/frits/tier3-text.vtfrit names), in the cell the variant's
# console draws in, so a pixel that differs is a difference to name, a
# font file of another version or a test case that draws otherwise on a
# larger grid, never a rounding to hide.
TOLERANCE = None


def configurations(path=CONFIGURATIONS_FILE):
    """{variant: tier 2's configuration} from the column TIER3 of tier 2's
    configurations.tsv: the configuration whose font and cell each variant
    draws."""
    out = {}
    with open(path) as f:
        for n, line in enumerate(f, 1):
            if not line.strip() or line.startswith("#"):
                continue
            fields = line.rstrip("\n").split("\t")
            if len(fields) != 6:
                raise ValueError("%s:%d: want 6 fields separated by tabs" % (rel(path), n))
            name, tier3 = fields[0], fields[5]
            for variant in (v.strip() for v in tier3.split(",")):
                if variant and variant != "-":
                    if variant in out:
                        raise ValueError("%s:%d: %s draws in both %s and %s"
                                         % (rel(path), n, variant, out[variant], name))
                    out[variant] = name
    return out


def configuration_of(variant):
    """Tier 2's configuration `variant` plays test cases in, or None for a
    variant that plays none."""
    return configurations().get(variant)


def testcases(cases=CASES):
    """Every test case of the repository, in the order cases.list gives,
    each a dict of its file's fields (t3_showcase.testcase) with its "id"
    and its size as "cols" and "rows"."""
    out = []
    with open(os.path.join(cases, "cases.list")) as f:
        ids = [line.strip() for line in f if line.strip() and not line.startswith("#")]
    for id in ids:
        fields = t3_showcase.testcase(id, cases)
        cols, _, rows = fields["size"].partition("x")
        out.append(dict(fields, id=id, cols=int(cols), rows=int(rows)))
    return out


def isolated(case):
    """Whether `case` runs alone: an isolated test case, or one that judges
    the grid's right edge, which the library counts as isolated too."""
    return bool(case.get("isolated") or case.get("right-edge"))


# The test cases tier 3 cannot judge, with why, each skipped in every
# variant. A test case narrows its configurations in its own file; this
# list holds only what tier 3's capture cannot do.
NOT_PLAYED = {
    "pictures/kitty-animation": (
        "its left square changes color every half second for as long as it shows, so its "
        "screen never settles, and which frame a capture catches depends on how fast the "
        "guest ran, which no baseline can fix"),
}


# Tier 3's own screens that test cases replace, each with the test cases
# that check what it checks. A variant that plays the test cases draws
# none of them (t3_scenario.PLAYING_SCREENS), and keeps no baseline of
# them. A screen joins this table only once each of its test cases has an
# approved tier 2 baseline in the configuration of every variant that
# drops it, which test_t3.py's RetiredScreensTest checks. Whether each
# test case also passes in those variants shows only in a run of tier 3.
REPLACED = {
    "sgr": ["color/sixteen", "color/backgrounds", "color/256", "color/24-bit",
            "attributes/each", "attributes/together"],
    "colour-forms": ["color/forms"],
    "underline-colour": ["attributes/underline-colors", "attributes/together"],
    "strike": ["attributes/strike", "attributes/each", "attributes/together"],
    "boxdraw": ["sprites/boxes", "sprites/blocks"],
    "blocks": ["sprites/blocks", "sprites/boxes", "sprites/legacy"],
    "mosaic": ["sprites/braille", "sprites/legacy"],
    "combining": ["text/combining"],
}


def selection(configuration, cases):
    """(the test cases of `cases` that run in `configuration`, {id: why}
    for each one skipped): a test case whose `configurations` field leaves
    the configuration out is skipped with its `configurations-reason`, and
    one that NOT_PLAYED names with the reason there."""
    played, skipped = [], {}
    for c in cases:
        named = [n.strip() for n in c.get("configurations", "").split(",") if n.strip()]
        if c["id"] in NOT_PLAYED:
            skipped[c["id"]] = "tier 3 does not play it: " + NOT_PLAYED[c["id"]]
        elif named and configuration not in named:
            skipped[c["id"]] = "runs only in %s: %s" % (", ".join(named),
                                                         c.get("configurations-reason", ""))
        else:
            played.append(c)
    return played, skipped


def baseline_of(configuration, id, root=BASELINES):
    """The path of tier 2's baseline of test case `id` in
    `configuration`."""
    return os.path.join(root, configuration, id + ".ppm")


def cell_of(configuration, cases, root=BASELINES):
    """The cell (width, height) tier 2 draws `configuration` in, from its
    baselines of `cases`: a baseline is its test case's cells, so its
    width over the case's columns is the cell's width. Raises when no
    baseline exists, or two give different cells."""
    cells = {}
    for c in cases:
        path = baseline_of(configuration, c["id"], root)
        if not os.path.exists(path):
            continue
        img = t3img.read(path)
        cell = (img.width // c["cols"], img.height // c["rows"])
        if (cell[0] * c["cols"], cell[1] * c["rows"]) != (img.width, img.height):
            raise ValueError("%s is %dx%d, no whole number of cells for %dx%d"
                             % (rel(path), img.width, img.height, c["cols"], c["rows"]))
        cells.setdefault(cell, c["id"])
    if not cells:
        raise ValueError("tier 2 has no baseline in %s" % configuration)
    if len(cells) > 1:
        raise ValueError("tier 2's baselines in %s draw in several cells: %s" % (
            configuration, ", ".join("%dx%d (%s)" % (w, h, id) for (w, h), id in cells.items())))
    return next(iter(cells))


# A test case's title on a run view's screen: the cursor moved to its
# cell, the title's color, the title, then SGR 0 (tools/specimens/src/card.rs,
# `titled`). Its fixture starts on the row below, in the same column.
TITLE = r"\x1b\[(\d+);(\d+)H\x1b\[[0-9;]*m%s\x1b\[m"


def placed(data, cases):
    """{id: [column, row, columns, rows]} of each of `cases` on a run
    view's screen whose bytes are `data`: its fixture's first cell, from 0
    at the grid's top left, and its size in cells, read from where the
    screen writes its title. Raises when a title is not there once."""
    out = {}
    for c in cases:
        found = re.findall((TITLE % re.escape(c["title"])).encode(), data)
        if len(found) != 1:
            raise ValueError("the run view writes the title of %s %d times"
                             % (c["id"], len(found)))
        row, col = (int(v) for v in found[0])
        out[c["id"]] = [col - 1, row, c["cols"], c["rows"]]
    return out


# What specimens run-view says when the test cases named need more than one
# screen on the grid.
MORE = re.compile(r"take \d+ run views")


def layout(cols, rows, cases, run_view=t3_showcase.specimens_run_view):
    """The screens that show `cases` on a grid of `cols` by `rows`, each
    {"ids": [...], "bytes": the run view's bytes, "placed": placed()}. The
    shared test cases fill each screen in their order until the next one
    would need another, and each isolated test case has a screen of its
    own, as `specimens run-view` lays them out. The grid's last row stays
    free for the shell's prompt. A test case that judges the grid's right
    edge must end on the grid's last column, as tier 2's grid of the test
    case's own width has it, and a run view that puts it elsewhere is
    refused."""
    room = rows - 1
    screens = []

    def add(ids, data):
        picked = [c for c in cases if c["id"] in ids]
        where = placed(data, picked)
        for c in picked:
            if c.get("right-edge") and where[c["id"]][0] + c["cols"] != cols:
                raise ValueError("the run view puts %s, which judges the right edge, at column "
                                 "%d, so its last column is not the grid's %d"
                                 % (c["id"], where[c["id"]][0] + 1, cols))
        screens.append({"ids": list(ids), "bytes": data, "placed": where})

    current, data = [], None
    for c in cases:
        if isolated(c):
            continue
        try:
            more = run_view(cols, room, current + [c["id"]])
        except RuntimeError as e:
            if not current or not MORE.search(str(e)):
                raise
            add(current, data)
            current, data = [c["id"]], run_view(cols, room, [c["id"]])
        else:
            current, data = current + [c["id"]], more
    if current:
        add(current, data)
    for c in cases:
        if isolated(c):
            add([c["id"]], run_view(cols, room, [c["id"]]))
    return screens


def script(n, grid, ids):
    """The text of screen `n`'s script on the disc: it draws the screen's
    bytes on a terminal of `grid`, (columns, rows), through
    screens/testcases.inc."""
    return ("#!/bin/bash\n"
            "# Screen %d of the test cases of vtium's test repository that tier 3\n"
            "# plays (tools/tier3/t3_testcases.py), laid out for %dx%d cells: %s.\n"
            '. "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")/testcases.inc"\n'
            "testcases %dx%d %d\n" % (n, grid[0], grid[1], " ".join(ids), grid[0], grid[1], n))


def disc(variant, screens, work, display, smooth, run_view=t3_showcase.specimens_run_view,
         cases=None, root=BASELINES):
    """Lay out the test cases `variant` plays on its grid and write each
    screen onto the disc's `screens` directory: its script SCREEN % N and
    its bytes in DIRECTORY/N. The plan goes into `work`/PLAN for `play` and
    `evaluate`, and is returned. `display` is the variant's (width,
    height), and `smooth` whether its console scrolls smoothly, which moves
    the grid (t3_pointer.origin)."""
    configuration = configuration_of(variant)
    played, skipped = selection(configuration, testcases() if cases is None else cases)
    cell = cell_of(configuration, played, root)
    grid = (display[0] // cell[0], display[1] // cell[1])
    os.makedirs(os.path.join(screens, DIRECTORY), exist_ok=True)
    plan = {"configuration": configuration, "cell": list(cell), "grid": list(grid),
            "origin": list(t3_pointer.origin(display, cell, smooth)), "skipped": skipped,
            "screens": []}
    for n, screen in enumerate(layout(grid[0], grid[1], played, run_view), 1):
        name = SCREEN % n
        with open(os.path.join(screens, DIRECTORY, str(n)), "wb") as f:
            f.write(screen["bytes"])
        with open(os.path.join(screens, name + ".sh"), "w") as f:
            f.write(script(n, grid, screen["ids"]))
        plan["screens"].append({"name": name, "placed": screen["placed"]})
    with open(os.path.join(work, PLAN), "w") as f:
        json.dump(plan, f, indent=1)
    return plan


def load_plan(work):
    """The plan `disc` wrote into `work`, or None when it wrote none."""
    try:
        with open(os.path.join(work, PLAN)) as f:
            return json.load(f)
    except FileNotFoundError:
        return None


def faults(events, name):
    """Why screen `name` drew no test case, from what its script reported
    on the event port (screens/testcases.inc), or None."""
    for e in events:
        fields = e.split()
        if len(fields) >= 2 and fields[1] == name:
            if fields[0] == "T3-TESTCASE-GRID":
                return ("the screen is laid out for %s cells, and the terminal has %s"
                        % (fields[2], fields[3]))
            if fields[0] == "T3-NO-TESTCASES":
                return "the screen's bytes are not on the disc"
    return None


def play(vm, work, caps, errors, log, phase):
    """Draw each screen of the plan in `work` and capture it once it has
    settled and differs from the screen before, which fills `caps` with
    the capture of each test case on it. A screen that cannot be drawn or
    never settles gives each of its test cases the reason in `errors`, and
    the screens after it still run."""
    plan = load_plan(work)
    last = wait_stable(vm, os.path.join(work, "wait.ppm"))
    for screen in plan["screens"]:
        name, ids = screen["name"], list(screen["placed"])
        path = os.path.join(work, name + ".ppm")
        try:
            vm.type("t3 %s\n" % name)
            vm.wait_event("T3-DONE %s" % name, timeout=SCREEN_TIMEOUT)
            with open(vm.events, "rb") as f:
                why = faults(f.read().decode(errors="replace").splitlines(), name)
            last = wait_stable(vm, path, want=lambda img, prev=last: img.data != prev.data)
        except RuntimeError as e:
            why = str(e)
        for id in ids:
            if why:
                errors[PREFIX + id] = why
            else:
                caps[PREFIX + id] = path
        log("%s: %s" % (name, why or "%d test cases captured" % len(ids)))
        phase(name)


def read_unapproved(path=UNAPPROVED_FILE):
    """Tier 2's unapproved.tsv of the test cases' baselines, as
    {"CONFIGURATION/ID": why}."""
    out = {}
    with open(path) as f:
        for line in f:
            if line.strip() and not line.startswith("#"):
                name, _, why = line.rstrip("\n").partition("\t")
                out[name] = why
    return out


def entry(variant, case, configuration, root):
    """The report entry of test case `case` before it is judged."""
    caption = "%s. Correct: %s" % (case["title"], case["expected"])
    return {"name": "%s/%s%s" % (variant, PREFIX, case["id"]), "description": caption,
            "wrong": case["fail"], "covers": case["covers"], "text": None,
            "configuration": configuration,
            "baseline": rel(baseline_of(configuration, case["id"], root)),
            "actual": None, "diff": None, "screen": None, "tolerance": TOLERANCE,
            "thumb_actual": None, "thumb_baseline": None, "thumb_diff": None,
            "stats": {"pixels": 0, "bbox": [], "max_delta": 0}}


def evaluate(variant, caps, meta, work=None, root=BASELINES, unapproved=None, cases=None):
    """The report entries of the test cases `variant` plays, in the order
    of cases.list: each played test case's crop judged by tier 2's
    baseline under TOLERANCE, unapproved when tier 2's unapproved.tsv lists
    that baseline, and each skipped one with its reason. A case fails with
    its error when it has no capture, and every case fails when the
    console drew in a cell other than tier 2's."""
    work = work or os.path.join(RUNDIR, variant)
    configuration = configuration_of(variant)
    unapproved = read_unapproved() if unapproved is None else unapproved
    played, skipped = selection(configuration, testcases() if cases is None else cases)
    plan = load_plan(work)
    where = {}
    for screen in (plan or {}).get("screens", []):
        where.update(screen["placed"])
    cell = meta.get("cell")
    wrong_cell = None
    if plan and cell and list(cell) != plan["cell"]:
        wrong_cell = ("the console drew in a %dx%d cell, and tier 2's configuration %s in %dx%d"
                      % (cell[0], cell[1], configuration, plan["cell"][0], plan["cell"][1]))
    images, out = {}, []
    for case in played + [c for c in (testcases() if cases is None else cases)
                          if c["id"] in skipped]:
        id, e = case["id"], entry(variant, case, configuration, root)
        out.append(e)
        if id in skipped:
            e["status"], e["note"] = "skip", skipped[id]
            continue
        name = PREFIX + id
        baseline = baseline_of(configuration, id, root)
        path = caps.get(name)
        if path is None or wrong_cell:
            e["status"] = "fail"
            e["error"] = (wrong_cell or meta.get("errors", {}).get(name) or meta.get("error")
                          or "no capture")
            continue
        if not os.path.exists(baseline):
            e["status"] = "missing"
            e["note"] = "tier 2 has no baseline of it in %s; make tier2-record draws it" % (
                configuration)
            continue
        if path not in images:
            images[path] = t3img.read(path)
        e["screen"], e["cells"] = rel(path), where[id]
        stem = os.path.join(work, "testcases", id)
        os.makedirs(os.path.dirname(stem), exist_ok=True)
        gimg = t3img.read(baseline)
        try:
            stats, diff, crop = t3img.compare_cells(images[path], gimg, plan["cell"],
                                                    plan["origin"], plan["grid"], where[id],
                                                    TOLERANCE, isolated(case))
        except ValueError as err:
            e["status"], e["error"] = "fail", str(err)
            continue
        if "faults" in stats:
            e["error"] = "; ".join(stats.pop("faults"))
        t3img.write_png(stem + ".png", crop)
        e["actual"] = rel(stem + ".png")
        e["thumb_actual"] = e["actual"]
        t3img.write_png(stem + ".baseline.png", gimg)
        e["thumb_baseline"] = rel(stem + ".baseline.png")
        if diff is not None:
            t3img.write_png(stem + ".diff.png", diff)
            e["diff"] = e["thumb_diff"] = rel(stem + ".diff.png")
        e["status"] = stats.pop("status")
        e["stats"] = stats
        if "%s/%s" % (configuration, id) in unapproved:
            e["note"] = ("unapproved: tier 2's baseline is not yet approved, so not judged; "
                         "judged, it would be %s" % e["status"])
            e["status"] = "unapproved"
        error = meta.get("errors", {}).get(name)
        if error:
            e["status"], e["error"] = "fail", error
    return out
