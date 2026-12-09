#!/bin/bash
# Rectangles with holes built from box drawing, block and mosaic pieces, each
# under its label: one shape drawn in quadrants, separated quadrants,
# sextants and separated sextants; a box drawing grid; a frame of one eighth
# blocks; diamonds of light diagonals; boxes of the Supplement's corners
# U+1CE16-U+1CE19 with light verticals; the Supplement's double diagonals;
# and a ring of twelfth circles round a circle of quarters (vtium/vtium#521).
# vtium's sprites draw the quadrants and sextants, joined and separated, the
# box drawing, eighths and diagonals; Unifont draws the Supplement's
# corners, double diagonals and twelfths, which vtium does not draw itself
# yet.
# look-for: each rectangle's outline and bars unbroken across cells, the
# look-for: separated pieces in an even lattice, the corners meeting the
# look-for: verticals, the circles round.
# wrong-looks-like: a gap or a step where two cells meet, pieces off the
# wrong-looks-like: cell grid, or a hollow box.

# Written by tools/tier3/t3_legacy.py; do not edit it by hand.
cat <<'EOF'
Rectangles with holes: every row and column of pieces must meet, with no gap between cells

quadrants      separated      box drawing   eighths   diagonals
▛▀▀▜▛▀▀▜▛▀▀▜   𜰧𜰣𜰣𜰫𜰧𜰣𜰣𜰫𜰧𜰣𜰣𜰫   ┌───┬───┐     🭽▔▔▔▔🭾    🮣🮢🮣🮢🮣🮢
▌  ▐▌  ▐▌  ▐   𜰥  𜰪𜰥  𜰪𜰥  𜰪   │   │   │     ▏    ▕    🮡🮠🮡🮠🮡🮠
▙▄▄▟▙▄▄▟▙▄▄▟   𜰭𜰬𜰬𜰮𜰭𜰬𜰬𜰮𜰭𜰬𜰬𜰮   ├───┼───┤     ▏    ▕
▛▀▀▀▀▜▛▀▀▀▀▜   𜰧𜰣𜰣𜰣𜰣𜰫𜰧𜰣𜰣𜰣𜰣𜰫   │   │   │     🭼▁▁▁▁🭿
▌    ▐▌    ▐   𜰥    𜰪𜰥    𜰪   └───┴───┘
▙▄▄▄▄▟▙▄▄▄▄▟   𜰭𜰬𜰬𜰬𜰬𜰮𜰭𜰬𜰬𜰬𜰬𜰮

sextants       separated      U+1CE16-19   double diagonals   twelfths
🬕🬂🬂🬨🬕🬂🬂🬨🬕🬂🬂🬨   𜹧𜹓𜹓𜹻𜹧𜹓𜹓𜹻𜹧𜹓𜹓𜹻   𜸖𜸘𜸖𜸘         𜸉  𜰠    𜰟          𜰰𜰱𜰲𜰳
🬲🬭🬭🬷🬲🬭🬭🬷🬲🬭🬭🬷   𜺅𜺀𜺀𜺊𜺅𜺀𜺀𜺊𜺅𜺀𜺀𜺊   ││││         𜸊   𜰠  𜰟           𜰴𜰵𜰶𜰷
🬕🬂🬂🬂🬂🬨🬕🬂🬂🬂🬂🬨   𜹧𜹓𜹓𜹓𜹓𜹻𜹧𜹓𜹓𜹓𜹓𜹻   ││││         𜸉    𜰠𜰟            𜰸𜰹𜰺𜰻
🬲🬭🬭🬭🬭🬷🬲🬭🬭🬭🬭🬷   𜺅𜺀𜺀𜺀𜺀𜺊𜺅𜺀𜺀𜺀𜺀𜺊   𜸗𜸙𜸗𜸙         𜸊                  𜰼𜰽𜰾𜰿
EOF
