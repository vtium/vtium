#!/bin/bash
# The operator's review of vtium on a real VT in one blocking command, as make
# vt-accept, vt-login, vt-check and vt-shell run it (docs/vt-review.md):
# picks the development VT, or a free VT where there is none, runs run-vt.sh
# there through sudo, and when the run ends prints a health check of vtium's
# log and the run's answers. Before the acceptance pass, it refuses to start
# while a font that the pass's font sets use is not active (check_fonts), or
# while vtium cannot draw the vtlook LOOK names (check_look).
#
#   vt.sh [N] [-- VTIUM-OPTION...]
#
# make passes its variables in the environment, so none is ever recipe text:
#   VTIUM_VT_BIN      the vtium binary, which run-vt.sh runs as root
#   VTIUM_VT_HELPER   the glyph helper built with it, which run-vt.sh copies
#                     into /run/vtium-vt/ and names with --font-helper
#   VTIUM_VT_CONFIG_TOOL  vtium-config built with it, which run-vt.sh copies
#                     beside the glyph helper for the acceptance pass's
#                     pages that walk vtium-config's TUI; none when the
#                     checkout holds no vtium-config, and those pages then
#                     say so and are recorded as skip
#   VTIUM_VT_IMAGE    with a binary that has pictures, the image helper built
#                     with it, which run-vt.sh copies beside the glyph helper
#                     and names with --image-helper
#   VTIUM_VT_SPECIMENS  for the acceptance pass: the specimens binary
#                     (tools/specimens), which run-vt.sh copies beside the
#                     glyph helper; the walk draws the test card's screens and
#                     its title cards with it (ADR-1517 D3)
#   VTIUM_VT_NR       the VT (VT=); without it, the development VT, the first
#                     VT whose manifest make vt-install wrote and whose
#                     vtium-dev@ttyN is enabled, which the run borrows and
#                     gives back; without one, the first free VT of 5, 6, 4,
#                     3 and 2. A VT can be borrowed when it is not on screen,
#                     no logind session is on it, the packaged vtium does not
#                     hold it and it is not logind's reserved VT; run-vt.sh
#                     checks again before it stops anything.
#   VTIUM_VT_ARGS     vtium options (DEMO_ARGS=), split into words by xargs,
#                     which honours quotes and backslashes and expands nothing
#   VTIUM_VT_SESSION  accept (the default), the acceptance pass; login, guide or shell;
#                     shell's session is recorded in a transcript beside
#                     vtium's log
#   VTIUM_VT_FEATURES the features the binary was built with (FEATURES=),
#                     which the acceptance pass's record names
#   VTIUM_VT_RENDER_PATH  for the acceptance pass: gpu or cpu (RENDER_PATH=),
#                     which run-vt.sh gives vtium as --hwaccel or
#                     --no-hwaccel and the pass's record names
#   VTIUM_VT_LOOK     for the acceptance pass: a vtlook (LOOK=crt), checked
#                     here with vtium check-config before sudo and handed to
#                     run-vt.sh as --look, which writes vtlook = NAME into
#                     the pass's vtium.conf
#   VTIUM_VT_PAGES    for the acceptance pass: only these pages (PAGES='56
#                     79'), by number or file name, checked here with
#                     accept.sh --check before sudo and handed to run-vt.sh
#                     as --pages, one word
#   VTIUM_VT_GUIDE    for guide: a name in tools/vt/checks (NAME.guide) or a
#                     path, checked here with guide.sh --check before sudo
#   VTIUM_VT_STEPS    for guide: only these steps (GUIDE_STEPS="4 8 9")
#   VTIUM_VT_CONF     for login, shell and guide: a vtium.conf (CONF=) that takes
#                     the place of tools/vt/config/vtium.conf for the run,
#                     checked here before sudo and by run-vt.sh as it checks
#                     the review's (run-vt.sh --config)
#   VTIUM_VT_DRY_RUN  1: pick the VT and print the run-vt.sh command, and run
#                     run-vt.sh --dry-run without sudo
#   VTIUM_VT_SHOTS    for the acceptance pass: 1 (SHOTS=1) saves a PNG of
#                     each page's screen beside the pass's record. This
#                     script makes two FIFOs in a directory of its own beside
#                     the log and serves them with shot.sh --serve, as the
#                     user, while the run lasts; shot.sh runs ffmpeg through
#                     sudo -n on the credentials the run's sudo -v caches,
#                     and its lines go to the log. run-vt.sh hands the
#                     directory to the pass (run-vt.sh --shots).
#   VTIUM_VT_DEBUG    1: vtium logs its debug messages too, and the kernel's
#                     DRM state is copied into a directory beside the log
#                     each time a display comes or goes and at the end
#                     (run-vt.sh --debug)
#
# For the tests, VTIUM_VT_STANDINS names a directory of stand-ins: sudo,
# systemctl, loginctl, systemd-analyze, the file "active" in place of
# /sys/class/tty/tty0/active, and "root" in place of / for the manifests,
# come from there, and run-vt.sh takes its own (see run-vt.sh). VTIUM_VT_DIR
# is honoured only then, since a run's session writes to the default. The
# acceptance pass's passes go to ACCEPT_DIR, else $XDG_STATE_HOME/vtium/acceptance,
# which run-vt.sh hands the session, so the session and this script read the
# same directory.
set -euo pipefail

