#!/bin/bash
# look-for: Did the text change to 20 pt and return to its original size?
# look-for: The countdown starts at 10 seconds. Esc ends it early. Every
# look-for: character should be whole and in place at both sizes.
# wrong-looks-like: Missing countdown, clipped or overlapping characters,
# wrong-looks-like: or text that stays at 20 pt after the trial.
# font-switch: acceptance-outline
# The review already has a 20 pt look. The guest case
# looks/try-a-size-of-a-look-on-the-console also checks the size picker.
# The macro player waits for vtium's answer to Use before its next step.
# Both pauses let the operator see the original size on the look's card.
#
# References:
# - ADR-1201 D4, its note of 2026-11-29: u uses a look, and Try live, with
#   its t and its k, is gone.
# - ADR-1205 D7: a look offers the sizes its fonts supply.
# - ADR-1516 D10: the page's flow became a use case, and the page keeps
#   what needs eyes.
# - ADR-1517, note of 2026-12-19: the player drives the size trial.
# shellcheck source=tools/vt/sections/common.inc
. "$(dirname "$(readlink -f "$0")")/common.inc"

looks_question='Did the text change to 20 pt and return to its original size?'
looks_macro=('Choose "big"' 'Expect At looks.look' 'Sleep 1s' 'u' 'Expect At looks.look' 'Sleep 2s' 'Escape' 'q')
looks_tui \
	'Watch the change to 20 pt and back. Esc ends the trial. Avoid k, which keeps it.' \
	'  Open Looks with Alt+L. Highlight big.' \
	'  Press u to try 20 pt. Press Esc or wait 10 seconds to go back.'
