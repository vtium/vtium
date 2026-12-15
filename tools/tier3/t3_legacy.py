"""Tier 3's proof of the Symbols for Legacy Computing (vtium/vtium#521).

https://arewelegacycomputingyet.com/ counts the characters of Unicode's
Symbols for Legacy Computing (U+1FB00-U+1FBFF) and its Supplement
(U+1CC00-U+1CEBF) that a terminal still shows with a text font that lacks
them. The variant VARIANT draws them on an ordinary look: vtium's built-in
look `default`, in a console built with the full package's features, at a
cell 24 pixels high, where Cullet Mono draws the text (ADR-1204 D16).
Cullet Mono holds the ten segmented digits, U+1FBF0 to U+1FBF9, and none
of the other characters, so vtium's sprites and the look's layers, GNU
Unifont last, draw the rest.

The variant draws two screens, each judged by its baseline:

- CHART, a grid of every character of both blocks that Unicode 18.0
  assigns, 64 to a row, each row labelled with its range of codepoints,
  then U+1FB93, which Unicode leaves unassigned and the site counts, and
  U+10FFFD, which no font of the look holds, so that the screen shows
  vtium's missing glyph in the same cell.
- RECTANGLE, rectangles with holes built from box drawing, block and
  mosaic pieces, whose rows and columns must meet with no gap between
  cells.

The check CASE then reads CHART's capture cell by cell. vtium logs nothing
for a character that no source holds: the cell shows the missing glyph, a
hollow box (vtium-font's README, "A character the face lacks"). So the
check compares each character's cell with the cell of U+10FFFD, and each
must differ from it and hold ink. Each character the sprites cover
(crates/vtium-font/src/sprite/spans.rs) must be drawn by something other
than Unifont. Each part of a picture split across cells, the characters
whose fit is `stretch` by default (crates/vtium-font/src/spacing.rs), must
be Unifont's glyph stretched to its cell: each pixel of the cell takes the
glyph's pixel under its centre. Each segmented digit must be drawn by Cullet Mono: other ink
than Unifont's glyph, inside the rows of the ASCII eight that Cullet Mono
draws on the chart, with the segmented eight on exactly those rows, so the
digits sit on the figures' baseline with their height. Each other
character must be Unifont's glyph, read from the run's install tree, at a
whole factor. The check writes which source drew each character to
SOURCES in the variant's run directory.

The generator writes both screens' scripts. CHART's characters come from
Unicode's UnicodeData.txt (UCD_VERSION, checked against UCD_SHA256, the pin
crates/vtium-term/gen-unicode holds), so no list of characters is typed by
hand:

    python3 tools/tier3/t3_legacy.py PATH/TO/UnicodeData.txt

References:
- Unicode 18.0's code charts, https://www.unicode.org/charts/PDF/U1FB00.pdf
  and https://www.unicode.org/charts/PDF/U1CC00.pdf: the pieces the
  rectangles are built from.
- ADR-1204 D16: the look default, its chain and its layers, Unifont last.
- ADR-1204 D5: the unifont layer, which leaves the private-use areas out.
- ADR-1209 D4: the segmented digits, drawn by Cullet Mono on the figures'
  baseline.
- ADR-1209 D5 and D6: the parts of a split picture, which the font draws
  stretched to their cells, and the check that reads them as Unifont
  scaled to the cell.
"""

import hashlib
import io
import json
import os
import re
import sys
import tarfile

import t3_fonts
import t3img
from t3_common import GUEST, ROOT

VARIANT = "legacy-computing"
CHART = "legacy-chart"
RECTANGLE = "legacy-rectangle"
SCREENS = [CHART, RECTANGLE]
CASE = "legacy-sources"
CONF = "vtium-legacy-computing.conf"
# Where the check writes the source of each character, in the variant's
# run directory.
SOURCES = "legacy-sources.json"

UCD_VERSION = "18.0.0"
UCD_SHA256 = "0736451de439ae7baf1425136617da495e09ee5afbe6e394374db7009ea08950"
# (name, first, last, chart) of each block.
BLOCKS = (
    ("Symbols for Legacy Computing", 0x1FB00, 0x1FBFF,
     "https://www.unicode.org/charts/PDF/U1FB00.pdf"),
    ("Symbols for Legacy Computing Supplement", 0x1CC00, 0x1CEBF,
     "https://www.unicode.org/charts/PDF/U1CC00.pdf"),
)
# Unassigned in Unicode, counted by the site as one of its 946 characters.
SITE_UNASSIGNED = 0x1FB93
SITE_COUNT = 946
# The segmented digits, which the look's text font Cullet Mono draws, and
# the figure they must sit beside: the eight, which lights every segment
# of a seven-segment digit, as the segmented eight does.
TEXT_FONT = "Cullet Mono"
# The source of a part of a split picture that Unifont draws stretched to
# its cell.
STRETCHED = "Unifont stretched"
SEGMENTED = range(0x1FBF0, 0x1FBFA)
SEGMENTED_EIGHT = 0x1FBF8
FIGURE = "8"
# A codepoint no font of the look holds: plane 16's private use, which the
# unifont layer leaves out and no other source covers. Its cell shows
# vtium's missing glyph.
MISSING = 0x10FFFD

