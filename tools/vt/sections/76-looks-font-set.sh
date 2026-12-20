#!/bin/bash
# look-for: Did mine show DejaVu Sans Mono with whole characters,
# look-for: boxes, bold and italic text?
# wrong-looks-like: No picture, another font, or clipped or overlapping text.
#
# References:
# - ADR-1201 D4: the Looks tab lets you build a font set.
# - ADR-1516 D10: the use case checks the steps, the operator judges the picture.
# - ADR-1517, note of 2026-12-19: the player opens the preview.
# shellcheck source=tools/vt/sections/common.inc
. "$(dirname "$(readlink -f "$0")")/common.inc"

looks_screen='Font set mine'
looks_question='Did mine show DejaVu Sans Mono with whole characters, boxes, bold and italic text?'
looks_macro=('Click "acceptance-outline"' 'Choose "New font set"' 'Expect At looks.new-frit'
	'Choose "DejaVu Sans Mono" For "Regular"' 'Choose "Name"' 'Type "mine"' 'Enter'
	'Choose "Add this font set"' 'Click "mine"' 'Expect At looks' 'Sleep 5s' 'Screenshot preview' 'q' 'q')
looks_tui \
	'Watch the preview as the player adds mine with DejaVu Sans Mono for Regular.' \
	'  Open Looks with Alt+L. Highlight acceptance-outline and press n.' \
	'  Set Regular to DejaVu Sans Mono. Choose Name, type mine and press Enter.' \
	'  Choose Add this font set. Look at the preview beside mine.'
