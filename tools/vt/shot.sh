#!/bin/bash
# Captures what a console shows now as a PNG at the display's own size, for
# tests and verification: make vt-shot OUT=FILE runs it, and the acceptance
# pass asks it for each page's screen when make vt-accept SHOTS=1 runs the
# pass (tools/vt/README.md).
#
#   shot.sh [--card=PATH] [--plain] [--no-prompt] --out=FILE
#   shot.sh --serve=DIR --under=PASSES [--card=PATH] [--plain]
#
# ffmpeg reads the scanout buffer with kmsgrab, its DRM capture. kmsgrab
# needs CAP_SYS_ADMIN, so the script runs that ffmpeg as root, through sudo
# when it is not root itself; --no-prompt makes sudo fail rather than ask for
# a password. Everything else, the PNG it writes among them, runs as the
# caller.
#
# The card: --card names one; without it, the script tries /dev/dri/card0,
# card1 and on in number order and takes the first whose kmsgrab opens. On a
# laptop with two cards, only the card that drives the display has a plane in
# use, and kmsgrab says "No usable planes found" on the other.
#
# The download: a GPU draws into a tiled buffer, which a plain copy reads as
# if it were linear and so scrambles. The script first detiles through
# VAAPI, the GPU's own video engine, which converts the frame to NV12 on the
# GPU. NV12 keeps one color sample for each 2x2 pixels, so the color of fine
# detail such as text edges is blurred, while brightness keeps every pixel.
# When VAAPI is missing or fails, as on a machine without intel-media-driver
# or with only dumb buffers, the script takes the plain download in bgr0,
# which is right for the linear buffers of vtium's CPU path and scrambled for
# a tiled one. --plain takes the plain download at once. The script says
# which it took.
#
# The check: a PNG of one color everywhere is a failure, since a console
# shows at least its cursor or a line of text. ffmpeg's signalstats filter
# gives the least and greatest of each YUV plane over the frame, and when
# each plane's least equals its greatest the frame is one color. That is what
# a conversion that failed quietly gives, such as VAAPI's bgr0 output on
# Intel's driver, which is all black. A scrambled frame is not one color, and
# only the eye can tell it. The script also checks that ffmpeg wrote a PNG,
# and reads its size from the PNG's header.
#
# kmsgrab reads one plane, the one the console draws on. The mouse pointer,
# which the kernel shows on a cursor plane of its own, does not appear.
#
# --serve=DIR answers the acceptance pass (accept.sh, ACCEPT_SHOTS=DIR). DIR
# holds two FIFOs, request and reply, which vt.sh makes. Each request line is
# the absolute path of the PNG to write, which must end in .png, sit in a
# directory under PASSES and name no "..". The server captures with sudo -n
# and writes one reply line: "ok WxH CARD PATH", "failed: WHY" or
# "refused: WHY". It runs until it is stopped.
#
# Exit status: 0 for a PNG written, 1 when the capture fails or the frame is
# blank (no file is left at FILE then), and 2 for a usage error.
#
# For the tests, VTIUM_VT_STANDINS names a directory holding stand-ins for
# ffmpeg and sudo, and "dri" in place of /dev/dri. As root the variable is
# refused.
set -uo pipefail

usage() {
	sed -n '7,8s/^# \{0,1\}//p' "$0" >&2
	exit 2
}

say() { printf 'vt-shot: %s\n' "$*"; }
warn() { printf 'vt-shot: %s\n' "$*" >&2; }
die() {
	warn "$*"
	exit 1
}

card=
plain=
prompt=1
out=
serve=
under=
while [ $# -gt 0 ]; do
	case $1 in
	--card=*) card=${1#*=} ;;
	--card) [ $# -gt 1 ] || usage; card=$2; shift ;;
	--plain) plain=1 ;;
	--no-prompt) prompt= ;;
	--out=*) out=${1#*=} ;;
	--out) [ $# -gt 1 ] || usage; out=$2; shift ;;
	--serve=*) serve=${1#*=} ;;
	--serve) [ $# -gt 1 ] || usage; serve=$2; shift ;;
	--under=*) under=${1#*=} ;;
	--under) [ $# -gt 1 ] || usage; under=$2; shift ;;
	-h | --help) usage ;;
	*) usage ;;
	esac
	shift
