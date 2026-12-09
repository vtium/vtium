#!/bin/bash
# Reads the acceptance pass's records (ADR-1501), the markdown files accept.sh
# writes: a list of what the pass ran on, then a table of each page's answer
# (yes, no, unsure, skip, or - for none yet) and comment.
#
#   feedback.sh [--dir DIR] [PASS]          one pass: its build, then each page's
#                                           answer and comment (default: the newest),
#                                           then the pages answered no, each
#                                           regression marked, and the skips
#   feedback.sh [--dir DIR] --list          every pass, oldest first
#   feedback.sh [--dir DIR] --compare A B   the pages whose answer differs from
#                                           pass A to pass B, warning first when they
#                                           ran on different hardware and naming a
#                                           blink style, render path or vtlook
#                                           that differs; exits 1 when a page went
#                                           from yes to no; a page that one pass
#                                           has and the other has as tests on the
#                                           card is paired with those tests
#   feedback.sh [--dir DIR] --compare       the same for the two newest passes
#   feedback.sh [--dir DIR] --save [--into OUT] [--dry-run] [PASS]
#                                           copies the pass (default: the newest)
#                                           into OUT under the name it is
#                                           committed by, and prints that path
#   feedback.sh [--dir DIR] --newest LABEL [--pages TEXT]
#                                           the path of the newest pass of LABEL;
#                                           with --pages, the newest whose pages
#                                           line is TEXT, a full pass when TEXT
#                                           is empty
#   feedback.sh --tsv PASS                  the pass as tab-separated lines
#
# --compare reads card.map beside this script, which names each page that
# became tests on the test card (ADR-1517 D1) and those tests. When one pass
# has such a page and the other has not, the comparison sets the page's
# answer beside each of its tests' answers in the other pass, as a row
# "PAGE -> TEST", and marks a pair that went from yes to no. So a pass from
# before the card took a page over compares with one from after.
#
# PASS is a pass's id in DIR, or the path of a record, such as one committed
# under docs/acceptance/. DIR is ACCEPT_DIR, else
# $XDG_STATE_HOME/vtium/acceptance (~/.local/state/vtium/acceptance), where
# accept.sh keeps the passes. The newest pass is the one started last.
#
# --save puts a pass where the steering session commits it, one for each
# render path on the build of each batch that goes from stage to main
# (ADR-1501 D8): OUT, by default this checkout's docs/acceptance/, as
# <YYYY-MM-DD>-<git describe>-<render path>.md, from the day the pass
# started, the build its label names and the path its record names. A pass
# run with a vtlook (make vt-accept LOOK=NAME) gets -<vtlook> after the
# render path, so it never takes the name of the plain pass. It
# refuses a pass of another label than a review run's, "vtium dev build
# <git describe>", a pass that names no render path, and a file already
# there. --dry-run prints the path and writes nothing.
set -euo pipefail

usage() {
	sed -n '6,29s/^# \{0,1\}//p' "$0" >&2
	exit 2
}

die() {
	printf 'feedback: %s\n' "$*" >&2
	exit 2
}

here=$(cd "$(dirname "$(readlink -f "$0")")" && pwd)
dir=${ACCEPT_DIR:-${XDG_STATE_HOME:-$HOME/.local/state}/vtium/acceptance}
into=$here/../../docs/acceptance
dry=
pages=
by_pages=
mode=show
args=()
while [ $# -gt 0 ]; do
	case $1 in
	--dir) [ $# -ge 2 ] || usage; dir=$2; shift ;;
	--list) mode=list ;;
	--compare) mode=compare ;;
	--newest) [ $# -ge 2 ] || usage; mode=newest; args+=("$2"); shift ;;
	--pages) [ $# -ge 2 ] || usage; pages=$2; by_pages=1; shift ;;
	--tsv) mode=tsv ;;
	--save) mode=save ;;
	--into) [ $# -ge 2 ] || usage; into=$2; shift ;;
	--dry-run) dry=1 ;;
	-*) usage ;;
	*) args+=("$1") ;;
	esac
	shift
done

