# Shared by the showcase scenes (showcase-*.sh), which source it: the
# terminal's size, the font switch the fonts scene makes, the colors the
# scenes write, and the run view a scene of test cases draws. It draws
# nothing itself. The scenes are tier 3's variant
# showcase-1920x1080 (tools/tier3/t3_showcase.py, ADR-1502 D6); each writes
# fixed bytes, so every run draws the same screen.

# shellcheck shell=bash
# The scenes read here, showcase, rows and cols.
# shellcheck disable=SC2034
here=$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")
esc=$'\033'
showcase=$here/showcase

# The terminal's rows and columns, in rows and cols.
read -r rows cols < <(stty size </dev/tty 2>/dev/null || echo '27 120')

# 24-bit foreground and background colors, and the reset.
fg() { printf '%s[38;2;%d;%d;%dm' "$esc" "$1" "$2" "$3"; }
bg() { printf '%s[48;2;%d;%d;%dm' "$esc" "$1" "$2" "$3"; }
off() { printf '%s[0m' "$esc"; }

# The terminal's answer to QUERY, up to the byte FINAL, which is dropped;
# empty when none comes within 3 seconds. Echo is off while it waits.
ask() {
	local reply='' mode
	if mode=$(stty -g </dev/tty 2>/dev/null); then
		stty -echo </dev/tty
		printf '%s' "$1" >/dev/tty
		IFS= read -rsd "$2" -t 3 reply </dev/tty
		stty "$mode" </dev/tty
	fi
	printf '%s' "$reply"
}

# Switches the console to frit $1 with OSC 50, then makes a round trip to the
# terminal so the switch has been read, and asks OSC 50's query which font
# is in use, as the acceptance pass does (ADR-1501 D6). Under tier 3 a
# switch that did not take is reported on the event port, and the case
# fails; the screen says so either way. The terminal's size changes with its
# cell, so rows and cols are read again; with no terminal, as on the host,
# they keep what they held.
switch_font() {
	local now
	printf '%s]50;%s\a' "$esc" "$1" >/dev/tty
	ask "${esc}[6n" R >/dev/null
	now=$(ask "$esc]50;?"$'\a' $'\a')
	now=${now##*]50;}
	if [ "$now" != "$1" ]; then
		printf 'vtium did not switch to the font %s: OSC 50 named %s\n' "$1" "${now:-nothing}"
		[ -n "${T3_EVENTS:-}" ] && echo "T3-FONT-REFUSED $1 ${now:-none}" >"$T3_EVENTS"
	fi
	# shellcheck disable=SC2034
	read -r rows cols < <(stty size </dev/tty 2>/dev/null || echo "$rows $cols")
}

# Asks the driver to put the mouse pointer on the middle of the character
# cell at column $1 and row $2, counted from 0. Once the scene ends, the
# driver moves the pointer there with QMP and captures the scene once the
# arrow, which vtium draws into the frame, shows (t3_pointer.py).
# The driver aims by the cell's size, which the terminal reports (CSI 16 t).
# Under tier 3 a scene whose cell size does not come reports T3-NO-POINT,
# and its case fails.
point_at() {
	local cell
	[ -n "${T3_EVENTS:-}" ] || return 0
	cell=$(ask "${esc}[16t" t)
	if [[ $cell =~ \[6\;([0-9]+)\;([0-9]+)$ ]]; then
		echo "T3-POINT $1 $2 cell=${BASH_REMATCH[2]}x${BASH_REMATCH[1]}" >"$T3_EVENTS"
	else
		echo "T3-NO-POINT" >"$T3_EVENTS"
	fi
}

# Draws the scene's run view: the test cases of vtium's test repository
# that the scene's line `run_view GRID ID...` names, side by side, each
# under its title, as `specimens run-view` lays them out for the grid GRID,
# written COLSxROWS. The guest cannot run that tool, so t3_showcase.py
# reads each scene's line when it writes the disc, and puts the bytes in
# run-views/ beside the scenes under the scene's name. The scene switches
# to the font whose cell gives GRID first. Under tier 3 a terminal of
# another size reports T3-RUN-VIEW-GRID, and bytes missing from the disc
# T3-NO-RUN-VIEW, and either fails the case. The cursor ends on the grid's
# last row, which no test case reaches on the grids the scenes name.
run_view() {
	local grid=$1 file
	file=$showcase/run-views/$(basename "$0" .sh)
	if [ "${cols}x${rows}" != "$grid" ]; then
		printf 'The run view is laid out for %s cells, and the terminal has %sx%s.\n' "$grid" "$cols" "$rows"
		[ -n "${T3_EVENTS:-}" ] && echo "T3-RUN-VIEW-GRID $grid ${cols}x${rows}" >"$T3_EVENTS"
	elif [ -r "$file" ]; then
		cat "$file"
		printf '%s[%d;1H' "$esc" "$rows"
	else
		printf 'The run view %s is not on the disc.\n' "$file"
		[ -n "${T3_EVENTS:-}" ] && echo "T3-NO-RUN-VIEW" >"$T3_EVENTS"
	fi
	return 0
}
