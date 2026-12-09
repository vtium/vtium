#!/bin/bash
# look-for: Once the new font set mine is added, the box beside the list
# look-for: shows the console drawn with mine: its sample text in the text
# look-for: font picked for it, with its box drawing, bold and italic.
# wrong-looks-like: No picture beside the list, a picture in another font
# wrong-looks-like: than the one picked, or characters cut off or overlapping.
# The Looks tab's form for a new font set, by role: the text font, box
# drawing, scripts, symbols and icons, emoji and the fallback, then a name.
# A font set made there belongs to the draft, and the Looks tab lists it
# with the installed ones. The use case
# looks/make-a-font-set-from-a-font-for-each-role checks the form, the new
# font set among the font sets and on a look's card, and the console that
# draws it once it is saved. This page keeps what needs a person's eyes:
# the picture of the console drawn with the new font set. The page runs
# vtium-config on a vtium.conf of its own (common.inc's looks_tui).
#
# References:
# - ADR-1201 D4: the Looks tab's font sets and the new-font-set form.
# - ADR-1516 D10: the page's flow became a use case, and the page keeps
#   what needs eyes.
# shellcheck source=tools/vt/sections/common.inc
. "$(dirname "$(readlink -f "$0")")/common.inc"
looks_tui \
	'A new font set made from a font for each role, as the console draws it.' \
	'  1. Press 3 for the Looks tab, Down to a font set, then n for the form.' \
	'  2. Press Enter on Text font and pick any font it lists.' \
	'  3. Down to Name, press Enter, type mine and press Enter. Then Down to' \
	'     the last row and press Enter to add the font set.' \
	'  4. Look at the picture beside the list. Then quit with q, and q again' \
	'     if it asks.'