# A record as tab-separated lines: "#KEY value" for each line of its list,
# then "PAGE answer comment" for each row of its table, the comment with its
# backslashes doubled and each line break as \n. The cells' escapes, as
# accept.sh writes them, are undone: \\ and \| in the comment, then <br>, &lt;,
# &gt; and &amp;.
tsv() {
	awk '
	function unescape(s,   out, c, i) {
		out = ""
		for (i = 1; i <= length(s); i++) {
			c = substr(s, i, 1)
			if (c == "\\" && i < length(s)) c = substr(s, ++i, 1)
			out = out c
		}
		gsub(/<br>/, "\n", out)
		gsub(/&lt;/, "<", out)
		gsub(/&gt;/, ">", out)
		gsub(/&amp;/, "\\&", out)
		return out
	}
	# the cells of a row "| a | b | c |", split at each | that no backslash
	# escapes
	function cells(line, out,   n, i, c, cur) {
		n = 0
		cur = ""
		for (i = 2; i <= length(line); i++) {
			c = substr(line, i, 1)
			if (c == "\\" && i < length(line)) { cur = cur c substr(line, ++i, 1); continue }
			if (c == "|") { sub(/^ +/, "", cur); sub(/ +$/, "", cur); out[++n] = cur; cur = ""; continue }
			cur = cur c
		}
		return n
	}
	function field(s) {
		gsub(/\\/, "\\\\", s)
		gsub(/\n/, "\\n", s)
		gsub(/\t/, " ", s)
		return s
	}
	/^\| page \| answer \| comment \|$/ { table = 1; next }
	table && /^\|---/ { next }
	table && /^\| / {
		if (cells($0, c) >= 3) printf "%s\t%s\t%s\n", c[1], c[2], field(unescape(c[3]))
		next
	}
	table { table = 0; done = 1 }
	!table && !done && match($0, /^- [a-z0-9-]+: /) {
		key = substr($0, 3, RLENGTH - 4)
		printf "#%s\t%s\n", key, substr($0, RLENGTH + 1)
	}' "$1"
}

# The path of PASS: a record's path, or an id in the passes directory.
path_of() {
	if [ -f "$1" ]; then
		printf '%s' "$1"
	elif [[ $1 =~ ^[0-9T]+-[0-9]+$ ]] && [ -f "$dir/$1.md" ]; then
		printf '%s' "$dir/$1.md"
	else
		die "no pass $1 in $dir, and no such record"
	fi
}

# The records in the passes directory, oldest first. A pass id sorts as text
# by the second the pass started, and then by accept.sh's PID, which
# accept.sh pads to seven digits so that PIDs of different lengths sort as
# numbers.
records() {
	local f
	for f in "$dir"/*.md; do
		if [[ -f $f && ${f##*/} =~ ^[0-9T]+-[0-9]+\.md$ ]]; then printf '%s\n' "$f"; fi
	done | sort
}

# An awk function that prints a comment from a tab-separated line, one
# indented line for each line typed, after PREFIX: \\ is a backslash and \n
# a line break.
lines='
function lines(prefix, s,   i, c, l) {
	l = ""
	for (i = 1; i <= length(s); i++) {
		c = substr(s, i, 1)
		if (c == "\\" && i < length(s)) {
			c = substr(s, ++i, 1)
			if (c == "n") { printf "    %s%s\n", prefix, l; l = ""; continue }
		}
		l = l c
	}
	printf "    %s%s\n", prefix, l
}'

# The value of KEY in a record's tab-separated lines on stdin.
value() {
	awk -F'\t' -v k="#$1" '$1 == k { print $2; exit }'
}

