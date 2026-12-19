#!/bin/bash
# The acceptance pass (ADR-1501): the operator answers, in one pass, one
# question for each test on vtium's test card, then each page in sections/,
# in file name order, each with one key.
#
# The card's questions come first, in the card's order (ADR-1517 D1). The
# specimens binary (tools/specimens) names them, one for each test case of
# vtium's test repository (tools/testcases), and draws the card's screens for
# the terminal's grid, less the rows the walk keeps above and below them. The walk shows each question on the
# card's screen that holds its test, whole, and its footer names the test by
# its heading, in the card's heading color, with its guidance: what it looks
# like right and what it looks like wrong. The questions on one screen share
# it: the walk draws the next screen when the next question's test is on it.
# When the footer leaves the card no room for its tallest test, as on 80x25,
# the card's screen comes first and a key shows the question on a screen of
# its own. A terminal too small for the card records each question as skip,
# and says why. In the record a card question is named by its test's id, as
# in attributes/underline-styles, and its guidance is the test's look-for.
#
# A test case that names the test configurations it runs in, such as
# languages/hindi with acceptance-outline and acceptance-bitmap, is not on
# the card. The walk asks it after the card's questions, once in each font
# set it names, as it walks a page with a "# frits:" line: it switches the
# console to the font set, draws the test case alone with `specimens case`,
# and asks its question below it. The record names such a question by the
# test's id, @ and the font set's name.
#
# card.map names the pages whose checks test cases hold now. A page it names
# that is still in sections/ is retired: the walk leaves it out, unless the
# pass names it, until the maintainer has run the review once on the test
# cases that replace it.
#
# Above each screen a title card names the page or the test, the terminal
# and what the pass runs on (title_card); the specimens binary draws it, as
# it draws the card's own. Below each page a footer gives the page's
# guidance, held in its file: what a correct screen looks like (its
# "# look-for:" lines) and what a defect looks like ("# wrong-looks-like:").
# Then one key answers it:
#
#   y looks right   n looks wrong   u unsure   s skip
#   c types a comment of any length, then asks for the answer
#   r draws the page again   b goes back one page   q quits; the pass resumes later
#
# A page that exits 77 says on screen why this build cannot show it, and is
# recorded as skip. A page that exits 78 says on screen why it cannot show
# although a review run should show it, and is recorded as no, a
# regression, with a comment that starts "regression: " and gives the
# reason (common.inc's cannot_show and regression). A page whose "# frits:" line names font sets (frits, in
# sections/frits) is walked once in each: the walk switches the console to
# the frit with OSC 50 before the page, checks with OSC 50's query that it
# did, and switches back to the console's own font after. A page whose
# "# font-switch:" line names a frit switches the console to it itself, part
# way through the page, and the walk switches back after it. A frit whose
# font files are missing makes the page a skip that says why; a frit that
# vtium does not switch to makes it a regression in a review run, which
# stages the frits, and a skip in any other terminal. The walk checks the
# switch back with OSC 50's query too: when vtium does not return to the font
# it started in, the next page that needs that font is not judged in the
# wrong font, and is recorded the same way. A page that exits 77 or 78
# through common.inc gives its reason to the record as well. The record's
# list counts the no answers, the regressions among them, and the skips. Every answer rewrites the pass's record, a
# markdown file named after the pass in the passes directory: ACCEPT_DIR, else
# $XDG_STATE_HOME/vtium/acceptance (~/.local/state/vtium/acceptance). The record
# holds the build, the terminal, and each page's answer and comment; a pass
# quit part way keeps its answers, and the next run with the same label
# offers to resume it at its first unanswered page. feedback.sh prints a
# pass, lists them and compares two.
#
# It runs in any terminal as any user and needs nothing from vtium but the
# specimens binary, so the same card and pages can be compared in vtium and in
# another terminal. ACCEPT_SPECIMENS names the binary, which a review run
# stages; without it a walk by hand takes the specimens on PATH, and a review
# run (one that names ACCEPT_VTIUM_CONF) never does. The walk refuses to start
# when there is none.
#
#   accept.sh [--check | --frits] [PAGE...]
#
# PAGE names a page by its number (56), its file name without .sh
# (56-glyph-fit) or that name without its number (glyph-fit), or names
# the card's questions, card. ACCEPT_ONLY
# names more pages the same way, as one string of names separated by spaces
# or commas; make vt-accept's PAGES reaches accept.sh as ACCEPT_ONLY. The
# string is split into names and never run as shell code. With no page named,
# the card's questions and every page run; ACCEPT_NOCARD=1 leaves the card
# out, for the tests of the walk's other parts. With pages named, only those
# run, the card first when it is named, then the pages in file name order, and
# the title page and the record say that the pass is not a full pass. A name
# that matches no page refuses the pass before it starts, naming the page.
# --check prints the pages chosen, one file name without .sh per line, after
# card when the card's questions are walked, and
# exits 0, or names a page that matches none and exits 2; it draws nothing.
# --frits prints the font sets the chosen pages use, from their "# frits:"
# and "# font-switch:" lines, one name per line in sorted order, and nothing
# when they use none; it draws nothing either, and vt.sh asks it which font
# sets to check before it starts vtium.
#
# ACCEPT_LABEL names the terminal on the title page and in the record; run-vt.sh
# sets it to "vtium dev build <git describe>". ACCEPT_VT, ACCEPT_BINARY and
# ACCEPT_FEATURES, when set, name the VT, the binary and its features in the
# record, and ACCEPT_RENDER_PATH, gpu or cpu, the render path vtium was run
# on, with --hwaccel or --no-hwaccel. ACCEPT_LOOK, when set, names the vtlook
# the pass runs with, which run-vt.sh writes into the pass's vtium.conf: the
# title page and the record name it, and the pages get it, as the vtlook page
# does. A pass with a vtlook and one without, or with another, never resume
# each other. ACCEPT_NOPROMPT=1 shows the guidance, asks nothing and records
# nothing: any key goes to the next page and q quits. ACCEPT_NOPAGE=1 also waits
# for no key and leaves the last page on the screen, for checking the pages
# outside a VT. ACCEPT_PAGES names another directory of pages, for the
# tests.
#
# ACCEPT_ANSWER_WAIT sets how many seconds the walk waits for each answer
# the terminal owes it, such as the cursor's place or the font OSC 50's
# query names: a whole or decimal number above 0, 1 when unset. A slow
# machine, such as the browser demo's emulated one, can take longer than a
# second to switch to a font set it has not loaded yet, and its review sets
# a longer wait.
#
# ACCEPT_SHOTS names a directory holding the FIFOs request and reply of a
# capture server, shot.sh --serve, which make vt-accept SHOTS=1 starts. With
# it, the walk asks for a PNG of each page's screen once the page, its
# guidance and the prompt are drawn, and waits up to 60 seconds for the
# answer before it reads a key. The PNG goes beside the pass's record, in a
# directory named after the pass, as PAGE.png, and a redraw takes it again.
# The record's shots line names the directory and each screen not saved,
# with the reason, and the prompt says "no shot" when one is not saved.
set -u
shopt -u patsub_replacement 2>/dev/null || true

here=$(cd "$(dirname "$(readlink -f "$0")")" && pwd)
# shellcheck source=tools/vt/blink.inc
. "$here/blink.inc"
# shellcheck source=tools/vt/mode.inc
. "$here/mode.inc"
nopage=${ACCEPT_NOPAGE:-}
noprompt=${ACCEPT_NOPROMPT:-$nopage}
passes=${ACCEPT_DIR:-${XDG_STATE_HOME:-$HOME/.local/state}/vtium/acceptance}
label=${ACCEPT_LABEL:-unlabelled}
# A review run (run-vt.sh) names the vtium.conf it staged in
# ACCEPT_VTIUM_CONF. There vtium should switch to each frit the run staged,
# so a refused switch is a regression (status 78); in any other terminal it
# is a skip (77).
refused_status=77
[ -z "${ACCEPT_VTIUM_CONF:-}" ] || refused_status=78
# The start of the comment that marks a no as a regression: a page a review
# run should show, and that could not show.
regression_mark='regression: '
check=
case ${1:-} in --check | --frits) check=$1; shift ;; esac
# The render path the pass judges, as the record names it (ADR-1501 D3).
case ${ACCEPT_RENDER_PATH:-} in
gpu) render_path='gpu, vtium run with --hwaccel' ;;
cpu) render_path='cpu, vtium run with --no-hwaccel' ;;
*) render_path='not given' ;;
esac
# The vtlook the pass runs with, a name as vtium takes it (ADR-1304 D4).
look=${ACCEPT_LOOK:-}
[[ -z $look || $look =~ ^[A-Za-z0-9._+-]{1,64}$ ]] ||
	{ printf 'accept: ACCEPT_LOOK names a vtlook: 1 to 64 letters, digits and ._+-\n' >&2; exit 2; }
# How many seconds the walk waits for each of the terminal's answers.
answer_wait=${ACCEPT_ANSWER_WAIT:-1}
[[ $answer_wait =~ ^[0-9]+(\.[0-9]+)?$ && $answer_wait =~ [1-9] ]] ||
	{ printf 'accept: ACCEPT_ANSWER_WAIT is how many seconds to wait for the terminal: a number above 0, such as 1 or 2.5\n' >&2; exit 2; }
pass=
record=
rows=25
cols=80
key=
note=
go=
bracketed=

clear_screen() {
	printf '\033[0m\033[H\033[2J\033[3J'
}

