#!/bin/bash
# look-for: A look card's line under its lines names the cell and the grid of
# look-for: its size, and in its size list the line beside the list follows
# look-for: the highlighted size. u uses the look: the console redraws at that
# look-for: size for 10 seconds, and Esc puts it back.
# wrong-looks-like: A card or a size list that names no cell or grid, a line
# wrong-looks-like: that stays at one size while the highlight moves, or a
# wrong-looks-like: console that stays at the size after u and Esc.
# The Looks tab's sizes. On a look's card, the line under its lines names
# the character cell and the grid that the look's size gives on the
# display, once the font helper has measured the look's font set at that
# size. In the card's size list, the same line follows the highlighted
# size, beside the list, which covers the card's own line. u uses the look
# on this console: vtium-config sends the console the look's font set at
# its size, in OSC 50's trial form, and counts down 10 seconds. Esc, any
# other key and the end of the countdown put the console back, and nothing
# is written. Enter in the countdown keeps the look and opens Save's
# review, which the page does not take. The page gives vtium-config a
# vtium.conf of its own (common.inc's looks_tui).
#
# References:
# - ADR-1201 D4, "Sizes, live on a vtium console": the preview follows the
#   highlighted size in a look card's size list.
# - ADR-1201 D4, its note of 2026-11-29: u uses a look, and Try live, with
#   its t and its k, is gone.
# - ADR-1205 D7: a look offers the sizes its fonts supply.
# shellcheck source=tools/vt/sections/common.inc
. "$(dirname "$(readlink -f "$0")")/common.inc"

looks_tui \
	'The Looks tab names the cell and the grid of a size, and u uses the look.' \
	'  1. Press 3 for the Looks tab. The look big is highlighted.' \
	'  2. Press Enter to open its card, then Down twice to the Size line. The' \
	'     line under the card'"'"'s lines names the cell and the grid of 20 pt.' \
	'  3. Press Enter for the size list and move through the sizes: the line' \
	'     beside the list names the cell and the grid of each. Press Enter on' \
	'     another size to pick it.' \
	'  4. Press u: the console redraws in the look'"'"'s font set at that size and' \
	'     asks Keep this look? Press Esc, or wait 10 seconds: it goes back.' \
	'  5. Quit with q, then q again if it asks.'