case $mode in
save)
	[ ${#args[@]} -le 1 ] || usage
	if [ ${#args[@]} -eq 1 ]; then
		f=$(path_of "${args[0]}")
	else
		f=$(records | tail -n 1)
		[ -n "$f" ] || die "no passes in $dir"
	fi
	t=$(tsv "$f")
	label=$(value label <<<"$t")
	[[ $label =~ ^vtium\ dev\ build\ ([A-Za-z0-9._+-]+)$ ]] ||
		die "$f is not a pass of a review run's build: its label is '$label', not 'vtium dev build <git describe>'"
	build=${BASH_REMATCH[1]}
	render=$(value render-path <<<"$t")
	render=${render%%,*}
	[[ $render == gpu || $render == cpu ]] ||
		die "$f names no render path, so its name could not say which path it judged"
	started=$(value started <<<"$t")
	[[ $started =~ ^([0-9]{4}-[0-9]{2}-[0-9]{2})T ]] || die "$f names no day it started"
	day=${BASH_REMATCH[1]}
	look=$(value vtlook <<<"$t")
	look=${look%%,*}
	[[ -z $look || $look =~ ^[A-Za-z0-9._+-]{1,64}$ ]] || die "$f names a vtlook that is not a vtlook's name: '$look'"
	out=$(readlink -m -- "$into")/$day-$build-$render${look:+-$look}.md
	[ ! -e "$out" ] && [ ! -L "$out" ] || die "$out already holds a pass; each pass is committed once"
	if [ -z "$dry" ]; then
		mkdir -p -- "${out%/*}"
		(set -o noclobber && cat -- "$f" >"$out") || die "cannot write $out"
	fi
	printf '%s\n' "$out"
	;;
tsv)
	[ ${#args[@]} -eq 1 ] || usage
	tsv "$(path_of "${args[0]}")"
	;;
newest)
	found=
	while IFS= read -r f; do
		t=$(tsv "$f")
		[ "$(value label <<<"$t")" = "${args[0]}" ] || continue
		# A pass of only some pages has a pages line, and a full pass none.
		[ -z "$by_pages" ] || [ "$(value pages <<<"$t")" = "$pages" ] || continue
		found=$f
	done < <(records)
	[ -n "$found" ] || exit 1
	printf '%s\n' "$found"
	;;
list)
	[ ${#args[@]} -eq 0 ] || usage
	[ -n "$(records)" ] || die "no passes in $dir"
	printf '%-24s %-10s %s\n' pass answered label
	while IFS= read -r f; do
		t=$(tsv "$f")
		printf '%-24s %-10s %s\n' "$(value pass <<<"$t")" "$(value answered <<<"$t" | sed 's/ of /\//')" \
			"$(value label <<<"$t")"
	done < <(records)
	;;
show)
	[ ${#args[@]} -le 1 ] || usage
	if [ ${#args[@]} -eq 1 ]; then
		f=$(path_of "${args[0]}")
	else
		f=$(records | tail -n 1)
		[ -n "$f" ] || die "no passes in $dir"
	fi
	printf 'pass      %s\n' "$(tsv "$f" | value pass)"
	tsv "$f" | awk -F'\t' "$lines"'
	/^#/ { if ($1 != "#pass") printf "%-10s%s\n", substr($1, 2), $2; next }
	{
		if (!rows++) printf "\n%-24s  %s\n", "page", "answer"
		printf "%-24s  %s\n", $1, $2
		if ($3 != "") lines("", $3)
		if ($2 == "-") left[++nl] = $1
		if ($2 == "no") nos[++nn] = $1 (index($3, "regression: ") == 1 ? " (regression)" : "")
		if ($2 == "skip") skipped[++ns] = $1
	}
	END {
		if (nl) { printf "\nstill to answer\n"; for (i = 1; i <= nl; i++) printf "  %s\n", left[i] }
		if (nn) { printf "\nno\n"; for (i = 1; i <= nn; i++) printf "  %s\n", nos[i] }
		if (ns) { printf "\nskipped\n"; for (i = 1; i <= ns; i++) printf "  %s\n", skipped[i] }
	}'
	echo "record    $f"
	;;
compare)
	case ${#args[@]} in
	0)
		mapfile -t two < <(records | tail -n 2)
		[ ${#two[@]} -eq 2 ] || die "--compare needs two passes; $dir has ${#two[@]}"
		a=${two[0]} b=${two[1]}
		;;
	2) a=$(path_of "${args[0]}") b=$(path_of "${args[1]}") ;;
	*) usage ;;
	esac
	# card.map's lines as "M PAGE TEST", one for each test
	map=$here/card.map
	[ -f "$map" ] || die "--compare needs the card's page map, and $map is missing"
	{
		awk '!/^#/ && NF > 1 { for (i = 2; i <= NF; i++) printf "M\t%s\t%s\n", $1, $i }' "$map"
		tsv "$a" | sed 's/^/A\t/'
		tsv "$b" | sed 's/^/B\t/'
	} | awk -F'\t' "$lines"'
	$1 == "M" { if (!($2 in tests_of)) map_order[++nm] = $2; tests_of[$2] = tests_of[$2] SUBSEP $3; next }
	$2 == "#font" || $2 == "#frit" { fonts[$1, $3] = 1; order_f[++nf] = $1 SUBSEP $3; next }
	$2 == "#machine" || $2 == "#kernel" || $2 == "#gpu" || $2 == "#display" {
		hw[$1, substr($2, 2) ": " $3] = 1; order_h[++nh] = $1 SUBSEP substr($2, 2) ": " $3; next
	}
	$2 ~ /^#/ { meta[$1, substr($2, 2)] = $3; next }
	{
		if (!(($2) in seen)) { seen[$2] = 1; order[++n] = $2 }
		answer[$1, $2] = $3
		note[$1, $2] = $4
		has[$1, $2] = 1
	}
	# One row of the comparison: NAME, with pass A answer of entry PA and
	# pass B answer of entry PB, printed when the two differ.
	function row(name, pa, pb,   ra, rb, mark) {
		ra = has["A", pa] ? answer["A", pa] : "(none)"
		rb = has["B", pb] ? answer["B", pb] : "(none)"
		if (ra == rb) return
		changed++
		mark = ""
		if (ra == "yes" && rb == "no") { mark = "  <- went from yes to no"; worse[++nw] = name }
		if (!has["A", pa]) mark = "  (a page new in B)"
		if (!has["B", pb]) mark = "  (a page B does not have)"
		printf "%-24s  %-7s  %-7s%s\n", name, ra, rb, mark
		if (note["A", pa] != "") lines("A: ", note["A", pa])
		if (note["B", pb] != "") lines("B: ", note["B", pb])
	}
	END {
		for (s = 1; s <= 2; s++) {
			side = s == 1 ? "A" : "B"
			printf "%s  %s  %s, %s answered\n", side, meta[side, "pass"], meta[side, "label"], meta[side, "answered"]
		}
		for (i = 1; i <= nh; i++) {
			split(order_h[i], k, SUBSEP)
			other = k[1] == "A" ? "B" : "A"
			if ((other, k[2]) in hw) continue
			if (!hhead++) printf "\nWARNING: the two passes ran on different hardware, and each is evidence about its own only:\n"
			printf "  %s: %s\n", k[1], k[2]
		}
		# A page that one pass has and the other has not, while card.map
		# names its tests, is paired with those tests in the other pass;
		# neither the page nor its tests then stand alone.
		for (i = 1; i <= nm; i++) {
			p = map_order[i]
			if (has["A", p] == has["B", p]) continue
			old = has["A", p] ? "A" : "B"
			new = old == "A" ? "B" : "A"
			paired[p] = old
			npaired[old]++
			nt = split(substr(tests_of[p], 2), t, SUBSEP)
			for (j = 1; j <= nt; j++) taken[new, t[j]] = 1
		}
		for (s = 1; s <= 2; s++) {
			side = s == 1 ? "A" : "B"
			if (npaired[side])
				printf "\n%d page%s of %s became tests on the card in %s, and each is paired with its tests (card.map)\n",
					npaired[side], npaired[side] == 1 ? "" : "s", side, side == "A" ? "B" : "A"
		}
		printf "\n%-24s  %-7s  %-7s\n", "page", "A", "B"
		for (i = 1; i <= n; i++) {
			p = order[i]
			if (p in paired) {
				old = paired[p]
				nt = split(substr(tests_of[p], 2), t, SUBSEP)
				for (j = 1; j <= nt; j++) {
					ta = old == "A" ? p : t[j]
					tb = old == "A" ? t[j] : p
					row(p " -> " t[j], ta, tb)
				}
				continue
			}
			if (("A", p) in taken || ("B", p) in taken) continue
			row(p, p, p)
		}
		if (!changed) printf "(every page has the same answer in both)\n"
		for (i = 1; i <= nf; i++) {
			split(order_f[i], k, SUBSEP)
			other = k[1] == "A" ? "B" : "A"
			if ((other, k[2]) in fonts) continue
			if (!fhead++) printf "\nfont files that differ, so a changed page may come from a font update:\n"
			printf "  %s: %s\n", k[1], k[2]
		}
		if (meta["A", "render-path"] != meta["B", "render-path"]) {
			printf "\nthe render path differs, so a changed page may come from it:\n"
			printf "  A: %s\n  B: %s\n", meta["A", "render-path"] == "" ? "(not recorded)" : meta["A", "render-path"], meta["B", "render-path"] == "" ? "(not recorded)" : meta["B", "render-path"]
		}
		if (meta["A", "vtlook"] != meta["B", "vtlook"]) {
			printf "\nthe vtlook differs, so a changed page may come from it:\n"
			printf "  A: %s\n  B: %s\n", meta["A", "vtlook"] == "" ? "(none)" : meta["A", "vtlook"], meta["B", "vtlook"] == "" ? "(none)" : meta["B", "vtlook"]
		}
		if (meta["A", "blink-text"] != meta["B", "blink-text"]) {
			printf "\nthe blink style differs, so a changed blink page may come from it:\n"
			printf "  A: %s\n  B: %s\n", meta["A", "blink-text"] == "" ? "(not recorded)" : meta["A", "blink-text"], meta["B", "blink-text"] == "" ? "(not recorded)" : meta["B", "blink-text"]
		}
		printf "\n"
		if (nw) {
			printf "%d page%s went from yes to no:", nw, nw == 1 ? "" : "s"
			for (i = 1; i <= nw; i++) printf " %s", worse[i]
			printf "\n"
			exit 1
		}
		printf "no page went from yes to no\n"
	}' | sed 's/ *$//'
	;;
esac
