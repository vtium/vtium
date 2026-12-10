#!/bin/bash
# look-for: u uses the look big on this console: vtium-config redraws in
# look-for: big's font set at 20 pt, every character whole and in its place,
# look-for: and asks Keep this look? while it counts down 10 seconds. Esc puts
# look-for: the console back at its own size, every line in place.
# wrong-looks-like: A console that keeps its size at u, characters cut off or
# wrong-looks-like: overlapping at the new size, a countdown that does not
# wrong-looks-like: run, or a console that stays at the size after Esc.
# The Looks tab's u uses a look on this console: vtium-config sends the
# console the look's font set at its size, in OSC 50's trial form, and
# counts down 10 seconds. Esc, any other key and the end of the countdown
# put the console back, and nothing is written. The use case
# looks/try-a-size-of-a-look-on-the-console checks the cell and the grid
# that a look's card names for its size, the same line beside the size
# list following the highlighted size, and the font set and the cell the
# console takes at u and after Esc. This page keeps what needs a person's
# eyes: the console drawn at the new size and drawn again at its own. The
# page gives vtium-config a vtium.conf of its own (common.inc's
# looks_tui).
#
# References:
# - ADR-1201 D4, its note of 2026-11-29: u uses a look, and Try live, with
#   its t and its k, is gone.
# - ADR-1205 D7: a look offers the sizes its fonts supply.
# - ADR-1516 D10: the page's flow became a use case, and the page keeps
#   what needs eyes.
# shellcheck source=tools/vt/sections/common.inc
. "$(dirname "$(readlink -f "$0")")/common.inc"

looks_tui \
	'u uses a look on the console at its size, and Esc puts the console back.' \
	'  1. Press 3 for the Looks tab. The look big is highlighted.' \
	'  2. Press u: the console redraws in the look'"'"'s font set at 20 pt and' \
	'     asks Keep this look? Press Esc, or wait 10 seconds: it goes back.' \
	'  3. Quit with q.'