usage() {
	sed -n '7,7s/^# \{0,1\}//p' "$0" >&2
	exit 2
}

die() {
	printf 'vt: %s\n' "$*" >&2
	exit 1
}

here=$(cd "$(dirname "$(readlink -f "$0")")" && pwd)
standins=${VTIUM_VT_STANDINS:-}
[ -n "$standins" ] || unset VTIUM_VT_DIR
# shellcheck source=tools/vt/common.sh
. "$here/common.sh"
# shellcheck source=tools/vt/frit.inc
. "$here/frit.inc"

vt=${VTIUM_VT_NR:-}
extra=()
session=()
mode=${VTIUM_VT_SESSION:-accept}
case $mode in
accept | login | guide | shell) ;;
*) die "VTIUM_VT_SESSION=$mode: accept, login, guide or shell" ;;
esac
[ "$mode" = login ] && session=(--login)
[ "$mode" = shell ] && session=(--shell)
guide=
if [ "$mode" = guide ]; then
	guide=${VTIUM_VT_GUIDE:-}
	names=
	for g in "$here"/checks/*.guide; do
		[ ! -e "$g" ] || names+=" $(basename "$g" .guide)"
	done
	[ -n "$guide" ] || die "GUIDE=NAME names the guide; the guides in tools/vt/checks:${names:- none}"
	[[ $guide == */* ]] || guide=$here/checks/$guide.guide
	[ -f "$guide" ] || die "GUIDE=$VTIUM_VT_GUIDE: no guide $guide; the guides in tools/vt/checks:${names:- none}"
	guide=$(readlink -f -- "$guide")
	GUIDE_STEPS=${VTIUM_VT_STEPS:-} "$here/checks/guide.sh" --check "$guide" >/dev/null ||
		die "GUIDE=$VTIUM_VT_GUIDE: the guide or GUIDE_STEPS is refused (above)"
	# The step numbers guide.sh took, one space apart, as run-vt.sh takes
	# them: "4, 5" or a tab between them is typed easily.
	steps=()
	steps_typed=${VTIUM_VT_STEPS:-}
	read -ra steps <<<"${steps_typed//,/ }"
	session=(--guide="$guide")
	[ ${#steps[@]} -eq 0 ] || session+=(--steps="${steps[*]}")
elif [ -n "${VTIUM_VT_GUIDE:-}${VTIUM_VT_STEPS:-}" ]; then
	die "GUIDE and GUIDE_STEPS go with make vt-check"
fi
# The vtlook the acceptance pass runs with, a name as vtium takes it.
look=${VTIUM_VT_LOOK:-}
if [ -n "$look" ]; then
	[ "$mode" = accept ] || die "LOOK goes with make vt-accept"
	[[ $look =~ ^[A-Za-z0-9._+-]{1,64}$ ]] ||
		die "LOOK=$look: a vtlook's name is 1 to 64 letters, digits and ._+-, such as LOOK=crt"
fi
# The run's own vtium.conf, by its absolute path, as sudo's run-vt.sh reads it.
# The path is made absolute and not resolved, so run-vt.sh sees a symlink and
# refuses it.
conf_arg=()
if [ -n "${VTIUM_VT_CONF:-}" ]; then
	[ "$mode" = login ] || [ "$mode" = shell ] || [ "$mode" = guide ] ||
		die "CONF goes with make vt-login, make vt-shell and make vt-check"
	conf=$VTIUM_VT_CONF
	[[ $conf == /* ]] || conf=$PWD/$conf
	[ -f "$conf" ] || die "CONF=$VTIUM_VT_CONF: no file $conf"
	conf_arg=(--config="$conf")
fi
# The acceptance pass's pages, checked before sudo: accept.sh names a page
# that matches none. The list is split into words and never run as code.
pages_arg=()
if [ "$mode" = accept ] && [ -n "${VTIUM_VT_PAGES:-}" ]; then
	ACCEPT_ONLY=$VTIUM_VT_PAGES ACCEPT_PAGES='' "$here/accept.sh" --check >/dev/null ||
		die "PAGES is refused (above): name pages of tools/vt/sections by number (56) or file name (56-glyph-fit), or the card's questions by card"
	read -ra page_words <<<"${VTIUM_VT_PAGES//,/ }"
	pages_arg=(--pages="${page_words[*]}")
fi
if [ -n "${VTIUM_VT_ARGS:-}" ]; then
	printf '%s' "$VTIUM_VT_ARGS" | xargs -r printf '%s\0' >/dev/null ||
		die "DEMO_ARGS cannot be split into words: $VTIUM_VT_ARGS"
	mapfile -d '' -t extra < <(printf '%s' "$VTIUM_VT_ARGS" | xargs -r printf '%s\0')
fi
while [ $# -gt 0 ]; do
	case $1 in
	-h | --help) usage ;;
	--) shift; extra+=("$@"); break ;;
	*) [ -z "$vt" ] || usage; vt=$1 ;;
	esac
	shift
done

bin=${VTIUM_VT_BIN:-}
[ -n "$bin" ] || die "VTIUM_VT_BIN names the vtium binary; make vt-accept sets it"
bin=$(readlink -m -- "$bin")
[ -f "$bin" ] && [ -x "$bin" ] || die "no vtium binary at $bin: build it first (make minspec)"
helper=${VTIUM_VT_HELPER:-}
helper_arg=()
if [ -n "$helper" ]; then
	helper=$(readlink -m -- "$helper")
	[ -f "$helper" ] && [ -x "$helper" ] || die "no glyph helper at $helper: build it first (make font-helper-release)"
	helper_arg=(--helper="$helper")
fi
config_tool=${VTIUM_VT_CONFIG_TOOL:-}
if [ "$config_tool" = none ]; then
	helper_arg+=(--config-tool=none)
elif [ -n "$config_tool" ]; then
	config_tool=$(readlink -m -- "$config_tool")
	[ -f "$config_tool" ] && [ -x "$config_tool" ] || die "no vtium-config at $config_tool: build it first (make config-release)"
	helper_arg+=(--config-tool="$config_tool")
fi
image=${VTIUM_VT_IMAGE:-}
if [ -n "$image" ]; then
	image=$(readlink -m -- "$image")
	[ -f "$image" ] && [ -x "$image" ] || die "no image helper at $image: build it first (make image-release)"
	helper_arg+=(--image="$image")
fi
# The acceptance pass needs the specimens binary, so the run is refused
# before sudo when it is missing.
if [ "$mode" = accept ]; then
	specimens=${VTIUM_VT_SPECIMENS:-}
	[ -n "$specimens" ] || die "VTIUM_VT_SPECIMENS names the specimens binary the acceptance pass draws the test card with; make vt-accept sets it"
	specimens=$(readlink -m -- "$specimens")
	[ -f "$specimens" ] && [ -x "$specimens" ] || die "no specimens binary at $specimens: build it first (make specimens-release)"
	helper_arg+=(--specimens="$specimens")
fi

# The acceptance pass judges each font page in the font sets that the page's
# "# frits:" and "# font-switch:" lines name, and each test case the card
# leaves out in the font sets its configurations name, which accept.sh reads
# from the specimens binary. vtium draws a font only while
# the batch file lists it, and treats any other font as missing, so a font
# set whose fonts are not active draws in vtium's built-in font, and the
# pass would judge that font instead. So before vtium starts, vt.sh asks
# vtium check-config, with the binary the run starts, about each font set
# the chosen pages use, and refuses the run when the check finds a font file
# that vtium would treat as missing. An absent file skips its pages, so
# offer to stop before sudo. ADR-1501 D6 keeps the reason with each skip.
inactive_re=": The font (/.+) is not active\. vtium treats the font as missing and draws its characters from the next font in the font set\. A font is active while (/.+) lists the path of the font file\."
refused_re=": vtium draws the characters of the font (/.+) from the next font in the font set\. vtium treats /.+ as missing, because (.+)$"
check_fonts() (
	local file font answer absent=() root=
	if [ -n "$standins" ]; then root=${BIN_FONT_ROOT:-}; fi
	local ACCEPT_FONT_ROOT=$root
	local names name dir out status line batch='' refused='' found=() activate=() wanted=() seen=" "
	names=$(ACCEPT_ONLY=${VTIUM_VT_PAGES:-} ACCEPT_PAGES='' ACCEPT_SPECIMENS=$specimens "$here/accept.sh" --frits) ||
		die "accept.sh cannot list the font sets the pass uses (above)"
	[ -n "$names" ] || return 0
	mapfile -t wanted <<<"$names"
	# The checkout may be under /tmp. Check private copies as the caller,
	# since check-config rejects a font set under a world-writable parent.
	# run-vt.sh still checks and stages the originals independently.
	dir=$(mktemp -d "$HOME/.vtium-vt-fonts.XXXXXX") || die "cannot create a directory for the font check"
	trap 'rm -rf -- "$dir"' EXIT
	for name in "${wanted[@]}"; do
		file=$here/sections/frits/$name.vtfrit
		[[ $name =~ ^[a-zA-Z0-9_.-]+$ && -f $file && ! -L $file ]] || die "cannot check font set $name at $file"
		install -m 0600 -- "$file" "$dir/$name.vtfrit"
		while IFS= read -r font; do
			[[ -f $root$font || ( -n $root && $font == "$root/"* && -f $font ) ]] ||
				absent+=("  $name: $font")
		done < <(frit_files "$dir/$name.vtfrit")
		printf 'font-name=%s\n' "$name" >"$dir/vtium.conf"
		status=0
		out=$("$bin" --font-frits="$dir" check-config --no-devices "$dir/vtium.conf" 2>&1 >/dev/null) ||
			status=$?
		case $status in
		0 | 1 | 6) ;;
		*)
			die "vtium check-config failed with status $status on the font set $name, so vt.sh cannot tell whether its fonts are active:"$'\n'"$out" ;;
		esac
		while IFS= read -r line; do
			if [[ $line == "vtium does not read the font set $name from "* ]]; then
				die "cannot check the fonts in $name. Check the permissions on the home directory."
			elif [[ $line =~ $inactive_re ]]; then
				found+=("  font set $name: ${BASH_REMATCH[1]} is not active")
				batch=${BASH_REMATCH[2]}
				[[ $seen == *" ${BASH_REMATCH[1]} "* ]] || activate+=("${BASH_REMATCH[1]}")
				seen+="${BASH_REMATCH[1]} "
			elif [[ $line =~ $refused_re ]]; then
				found+=("  font set $name: ${BASH_REMATCH[1]}: ${BASH_REMATCH[2]}")
				refused=1
			fi
		done <<<"$out"
	done
	if ((${#absent[@]})); then
		echo "vt: Missing font files. The review skips pages that use these font sets." >&2
		printf '%s\n' "${absent[@]}" >&2
		if ((!${#found[@]})) && [ -z "${VTIUM_VT_DRY_RUN:-}" ]; then
			printf 'Continue with skipped pages? [y/N] ' >&2
			IFS= read -r answer && [[ $answer =~ ^[Yy]([Ee][Ss])?$ ]] ||
				die "review canceled before starting vtium"
		fi
	fi
	[ ${#found[@]} -gt 0 ] || return 0
	{
		echo "vt: vtium cannot use some fonts that the acceptance pass needs."
		echo "vtium treats each font below as missing, so the pages that use it would show vtium's built-in font instead. The pass judges a font page only with its fonts active, so vt.sh does not start the pass. vtium check-config names each font:"
		printf '%s\n' "${found[@]}"
		if [ ${#activate[@]} -gt 0 ]; then
			echo "To activate the fonts that are not active, run this command, then start the pass again:"
			printf '  vtium config activate'
			printf ' %q' "${activate[@]}"
			printf ' --install\n'
			echo "Or add each path, one a line, to the batch file $batch."
		fi
		[ -z "$refused" ] ||
			echo "For each other font, its line says why vtium refuses the file. Fix that, then start the pass again."
	} >&2
	exit 1
)
if [ "$mode" = accept ]; then check_fonts; fi

# The acceptance pass with a vtlook judges that look, so vtium must be able to
# draw it. vtium reads a vtlook from its folders, /etc/vtium/looks and the
# package's, and a shader or a .cube file the vtlook names only while the
# batch file lists it; with any of them missing, every head draws the
# built-in vtlook, and the pass would judge no look. So before vtium starts,
# vt.sh asks vtium check-config, with the binary the run starts and on the
# path the pass runs on, about a vtium.conf that names the vtlook. When the
# check says the vtlook has errors, or that the build has no frame filters,
# vt.sh refuses the run and prints what the check says of the vtlook. The
# check's notes, such as a filter the CPU path skips, are printed, and the
# run goes on.
look_failed_re=": (The vtlook .+ has errors|This build of vtium has no frame filters)\. "
check_look() {
	local dir out status line path_opt=() lines=() failed=
	[ -n "$look" ] || return 0
	case ${VTIUM_VT_RENDER_PATH:-} in
	gpu) path_opt=(--hwaccel) ;;
	cpu) path_opt=(--no-hwaccel) ;;
	esac
	dir=$(mktemp -d "${TMPDIR:-/tmp}/vt-look.XXXXXX") || die "cannot create a directory for the vtlook check"
	printf 'vtlook = %s\n' "$look" >"$dir/vtium.conf"
	status=0
	out=$("$bin" "${path_opt[@]}" check-config --no-devices "$dir/vtium.conf" 2>&1 >/dev/null) || status=$?
	case $status in
	0 | 1 | 6) ;;
	*)
		rm -rf -- "$dir"
		die "vtium check-config failed with status $status on the vtlook $look, so vt.sh cannot tell whether vtium draws it:"$'\n'"$out" ;;
	esac
	while IFS= read -r line; do
		if [[ $line =~ $look_failed_re ]]; then
			failed=1
			lines+=("  ${line#"$dir/vtium.conf:1: "}")
		elif [[ $line == *"/$look.vtlook"* || $line == *.vtshader* || $line == *.cube* || $line == *"vtlook $look "* ]]; then
			lines+=("  $line")
		fi
	done <<<"$out"
	rm -rf -- "$dir"
	if [ -n "$failed" ]; then
		{
			echo "vt: vtium cannot draw the vtlook $look, which LOOK names."
			echo "Every head would draw the built-in vtlook instead, and the pass would judge no look, so vt.sh does not start the pass. vtium check-config says:"
			printf '%s\n' "${lines[@]}"
			echo "Put the vtlook and the shaders it names where vtium reads them, and list the shaders in the batch file, then start the pass again. docs/vt-review.md, \"A pass with a vtlook\", says how."
		} >&2
		exit 1
	fi
	[ ${#lines[@]} -eq 0 ] || {
		echo "vt: vtium check-config says of the vtlook $look:"
		printf '%s\n' "${lines[@]}"
	}
}
[ "$mode" != accept ] || check_look

dry=${VTIUM_VT_DRY_RUN:-}
case $dry in '' | 1) ;; *) die "VTIUM_VT_DRY_RUN=$dry: 1 or nothing" ;; esac
debug=${VTIUM_VT_DEBUG:-}
case $debug in '' | 1) ;; *) die "VTIUM_VT_DEBUG=$debug: 1 or nothing" ;; esac
want_shots=${VTIUM_VT_SHOTS:-}
case $want_shots in '' | 1) ;; *) die "VTIUM_VT_SHOTS=$want_shots: 1 or nothing" ;; esac
[ -z "$want_shots" ] || [ "$mode" = accept ] || die "SHOTS goes with make vt-accept"
active_file=/sys/class/tty/tty0/active
sudo=sudo
if [ -n "$standins" ]; then
	active_file=$standins/active
	sudo=$standins/sudo
	[ -x "$sudo" ] || die "VTIUM_VT_STANDINS has no stand-in sudo"
fi
loginctl=${standins:+$standins/}loginctl
systemctl=${standins:+$standins/}systemctl
analyze=${standins:+$standins/}systemd-analyze
passes=${ACCEPT_DIR:-${XDG_STATE_HOME:-$HOME/.local/state}/vtium/acceptance}
passes=$(readlink -m -- "$passes")
checklog=$vt_dir/vt-check.log

# The VT on screen now: the desktop's, since this runs from it.
active=$(cat "$active_file") || die "cannot read $active_file, so the VT on screen is unknown"
active=${active#tty}

# One "VT session (name type)" entry per logind session that sits on a VT. A
# session that ends between the list and the query is gone, so it is skipped.
sessions=()
list=$("$loginctl" list-sessions --no-legend) || die "loginctl list-sessions failed"
while read -r s _; do
	[ -n "$s" ] || continue
	n=$("$loginctl" show-session -p VTNr --value "$s" 2>/dev/null) || continue
	[ -n "$n" ] && [ "$n" != 0 ] || continue
	what=$("$loginctl" show-session -p Name -p Type --value "$s" 2>/dev/null | paste -sd' ') || continue
	sessions+=("$n $s ($what)")
done <<<"$list"

# Prints why VT $1 is refused, or nothing when a run can borrow it.
why_busy() {
	local e
	[ "$1" != "$active" ] || { echo "it is on screen"; return; }
	e=$(vt_borrowable "$systemctl" "$analyze" "$1")
	[ -z "$e" ] || { echo "$e"; return; }
	for e in "${sessions[@]}"; do
		[ "${e%% *}" != "$1" ] || { echo "logind session ${e#* } is on it"; return; }
	done
}

# Without VT=, the development VT, the lowest when make vt-install holds
# more than one. sed reads the whole list, so nothing before it in the pipe
# meets a closed pipe.
dev=
if [ -z "$vt" ]; then
	dev=$(vt_dev_vts "$systemctl" "${standins:+$standins/root}" | sed -n 1p)
	vt=$dev
fi
if [ -n "$vt" ]; then
	[[ $vt =~ ^[1-9][0-9]*$ ]] && [ "$vt" -ge 2 ] && [ "$vt" -le 12 ] ||
		die "VT must be a number from 2 to 12, not '$vt'"
	why=$(why_busy "$vt")
	if [ -n "$dev" ]; then
		hint="name another VT with VT=N"
		[[ $why != "logind session "* ]] || hint="log out there, or $hint"
		[ -z "$why" ] || die "the development VT $vt is refused: $why; $hint"
		echo "vt: VT $vt is the development VT (make vt-install VT=$vt); the run borrows it and gives it back as it found it"
	fi
	[ -z "$why" ] || die "VT $vt refused: $why"
else
	refused=
	for v in 5 6 4 3 2; do
		why=$(why_busy "$v")
		[ -n "$why" ] || { vt=$v; break; }
		refused+=$'\n'"  VT $v: $why"
	done
	[ -n "$vt" ] || die "no free VT among 5, 6, 4, 3 and 2; pick one with VT=N:$refused"
fi

if [[ $active =~ ^[0-9]+$ ]]; then
	back="Ctrl-Alt-F$active returns to this desktop"
else
	back="your desktop's Ctrl-Alt-F key returns to it"
fi

# The build, for the acceptance pass's title page: the checkout's commit, if git knows it.
label=$(git -C "$here" describe --always --dirty 2>/dev/null | tr -cd '[:alnum:] ._+:/@-' | cut -c1-60) || label=
log=$vt_dir/vt-$(date +%Y%m%dT%H%M%S)-tty$vt-XXXXXX.log
transcript=
drm=
shots=

# The command, once the log's name, and with it the transcript's, is final.
build_cmd() {
	local record=() state=() render=()
	[ -z "${VTIUM_VT_RENDER_PATH:-}" ] || render=(--render-path="$VTIUM_VT_RENDER_PATH")
	[ -z "$look" ] || render+=(--look="$look")
	[ -z "$transcript" ] || record=(--transcript="$transcript")
	[ -z "$drm" ] || state=(--debug="$drm")
	[ -z "$shots" ] || state+=(--shots="$shots")
	cmd=("$here/run-vt.sh" --bin="$bin" "${helper_arg[@]}" --label="dev build ${label:-unknown}"
		--features="${VTIUM_VT_FEATURES:-}" --passes="$passes" "${render[@]}" "${pages_arg[@]}" "${state[@]}" "${session[@]}"
		"${conf_arg[@]}" "${record[@]}" "$vt" -- "${extra[@]}")
}

banner() {
	local rule
	rule=$(printf '=%.0s' {1..64})
	printf '\n%s\n  Switch to VT %s now: Ctrl-Alt-F%s    (%s)\n%s\n\n' \
		"$rule" "$vt" "$vt" "$back" "$rule"
}

if [ -n "$dry" ]; then
	[ "$mode" != shell ] || transcript=${log%.log}.transcript
	[ -z "$debug" ] || drm=${log%.log}.drm
	[ -z "$want_shots" ] || shots=${log%.log}.shots
	build_cmd
	banner
	show=("$sudo" "${cmd[@]}")
	printf '+'
	printf ' %q' "${show[@]}"
	printf '\n'
	answers=$passes
	[ -z "$guide" ] || answers=$checklog
	if [ "$mode" = shell ]; then
		echo "  (vtium's log would go to $log; the shell's transcript to $transcript)"
	else
		echo "  (vtium's log would go to $log; the answers are read from $answers)"
	fi
	[ -z "$drm" ] || echo "  (the DRM state would be copied into $drm)"
	[ -z "$shots" ] || printf '  (each page'"'"'s screen would be saved beside the pass'"'"'s record, served by:\n   %s)\n' \
		"$here/shot.sh --serve=$shots --under=$passes"
	echo "  run-vt.sh --dry-run, without sudo:"
	"${cmd[0]}" --dry-run "${cmd[@]:1}"
	exit
fi

# The log goes only in a directory of the invoking user's own, under a new
# name mktemp creates (never a file already there).
vt_own_dir "$vt_dir" || die "$vt_dir is a symlink, or not a directory of yours; remove it and run again"
log=$(mktemp --suffix=.log "${log%.log}") || die "cannot create a log in $vt_dir"
# The transcript is named after the log, so its name is new as well. The shell
# writes it as the invoking user.
if [ "$mode" = shell ]; then
	transcript=${log%.log}.transcript
	(umask 077 && set -C && : >"$transcript") || die "cannot create the transcript $transcript"
fi
# So is the directory the DRM state is copied into, as the user.
if [ -n "$debug" ]; then
	drm=${log%.log}.drm
	mkdir -m 0700 -- "$drm" || die "cannot create the directory $drm for the DRM state"
fi
# So is the directory of the capture server's FIFOs, which only the user's
# processes can open.
if [ -n "$want_shots" ]; then
	shots=${log%.log}.shots
	mkdir -m 0700 -- "$shots" && mkfifo -m 0600 -- "$shots/request" "$shots/reply" ||
		die "cannot create the capture server's FIFOs in $shots"
fi
build_cmd
# Ask for the password, if sudo wants one, here, before the operator leaves
# for the VT.
"$sudo" -v || die "sudo failed"
# The capture server, which ends with this script.
server=
if [ -n "$shots" ]; then
	"$here/shot.sh" --serve="$shots" --under="$passes" >>"$log" 2>&1 </dev/null &
	server=$!
	trap 'kill "$server" 2>/dev/null; wait "$server" 2>/dev/null; rm -rf -- "$shots"' EXIT
fi

# A pass written from here on belongs to this run.
started=$(date +%s)
checked=0
[ ! -f "$checklog" ] || checked=$(stat -c %s "$checklog")

banner
# Ctrl-C, a closed terminal or SIGTERM reaches run-vt.sh, whose trap restores
# the VT. tee ignores them and keeps reading, so the restore never writes into
# a closed pipe; on Ctrl-C this script stays to print the summary.
trap 'echo "vt: interrupted" >&2' INT
set +e
"$sudo" "${cmd[@]}" 2>&1 | (trap '' INT HUP TERM; exec tee -p -a "$log")
status=${PIPESTATUS[0]}
set -e
trap - INT

# The dev build's pass this run wrote: the record of a "vtium dev build"
# label written last since the start; an acceptance pass in another terminal may
# have written its own meanwhile.
pass=
if [ -d "$passes" ]; then
	newest=0
	for f in "$passes"/*.md; do
		[ -f "$f" ] && grep -q '^- label: vtium dev build ' "$f" || continue
		t=$(stat -c %Y -- "$f")
		[ "$t" -ge "$started" ] && [ "$t" -ge "$newest" ] || continue
		pass=$f newest=$t
	done
fi

# A Rust panic prints this line before the release profile aborts.
panics=$(grep -c 'panicked at' "$log" || true)
echo
if [ "$panics" -eq 0 ]; then
	echo "health: 0 'panicked at' lines in vtium's log"
else
	echo "health: $panics 'panicked at' lines in vtium's log: vtium panicked"
fi
echo "vtium log: $log"
[ -z "$transcript" ] || echo "transcript: $transcript"
[ -z "$drm" ] || echo "DRM state: $drm"
echo

# The guided checks' lines, from the run's header on.
added=
if [ -n "$guide" ]; then
	if [ -f "$checklog" ]; then
		[ "$(stat -c %s "$checklog")" -ge "$checked" ] || checked=0
		added=$(tail -c "+$((checked + 1))" "$checklog")
	fi
	[ -z "$added" ] || printf '%s\n\n' "$added"
	echo "results: $(readlink -m "$checklog")"
fi

# The acceptance pass's record; a login's or a shell's, when an acceptance pass was run in it.
if [ "$mode" = accept ] || { [ "$mode" != guide ] && [ -n "$pass" ]; }; then
	[ -z "$pass" ] || "$here/feedback.sh" --dir "$passes" "$pass"
	echo
	echo "results: ${pass:-$passes}"
fi

# A login ends at its logout, a shell when it exits, and either at Ctrl-C
# (130); each is a normal end.
if { [ "$mode" = login ] || [ "$mode" = shell ]; } && [ "$status" -eq 130 ]; then
	echo "vt-$mode: ended with Ctrl-C"
	status=0
fi
if [ "$status" -ne 0 ]; then
	echo "vt: run-vt.sh exited with status $status: vtium failed or the run was cut short" >&2
	exit "$status"
fi
case $mode in
guide) [ -n "$added" ] || die "no lines from this run in $checklog: the guided checks did not start" ;;
accept) [ -n "$pass" ] || die "no pass from this run in $passes: the acceptance pass did not run, or q was pressed before the pass started" ;;
esac