# The display and the cell the variant draws in: Cullet Mono at 24 pixels,
# 0.46 times as wide as high (ADR-1204 D16), at display-dpi=72.
DISPLAY = (1366, 768)
SIZE = 24
CELL = (11, 24)
COLUMNS = DISPLAY[0] // CELL[0]
# A row's label, "1FB00-1FB3F ", and a space after each group of GROUP.
LABEL = 12
GROUP = 16

SPANS = os.path.join(ROOT, "crates", "vtium-font", "src", "sprite", "spans.rs")
# The file whose STRETCH_DEFAULT lists the characters that stretch to their
# cells when a font set gives them no fit.
SPACING = os.path.join(ROOT, "crates", "vtium-font", "src", "spacing.rs")
STRETCH_TABLE = "STRETCH_DEFAULT"
SCRIPTS = {name: os.path.join(GUEST, "screens", name + ".sh") for name in SCREENS}


def in_blocks(cp):
    return any(first <= cp <= last for _, first, last, _ in BLOCKS)


# --- the chart --------------------------------------------------------------

def assigned(lines):
    """The codepoints of BLOCKS that UnicodeData.txt's `lines` assign, in
    order. A range given as <..., First> and <..., Last> counts whole."""
    out, first = [], None
    for line in lines:
        fields = line.rstrip("\n").split(";")
        if len(fields) < 3:
            continue
        cp, name = int(fields[0], 16), fields[1]
        if name.endswith(", First>"):
            first = cp
            continue
        span = range(first, cp + 1) if name.endswith(", Last>") and first is not None else [cp]
        first = None
        out += [c for c in span if in_blocks(c)]
    return sorted(out)


def read_ucd(path):
    """The lines of UnicodeData.txt at `path`, refused unless its SHA-256 is
    UCD_SHA256."""
    with open(path, "rb") as f:
        data = f.read()
    digest = hashlib.sha256(data).hexdigest()
    if digest != UCD_SHA256:
        raise SystemExit("%s: SHA-256 %s, not Unicode %s's UnicodeData.txt (%s)"
                         % (path, digest, UCD_VERSION, UCD_SHA256))
    return data.decode("utf-8").splitlines()


def per_row(columns):
    """How many characters a row of the chart holds in `columns` columns:
    the most of 64, 32 and 16 whose row fits."""
    for n in (64, 32, 16):
        if LABEL + n + n // GROUP - 1 <= columns:
            return n
    raise ValueError("%d columns hold no row of 16" % columns)


def slot_column(i):
    """The column of the character `i` places into its row."""
    return LABEL + i + i // GROUP


def chart_lines(codepoints, columns=COLUMNS):
    """The chart's lines: each block's title, a header of offsets, and a
    row for each run of `per_row` codepoints that holds an assigned one,
    its slots blank where `codepoints` lacks one; then SITE_UNASSIGNED and
    MISSING, each with what it is."""
    n = per_row(columns)
    held = set(codepoints)
    out = []
    for name, first, last, _ in BLOCKS:
        count = sum(1 for c in held if first <= c <= last)
        out.append("%s, U+%04X-U+%04X: %d assigned in Unicode %s"
                   % (name, first, last, count, UCD_VERSION.rsplit(".", 1)[0]))
        head = [" "] * slot_column(n - 1)
        for g in range(0, n, GROUP):
            text = "+%02X" % g
            col = slot_column(g)
            head[col:col + len(text)] = text
        out.append("".join(head).rstrip())
        for base in range(first, last + 1, n):
            row = [c for c in range(base, base + n) if c in held]
            if not row:
                continue
            cells = [" "] * (slot_column(n - 1) + 1)
            for c in row:
                cells[slot_column(c - base)] = chr(c)
            label = "%04X-%04X" % (base, base + n - 1)
            out.append(label.ljust(LABEL) + "".join(cells[LABEL:]).rstrip())
        out.append("")
    out.append("U+%04X, which Unicode leaves unassigned and the site counts: %s"
               % (SITE_UNASSIGNED, chr(SITE_UNASSIGNED)))
    out.append("U+%04X, which no font of the look holds, as vtium's missing glyph: %s"
               % (MISSING, chr(MISSING)))
    return out


def figure_place(lines):
    """(column, row) of the first FIGURE on the screen whose rows are
    `lines`, in the text the look's text font draws: a block's title or a
    row's label."""
    for row, line in enumerate(lines):
        col = line.find(FIGURE)
        if col >= 0:
            return (col, row)
    raise ValueError("the screen shows no %s" % FIGURE)


