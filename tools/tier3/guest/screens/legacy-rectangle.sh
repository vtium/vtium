#!/bin/bash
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

# Written by tools/tier3/t3_legacy.py; do not edit it by hand.
cat <<'EOF'
Rectangles with holes: every row and column of pieces must meet, with no gap between cells

quadrants      separated      box drawing   eighths   diagonals   fills
▛▀▀▜▛▀▀▜▛▀▀▜   𜰧𜰣𜰣𜰫𜰧𜰣𜰣𜰫𜰧𜰣𜰣𜰫   ┌───┬───┐     🭽▔▔▔▔🭾    🮣🮢🮣🮢🮣🮢      𜱀𜱀𜱀𜱀 𜱁𜱁𜱁𜱁 𜱂𜱂𜱂𜱂 𜱃𜱃𜱃𜱃
▌  ▐▌  ▐▌  ▐   𜰥  𜰪𜰥  𜰪𜰥  𜰪   │   │   │     ▏    ▕    🮡🮠🮡🮠🮡🮠      𜱀𜱀𜱀𜱀 𜱁𜱁𜱁𜱁 𜱂𜱂𜱂𜱂 𜱃𜱃𜱃𜱃
▙▄▄▟▙▄▄▟▙▄▄▟   𜰭𜰬𜰬𜰮𜰭𜰬𜰬𜰮𜰭𜰬𜰬𜰮   ├───┼───┤     ▏    ▕
▛▀▀▀▀▜▛▀▀▀▀▜   𜰧𜰣𜰣𜰣𜰣𜰫𜰧𜰣𜰣𜰣𜰣𜰫   │   │   │     🭼▁▁▁▁🭿                𜱄𜱄𜱄𜱄 𜱅𜱅𜱅𜱅 𜱆𜱆𜱆𜱆 𜱇𜱇𜱇𜱇
▌    ▐▌    ▐   𜰥    𜰪𜰥    𜰪   └───┴───┘                           𜱄𜱄𜱄𜱄 𜱅𜱅𜱅𜱅 𜱆𜱆𜱆𜱆 𜱇𜱇𜱇𜱇
▙▄▄▄▄▟▙▄▄▄▄▟   𜰭𜰬𜰬𜰬𜰬𜰮𜰭𜰬𜰬𜰬𜰬𜰮

sextants       separated      U+1CE16-19   double diagonals   twelfths   sixteenths   halves
🬕🬂🬂🬨🬕🬂🬂🬨🬕🬂🬂🬨   𜹧𜹓𜹓𜹻𜹧𜹓𜹓𜹻𜹧𜹓𜹓𜹻   𜸖𜸘𜸖𜸘         𜸉  𜰠    𜰟          𜰰𜰱𜰲𜰳       𜺐𜺑𜺒𜺓         🯢 🯡𜸀𜸀🯣
🬲🬭🬭🬷🬲🬭🬭🬷🬲🬭🬭🬷   𜺅𜺀𜺀𜺊𜺅𜺀𜺀𜺊𜺅𜺀𜺀𜺊   ││││         𜸊   𜰠  𜰟           𜰴𜰵𜰶𜰷       𜺔𜺕𜺖𜺗         𜸁
🬕🬂🬂🬂🬂🬨🬕🬂🬂🬂🬂🬨   𜹧𜹓𜹓𜹓𜹓𜹻𜹧𜹓𜹓𜹓𜹓𜹻   ││││         𜸉    𜰠𜰟            𜰸𜰹𜰺𜰻       𜺘𜺙𜺚𜺛         𜸁 𜸋𜸌
🬲🬭🬭🬭🬭🬷🬲🬭🬭🬭🬭🬷   𜺅𜺀𜺀𜺀𜺀𜺊𜺅𜺀𜺀𜺀𜺀𜺊   𜸗𜸙𜸗𜸙         𜸊                  𜰼𜰽𜰾𜰿       𜺜𜺝𜺞𜺟         🯠

segmented digits        large type         schematic   U+1CC1B-1E   pictures
0123456789 🯰🯱🯲🯳🯴🯵🯶🯷🯸🯹   𜸜 𜸜 𜸞𜸠𜸥 𜸜 𜸜𜸜 𜸝𜸡𜸦   ┌─𜰉𜰉─┐      ──𜰛𜰝𜸘        𜱛  🮲🮳  𜲦𜲧
                        𜸩 𜸩  𜸩  𜸩 𜸩𜸩 𜸩𜸰𜸩   │    𜰊          │        𜱞      𜲪𜲫
                        𜸫𜹁𜸻  𜸼  𜸼 𜸾𜹃 𜸼 𜸼   └𜰋𜰌𜰍─┘      ──𜰜𜰞𜸙
EOF
