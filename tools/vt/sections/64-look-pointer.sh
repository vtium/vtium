#!/bin/bash
# look-for: Did all five pointers look sharp and whole at the stated size?
# wrong-looks-like: A missing, blurred, clipped or discolored pointer,
# wrong-looks-like: or words in place of pictures.
#
# References:
# - ADR-1309 D1 and ADR-1201 D4: a look can choose a pointer theme.
# - ADR-1516 D10: the use case checks the steps, the operator judges the picture.
# - ADR-1517, note of 2026-12-19: the player opens the preview.
# shellcheck source=tools/vt/sections/common.inc
. "$(dirname "$(readlink -f "$0")")/common.inc"

looks_screen="Pointer theme vtium's own pictures"
looks_question='Did all five pointers look sharp and whole at the stated size?'
looks_macro=("Click \"vtium's own pictures\"" 'Expect At looks-resources' 'Sleep 5s' 'Screenshot preview' 'q')
looks_tui \
	"Watch the five pointers appear beside vtium's own pictures." \
	"  Open Looks with Alt+L. Highlight vtium's own pictures under Pointer themes."