def positions(lines):
    """{codepoint: (column, row)} of each character of BLOCKS and MISSING
    on the screen whose rows are `lines`. Every character of the chart
    takes one cell."""
    out = {}
    for row, line in enumerate(lines):
        for col, c in enumerate(line):
            if in_blocks(ord(c)) or ord(c) == MISSING:
                out[ord(c)] = (col, row)
    return out


# --- the rectangles ---------------------------------------------------------

# A rectangle with holes, as (width, height) in sub-cells and its holes as
# (x0, y0, x1, y1), end-exclusive. Its outline is one sub-cell thick and its
# bars two, and the holes start on odd sub-cells, so every edge meets
# across a cell boundary somewhere.
SHAPE = ((24, 12), [(1, 1, 7, 5), (9, 1, 15, 5), (17, 1, 23, 5), (1, 7, 11, 11),
                    (13, 7, 23, 11)])
# Block Elements' quadrants by their bits: 1 upper left, 2 upper right, 4
# lower left, 8 lower right.
QUADRANTS = {1: 0x2598, 2: 0x259D, 3: 0x2580, 4: 0x2596, 5: 0x258C, 6: 0x259E, 7: 0x259B,
             8: 0x2597, 9: 0x259A, 10: 0x2590, 11: 0x259C, 12: 0x2584, 13: 0x2599,
             14: 0x259F, 15: 0x2588}


def filled(shape):
    """The set of filled sub-cells (x, y) of `shape`."""
    (w, h), holes = shape
    return {(x, y) for x in range(w) for y in range(h)
            if not any(x0 <= x < x1 and y0 <= y < y1 for x0, y0, x1, y1 in holes)}