# What a page or a card screen may have changed, put back before the next
# one: the pen; the card's own reset (`specimens reset`, the card's RESET),
# which puts back the palette, the default colors, the whole-screen reverse
# video and the scroll region; the cursor's shape and visibility; and kitty
# pictures. card_reset holds the card's bytes once the specimens binary is
# found.
card_reset=
reset_terminal() {
	printf '\033[0m%s\033[7 q\033[?25h\033_Ga=d,d=A,q=2\033\\' "$card_reset"
}

read_size() {
	local s
	s=$(stty size 2>/dev/null </dev/tty) || s=
	rows=${s% *}
	cols=${s#* }
	[[ $rows =~ ^[1-9][0-9]*$ && $cols =~ ^[1-9][0-9]*$ ]] || { rows=25; cols=80; }
}

# A mark for the title card's bar when the terminal is smaller than the 80x25
# the pages are made for: a font switch changes the grid, so the size is read
# before each page.
small_mark() {
	[ "$rows" -lt 25 ] || [ "$cols" -lt 80 ] || return 0
	printf '(%sx%s, smaller than 80x25)' "$cols" "$rows"
}

# The title card each screen of the walk opens with, the specimens' own
# (title::card in tools/specimens/src/title.rs, which `specimens title`
# prints): on row 1 a bar in bold reverse video across the terminal's width,
# TITLE on its left and on its right what the pass runs on, the render path,
# the vtlook and the grid; on row 2, when FACTS is set, a row of facts, each
# label plain and each value bold: the terminal, the font set FONT, else the
# one the terminal names, and the cell and the text area in pixels when the
# terminal gives them; then a rule of ─ across the width. The walk chooses
# what fits one row of each, and the specimens draw it. The screen below the
# card starts on row card_top, where the cursor is left.
card_top=3
title_rows=()
title_card() {
	local mark row=2
	mark=$(small_mark)
	# the terminal is asked first, so its answers come before the card
	[ -z "${2:-}" ] || winops
	fact_args=()
	[ -z "${2:-}" ] || facts_row "${3:-}"
	title_rows "$1" "$mark"
	printf '%s' "${title_rows[0]}"
	if [ ${#title_rows[@]} -gt 2 ]; then
		printf '\033[2;1H%s' "${title_rows[1]}"
		row=3
	fi
	printf '\033[%d;1H%s' "$row" "${title_rows[-1]}"
	card_top=$((row + 1))
	printf '\033[%d;1H' "$card_top"
}

# The title card's rows, from `specimens title`, into title_rows: its bar,
# with TITLE on the left and on the right the render path, the vtlook and the
# grid, or MARK in its place, in red; the facts in fact_args; and its rule.
# What does not fit the width goes, from the words "render path" on, and
# last TITLE's end.
title_rows() {
	local left=" $1" mark=$2 right path=${render_path%%,*} grid
	grid=${mark:-${cols}x$rows}
	for right in "render path $path${look:+, vtlook $look}  $grid " \
		"$path${look:+, vtlook $look}  $grid " "$grid " ''; do
		[ $((${#left} + ${#right} + 1)) -gt "$cols" ] || break
	done
	mapfile -t title_rows < <("$specimens" title "$cols" "$1" "${right% }" "${fact_args[@]}")
	[ ${#title_rows[@]} -ge 2 ] || title_rows=('' '')
	[ -z "$mark" ] || [ -z "$right" ] ||
		title_rows[0]=${title_rows[0]/"$mark"/$'\033[31m'"$mark"$'\033[39m'}
}

# The title card's facts, as names and values in turn into fact_args: the
# terminal, the font set FONT or the one the terminal names now, and the cell
# and the text area in pixels, from what winops last read, as many as fit one
# row of the width. The terminal's name is cut short first, in its middle so
# that its start and its end, such as a build's commit, stay, to no less than
# 12 characters; then the facts at the end go.
fact_args=()
facts_row() {
	local names=(terminal) values=("$(one_line "$label")") font=$1 i n len
	values[0]=${values[0]//[[:cntrl:]]/ }
	font=${font:-$now_font}
	[ -z "$font" ] || { names+=(set) values+=("$font"); }
	[ -z "$cell_px" ] || { names+=(cell) values+=("$cell_px"); }
	[ -z "$area_px" ] || { names+=(area) values+=("$area_px"); }
	while :; do
		len=$((1 + 2 * (${#names[@]} - 1)))
		for i in "${!names[@]}"; do len=$((len + ${#names[i]} + 1 + ${#values[i]})); done
		[ "$len" -gt "$cols" ] || break
		n=$((${#values[0]} - (len - cols) - 3))
		if [ "$n" -ge 12 ]; then
			values[0]=${values[0]:0:$((n / 2))}...${values[0]: -$((n - n / 2))}
		elif [ ${#names[@]} -gt 1 ]; then
			unset 'names[-1]' 'values[-1]'
		else
			values[0]=${values[0]:0:$((cols - 11 > 0 ? cols - 11 : 0))}
			break
		fi
	done
	fact_args=()
	for i in "${!names[@]}"; do fact_args+=("${names[i]}" "${values[i]}"); done
}

# What the terminal says of its cell and its text area in pixels (XTWINOPS
# 16 and 14) and of its font (OSC 50's query), into cell_px, area_px and
# now_font, each empty when it says nothing.
cell_px=
area_px=
now_font=
winops() {
	local r
	cell_px='' area_px='' now_font=''
	r=$(ask_closed $'\033[16t\033[14t\033]50;?\a') || return 0
	[[ $r =~ $'\033'\[6\;([0-9]+)\;([0-9]+)t ]] && cell_px=${BASH_REMATCH[2]}x${BASH_REMATCH[1]}
	[[ $r =~ $'\033'\[4\;([0-9]+)\;([0-9]+)t ]] && area_px=${BASH_REMATCH[2]}x${BASH_REMATCH[1]}
	[[ $r =~ \]50\;([[:alnum:]._+-]{1,64})($'\a'|$'\033') ]] && now_font=${BASH_REMATCH[1]}
	return 0
}

# Whether a page H rows high, with a footer of F rows, gets the title card's
# facts row: it does, unless that row alone keeps the page and its footer,
# or the page itself, from fitting the screen.
facts_fit() {
	local h=$1 f=$2
	! { [ $((4 + h + f)) -gt "$rows" ] && [ $((3 + h + f)) -le "$rows" ]; } &&
		! { [ $((4 + h)) -gt "$rows" ] && [ $((3 + h)) -le "$rows" ]; }
}

# Reads one key into $key. An escape sequence (an arrow key, a late reply from
# the terminal) is read whole and returned as ESC, so its bytes are never taken
# for keys. So is a paste: the walk turns on bracketed paste (DECSET 2004), so
# the terminal sends pasted text between ESC [ 200 ~ and ESC [ 201 ~, and the
# walk drops it whole, so a pasted y, n, c or q never answers a page.
read_key() {
	local c seq=
	# the rest of a paste whose start drain dropped
	[ -z "$in_paste" ] || skip_paste
	IFS= read -rsn1 key </dev/tty || exit 0
	[ "$key" = $'\033' ] || return 0
	if IFS= read -rsn1 -t 0.05 c </dev/tty && [ "$c" = '[' ]; then
		# a CSI sequence: parameters, then a final byte from @ to ~
		while IFS= read -rsn1 -t 0.05 c </dev/tty; do
			seq+=$c
			case $c in [@-~]) break ;; esac
		done
	fi
	if [ "$seq" = '200~' ]; then
		skip_paste
	else
		drain
	fi
}

# Reads a paste after its start, up to and with its end, ESC [ 201 ~, and drops
# it. A paste whose end does not come within a second of its last byte ends
# there, so a terminal that never sends the end cannot hang the walk; a paste
# that pauses longer than that between two of its bytes has its rest read as
# keys.
skip_paste() {
	local c tail=
	in_paste=
	while IFS= read -rsn1 -d '' -t 1 c </dev/tty; do
		tail=$tail$c
		[ ${#tail} -le 6 ] || tail=${tail:1}
		[ "$tail" != $'\033[201~' ] || return 0
	done
}

# Discards keys already typed, so a key pressed before a prompt appeared does
# not answer it, and any paste among them. A paste whose start drain reads and
# whose end has not come when drain stops leaves in_paste set, and read_key
# drops the rest of it, however long after the prompt it arrives. drain stops
# once 50 ms pass with no byte, so a paste's start marker split across writes
# more than 50 ms apart is not seen as one, and the paste's text after it is
# read as keys; terminals write the marker in one write, with the paste.
in_paste=
drain() {
	local c tail=
	while IFS= read -rsn1 -d '' -t 0.05 c </dev/tty; do
		tail=$tail$c
		[ ${#tail} -le 6 ] || tail=${tail:1}
		case $tail in
		*$'\033[200~') in_paste=1 tail='' ;;
		*$'\033[201~') in_paste='' tail='' ;;
		esac
	done
}

# Reads one key, as read_key does, for a prompt that any key answers: an
# escape sequence or a paste, which read_key returns as ESC, is no key there,
# so a paste never moves the walk on.
read_any_key() {
	read_key
	while [ "$key" = $'\033' ]; do read_key; done
}

# Shows PROMPT in reverse video on the current line and waits for a key; q ends
# the walk.
page_end() {
	[ -z "$nopage" ] || return 0
	printf '\033[7m %s \033[0m' "$1"
	read_any_key
	case $key in q | Q) clear_screen; exit 0 ;; esac
}

name_of() {
	local n=${1##*/}
	n=${n%.sh}
	printf '%s' "${n#[0-9][0-9]-}"
}

id_of() {
	local n=${1##*/}
	printf '%s' "${n%.sh}"
}

# Entry I's id in the record: a card question's test id, as in
# attributes/underline-styles; a page's file name without .sh; and for a
# page or a test case walked in a frit, @ and the frit's name.
entry_id() {
	if [ -n "${tests[$1]}" ]; then
		printf '%s%s' "${tests[$1]}" "${frits[$1]:+@${frits[$1]}}"
		return
	fi
	printf '%s%s' "$(id_of "${pages[$1]}")" "${frits[$1]:+@${frits[$1]}}"
}

# Entry I's name on the screen: a card question's test id, or the page's
# name, and the frit it is walked in.
entry_name() {
	if [ -n "${tests[$1]}" ]; then
		printf '%s%s' "${tests[$1]}" "${frits[$1]:+ @ ${frits[$1]}}"
		return
	fi
	printf '%s%s' "$(name_of "${pages[$1]}")" "${frits[$1]:+ @ ${frits[$1]}}"
}

# Whether entry I is asked on the card's screens: a test case the card shows,
# not one the walk draws alone in a frit.
on_card() {
	[ -n "${tests[$1]}" ] && [ -z "${frits[$1]}" ]
}

# A page's metadata lines "# KEY: text", joined into one line.
meta() {
	sed -n "s/^# $1: //p" "$2" | paste -sd' ' -
}

# TEXT folded to the screen's width, after a ten-column LABEL on the first
# line and under it on the others.
wrapped() {
	local label=$1 line
	[ -n "$2" ] || return 0
	while IFS= read -r line; do
		printf '%-10s%s\n' "$label" "${line% }"
		label=
	done < <(printf '%s\n' "$2" | fold -s -w $((cols - 11)))
}

# The footer of entry I, without its prompt line, into foot[]: for a page, a
# blank line and the guidance; for a card question, the test's heading in the
# card's heading color, and its guidance.
footer_lines() {
	local f=${pages[$1]} id=${tests[$1]}
	if [ -n "$id" ]; then
		mapfile -t foot < <(
			printf '%-10s\033[33m%s\033[m\n' 'test:' "${q_heading[$id]}"
			wrapped 'right:' "${q_right[$id]}"
			wrapped 'wrong:' "${q_wrong[$id]}"
		)
		return
	fi
	mapfile -t foot < <(
		echo
		wrapped 'right:' "$(meta look-for "$f")"
		wrapped 'wrong:' "$(meta wrong-looks-like "$f")"
	)
}

# The card's questions (ADR-1517 D1): one for each test case, in the
# repository's order, from `specimens questions`. card_ids lists the tests'
# ids, and q_heading, q_right and q_wrong give each id's heading and
# guidance. q_sets gives the font sets a test case the card leaves out is
# asked in, from the test configurations it names, separated by spaces, and
# is empty for a test case on the card.
card_ids=()
declare -A q_heading=() q_right=() q_wrong=() q_sets=()
load_card() {
	local line id h r w
	while IFS= read -r line; do
		id=${line%%$'\t'*} line=${line#*$'\t'}
		h=${line%%$'\t'*} line=${line#*$'\t'}
		r=${line%%$'\t'*} line=${line#*$'\t'}
		w=${line%%$'\t'*}
		card_ids+=("$id")
		q_heading[$id]=$h q_right[$id]=$r q_wrong[$id]=$w q_sets[$id]=
		[ "$w" = "$line" ] || q_sets[$id]=${line#*$'\t'}
		q_sets[$id]=${q_sets[$id]//,/ }
	done < <("$specimens" questions "$here/sections/frits")
	[ ${#card_ids[@]} -gt 0 ] ||
		{ printf 'accept: %s questions names no test on the card\n' "$specimens" >&2; exit 2; }
}

# How the card's screens fit the terminal's grid, planned once a grid: the
# walk keeps the title card's rows at the top, and below the card the rows of
# the tallest footer among the card's questions and the prompt. The plan takes
# the first that gives the card a layout (`specimens screens`): the title card
# with its facts row, then without it; then each again with the footer on a
# screen of its own, after the card's screen. screen_mode is below, own, or
# none when the card fits no way, with screen_why saying why; screen_facts is
# 1 when the title card has its facts row; screen_rows is the card's rows; and
# screen_of[ID] is the screen, from 1, that shows the test ID.
screen_grid=
screen_mode=
screen_facts=
screen_rows=
screen_why=
declare -A screen_of=()
screen_plan() {
	local grid=${cols}x$rows most=0 id try facts top keep out line lines
	[ "$screen_grid" != "$grid" ] || return 0
	screen_grid=$grid screen_mode=none screen_why='' screen_of=()
	# the tallest footer: the test's heading, then its guidance
	for id in "${!q_heading[@]}"; do
		[ -z "${q_sets[$id]}" ] || continue
		lines=$({
			wrapped 'right:' "${q_right[$id]}"
			wrapped 'wrong:' "${q_wrong[$id]}"
		} | wc -l)
		[ $((lines + 1)) -le "$most" ] || most=$((lines + 1))
	done
	for try in "below 1 3" "below - 2" "own 1 3" "own - 2"; do
		read -r screen_mode facts top <<<"$try"
		# the footer and the prompt below it, or the prompt alone that
		# leads to the footer's screen
		keep=$((top + 1))
		[ "$screen_mode" = own ] || keep=$((top + most + 1))
		screen_rows=$((rows - keep))
		[ "$screen_rows" -gt 0 ] || continue
		out=$("$specimens" screens "$cols" "$screen_rows" 2>/dev/null) || continue
		screen_facts=${facts#-}
		while IFS=$'\t' read -r line id; do screen_of[$id]=$line; done <<<"$out"
		return 0
	done
	screen_mode=none
	screen_why="the card's tests do not fit a terminal of ${cols}x$rows: it needs 40 columns, and rows for its tallest test, the title card and the question"
}

# The screen the card last drew whole, as GRID:SCREEN, and whether the next
# question may keep it: a question answered with one key keeps the screen for
# the next question on it, which then redraws only the bar and the footer.
screen_shown=
keep_screen=

# Whether the terminal shows the card's right-to-left screen, screen/bidi,
# asked before it as the page 68-bidi asked before it left for the card
# (ADR-1517 D1): DECRQM for mode 8, BDSM, which only a build with the bidi
# feature answers with a value other than 0. A build that answers 0 cannot
# show the screen, and the question is a skip that says so. A terminal that
# does not answer is a regression in a review run, which runs vtium, and a
# skip in any other terminal. Either way the record keeps the reason.
bidi_shown() {
	local r
	r=$(ask_closed $'\033[8$p') || r=
	if [[ ! $r =~ $'\033'\[8\;([0-4])\$y ]]; then
		unshown_why='The terminal does not answer DECRQM for mode 8, BDSM.' unshown_status=$refused_status
	elif [ "${BASH_REMATCH[1]}" = 0 ]; then
		unshown_why='vtium was built without bidirectional text: DECRQM answers mode 8 with 0.' unshown_status=77
	fi
}

# Draws card question I: the title card, then the card's screen that shows the
# test, below it; the cursor is left on the row below the card. Block 1's own
# title card names the terminal as the specimens name a display profile: its
# text area, cell and grid, and its font set. status is 77 when the card's
# screens do not fit the terminal, and as draw_page gives it when the console's
# font cannot be put back.
draw_card() {
	local id=${tests[$1]} n head=() title
	title="[$(($1 + 1))/${#pages[@]}] $(entry_name "$1")"
	unshown_why=
	restore_font || unshown_why=$why unshown_status=$why_status
	read_size
	screen_plan
	footer_lines "$1"
	if [ -z "$unshown_why" ] && [ "$screen_mode" = none ]; then
		unshown_why=$screen_why unshown_status=77
	fi
	[ -n "$unshown_why" ] || [ "$id" != screen/bidi ] || bidi_shown
	status=0
	n=${screen_of[$id]:-}
	if [ -z "$unshown_why" ] && [ -n "$keep_screen" ] && [ "$screen_mode" = below ] &&
		[ "$screen_shown" = "$screen_grid:$n" ]; then
		# the same screen: a new bar, and the footer cleared for the next
		fact_args=()
		title_rows "$title" "$(small_mark)"
		printf '\033[1;1H%s\033[%d;1H\033[J' "${title_rows[0]}" $((card_top + screen_rows))
		return
	fi
	# a screen drawn anew: what the screen before it set goes, its pictures
	# among it; a kept screen keeps its own
	reset_terminal
	screen_shown=
	clear_screen
	if [ -n "$unshown_why" ]; then
		title_card "$title" 1
		say_unshown
		return
	fi
	# the title card with its facts row asks the terminal itself
	[ -n "$screen_facts" ] || winops
	title_card "$title" "$screen_facts"
	[ -z "$area_px" ] || head+=(display "$area_px")
	[ -z "$cell_px" ] || head+=(cell "$cell_px")
	head+=(grid "${cols}x$rows")
	[ -z "$now_font" ] || head+=(set "$now_font")
	"$specimens" screen "$cols" "$screen_rows" "$n" $((card_top - 1)) "${area_px:-terminal}" "${head[@]}"
	printf '\033[%d;1H' $((card_top + screen_rows))
	[ "$screen_mode" != below ] || screen_shown=$screen_grid:$n
}

# The font set page I is drawn in, for its title card: the frit the walk
# switches to for it, or the one the page switches to itself; nothing when
# it names none, and the card names the one the terminal names.
# ACCEPT_NOPROMPT draws a frit's page in the font the terminal has.
page_font() {
	local frit=${frits[$1]}
	[ -z "$noprompt" ] || frit=
	printf '%s' "${switches[$1]:-$frit}"
}

# The rows each page took, by entry and grid, as "I:COLSxROWS", when it was
# last drawn there; drawn_at names the last page drawn and its grid.
declare -A heights=()
drawn_at=

# Page I is drawn and the cursor is on ROW: keeps the rows the page took, for
# the next time it is drawn at this grid, and succeeds when the page should
# be drawn again without the title card's facts row (facts_fit). A page that
# switched the font set changed the grid, and keeps its card as it is.
refit() {
	local h=$(($2 - card_top))
	[ -z "${switches[$1]}" ] || return 1
	heights[$drawn_at]=$h
	[ "$card_top" -eq 4 ] && ! facts_fit "$h" ${#foot[@]}
}

# Draws page I under its title card; status is the page's exit status, 77
# when this build cannot show it, 78 when a review run should show it and it
# cannot (a regression). A test case the walk shows in a frit is drawn the
# same way, its title and fixture from `specimens case` in place of a page.
status=0
unshown_why=
unshown_status=
why_file=
draw_page() {
	local frit=${frits[$1]} switch=${switches[$1]}
	screen_shown=
	reset_terminal
	unshown_why=
	# ACCEPT_NOPROMPT draws a frit's page in the font the terminal has.
	if [ -n "$frit" ] && [ -z "$noprompt" ]; then
		switch_font "$frit" || unshown_why=$why unshown_status=$why_status
	else
		restore_font || unshown_why=$why unshown_status=$why_status
	fi
	if [ -n "$switch" ] && [ -n "${missing[$switch]:-}" ]; then
		unshown_why="the font set $switch needs files this machine lacks: ${missing[$switch]}"
		unshown_status=77
	fi
	read_size
	# The facts row goes when the page, drawn at this grid before, had no
	# room for it.
	footer_lines "$1"
	drawn_at=$1:${cols}x$rows
	local facts=1
	[ -z "${heights[$drawn_at]:-}" ] || facts_fit "${heights[$drawn_at]}" ${#foot[@]} || facts=
	clear_screen
	# a page that cannot show names the font set the terminal names
	local font=
	[ -n "$unshown_why" ] || font=$(page_font "$1")
	title_card "[$(($1 + 1))/${#pages[@]}] $(entry_name "$1")" "$facts" "$font"
	status=0
	if [ -n "$unshown_why" ]; then
		say_unshown
		return
	fi
	[ -z "$why_file" ] || : >"$why_file"
	if [ -n "${tests[$1]}" ]; then
		"$specimens" case "${tests[$1]}" $((card_top - 1)) || status=$?
	else
		ACCEPT_TOP=$card_top ACCEPT_FRIT=$frit ACCEPT_WHY=$why_file bash "${pages[$1]}" || status=$?
	fi
	# A page that cannot show itself says why in the file ACCEPT_WHY names
	# (common.inc's cannot_show and regression), and the record keeps that
	# reason.
	if { [ "$status" -eq 77 ] || [ "$status" -eq 78 ]; } && [ -s "$why_file" ]; then
		unshown_why=$(<"$why_file")
	fi
	# The page switched the font set itself: the next page, or a redraw,
	# gets the console's own font back first.
	[ -z "$switch" ] || current=$switch
	[ "$status" -eq 0 ] || [ "$status" -eq 77 ] || [ "$status" -eq 78 ] ||
		printf '\n\033[31m(the page exited with status %d)\033[0m\n' "$status"
}

# Says on the screen why the entry cannot show, unshown_why, and sets status
# to unshown_status.
say_unshown() {
	status=$unshown_status
	if [ "$status" -eq 78 ]; then
		printf '  A review run should show this page, and it cannot.\n  %s\n' "$unshown_why"
		printf '  The page is recorded as no: a regression, not a skip.\n'
	else
		printf '  This build cannot show this page.\n  %s\n' "$unshown_why"
		printf '  The page is recorded as skip, not as no.\n'
	fi
}

# The terminal's answer to QUERY, up to the byte FINAL, which is dropped;
# empty when none comes within ACCEPT_ANSWER_WAIT seconds.
ask_terminal() {
	local reply='' mode
	mode=$(quiet) || return 0
	printf '%s' "$1" >/dev/tty
	IFS= read -rsd "$2" -t "$answer_wait" reply </dev/tty || reply=
	unquiet "$mode"
	printf '%s' "$reply"
}

# The terminal's answers to QUERY, read up to its answer to DA1 sent after
# it. A terminal answers in the order it is asked, and every terminal
# answers DA1, so a query in QUERY that the terminal does not answer costs
# no wait. Fails when the DA1 answer does not come within
# ACCEPT_ANSWER_WAIT seconds.
ask_closed() {
	local reply='' more mode
	mode=$(quiet) || return 1
	printf '%s\033[c' "$1" >/dev/tty
	while IFS= read -rsd c -t "$answer_wait" more </dev/tty; do
		reply+=$more
		if [[ $reply =~ $'\033'\[\?[0-9\;]*$ ]]; then
			unquiet "$mode"
			printf '%s' "${reply%$'\033[?'*}"
			return 0
		fi
		reply+=c
	done
	unquiet "$mode"
	return 1
}

# Turns the terminal's echo off for a question to it, so that its answer is
# not printed on the page, and prints what unquiet puts back: nothing when
# the walk keeps echo off itself. Fails when there is no terminal to ask.
quiet() {
	{ : >/dev/tty; } 2>/dev/null || return 1
	[ -n "$nopage" ] || return 0
	stty -g </dev/tty 2>/dev/null && stty -echo </dev/tty 2>/dev/null
	return 0
}

unquiet() {
	[ -z "$1" ] || stty "$1" </dev/tty 2>/dev/null
}

# The cursor's row, asked of the terminal (DSR 6); fails when the terminal
# does not answer within ACCEPT_ANSWER_WAIT seconds.
cursor_row() {
	local reply
	reply=$(ask_terminal $'\033[6n' R)
	reply=${reply##*[}
	reply=${reply%;*}
	[[ $reply =~ ^[0-9]+$ ]] || return 1
	printf '%s' "$reply"
}

# The font OSC 50's query names, or nothing when the terminal does not
# answer it: font operations are off, or the terminal is not vtium.
query_font() {
	local r
	r=$(ask_terminal $'\033]50;?\a' $'\a')
	[[ $r == *']50;'* ]] || return 0
	printf '%s' "${r##*]50;}"
}

# The font files frit NAME names, a path a line: outline:, file:, bdf: and
# hex: sources as they are, a kbd: source as the first file of its name in the
# console font folders, in the order the font helper searches them: kbd's
# own folder, Debian's console-setup folder and the Red Hat family's folder
# (CONSOLE_FONT_FOLDERS in crates/vtium/src/check/frits.rs). A kbd: source
# with no file is kbd:NAME. font: and builtin: sources name no file the walk can
# check. ACCEPT_FONT_ROOT stands in for / in the kbd: lookup, for the tests.
frit_files() {
	local line value d s found
	while IFS= read -r line || [ -n "$line" ]; do
		[[ $line =~ ^source=(outline|file|bdf|hex|kbd):(.+)$ ]] || continue
		value=${BASH_REMATCH[2]}
		if [ "${BASH_REMATCH[1]}" != kbd ]; then
			printf '%s\n' "$value"
			continue
		fi
		found=
		for d in /usr/share/kbd/consolefonts /usr/share/consolefonts /usr/lib/kbd/consolefonts; do
			d=${ACCEPT_FONT_ROOT:-}$d
			for s in '' .psf .psfu .psf.gz .psfu.gz; do
				[ -n "$found" ] || [ ! -f "$d/$value$s" ] || found=$d/$value$s
			done
		done
		printf '%s\n' "${found:-kbd:$value}"
	done <"$frit_dir/$1.vtfrit"
}

# The package that owns the font file PATH, with its version: as pacman
# names it, or where pacman is absent, as dpkg-query names it on Debian.
# Nothing when neither tool is installed or no package owns the file. dpkg
# lists a file that two packages share as "a, b: PATH", so each owner gets
# its version; a "diversion by" line names no owner.
font_package() {
	local line owners owner version out=
	if command -v pacman >/dev/null; then
		pacman -Qo "$1" 2>/dev/null | sed -n 's/.* is owned by //p'
		return
	fi
	command -v dpkg-query >/dev/null || return 0
	while IFS= read -r line; do
		[[ $line != "diversion by "* && $line == *": $1" ]] || continue
		owners=${line%": $1"}
	done < <(dpkg-query -S "$1" 2>/dev/null)
	[ -n "${owners:-}" ] || return 0
	IFS=, read -ra owners <<<"$owners"
	for owner in "${owners[@]}"; do
		owner=${owner# }
		version=$(dpkg-query -W -f='${Version}' "$owner" 2>/dev/null) || version=
		out+="${out:+, }$owner${version:+ $version}"
	done
	printf '%s\n' "$out"
}

# The lines the record gives the frits this walk uses: each frit file's
# SHA-256, and each font file's SHA-256 and the package that owns it, so two
# passes tell a change in vtium from a font update. missing[NAME] lists a
# frit's files this machine lacks.
font_lines=()
declare -A missing=()
font_sums() {
	local name path sum pkg
	for name in $(printf '%s\n' "${frits[@]}" "${switches[@]}" | sed '/^$/d' | sort -u); do
		if [ ! -f "$frit_dir/$name.vtfrit" ]; then
			font_lines+=("- frit: $name missing from $frit_dir")
			missing[$name]="$frit_dir/$name.vtfrit"
			continue
		fi
		sum=$(sha256sum <"$frit_dir/$name.vtfrit") sum=${sum%% *}
		font_lines+=("- frit: $name sha256 $sum")
		while IFS= read -r path; do
			if [ ! -f "$path" ]; then
				font_lines+=("- font: $name $path missing")
				missing[$name]+="${missing[$name]:+, }$path"
				continue
			fi
			sum=$(sha256sum <"$path") sum=${sum%% *}
			pkg=$(font_package "$path")
			font_lines+=("- font: $name $path sha256 $sum${pkg:+ package $pkg}")
		done < <(frit_files "$name")
	done
	fonts=$(printf '%s\n' "${font_lines[@]}" | sha256sum) fonts=${fonts%% *}
}

# Switches the console to frit NAME and checks that it did; fails with why
# set when its files are missing or vtium does not take it, and why_status
# set to the page status that failure gives (unshown_status).
why=
why_status=
current=
switch_font() {
	if [ -n "${missing[$1]:-}" ]; then
		why="the font set $1 needs files this machine lacks: ${missing[$1]}"
		why_status=77
		return 1
	fi
	[ "$current" = "$1" ] && return 0
	printf '\033]50;%s\a' "$1" >/dev/tty
	# the switch is taken when the terminal reads it: a round trip first
	cursor_row >/dev/null
	local now
	now=$(query_font)
	if [ "$now" != "$1" ]; then
		why="vtium did not switch to the font set $1: OSC 50 named '${now:-nothing}'"
		why_status=$refused_status
		return 1
	fi
	current=$1
}

# Switches the console back to the font it had when the walk started, and
# checks with OSC 50's query that it did. When vtium refuses the switch, it
# fails with why and why_status set, and current names the font the console
# stays in, so the next page says why it is not shown and is never judged in
# the wrong font.
restore_font() {
	[ -n "$current" ] || return 0
	if [ -n "$font_start" ]; then
		printf '\033]50;%s\a' "$font_start" >/dev/tty
		# a round trip, so the grid the font gives is read after it
		cursor_row >/dev/null
		local now
		now=$(query_font)
		if [ "$now" != "$font_start" ]; then
			why="vtium did not switch back to the font it started in, $font_start: OSC 50 named '${now:-nothing}'"
			why_status=$refused_status
			current=${now:-$current}
			return 1
		fi
	fi
	current=
}

# The machine the pass runs on, as lines for the record: its model, its
# kernel, each GPU or display controller with its kernel driver, and each
# connected display with its connector, the mode it runs at and where that
# comes from, its preferred mode and the make and model its EDID gives, then
# the text area vtium reports. A pass is evidence about this hardware only,
# at these modes. ACCEPT_SYSFS and ACCEPT_PROC name other roots for /sys and
# /proc, for the tests.
#
# References:
# - ADR-1501 D3: a pass is evidence about the hardware it ran on.
hardware_lines=()
hardware=
hardware_scan() {
	local sys=${ACCEPT_SYSFS:-/sys} proc=${ACCEPT_PROC:-/proc} d card c v name area slot gpu
	hardware_lines=()
	pass_modes
	v=
	for name in sys_vendor product_name product_version; do
		[ ! -r "$sys/class/dmi/id/$name" ] || v+=" $(one_line "$(cat "$sys/class/dmi/id/$name")")"
	done
	hardware_lines+=("- machine: ${v# }")
	[ -n "${v# }" ] || hardware_lines[-1]="- machine: not given by /sys/class/dmi"
	hardware_lines+=("- kernel: $(cat "$proc/sys/kernel/osrelease" 2>/dev/null || echo unknown)")
	for card in "$sys"/class/drm/card[0-9]*; do
		[[ ${card##*/} =~ ^card[0-9]+$ ]] || continue
		d=$card/device
		slot=$(readlink "$d" 2>/dev/null) slot=${slot##*/}
		name=
		if [ -z "${ACCEPT_SYSFS:-}" ] && [ -n "$slot" ] && command -v lspci >/dev/null; then
			name=$(lspci -s "$slot" 2>/dev/null | cut -d' ' -f2- | head -n 1)
		fi
		v=$(readlink "$d/driver" 2>/dev/null) v=${v##*/}
		hardware_lines+=("- gpu: ${card##*/} driver ${v:-none}, $(cat "$d/vendor" 2>/dev/null || echo ?):$(cat "$d/device" 2>/dev/null || echo ?) at ${slot:-?}${name:+, $(one_line "$name")}")
		gpu=
		if [ -z "${ACCEPT_SYSFS:-}" ] && command -v udevadm >/dev/null; then
			gpu=$(udevadm info -q property -p "$(readlink -f "$card")" 2>/dev/null | sed -n 's/^ID_PATH=//p')
		fi
		[ -n "$gpu" ] || [ -z "$slot" ] || gpu=pci-$slot
		for c in "$card"-*; do
			[ "$(cat "$c/status" 2>/dev/null)" = connected ] || continue
			hardware_lines+=("- display: ${c##*/card[0-9]-}, $(display_mode "$gpu" "${c##*/card[0-9]-}" "$c/modes"), $(edid_name "$c/edid")")
		done
	done
	area=$(ask_terminal $'\033[14t' t)
	[[ $area =~ \[4\;([0-9]+)\;([0-9]+)$ ]] && area="${BASH_REMATCH[2]}x${BASH_REMATCH[1]} pixels" || area="no answer"
	hardware_lines+=("- text-area: $area, as vtium reports it (XTWINOPS 14)")
	hardware=$(printf '%s\n' "${hardware_lines[@]}" | grep -v '^- text-area' | sha256sum) hardware=${hardware%% *}
}

# The display-mode lines vtium is given, and where they come from: from
# ACCEPT_MODES and ACCEPT_MODE_FROM, which run-vt.sh sets, else from the
# vtium.conf that ACCEPT_VTIUM_CONF names, else /etc/vtium/vtium.conf, as
# when the pass runs by hand in a login of vtium's own.
modes=()
modes_from=
pass_modes() {
	local conf=${ACCEPT_VTIUM_CONF:-/etc/vtium/vtium.conf}
	if [ -n "${ACCEPT_MODE_FROM+set}" ]; then
		read -ra modes <<<"${ACCEPT_MODES:-}"
		modes_from=$(one_line "$ACCEPT_MODE_FROM")
	elif [ -r "$conf" ]; then
		mapfile -t modes < <(vt_mode_lines "$conf")
		modes_from=$conf
	fi
}

# display_mode GPU CONNECTOR MODES: the mode the display on CONNECTOR of the
# card at GPU runs at, for the record, from the lines pass_modes read and the
# connector's list of modes, the file MODES, whose first line is the
# preferred mode. vtium runs a display at its preferred mode when the display
# offers no mode of the size its line names.
display_mode() {
	local preferred line size
	preferred=$(head -n 1 "$3" 2>/dev/null) || preferred=
	preferred=${preferred:-unknown}
	line=$(vt_mode_pick "$1" "$2" "${modes[@]}")
	case $line in
	'') printf 'runs at its preferred mode %s' "$preferred" ;;
	use-original-mode) printf 'keeps the mode the console showed, from %s (use-original-mode), preferred mode %s' "$modes_from" "$preferred" ;;
	*)
		size=${line##*[]=]} size=${size%@*}
		if grep -qxF -e "$size" -e "${size}i" "$3" 2>/dev/null; then
			printf 'runs at %s from %s (%s), preferred mode %s' "${line##*[]=]}" "$modes_from" "$line" "$preferred"
		else
			printf 'runs at its preferred mode %s, since it offers no %s for %s (%s)' "$preferred" "$size" "$modes_from" "$line"
		fi ;;
	esac
}

# The make and model an EDID file holds: the manufacturer's three letters,
# the product code and the monitor's name descriptor, or why there are none.
edid_name() {
	local b o i n v
	[ -s "$1" ] || { printf 'no EDID'; return; }
	read -ra b < <(od -An -tu1 -v "$1" | tr -s ' \n' '  ')
	[ ${#b[@]} -ge 128 ] || { printf 'EDID too short'; return; }
	v=$((b[8] << 8 | b[9]))
	printf 'EDID make %b%b%b' "\\x$(printf %x $(((v >> 10 & 31) + 64)))" \
		"\\x$(printf %x $(((v >> 5 & 31) + 64)))" "\\x$(printf %x $(((v & 31) + 64)))"
	printf ' product 0x%04X' $((b[10] | b[11] << 8))
	for o in 54 72 90 108; do
		[ "${b[o]}" -eq 0 ] && [ "${b[o + 1]}" -eq 0 ] && [ "${b[o + 3]}" -eq 252 ] || continue
		n=
		for ((i = o + 5; i < o + 18; i++)); do
			[ "${b[i]}" -ne 10 ] || break
			[ "${b[i]}" -lt 32 ] || [ "${b[i]}" -gt 126 ] || n+=$(printf "\\x$(printf %x "${b[i]}")")
		done
		printf ' model %s' "$(printf '%b' "${n% }")"
	done
}

# A value for one line of the record's list: tabs and line breaks become
# spaces.
one_line() {
	local s=${1//$'\t'/ }
	s=${s//$'\n'/ }
	printf '%s' "${s//$'\r'/ }"
}

# A comment as one cell of the record's table: &, < and > as entities, a
# backslash as \\, | as \|, a tab as a space and a line break as <br>.
# feedback.sh reads it back.
cell() {
	local s=${1//&/&amp;}
	s=${s//</&lt;}
	s=${s//>/&gt;}
	s=${s//\\/\\\\}
	s=${s//|/\\|}
	s=${s//$'\t'/ }
	s=${s//$'\r'/}
	printf '%s' "${s//$'\n'/<br>}"
}

# Creates the passes directory, mode 0700 under a parent of the user's, and
# sets recording, or why_not when it cannot be written. Like the guide's log, a
# record goes only into a directory of the user's own.
recording=
why_not=
init_passes() {
	mkdir -p -- "$(dirname -- "$passes")" 2>/dev/null
	[ -e "$passes" ] || [ -L "$passes" ] || mkdir -m 0700 -- "$passes" 2>/dev/null
	if [ -L "$passes" ] || [ ! -d "$passes" ] || [ ! -O "$passes" ] || [ "$(stat -c %a -- "$passes")" != 700 ]; then
		why_not="$passes is a symlink, or not a directory of yours alone"
	elif [ ! -w "$passes" ]; then
		why_not="$passes cannot be written"
	else
		recording=1
	fi
}

# The pass's answers, by page index, and what the record says of the build.
answers=()
notes=()
extra=()
started=
da1=

# A new pass id: the second the pass starts and accept.sh's PID. The PID is
# padded with zeros to seven digits, the most a Linux PID has (the kernel's
# PID_MAX_LIMIT is 4194304). Two passes that start in the same second then
# sort as text in the order the kernel gave out their PIDs, and feedback.sh
# finds the newest pass by that order.
new_pass() {
	pass=$(printf '%s-%07d' "$(date +%Y%m%dT%H%M%S)" "$$")
	record=$passes/$pass.md
	started=$(date -Iseconds)
	answers=()
	notes=()
	extra=()
}

# Writes the whole record of the pass, through a file beside it renamed into
# place, so a record is never seen half written.
write_record() {
	local i n=0 tmp f
	[ -n "$recording" ] || return 0
	for i in "${!pages[@]}"; do [ -z "${answers[$i]:-}" ] || n=$((n + 1)); done
	tmp=$passes/.$pass.md.new
	{
		printf '# vtium acceptance pass %s\n\n' "$pass"
		printf -- '- pass: %s\n' "$pass"
		printf -- '- label: %s\n' "$(one_line "$label")"
		printf -- '- vt: %s\n' "$(one_line "${ACCEPT_VT:-not given}")"
		printf -- '- binary: %s\n' "$(one_line "${ACCEPT_BINARY:-not given}")"
		printf -- '- features: %s\n' "$(one_line "${ACCEPT_FEATURES:-not given}")"
		printf -- '- render-path: %s\n' "$render_path"
		[ -z "$look" ] || printf -- '- vtlook: %s, which the pass'"'"'s vtium.conf names: vtlook = %s\n' "$look" "$look"
		printf -- '- terminal: TERM=%s, %s rows by %s columns at the start\n' "$(one_line "${TERM:-unset}")" "$start_rows" "$start_cols"
		printf -- '- da1: %s\n' "${da1:-no answer}"
		printf '%s\n' "${hardware_lines[@]}"
		printf -- '- hardware: %s; this pass is evidence about the hardware above only\n' "$hardware"
		printf -- '- font-start: %s\n' "${font_start:-no answer to the OSC 50 query}"
		printf -- '- blink-text: %s (%s); the pages that blink text are judged in it\n' "$blink_style" "$(one_line "$blink_source")"
		[ ${#font_lines[@]} -eq 0 ] || printf '%s\n' "${font_lines[@]}"
		printf -- '- fonts: %s\n' "$fonts"
		printf -- '- started: %s\n' "$started"
		printf -- '- updated: %s\n' "$(date -Iseconds)"
		[ -z "$only" ] || printf -- '- pages: %s\n' "$only"
		[ -z "$shots" ] || printf -- '- shots: %s\n' "$(one_line "$(shots_line)")"
		printf -- '- answered: %d of %d\n' "$n" ${#pages[@]}
		tally
		printf -- '- no: %d, %d of them regressions: pages a review run should show and that could not show\n' "$no" "$regressions"
		printf -- '- skip: %d\n\n' "$skips"
		printf '| page | answer | comment |\n|---|---|---|\n'
		for i in "${!pages[@]}"; do
			printf '| %s | %s | %s |\n' "$(entry_id "$i")" "${answers[$i]:--}" "$(cell "${notes[$i]:-}")"
		done
		for f in "${extra[@]}"; do printf '%s\n' "$f"; done
		printf '\n## What each page shows when it is right\n\n'
		local -A said=()
		for i in "${!pages[@]}"; do
			[ -n "${tests[$i]}" ] && [ -z "${said[${tests[$i]}]:-}" ] || continue
			said[${tests[$i]}]=1
			printf -- '- %s: %s\n' "${tests[$i]}" "$(one_line "${q_right[${tests[$i]}]}")"
		done
		for f in "${files[@]}"; do
			printf -- '- %s: %s\n' "$(id_of "$f")" "$(meta look-for "$f")"
		done
	} >"$tmp" 2>/dev/null && mv -f -- "$tmp" "$record" || {
		rm -f -- "$tmp"
		recording='' why_not="writing $record failed"
	}
}

# Counts the pass's answers: no, the regressions among them, and skips.
no=0
regressions=0
skips=0
tally() {
	local i
	no=0 regressions=0 skips=0
	for i in "${!pages[@]}"; do
		case ${answers[$i]:-} in
		no)
			no=$((no + 1))
			[[ ${notes[$i]:-} != "$regression_mark"* ]] || regressions=$((regressions + 1))
			;;
		skip) skips=$((skips + 1)) ;;
		esac
	done
}

# Records ANSWER for page I with the comment typed for it.
rate() {
	answers[$1]=$2
	notes[$1]=$note
	write_record
}

# Reads back the newest pass in the passes directory whose label is this
# run's, when it still has a page of this run's without an answer: sets pass,
# record, started, answers, notes and extra, and returns 0. feedback.sh
# finds the pass and reads its record; a comment comes back with its
# backslashes doubled and its line breaks as \n, which printf %b undoes.
resumable() {
	local newest k v comment i found limit='' seen_look=''
	newest=$("$here/feedback.sh" --dir "$passes" --newest "$label" --pages "$only" 2>/dev/null) || return 1
	[ -n "$newest" ] || return 1
	answers=() notes=() extra=()
	while IFS=$'\t' read -r k v comment; do
		case $k in
		'#pass') pass=$v ;;
		'#started') started=$v ;;
		'#fonts') [ "$v" = "$fonts" ] || return 1 ;;
		'#hardware') [ "${v%%;*}" = "$hardware" ] || return 1 ;;
		'#render-path') [ "$v" = "$render_path" ] || return 1 ;;
		'#pages') limit=$v ;;
		'#vtlook') seen_look=${v%%,*} ;;
		'#'*) ;;
		*)
			found=
			for i in "${!pages[@]}"; do
				[ "$(entry_id "$i")" = "$k" ] || continue
				found=1
				[ "$v" = - ] || answers[$i]=$v
				notes[$i]=$(printf '%b' "$comment")
			done
			[ -n "$found" ] || [ "$v" = - ] || extra+=("| $k | $v | $(cell "$(printf '%b' "$comment")") |")
			;;
		esac
	done < <("$here/feedback.sh" --tsv "$newest")
	[[ $pass =~ ^[0-9T]+-[0-9]+$ ]] || return 1
	# A full pass and a pass of only some pages never resume each other.
	[ "$limit" = "$only" ] || return 1
	# Nor do passes with different vtlooks, or a pass with one and one
	# without.
	[ "$seen_look" = "$look" ] || return 1
	record=$passes/$pass.md
	for i in "${!pages[@]}"; do
		[ -n "${answers[$i]:-}" ] || return 0
	done
	return 1
}

prompt() {
	printf '\r\033[K\033[7m %s \033[0m' "$1"
}

# Reads a comment of any number of lines into note, below the page so the page
# stays in view. Ctrl-D on an empty line or a line holding only "." ends it.
# Ctrl-D reaches the line editor as a key, never as the end of the walk's
# input. The line editor shows what is typed only while the terminal's echo is
# on, so echo is on for the comment. A paste is comment text. The walk turns
# the terminal's bracketed paste off while the line editor reads, and the line
# editor turns it on again for itself when its enable-bracketed-paste setting
# allows, as it does by default; it then takes a paste into the line whole,
# keeping its first line when it has several, so a pasted "." line never ends
# the comment. With that setting off in the user's inputrc, the terminal sends
# a paste as plain text, never markers the line editor would take as junk: its
# lines are typed lines, and what follows a "." line among them reaches the
# answer prompt in the same write, where drain drops it. The line editor turns
# bracketed paste off when it returns a line, so the walk turns it on again
# after the comment.
read_comment() {
	local line lines=()
	prompt 'comment: end it with Ctrl-D or a line holding only .'
	printf '\n'
	[ -z "$bracketed" ] || printf '\033[?2004l' >/dev/tty
	stty echo </dev/tty 2>/dev/null
	while :; do
		if ! IFS= read -r -e -p '> ' line </dev/tty; then
			printf '\n'
			break
		fi
		[ "$line" != . ] || break
		lines+=("$line")
	done
	stty -echo </dev/tty 2>/dev/null
	[ -z "$bracketed" ] || printf '\033[?2004h' >/dev/tty
	note=$(printf '%s\n' "${lines[@]}")
}

ask_keys='y yes  n no  u unsure  s skip  c comment  r redraw  b back  q quit'

# The capture server's FIFOs, open read-write so that neither open waits for
# the other end, and the screens it did not save, by entry id.
shots=
shot_req=
shot_rep=
declare -A shot_failed=()
open_shots() {
	local d=${ACCEPT_SHOTS:-}
	[ -n "$d" ] && [ -n "$recording" ] || return 0
	if [ -p "$d/request" ] && [ -p "$d/reply" ] &&
		exec {shot_req}<>"$d/request" {shot_rep}<>"$d/reply"; then
		shots=$passes/$pass
	else
		printf 'accept: ACCEPT_SHOTS names no directory holding the FIFOs request and reply; the pass takes no shots\n' >&2
	fi
}

# The record's shots line.
shots_line() {
	local k line="$shots, a PNG of each page's screen as the walk drew it (tools/vt/shot.sh)"
	for k in "${!shot_failed[@]}"; do
		line+="; $k not saved: ${shot_failed[$k]}"
	done
	printf '%s' "$line"
}

# Asks the capture server for a PNG of page I's screen as it is now, and
# waits for its answer; sets shot_note to " (no shot)" when none was saved.
shot_note=
take_shot() {
	local id reply
	shot_note=
	[ -n "$shots" ] || return 0
	id=$(entry_id "$1")
	id=${id//[^A-Za-z0-9._@+-]/_}
	[ -d "$shots" ] || mkdir -m 0700 -- "$shots" 2>/dev/null
	# A late answer to an earlier request is dropped.
	while read -r -t 0 -u "$shot_rep" && read -r -u "$shot_rep" reply; do :; done
	printf '%s\n' "$shots/$id.png" >&"$shot_req"
	if ! read -r -t 60 -u "$shot_rep" reply; then
		reply='failed: the capture server gave no answer in 60 seconds'
	fi
	if [[ $reply == ok\ * ]]; then
		unset 'shot_failed[$id]'
	else
		shot_failed[$id]=${reply#*: }
		shot_note=' (no shot)'
	fi
	write_record
}

# Shows page I with its footer and reads keys until one answers the page, goes
# back or quits; go says which. When the footer does not fit below the page,
# it gets a screen of its own.
ask() {
	local i=$1 row kept
	note=${notes[$i]:-}
	while :; do
		read_size
		if on_card "$i"; then
			draw_card "$i"
		else
			draw_page "$i"
		fi
		keep_screen=
		if [ "$status" -eq 77 ] || [ "$status" -eq 78 ]; then
			unshown "$i"
			return
		fi
		if on_card "$i"; then
			# the card's screen keeps the footer's rows below it, or
			# leaves the footer a screen of its own
			row=
			[ "$screen_mode" != below ] || row=$((card_top + screen_rows))
		else
			# a page that switched the font set changed the grid
			[ -z "${switches[$i]}" ] || read_size
			footer_lines "$i"
			row=$(cursor_row) || row=
			# drawn again without the facts row, which left it no room
			[ -z "$row" ] || ! refit "$i" "$row" || continue
		fi
		if [ -z "$row" ] || [ $((row + ${#foot[@]})) -gt "$rows" ]; then
			drain
			if on_card "$i"; then
				printf '\033[7m %s \033[0m' 'press a key for the question on this test'
			elif [ -n "${tests[$i]}" ]; then
				printf '\n\033[7m %s \033[0m' 'press a key for the question on this test'
			else
				printf '\n\033[7m %s \033[0m' 'press a key for the questions on this page'
			fi
			read_key
			clear_screen
			title_card "[$((i + 1))/${#pages[@]}] $(entry_name "$i"): questions" ''
		fi
		printf '%s\n' "${foot[@]}"
		drain
		prompt "$ask_keys"
		take_shot "$i"
		[ -z "$shot_note" ] || prompt "$ask_keys$shot_note"
		while :; do
			read_key
			case $key in
			y | Y | n | N | u | U | s | S)
				case $key in
				y | Y) rate "$i" yes ;;
				n | N) rate "$i" no ;;
				u | U) rate "$i" unsure ;;
				*) rate "$i" skip ;;
				esac
				# the next question on this screen keeps it
				! on_card "$i" || keep_screen=1
				go=next
				return
				;;
			c | C)
				kept=$note
				read_comment
				# An empty comment keeps the comment the page had, and
				# the page is drawn again.
				[ -n "$note" ] || { note=$kept; continue 2; }
				ask_answer "$i"
				go=next
				return
				;;
			# The page drawn again from the start, for a page whose keys
			# changed the terminal's state.
			r | R) continue 2 ;;
			b | B) [ "$i" -eq 0 ] || { go=back; return; } ;;
			q | Q) go=quit; return ;;
			esac
			prompt "$ask_keys"
		done
	done
}

# Page I said it cannot show: it is recorded at once, with its reason as the
# note, and any key goes on. Status 77, a page this build or this terminal
# cannot show, records skip; status 78, a page a review run should show,
# records no, a regression, whose note starts with regression_mark.
unshown() {
	local answer=skip
	note=${unshown_why:-this build cannot show this page}
	if [ "$status" -eq 78 ]; then
		answer=no
		note=$regression_mark${unshown_why:-a review run should show this page}
	fi
	rate "$1" "$answer"
	printf '\n'
	drain
	if [ "$answer" = no ]; then
		prompt 'recorded as no, a regression  any key: next page  b back  q quit'
	else
		prompt 'recorded as skip  any key: next page  b back  q quit'
	fi
	read_any_key
	case $key in
	b | B) [ "$1" -eq 0 ] && go=next || go=back ;;
	q | Q) go=quit ;;
	*) go=next ;;
	esac
}

# Records the comment of page I with the one-key answer that follows it.
ask_answer() {
	drain
	prompt 'y yes  n no  u unsure  s skip'
	while :; do
		read_key
		case $key in
		y | Y) rate "$1" yes; return ;;
		n | N) rate "$1" no; return ;;
		u | U) rate "$1" unsure; return ;;
		s | S) rate "$1" skip; return ;;
		esac
		prompt 'y yes  n no  u unsure  s skip'
	done
}

# The answers of this pass, then q.
summary() {
	local i id nt left=0
	reset_terminal
	clear_screen
	read_size
	title_card "vtium acceptance pass $pass" 1
	for i in "${!pages[@]}"; do
		id=$(entry_id "$i")
		nt=${notes[$i]:-}
		nt=${nt//$'\n'/ / }
		printf '  %-22s %-7s %s\n' "$id" "${answers[$i]:--}" "${nt:0:$((cols - 35))}"
		[ -n "${answers[$i]:-}" ] || left=$((left + 1))
	done
	echo
	tally
	printf '  no: %d, %d of them regressions (pages a review run should show and that could not show)\n' "$no" "$regressions"
	printf '  skip: %d\n\n' "$skips"
	if [ -n "$recording" ]; then
		[ "$left" -eq 0 ] || printf '  %d pages still to answer: the next run offers to resume this pass.\n' "$left"
		printf '  recorded in %s\n' "$record"
		printf '  tools/vt/feedback.sh prints it, and --compare sets two passes side by side\n\n'
	else
		printf '  \033[31mnot recorded: %s\033[0m\n\n' "$why_not"
	fi
	drain
	prompt 'q exit'
	while :; do
		read_key
		case $key in q | Q) return ;; esac
		prompt 'q exit'
	done
}

# Whether page file F is the one that name W names: by its number, by its
# file name without .sh, or by that name without its number.
names_page() {
	local id
	id=$(id_of "$1")
	[ "$2" = "$id" ] || [ "$2" = "$(name_of "$1")" ] || [ "$2" = "${id%%-*}" ]
}

# The pages named, from ACCEPT_ONLY and the command line. read splits
# ACCEPT_ONLY at spaces and commas into words, and expands nothing in them.
only_text=${ACCEPT_ONLY:-}
read -ra wanted <<<"${only_text//,/ }"
wanted+=("$@")
every=("${ACCEPT_PAGES:-$here/sections}"/*.sh)
for want in "${wanted[@]}"; do
	found=
	[ "$want" != card ] || found=1
	for f in "${every[@]}"; do
		! names_page "$f" "$want" || found=1
	done
	[ -n "$found" ] || { printf 'accept: no such page: %s\n' "$want" >&2; exit 2; }
done

# The retired pages: each page card.map gives to test cases, by its file name
# without .sh, whatever frit its record names it in. all holds the pages a
# full pass walks, every page but those.
declare -A retired=()
if [ -f "$here/card.map" ]; then
	while read -r line; do
		[[ $line == '#'* || $line != *' '* ]] || retired[${line%%[@ ]*}]=1
	done <"$here/card.map"
fi
all=()
for f in "${every[@]}"; do
	[ -n "${retired[$(id_of "$f")]:-}" ] || all+=("$f")
done

# The card is walked in a full pass, and in a pass that names it, unless
# ACCEPT_NOCARD=1, which walks the pages of their own alone, for the tests of
# the walk's other parts.
walk_card=
[ ${#wanted[@]} -gt 0 ] || [ -n "${ACCEPT_NOCARD:-}" ] || walk_card=1
for want in "${wanted[@]}"; do [ "$want" != card ] || walk_card=1; done

# The entries: each of the card's tests, when the card is walked, then each
# page, once in each frit its "# frits:" line names. tests[I] is entry I's
# test id, and empty for a page.
pages=()
frits=()
switches=()
tests=()
chosen=()
[ -z "$walk_card" ] || chosen+=(card)
frit_dir=${ACCEPT_PAGES:-$here/sections}/frits
for f in "${every[@]}"; do
	take=
	if [ ${#wanted[@]} -eq 0 ]; then
		[ -n "${retired[$(id_of "$f")]:-}" ] || take=1
	else
		for want in "${wanted[@]}"; do
			! names_page "$f" "$want" || take=1
		done
	fi
	[ -n "$take" ] || continue
	chosen+=("$(id_of "$f")")
	set_frits=$(meta frits "$f")
	set_switch=$(meta font-switch "$f")
	if [ -z "$set_frits" ]; then
		pages+=("$f") frits+=("") switches+=("$set_switch") tests+=("")
	else
		for fr in $set_frits; do
			pages+=("$f") frits+=("$fr") switches+=("$set_switch") tests+=("")
		done
	fi
done
[ ${#pages[@]} -gt 0 ] || [ -n "$walk_card" ] || { echo "accept: no page in ${ACCEPT_PAGES:-$here/sections}" >&2; exit 2; }

# The specimens binary draws the title card and the card's screens, and
# names the card's questions: ACCEPT_SPECIMENS names it, which a review run
# stages, else the specimens on PATH. A review run, which names its vtium.conf,
# runs only the binary it staged, so it never takes one from PATH.
find_specimens() {
	if [ -n "${ACCEPT_SPECIMENS:-}" ] || [ -n "${ACCEPT_VTIUM_CONF:-}" ]; then
		specimens=${ACCEPT_SPECIMENS:-}
	else
		specimens=$(command -v specimens || true)
	fi
	if [ -z "$specimens" ] || [ ! -f "$specimens" ] || [ ! -x "$specimens" ]; then
		printf 'accept: no specimens binary%s: build it with cargo build --release -p vtium-specimens --bin specimens, and name it in ACCEPT_SPECIMENS\n' \
			"${specimens:+ at $specimens}" >&2
		exit 2
	fi
}

# The card's entries, before the pages: a question for each test case on the
# card, in the card's order, then each test case the card leaves out, once in
# each font set it names.
card_entries() {
	local id fr ep=() ef=() es=() et=()
	load_card
	for id in "${card_ids[@]}"; do
		[ -z "${q_sets[$id]}" ] || continue
		ep+=("") ef+=("") es+=("") et+=("$id")
	done
	for id in "${card_ids[@]}"; do
		for fr in ${q_sets[$id]}; do
			ep+=("") ef+=("$fr") es+=("") et+=("$id")
		done
	done
	pages=("${ep[@]}" "${pages[@]}")
	frits=("${ef[@]}" "${frits[@]}")
	switches=("${es[@]}" "${switches[@]}")
	tests=("${et[@]}" "${tests[@]}")
}

case $check in
--check)
	printf '%s\n' "${chosen[@]}"
	exit 0 ;;
--frits)
	# the card's test cases name font sets too, which the specimens binary
	# gives
	if [ -n "$walk_card" ]; then
		find_specimens
		card_entries
	fi
	printf '%s\n' "${frits[@]}" "${switches[@]}" | tr ' ' '\n' | sed '/^$/d' | sort -u
	exit 0 ;;
esac
# A pass of only some pages says so on its title page and in its record, so
# that it never reads as a full pass. A pass resumes only a pass of the same
# pages (resumable).
only=
if [ ${#wanted[@]} -gt 0 ]; then
	only="only ${chosen[0]}"
	for ((k = 1; k < ${#chosen[@]}; k++)); do
		if [ "$k" -eq $((${#chosen[@]} - 1)) ]; then only+=" and ${chosen[k]}"; else only+=", ${chosen[k]}"; fi
	done
	only+=", of the ${#all[@]} pages; this is not a full pass"
fi
# The page files, each once.
files=()
for f in "${pages[@]}"; do
	[ "${files[*]: -1}" = "$f" ] || files+=("$f")
done

find_specimens
card_reset=$("$specimens" reset) && [ -n "$card_reset" ] ||
	{ printf 'accept: %s reset prints no reset for the card'"'"'s screens\n' "$specimens" >&2; exit 2; }
# The card's questions come first, in the card's order.
[ -z "$walk_card" ] || card_entries

[ -n "$noprompt" ] || init_passes
read_size
# The size the pass starts at, for the record; each page reads it again.
start_rows=$rows start_cols=$cols

# Echo stays off for the whole run, so neither a key typed between prompts nor
# the terminal's answer to cursor_row lands on a page. read_comment turns it on
# while a comment is typed.
#
# Line editing stays off too. read -n1 turns
# it off only while it reads, and a Ctrl-D that arrives between two reads,
# while the page or a prompt is drawn, meets a line-editing terminal: it
# becomes an end of file, which the next read receives as a NUL byte and
# drops, and that read then waits for another key. Off for the whole run,
# Ctrl-D is a key whenever it arrives.
if [ -z "$nopage" ] && tty_mode=$(stty -g </dev/tty 2>/dev/null); then
	trap 'restore_font; reset_terminal; printf "\033[?2004l" >/dev/tty; stty "$tty_mode" </dev/tty; [ -z "$why_file" ] || rm -f -- "$why_file"' EXIT
	stty -echo -icanon min 1 time 0 </dev/tty
	# Pasted text comes bracketed, so the walk can tell it from keys (read_key).
	printf '\033[?2004h' >/dev/tty
	bracketed=1
fi

# The file a page writes its reason into when it cannot show itself, for the
# record. ACCEPT_NOPROMPT records nothing, so it needs none.
if [ -z "$noprompt" ]; then
	why_file=$(mktemp "${TMPDIR:-/tmp}/vtium-accept-why.XXXXXX") || why_file=
fi

if [ -n "$noprompt" ]; then
	for i in "${!pages[@]}"; do
		if on_card "$i"; then
			read_size
			draw_card "$i"
			if [ "$status" -ne 77 ] && [ "$status" -ne 78 ]; then
				if [ "$screen_mode" = own ]; then
					page_end 'press a key for the question on this test'
					clear_screen
					title_card "[$((i + 1))/${#pages[@]}] $(entry_name "$i"): questions" ''
				fi
				printf '%s\n' "${foot[@]}"
			fi
		else
		draw_page "$i"
		[ "$status" -eq 77 ] || [ "$status" -eq 78 ] || {
			footer_lines "$i"
			if row=$(cursor_row) && refit "$i" "$row"; then
				draw_page "$i"
				footer_lines "$i"
			fi
			[ "$status" -eq 77 ] || [ "$status" -eq 78 ] || printf '%s\n' "${foot[@]}"
		}
		fi
		if [ "$i" -lt $((${#pages[@]} - 1)) ]; then
			page_end 'press a key for next, q to quit'
		else
			page_end 'end of the acceptance pass: press a key to finish'
		fi
	done
	[ -n "$nopage" ] || clear_screen
	exit 0
fi

# The terminal's DA1 answer, for the record: attribute 4 is sixel, which
# vtium offers only in a build with pictures.
da1=$(ask_terminal $'\033[c' c)
da1=${da1##*\?}
[[ $da1 =~ ^[0-9\;]+$ ]] || da1=
# The font to switch back to, and the frits' files, for the record.
font_start=$(query_font)
[[ $font_start =~ ^[[:alnum:]._+-]{1,64}$ ]] || font_start=
font_sums
hardware_scan
# The blink style the pages that blink text name, for the record.
blink_style

start=0
resume=
if [ -n "$recording" ] && resumable; then
	resume=1
	for i in "${!pages[@]}"; do
		[ -n "${answers[$i]:-}" ] || { start=$i; break; }
	done
fi

# The title page: its card names the terminal and what the pass runs on.
clear_screen
title_card 'vtium acceptance pass' 1
if [ -n "$(small_mark)" ]; then
	printf '  \033[31mThe terminal is smaller than 80x25: a page may be cut, and its\n'
	printf '  questions moved to a screen of their own.\033[0m\n'
fi
[ -z "$only" ] ||
	printf '  \033[31mpages     only %d of the %d pages: this is not a full pass\033[0m\n' ${#chosen[@]} ${#all[@]}
printf '  Each page says below it what right and wrong look like. Answer each with\n'
printf '  one key: y looks right, n looks wrong, u unsure, s skip; c types a comment\n'
printf '  first, b goes back a page, q quits, and the pass resumes later.\n'
if [ -n "$recording" ]; then
	printf '  Passes are kept in %s.\n' "$passes"
else
	printf '  \033[31mThe pass is not recorded: %s.\033[0m\n' "$why_not"
fi
# The pages' names, in four columns: with the card above, a full pass's
# title page fits 80x25.
names=()
[ -z "$walk_card" ] || names+=("card: ${#card_ids[@]} tests")
for f in "${files[@]}"; do names+=("$(name_of "$f")"); done
n=${#pages[@]} per=$(((${#names[@]} + 3) / 4))
for ((r = 0; r < per; r++)); do
	line=
	for ((c = 0; c < 4; c++)); do
		i=$((c * per + r))
		[ "$i" -lt ${#names[@]} ] || continue
		printf -v cell '%-18s' "${names[$i]:0:18}"
		line+="  $cell"
	done
	printf '%s\n' "${line% }"
done
# a blank row before the prompt, or the line that counts the entries
if [ "$n" -eq $((${#files[@]} + ${#card_ids[@]})) ]; then
	echo
else
	printf '  %d pages; some are walked once in each of several font sets.\n' "$n"
fi
if [ -n "$resume" ]; then
	k=0
	for i in "${!pages[@]}"; do [ -z "${answers[$i]:-}" ] || k=$((k + 1)); done
	printf '  Pass %s of this build stopped part way.\n\n' "$pass"
	prompt "r resume it at page $((start + 1)) ($k of $n answered)  n new pass  q quit"
	while :; do
		read_key
		case $key in
		r | R) break ;;
		n | N) resume='' start=0; break ;;
		q | Q) clear_screen; exit 0 ;;
		esac
	done
else
	prompt 'press a key to start the pass, q to quit'
	read_any_key
	case $key in q | Q) clear_screen; exit 0 ;; esac
fi
[ -n "$resume" ] || new_pass
open_shots
write_record

i=$start
while [ "$i" -lt ${#pages[@]} ]; do
	ask "$i"
	case $go in
	next) i=$((i + 1)) ;;
	back) i=$((i - 1)) ;;
	quit) break ;;
	esac
done
summary
clear_screen
