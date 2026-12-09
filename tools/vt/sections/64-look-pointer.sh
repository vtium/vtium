#!/bin/bash
# look-for: With vtium's own pictures highlighted under the Looks tab's
# look-for: pointer themes, the box beside the list shows its five pointers
# look-for: as pictures, each whole and sharp, at the size its title names.
# wrong-looks-like: An empty box, a pointer cut off, smeared or drawn in the
# wrong-looks-like: wrong colors, fewer than five pointers with no word on
# wrong-looks-like: why, or the shapes named in words on this console, which
# wrong-looks-like: shows pictures.
# Each look picks its own pointer theme: a [look NAME] section may set
# pointer-theme, and a look that sets none uses the one vtium.conf sets at
# its top level. The Looks tab lists the pointer themes after the looks,
# and shows the highlighted theme's pointers beside the list. The use case
# looks/choose-the-pointer-theme-of-each-look checks the cards' Pointer
# theme lines, the list of themes and the pick, so this page keeps only
# the pictures, which need a person's eyes. The page runs vtium-config on
# a vtium.conf of its own (common.inc's looks_tui).
#
# References:
# - ADR-1309 D1: the pointer-theme key, which a look may set.
# - ADR-1201 D4: the look card's Pointer theme line and its list.
# - ADR-1516 D10: the page's flow became a use case, and the page keeps
#   what needs eyes.
# shellcheck source=tools/vt/sections/common.inc
. "$(dirname "$(readlink -f "$0")")/common.inc"
looks_tui \
	'A pointer theme shows its pointers as pictures.' \
	'  1. Press 3 for the Looks tab, and Down to vtium'"'"'s own pictures under' \
	'     Pointer themes.' \
	'  2. Look at its pointers in the box beside the list. Then quit with q.'