def mosaic(shape, cols, rows, char):
    """The lines that draw `shape` with cells of `cols` by `rows` sub-cells
    each, the sub-cells numbered from 1 across then down, as Unicode
    numbers sextants and quadrants; `char` gives the character for a
    cell's bits (bit k-1 for sub-cell k), None for a blank cell."""
    (w, h), _ = shape
    on = filled(shape)
    out = []
    for cy in range(h // rows):
        line = ""
        for cx in range(w // cols):
            bits = sum(1 << (j * cols + i) for j in range(rows) for i in range(cols)
                       if (cx * cols + i, cy * rows + j) in on)
            c = char(bits) if bits else None
            line += chr(c) if c else " "
        out.append(line)
    return out


def sextant(bits):
    """Unicode's sextant for `bits`: U+1FB00 on, leaving out the three
    Block Elements holds, the left half, the right half and the full
    block."""
    special = {21: 0x258C, 42: 0x2590, 63: 0x2588}
    if bits in special:
        return special[bits]
    return 0x1FB00 + bits - 1 - (bits > 21) - (bits > 42)


def rectangle_panels():
    """[(label, lines)] of each band of panels: a band of six, a band of
    seven that ends in the half circles and ellipses, then the segmented
    digits, the large type pieces, the schematic symbols, the Supplement's
    box drawings on the cell's edges and the pictures."""
    shape = SHAPE
    eighths = [chr(0x1FB7D) + "▔" * 4 + chr(0x1FB7E),
               "▏    ▕", "▏    ▕",
               chr(0x1FB7C) + "▁" * 4 + chr(0x1FB7F)]
    diamond = [(chr(0x1FBA3) + chr(0x1FBA2)) * 3, (chr(0x1FBA1) + chr(0x1FBA0)) * 3]
    box = ["┌───┬───┐",
           "│   │   │",
           "├───┼───┤",
           "│   │   │",
           "└───┴───┘"]
    corners = [(chr(0x1CE16) + chr(0x1CE18)) * 2, "││" * 2, "││" * 2,
               (chr(0x1CE17) + chr(0x1CE19)) * 2]
    diagonals = [chr(0x1CE09) + "  " + chr(0x1CC20) + "    " + chr(0x1CC1F),
                 chr(0x1CE0A) + "   " + chr(0x1CC20) + "  " + chr(0x1CC1F),
                 chr(0x1CE09) + "    " + chr(0x1CC20) + chr(0x1CC1F),
                 chr(0x1CE0A)]
    twelfths = ["".join(chr(0x1CC30 + 4 * r + c) for c in range(4)) for r in range(4)]
    first = [("quadrants", mosaic(shape, 2, 2, QUADRANTS.get)),
             ("separated", mosaic(shape, 2, 2, lambda b: 0x1CC20 + b)),
             ("box drawing", box),
             ("eighths", eighths),
             ("diagonals", diamond),
             ("fills", fills())]
    second = [("sextants", mosaic(shape, 2, 3, sextant)),
              ("separated", mosaic(shape, 2, 3, lambda b: 0x1CE50 + b)),
              ("U+1CE16-19", corners),
              ("double diagonals", diagonals),
              ("twelfths", twelfths),
              ("sixteenths", sixteenths()),
              ("halves", halves())]
    third = [("segmented digits", [digits()]),
             ("large type", large_type()),
             ("schematic", schematic()),
             ("U+1CC1B-1E", edge_boxes()),
             ("pictures", pictures())]
    return [first, second, third]


def digits():
    """The ASCII digits 0-9, then the segmented digits U+1FBF0-U+1FBF9 beside
    them, so each stands on the same baseline as the digit it stands for."""
    return "0123456789 " + "".join(chr(0x1FBF0 + d) for d in range(10))


def pictures():
    """Three pictures that Unicode splits across cells, two blank columns
    apart, each part in the cell its name gives it: a robot of two cells,
    U+1CC5B TOP HALF FORWARD-FACING ROBOT over U+1CC5E BOTTOM HALF
    FORWARD-FACING ROBOT; a running man, U+1FBB2 LEFT HALF RUNNING MAN
    beside U+1FBB3 RIGHT HALF RUNNING MAN; and a face of four quadrants,
    U+1CCA6 UPPER LEFT and U+1CCA7 UPPER RIGHT QUADRANT FACE WITH OPEN EYES
    over U+1CCAA LOWER LEFT and U+1CCAB LOWER RIGHT QUADRANT SMILING FACE."""
    return [chr(0x1CC5B) + "  " + chr(0x1FBB2) + chr(0x1FBB3) + "  " + chr(0x1CCA6) + chr(0x1CCA7),
            chr(0x1CC5E) + "      " + chr(0x1CCAA) + chr(0x1CCAB)]


# The large type pieces of Unicode 18.0's UnicodeData.txt that each letter
# of LARGE_TYPE is built from, row by row, a space for a blank cell: each
# piece's strokes meet its neighbours' at the cell edges (ADR-1209 D3).
LARGE_TYPE = {
    "V": [[0x1CE1C, None, 0x1CE1C],      # UPPER TERMINAL
          [0x1CE29, None, 0x1CE29],      # STEM
          [0x1CE2B, 0x1CE41, 0x1CE3B]],  # DIAGONAL UPPER RIGHT, VERTEX OF V, DIAGONAL UPPER LEFT
    "T": [[0x1CE1E, 0x1CE20, 0x1CE25],   # LEFT ARM, CROSSBAR WITH LOWER STEM, RIGHT ARM
          [None, 0x1CE29, None],
          [None, 0x1CE3C, None]],        # LOWER TERMINAL
    "I": [[0x1CE1C], [0x1CE29], [0x1CE3C]],
    "U": [[0x1CE1C, 0x1CE1C],
          [0x1CE29, 0x1CE29],
          [0x1CE3E, 0x1CE43]],           # LOWER LEFT ARC, LOWER RIGHT ARC
    "M": [[0x1CE1D, 0x1CE21, 0x1CE26],   # UPPER LEFT CROTCH, UPPER HALF VERTEX OF M, UPPER RIGHT CROTCH
          [0x1CE29, 0x1CE30, 0x1CE29],   # LOWER HALF VERTEX OF M
          [0x1CE3C, None, 0x1CE3C]],
}


def large_type(word="VTIUM"):
    """The lines that spell `word` in LARGE_TYPE's pieces, three rows tall,
    a blank column between letters."""
    rows = []
    for r in range(3):
        rows.append(" ".join("".join(chr(c) if c else " " for c in LARGE_TYPE[letter][r])
                             for letter in word))
    return rows


def schematic():
    """A loop of box drawing wired through schematic symbols: two
    horizontal resistor segments, U+1CC09, in its top, a vertical one,
    U+1CC0A, in its right side, and the three thirds of an inductor,
    U+1CC0B-U+1CC0D, in its bottom."""
    return ["┌─" + chr(0x1CC09) * 2 + "─┐",
            "│    " + chr(0x1CC0A),
            "└" + "".join(chr(c) for c in range(0x1CC0B, 0x1CC0E)) + "─┘"]


def edge_boxes():
    """Two pairs of U+2500 wires that step to the cell's top and bottom
    edges through U+1CC1B and U+1CC1D, and U+1CC1C and U+1CC1E, then join
    U+2502 through U+1CE18 and U+1CE19, the Supplement's box drawings on
    the cell's edges meeting U+2500's and U+2502's lines."""
    return ["──" + chr(0x1CC1B) + chr(0x1CC1D) + chr(0x1CE18),
            "    │",
            "──" + chr(0x1CC1C) + chr(0x1CC1E) + chr(0x1CE19)]


def halves():
    """The half circles and half ellipses of the Supplement, each completed
    across cells: down the first column U+1FBE2 BOTTOM JUSTIFIED UPPER
    HALF WHITE CIRCLE, two U+1CE01 LOWER HALF AND UPPER HALF WHITE CIRCLE
    and U+1FBE0 TOP JUSTIFIED LOWER HALF WHITE CIRCLE, three circles one
    over another; across the first row U+1FBE1 RIGHT JUSTIFIED LEFT HALF
    WHITE CIRCLE, two U+1CE00 RIGHT HALF AND LEFT HALF WHITE CIRCLE and
    U+1FBE3 LEFT JUSTIFIED RIGHT HALF WHITE CIRCLE, three circles side by
    side; and in the third row U+1CE0B LEFT HALF WHITE ELLIPSE beside
    U+1CE0C RIGHT HALF WHITE ELLIPSE, one ellipse across two cells."""
    down = [chr(0x1FBE2), chr(0x1CE01), chr(0x1CE01), chr(0x1FBE0)]
    across = chr(0x1FBE1) + chr(0x1CE00) * 2 + chr(0x1FBE3)
    ellipse = chr(0x1CE0B) + chr(0x1CE0C)
    return [down[0] + " " + across, down[1], down[2] + " " + ellipse, down[3]]


def sixteenths():
    """The one sixteenth blocks, U+1CE90-U+1CE9F, in a square of 4 by 4
    cells, each in the cell of its own place in a cell's 4x4 grid: Unicode
    numbers them across then down that grid, so together they cover each
    place of it once."""
    return ["".join(chr(0x1CE90 + 4 * r + c) for c in range(4)) for r in range(4)]


# How many cells across and down each fill's field takes.
FILL = (4, 2)


def fills():
    """The fills, U+1CC40-U+1CC47, each a field of FILL cells, four fields
    to a row and a blank column and row between them, in Unicode's order."""
    w, h = FILL
    out = []
    for first in (0x1CC40, 0x1CC44):
        if out:
            out.append("")
        out += [" ".join(chr(c) * w for c in range(first, first + 4))] * h
    return out


def rectangle_lines(bands=None):
    """The rectangle screen's lines: a title, then each band of panels side
    by side, each under its label, three columns apart; `bands` stands in
    for rectangle_panels()."""
    out = ["Rectangles with holes: every row and column of pieces must meet, with no gap "
           "between cells", ""]
    for band in rectangle_panels() if bands is None else bands:
        widths = [max(len(label), max(len(line) for line in lines)) + 3
                  for label, lines in band]
        height = max(len(lines) for _, lines in band)
        out.append("".join(label.ljust(w) for (label, _), w in zip(band, widths)).rstrip())
        for r in range(height):
            out.append("".join((lines[r] if r < len(lines) else "").ljust(w)
                               for (_, lines), w in zip(band, widths)).rstrip())
        out.append("")
    return out[:-1]


# --- the scripts ------------------------------------------------------------

CHART_HEAD = """\
# covers: text.sprites
# Every character of Unicode's Symbols for Legacy Computing (U+1FB00-U+1FBFF)
# and its Supplement (U+1CC00-U+1CEBF) that Unicode 18.0 assigns, 64 to a
# row, each row labelled with its codepoints, then U+1FB93, which Unicode
# leaves unassigned and arewelegacycomputingyet.com counts, and U+10FFFD,
# which no font holds, drawn as vtium's missing glyph. The look default
# draws its text in Cullet Mono, which holds the segmented digits and none
# of the rest: vtium's sprites draw the sextants, octants and block shapes,
# and the unifont layer the rest (vtium/vtium#521).
# look-for: a glyph in every slot of each labelled row, none of them the
# look-for: hollow box that the last line shows; sextants, octants and the
# look-for: block shapes filling their cells.
# wrong-looks-like: a hollow box like the last line's, or an empty slot in a
# wrong-looks-like: row where Unicode assigns a character.
"""

RECTANGLE_HEAD = """\
# covers: text.sprites, ADR-1209 D5
# Rectangles with holes built from box drawing, block and mosaic pieces, each
# under its label: one shape drawn in quadrants, separated quadrants, sextants
# and separated sextants; a box drawing grid; a frame of one eighth blocks;
# diamonds of light diagonals; the Supplement's eight fills, each a field of 4
# by 2 cells; boxes of the Supplement's corners U+1CE16-U+1CE19 with light
# verticals; the Supplement's double diagonals; a ring of twelfth circles
# round a circle of quarters; the sixteen one sixteenth blocks in a square of
# 4 by 4 cells, each in the cell of its own place in a cell's 4x4 grid; and
# the Supplement's half circles and half ellipses with U+1FBE0 to U+1FBE3,
# three circles one over another, three side by side and an ellipse across two
# cells; then the ASCII digits 0-9 and beside them the segmented digits
# U+1FBF0-U+1FBF9; the word VTIUM in the Supplement's large type pieces, each
# letter three rows tall; a loop of box drawing wired through two horizontal
# resistor segments U+1CC09, a vertical one U+1CC0A and an inductor's three
# thirds U+1CC0B-U+1CC0D; two pairs of U+2500 wires that step to the cells'
# top and bottom edges through U+1CC1B-U+1CC1E and join a U+2502 through
# U+1CE18 and U+1CE19; and three pictures that Unicode splits across cells,
# each part in the cell its name gives it: a forward-facing robot, its top
# half U+1CC5B over its bottom half U+1CC5E, a running man, his left half
# U+1FBB2 beside his right half U+1FBB3, and a face of four quadrants, the
# open eyes U+1CCA6 and U+1CCA7 over the smile U+1CCAA and U+1CCAB
# (vtium/vtium#521).
# vtium's sprites draw the quadrants and sextants, joined and separated, the
# box drawing, eighths, diagonals, fills and sixteenths, and the Supplement's
# corners, double diagonals, circle pieces, half circles, half ellipses, large
# type pieces, resistors, inductor and box drawings on the cells' edges. The
# segmented digits come from the look's fonts, as digits do: Cullet Mono draws
# them once it holds them, and Unifont until then. Unifont draws the pictures'
# parts, each stretched to fill its cell (ADR-1209 D5).
# look-for: each rectangle's outline and bars unbroken across cells, the
# look-for: separated pieces in an even lattice, each fill's lines and dots
# look-for: running on across cell edges at the spacing they keep inside a
# look-for: cell, each sixteenth a quarter of its cell across and down and
# look-for: a quarter of a cell further into its cell than the one before it
# look-for: along its row and down its column, the corners meeting the
# look-for: verticals, the double diagonals closing their diamonds, the
# look-for: twelfths' ring and the quarters' circle inside it closed and
# look-for: round, each half circle and half ellipse closed with its
# look-for: partner, each segmented digit reading as the ASCII digit
# look-for: of the same place and standing on its baseline, each large type
# look-for: letter whole, its strokes running on from cell to cell, the
# look-for: resistors, the inductor and the wires on the cells' edges joined
# look-for: to the box drawing on both sides, and each picture whole: one
# look-for: robot, one running man and one face, their parts meeting with
# look-for: no gap row or column between.
# wrong-looks-like: a gap or a step where two cells meet, a circle or an
# wrong-looks-like: ellipse open at a cell edge or flattened, a fill whose
# wrong-looks-like: spacing jumps at a cell edge, a sixteenth out of step
# wrong-looks-like: with its row or column, pieces off the cell grid, a
# wrong-looks-like: segmented digit above or below the ASCII digits' baseline
# wrong-looks-like: or stretched to the cell, a letter or a wire broken at a
# wrong-looks-like: cell edge, a picture cut by a blank row or column between
# wrong-looks-like: its parts or with a part out of place, such as a robot's
# wrong-looks-like: legs above its head, or a hollow box.
"""

GENERATED = """\
# Written by tools/tier3/t3_legacy.py%s; do not edit it by hand.
"""


def script(head, lines, source=""):
    """A screen script that prints `lines`, with the comment `head` as its
    caption."""
    body = "\n".join(lines)
    if "\nEOF\n" in "\n" + body + "\n":
        raise ValueError("a line is the here-document's end")
    return ("#!/bin/bash\n%s\n%scat <<'EOF'\n%s\nEOF\n"
            % (head, GENERATED % source, body))


def chart_script(codepoints):
    return script(CHART_HEAD, chart_lines(codepoints),
                  " from Unicode %s's UnicodeData.txt" % UCD_VERSION)


def rectangle_script():
    return script(RECTANGLE_HEAD, rectangle_lines())


def script_lines(path):
    """The lines the screen script at `path` prints, read from its
    here-document without running it."""
    with open(path, encoding="utf-8") as f:
        text = f.read()
    m = re.search(r"^cat <<'EOF'\n(.*?)\nEOF\n", text, re.S | re.M)
    if not m:
        raise ValueError("%s prints no here-document" % path)
    return m.group(1).split("\n")


def write(ucd):
    """Writes both screens' scripts, the chart's from UnicodeData.txt at
    `ucd`."""
    texts = {CHART: chart_script(assigned(read_ucd(ucd))), RECTANGLE: rectangle_script()}
    for name, text in texts.items():
        with open(SCRIPTS[name], "w", encoding="utf-8") as f:
            f.write(text)


# --- the check --------------------------------------------------------------

def spans_of(text):
    """[(first, last)] of each `(0xFIRST, 0xLAST)` pair in the Rust source
    `text`."""
    return [(int(a, 16), int(b, 16))
            for a, b in re.findall(r"\(0x([0-9a-fA-F]+),\s*0x([0-9a-fA-F]+)\)", text)]


def sprite_spans(text):
    """[(first, last)] of each span of `text`, vtium-font's spans.rs, that
    lies in BLOCKS: the characters vtium's sprites draw there."""
    return [(a, b) for a, b in spans_of(text) if in_blocks(a) and in_blocks(b)]


def stretch_spans(text):
    """[(first, last)] of each span of the table STRETCH_TABLE in `text`,
    vtium-font's spacing.rs: the characters whose fit is `stretch` when a
    font set gives them none."""
    m = re.search(r"const %s: &\[\(u32, u32\)\] = &\[(.*?)\];" % STRETCH_TABLE, text, re.S)
    if not m:
        raise ValueError("spacing.rs holds no table %s" % STRETCH_TABLE)
    return spans_of(m.group(1))


def stretched(glyph, cell):
    """The pixels of a cell of `cell` (width, height) that the 1-bit
    `glyph` (width, height, on) lights when it is stretched to the cell:
    each pixel takes the glyph's pixel under its centre."""
    w, h, on = glyph
    cw, ch = cell
    return {(x, y) for y in range(ch) for x in range(cw)
            if ((2 * x + 1) * w // (2 * cw), (2 * y + 1) * h // (2 * ch)) in on}


def background(img):
    """The color most pixels of `img` have."""
    counts = {}
    for y in range(0, img.height, 4):
        row = img.row(y)
        for i in range(0, len(row), 3):
            color = bytes(row[i:i + 3])
            counts[color] = counts.get(color, 0) + 1
    return max(counts, key=counts.get)


def cell_box(at, cell, origin):
    col, row = at
    return (origin[0] + col * cell[0], origin[1] + row * cell[1], cell[0], cell[1])


def rows_of(on):
    """(top, bottom) of the rows the pixels `on` hold."""
    ys = [y for _, y in on]
    return (min(ys), max(ys))


def judge(img, places, cell, origin, unifont, spans, stretch=(), figure=None):
    """({codepoint: source}, faults) for the chart `img`, whose characters
    lie at `places` ({codepoint: (column, row)}) in a grid of `cell` cells
    from `origin`. `unifont` is {codepoint: glyph} (t3_fonts.parse_hex),
    `spans` the sprites' spans and `stretch` the spans whose fit is
    `stretch`. A source is "sprite", "Unifont", STRETCHED, TEXT_FONT,
    "another font", "blank" or "the missing glyph"; a fault names a
    character whose source is not the one expected. A character of
    `stretch` is STRETCHED when its cell is Unifont's glyph stretched to
    the cell (stretched), and only those characters are read so. Each of
    SEGMENTED is TEXT_FONT's when it is not Unifont's glyph. `figure`, the (column, row)
    of a FIGURE the text font draws, gives the rows the segmented digits
    must keep to: each lies inside them, and SEGMENTED_EIGHT fills them."""
    paper = background(img)
    missing = set(t3_fonts.ink(img, cell_box(places[MISSING], cell, origin), paper))
    if not missing or not t3_fonts.hollow_box(missing):
        return {}, ["U+%04X's cell is not a hollow box, so the chart shows no missing glyph "
                    "to compare with" % MISSING]
    eight = None
    if figure is not None:
        drawn = t3_fonts.ink(img, cell_box(figure, cell, origin), paper)
        if not drawn:
            return {}, ["the chart's %s draws as a blank cell, so the segmented digits have no "
                        "figure to sit beside" % FIGURE]
        eight = rows_of(drawn)
    sources, faults = {}, []
    for cp in sorted(places):
        if cp == MISSING:
            continue
        on = set(t3_fonts.ink(img, cell_box(places[cp], cell, origin), paper))
        sprite = any(a <= cp <= b for a, b in spans)
        stretches = any(a <= cp <= b for a, b in stretch)
        expected = ("sprite" if sprite else STRETCHED if stretches
                    else TEXT_FONT if cp in SEGMENTED else "Unifont")
        if not on:
            source = "blank"
        elif on == missing:
            source = "the missing glyph"
        elif stretches and cp in unifont and on == stretched(unifont[cp], cell):
            source = STRETCHED
        elif cp in unifont and t3_fonts.matches(on, {"Unifont": unifont[cp]}, cell[1]):
            source = "Unifont"
        else:
            source = expected if expected not in ("Unifont", STRETCHED) else "another font"
        sources[cp] = source
        if source in ("blank", "the missing glyph"):
            faults.append("U+%04X draws as %s" % (cp, source))
        elif cp != SITE_UNASSIGNED and source != expected:
            faults.append("U+%04X draws from %s, not %s" % (
                cp, source, "vtium's sprites" if sprite
                else "Unifont stretched to its cell" if stretches else expected))
        elif source == TEXT_FONT and eight is not None:
            top, bottom = rows_of(on)
            if cp == SEGMENTED_EIGHT and (top, bottom) != eight:
                faults.append("U+%04X's ink takes rows %d to %d of its cell, not rows %d to %d "
                              "as the %s's does" % ((cp, top, bottom) + eight + (FIGURE,)))
            elif top < eight[0] or bottom > eight[1]:
                faults.append("U+%04X's ink takes rows %d to %d of its cell, outside rows %d to "
                              "%d of the %s's" % ((cp, top, bottom) + eight + (FIGURE,)))
    return sources, faults


def ranges(cps):
    """`cps` as "U+A-U+B, U+C" text, runs of consecutive codepoints joined."""
    out, run = [], []
    for cp in sorted(cps):
        if run and cp != run[-1] + 1:
            out.append(run)
            run = []
        run.append(cp)
    if run:
        out.append(run)
    return ", ".join("U+%04X" % r[0] if len(r) == 1 else "U+%04X-U+%04X" % (r[0], r[-1])
                     for r in out)


def tally(sources):
    """{source: count} of `sources`."""
    out = {}
    for source in sources.values():
        out[source] = out.get(source, 0) + 1
    return out


CHECKS = {
    CASE: "The chart of every character of Unicode's Symbols for Legacy Computing and its "
          "Supplement, read cell by cell, in the look default at a %dx%d cell, whose text "
          "font Cullet Mono lacks them but for the segmented digits. Correct: no character "
          "draws as the missing glyph, the hollow box U+%04X shows, or as a blank cell; each "
          "character vtium's sprites cover draws from them; each segmented digit draws from "
          "Cullet Mono, inside the rows the chart's ASCII eight takes in its cell, and the "
          "segmented eight on exactly those rows; each part of a picture split across cells "
          "from the unifont layer, Unifont's glyph stretched to the cell, each pixel the "
          "glyph's pixel under its centre; and each other from the unifont layer, Unifont's "
          "glyph exactly." % (CELL + (MISSING,)),
}


def variants():
    """{VARIANT: variant}: the minspec machine at DISPLAY, vtium built with
    the full package's features, so the look default draws Cullet Mono at
    SIZE pixels, with no font named; it logs in, draws SCREENS and runs the
    check CASE, with no VT switch."""
    return {VARIANT: {
        "device": "virtio-vga,xres=%d,yres=%d,edid=on" % DISPLAY,
        "display": "none",
        "renderer": "cpu",
        "cpus": 1,
        "memory_mb": 512,
        "images": False,
        "features": t3_fonts.FEATURES,
        "conf": CONF,
        "screens": list(SCREENS),
        "vt_switch": False,
        "checks": [CASE],
    }}


def run(v, vm, work, caps, errors, log):
    """The check CASE, after the screens: judges CHART's capture, logs the
    count of each source and writes SOURCES. Like every check without a
    baseline, it keeps a capture, CHART's, only when it passes."""
    try:
        path = caps.get(CHART)
        if not path:
            raise RuntimeError("%s was not captured" % CHART)
        with open(vm.serial, "rb") as f:
            serial = f.read().decode(errors="replace")
        cell = t3_fonts.console_cell(serial, t3_fonts.CULLET_MONO, CHART)
        if cell != CELL:
            raise RuntimeError("the console's cell is %dx%d, not %dx%d"
                               % (cell + CELL))
        t3_fonts.chose(serial, t3_fonts.CULLET_MONO)
        lines = script_lines(SCRIPTS[CHART])
        places = positions(lines)
        with open(SPANS) as f:
            spans = sprite_spans(f.read())
        with open(SPACING) as f:
            stretch = stretch_spans(f.read())
        tree = os.path.join(work, "disc", "tree.tar")
        with tarfile.open(tree) as tar:
            text = io.TextIOWrapper(io.BytesIO(t3_fonts.tree_member(tar, t3_fonts.UNIFONT)),
                                    encoding="ascii")
            unifont = t3_fonts.parse_hex(text, set(places))
        sources, faults = judge(t3img.read(path), places, cell,
                                t3_fonts.grid_origin(v, cell), unifont, spans, stretch,
                                figure_place(lines))
    except Exception as e:  # any failure fails the case
        log("%s: %s: %s" % (CASE, type(e).__name__, e))
        errors[CASE] = "%s: %s" % (type(e).__name__, e)
        return
    with open(os.path.join(work, SOURCES), "w") as f:
        json.dump({"U+%04X" % cp: s for cp, s in sources.items()}, f, indent=1)
    counts = tally(sources)
    log("%s: %d characters: %s" % (CASE, len(sources), ", ".join(
        "%s %d" % kv for kv in sorted(counts.items()))))
    for source in sorted(counts):
        log("%s: %s: %s" % (CASE, source, ranges(c for c, s in sources.items() if s == source)))
    if faults:
        errors[CASE] = "in a %dx%d cell, %s" % (cell[0], cell[1], "; ".join(faults[:20]) + (
            "; and %d more" % (len(faults) - 20) if len(faults) > 20 else ""))
    else:
        caps[CASE] = path


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: %s PATH/TO/UnicodeData.txt" % sys.argv[0])
    write(sys.argv[1])