done
if [ -n "$serve" ]; then
	[ -z "$out" ] && [ -n "$under" ] || usage
else
	[ -n "$out" ] && [ -z "$under" ] || usage
fi

standins=${VTIUM_VT_STANDINS:-}
if [ -n "$standins" ]; then
	[ "$(id -u)" -ne 0 ] || die "VTIUM_VT_STANDINS is for the tests, which run without root; unset it"
	dri=$standins/dri
	sudo=$standins/sudo
	ffmpeg=$standins/ffmpeg
	[ -x "$ffmpeg" ] || ffmpeg=
else
	dri=/dev/dri
	sudo=sudo
	ffmpeg=$(command -v ffmpeg) || ffmpeg=
fi
[ -n "$ffmpeg" ] ||
	die "it needs ffmpeg, built with kmsgrab (its DRM capture) and, to detile a GPU's buffer, VAAPI"
if [ -n "$card" ]; then
	[ -c "$card" ] || { [ -n "$standins" ] && [ -f "$card" ]; } ||
		{ warn "--card names a DRM card such as /dev/dri/card1, not '$card'"; exit 2; }
fi

# ffmpeg as root, for kmsgrab.
root=()
if [ "$(id -u)" -ne 0 ]; then
	root=("$sudo")
	[ -n "$prompt" ] || root+=(-n)
	root+=(--)
fi

