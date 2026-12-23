#!/bin/bash
# category: lines and blocks
# hero: yes
# vtium draws box drawing, block elements, Braille and the symbols for
# legacy computing itself, edge to edge in every cell. So lines join and
# blocks stack without gaps, whatever the font. This screen is a run view
# of the test cases of vtium's test repository that check them, each under
# its title in yellow. The last shows the Nerd Fonts icons that the font
# set merges in.
# alt: Five test cases side by side in two columns, each under a yellow
# alt: title: light, heavy, double and rounded boxes with their junctions
# alt: and dashes; blocks, eighths, quadrants and shades; a wave and
# alt: patterns of Braille dots; sextants, octants and wedges for legacy
# alt: computing; and a row of Nerd Fonts icons.

# shellcheck source=tools/tier3/guest/screens/showcase.inc
. "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")/showcase.inc"
switch_font showcase-iosevka
run_view 120x27 sprites/boxes sprites/blocks sprites/braille sprites/legacy sprites/nerd-fonts
