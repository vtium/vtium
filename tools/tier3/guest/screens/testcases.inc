# Shared by the screens of test cases that tier 3 plays, testcases-N.sh,
# which tools/tier3/t3_testcases.py writes onto the run's disc with each
# screen's bytes in testcases/N beside them. Each screen shows test cases
# of vtium's test repository, tools/testcases/, laid out as a run view for
# the variant's grid, and the driver crops each test case's cells from the
# capture and compares them with tier 2's baseline (ADR-1503 D11).

# shellcheck shell=bash
here=$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")

# Draws screen $2, laid out for the grid $1, written COLSxROWS, then puts
# the cursor on the grid's last row, which the layout leaves free for the
# shell's prompt. A terminal of another grid reports T3-TESTCASE-GRID with
# both grids on the event port, and bytes missing from the disc report
# T3-NO-TESTCASES; either fails each test case of the screen.
testcases() {
	local grid=$1 name file rows cols mode='' reply
	name=testcases-$2
	file=$here/testcases/$2
	read -r rows cols < <(stty size)
	if [ "${cols}x${rows}" != "$grid" ]; then
		printf 'The test cases are laid out for %s cells, and the terminal has %sx%s.\n' "$grid" "$cols" "$rows"
		[ -n "${T3_EVENTS:-}" ] && echo "T3-TESTCASE-GRID $name $grid ${cols}x${rows}" >"$T3_EVENTS"
	elif [ -r "$file" ]; then
		# The replies to pictures/kitty-spec echo at the prompt and
		# scroll the test cases off the screen. Read through the answer
		# to a device status request before the shell gets the tty back.
		if [ -t 0 ]; then
			mode=$(stty -g)
			stty -echo
		fi
		cat "$file"
		if [ -n "$mode" ]; then
			printf '\033[5n'
			while IFS= read -rsd n -t 3 reply; do
				[[ $reply == *$'\033[0' ]] && break
			done
			stty "$mode"
		fi
		printf '\033[%d;1H' "$rows"
	else
		printf 'The test cases %s are not on the disc.\n' "$file"
		[ -n "${T3_EVENTS:-}" ] && echo "T3-NO-TESTCASES $name" >"$T3_EVENTS"
	fi
	return 0
}
