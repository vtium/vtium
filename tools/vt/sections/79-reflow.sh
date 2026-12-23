#!/bin/bash
# look-for: After the font set grows, line A's numbers run from 001 to its
# look-for: last in order, rewrapped to the narrower screen, none missing.
# look-for: Line B, written with reflow off, keeps each row's start only, so
# look-for: numbers are missing at the end of each of its rows.
# wrong-looks-like: A number missing or repeated in line A, line A cut like
# wrong-looks-like: line B, or line B rewrapped whole.
# font-switch: acceptance-large
# Reflow (ADR-1000's text.reflow and DEC-2028): the page writes two long
# lines that wrap, then switches the console with OSC 50 to the font set its
# "# font-switch:" line names. The example needs fewer columns after the
# switch, which depends on the starting cell width. Line A is written
# with mode 2028 set, vtium's default, so it rewraps to the new width; line B
# is written with mode 2028 reset, so each of its rows is cut at the new
# width. The page sets mode 2028 again after line B. accept.sh switches the
# console back to its own font before the next page, and records the font
# set's files. The page needs a walk with prompts, which puts the font back,
# and a terminal that switches font sets with OSC 50, as vtium does.
# shellcheck source=tools/vt/sections/common.inc
. "$(dirname "$(readlink -f "$0")")/common.inc"
frit=$(sed -n 's/^# font-switch: //p' "$0")
[ -z "${ACCEPT_NOPROMPT:-}${ACCEPT_NOPAGE:-}" ] ||
	cannot_show "This page switches the font set, which only a walk with prompts puts back."
font=$(ask "$esc]50;?"$'\a' $'\a')
[[ $font == *']50;'* ]] ||
	regression "The terminal does not answer OSC 50's query, so it cannot switch fonts."
# The grid's size as the terminal sets it: rows, then columns.
size() { stty size </dev/tty 2>/dev/null; }
read -r rows0 cols0 <<<"$(size)"
[[ $cols0 =~ ^[1-9][0-9]*$ ]] || regression "The terminal does not give its size."
# Numbers 001, 002 and on, each four columns with its space, enough to fill
# two and a half rows of the grid as it is now.
numbers() {
	local i out=''
	for ((i = 1; i <= cols0 * 5 / 2 / 4; i++)); do printf -v out '%s%03d ' "$out" "$i"; done
	printf '%s' "${out% }"
}
printf '  Line A, reflow on, then line B, reflow off (mode 2028 reset):\n'
printf 'A: %s\r\n' "$(numbers)"
printf '%s[?2028lB: %s\r\n%s[?2028h' "$esc" "$(numbers)" "$esc"
printf '%s]50;%s\a' "$esc" "$frit"
now=$(ask "$esc]50;?"$'\a' $'\a')
[ "${now##*]50;}" = "$frit" ] ||
	regression "vtium did not switch to the font set $frit: OSC 50 named '${now##*]50;}'."
# vtium switches at once, but it sets the font set's own cell only when the
# font helper tells it that cell, which can come a moment after the switch.
# It then changes the grid's size, and the kernel sends this page SIGWINCH.
# A fallback font can make the grid wider before the requested font
# makes it narrower. Wait for fewer columns or the five-second deadline.
# Each round asks for the cursor position so vtium can process the font
# change before the page reads the size. SIGWINCH ends the wait early.
trap : WINCH
deadline=$((SECONDS + 5))
while :; do
	ask "${esc}[6n" R >/dev/null
	read -r rows1 cols1 <<<"$(size)"
	[[ $cols1 =~ ^[1-9][0-9]*$ ]] || break
	[ "$cols1" -ge "$cols0" ] && [ "$SECONDS" -lt "$deadline" ] || break
	sleep 0.2 &
	wait $! 2>/dev/null
done
trap - WINCH
[[ $cols1 =~ ^[1-9][0-9]*$ ]] || regression "The terminal does not give its size."
[ "$cols1" -lt "$cols0" ] ||
	cannot_show "Reflow needs a narrower grid. The font set $frit gives $cols1 columns after starting with $cols0."
printf '  The grid went from %s by %s to %s by %s characters.\n' "$cols0" "$rows0" "$cols1" "$rows1"