# The DRM cards, in number order: card2 before card10.
cards() {
	local c
	for c in "$dri"/card*; do
		[[ ${c##*/} =~ ^card[0-9]+$ ]] || continue
		[ -e "$c" ] && printf '%s\n' "$c"
	done | sort -V
}

grab=(-hide_banner -loglevel error -nostdin -f kmsgrab -i - -frames:v 1)
vaapi_filter=hwmap=derive_device=vaapi,scale_vaapi=format=nv12,hwdownload,format=nv12
plain_filter=hwdownload,format=bgr0

# capture OUT: one frame into the file OUT, from the card picked, through
# VAAPI or the plain download; sets card, path and why.
capture() {
	local target=$1 c e cs=() tried=()
	why=
	if [ -n "$card" ]; then
		cs=("$card")
	else
		mapfile -t cs < <(cards)
		[ ${#cs[@]} -gt 0 ] || { why="no DRM card under $dri"; return 1; }
	fi
	# kmsgrab opens a card whose plane shows a picture; a frame downloaded
	# and thrown away proves it.
	picked=
	for c in "${cs[@]}"; do
		if e=$("${root[@]}" "$ffmpeg" -device "$c" "${grab[@]}" -vf "$plain_filter" -f null - 2>&1 >/dev/null); then
			picked=$c
			break
		fi
		tried+=("${c##*/}: $(printf '%s\n' "$e" | sed '/^$/d' | tail -n1)")
	done
	if [ -z "$picked" ]; then
		why="no card that kmsgrab opens: $(printf '%s; ' "${tried[@]}")"
		why="${why%; }. kmsgrab needs CAP_SYS_ADMIN, so ffmpeg runs as root"
		return 1
	fi
	card_used=$picked
	path=
	if [ -z "$plain" ]; then
		if e=$("${root[@]}" "$ffmpeg" -device "$picked" "${grab[@]}" -vf "$vaapi_filter" -c:v png -f image2pipe - \
			2>&1 >"$target"); then
			path=vaapi
		else
			warn "VAAPI failed: $(printf '%s\n' "$e" | sed '/^$/d' | tail -n1)"
			warn "taking the plain download, which is right for a linear buffer such as the CPU path's and scrambles a tiled one"
		fi
	fi
	if [ -z "$path" ]; then
		if ! e=$("${root[@]}" "$ffmpeg" -device "$picked" "${grab[@]}" -vf "$plain_filter" -c:v png -f image2pipe - \
			2>&1 >"$target"); then
			why="the plain download from ${picked##*/} failed: $(printf '%s\n' "$e" | sed '/^$/d' | tail -n1)"
			return 1
		fi
		path=plain
	fi
}

# check FILE: the PNG's size into size, and a failure in why when FILE is no
# PNG or is one color.
check() {
	local f=$1 head stats n v k
	declare -A fig=()
	head=$(od -An -tx1 -v -N24 -- "$f" 2>/dev/null | tr -d ' \n')
	[[ $head == 89504e470d0a1a0a????????49484452* ]] || { why="what ffmpeg wrote is not a PNG"; return 1; }
	size=$((16#${head:32:8}))x$((16#${head:40:8}))
	stats=$("$ffmpeg" -hide_banner -nostdin -nostats -loglevel info -i "$f" \
		-vf format=yuv444p,signalstats,metadata=mode=print -f null - 2>&1)
	while IFS='=' read -r k v; do
		fig[${k##*.}]=$v
	done < <(grep -o 'lavfi\.signalstats\.[YUV]M[AI][XN]=[0-9.]*' <<<"$stats")
	n=0
	for k in Y U V; do
		[ -n "${fig[${k}MIN]:-}" ] && [ -n "${fig[${k}MAX]:-}" ] || continue
		n=$((n + 1))
		[ "${fig[${k}MIN]}" = "${fig[${k}MAX]}" ] || return 0
	done
	if [ "$n" -lt 3 ]; then
		warn "cannot tell whether the frame is blank: ffmpeg's signalstats gave no figures; look at it"
		return 0
	fi
	why="the frame is one color everywhere (Y U V = ${fig[YMIN]} ${fig[UMIN]} ${fig[VMIN]}): a blank capture, not the screen"
	return 1
}

# shoot OUT: capture, check and move into place; prints the line said on
# success, and sets why on failure.
shoot() {
	local target=$1 tmp
	tmp=$(mktemp "$(dirname -- "$target")/.vt-shot.XXXXXX") || { why="cannot write in $(dirname -- "$target")"; return 1; }
	if capture "$tmp" && check "$tmp" && mv -f -- "$tmp" "$target"; then
		done_line="$size $card_used $target"
		return 0
	fi
	rm -f -- "$tmp"
	[ -n "$why" ] || why="cannot move the capture to $target"
	return 1
}

notes() {
	[ ${#root[@]} -eq 0 ] || warn "kmsgrab needs root (CAP_SYS_ADMIN): ffmpeg runs through sudo"
	warn "the mouse pointer, on a cursor plane of its own, does not appear"
}

if [ -z "$serve" ]; then
	notes
	shoot "$out" || die "$why"
	if [ "$path" = vaapi ]; then
		say "detiled through VAAPI"
		warn "NV12 keeps one color sample for each 2x2 pixels: color at half resolution, brightness at full"
	else
		say "took the plain download"
	fi
	say "a $size PNG from $card_used in $out"
	exit 0
fi

# The server. sudo -n, since no one is at this terminal to type a password.
[ ${#root[@]} -eq 0 ] || root=("$sudo" -n --)
[ -p "$serve/request" ] && [ -p "$serve/reply" ] || die "--serve names a directory holding the FIFOs request and reply"
under=$(readlink -m -- "$under")
exec 3<>"$serve/request" 4<>"$serve/reply" || die "cannot open the FIFOs in $serve"
notes
while IFS= read -r -u 3 req; do
	if [[ ${#req} -gt 4096 || $req != /* || $req != *.png || $req == *[[:cntrl:]]* || /$req/ == */../* ||
		/$req/ == */./* || ${req%/*} != "$under"/* ]]; then
		reply="refused: not a .png path in a directory under $under"
	elif [ -L "${req%/*}" ] || [ ! -d "${req%/*}" ] || [ ! -O "${req%/*}" ]; then
		reply="refused: ${req%/*} is not a directory of yours"
	elif shoot "$req"; then
		reply="ok $done_line"
	else
		reply="failed: $why"
	fi
	warn "$reply"
	printf '%s\n' "$reply" >&4
done
