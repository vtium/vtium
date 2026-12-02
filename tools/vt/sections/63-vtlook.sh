#!/bin/bash
# look-for: The "Look for" line at the top holds across the whole card: its
# look-for: text, colors, lines and picture alike. Under no vtlook the card
# look-for: shows plain, with a straight frame and true colors.
# wrong-looks-like: An effect the line names that does not show, one that
# wrong-looks-like: shows on only part of the card, an effect it does not
# wrong-looks-like: name, or text that the look makes hard to read.
# A card for judging a vtlook by eye, the look that make vt-accept LOOK=NAME
# runs the pass with (ADR-1304 D4, D5): run-vt.sh writes vtlook = NAME into
# the pass's vtium.conf, and the pass hands the name to the pages as
# ACCEPT_LOOK. The top lines name the look and the render path, then one
# line says what that look does to the card, from the table in look_for.
# The card holds what each filter acts on: text in plain, bold, dim and
# italic, the 16 colors and a gray ramp as flat cells, where a mask's
# stripes show; a white
# bar on black, where a glow spreads; thin and double lines, which
# scanlines cross; and a frame across the card, whose edges curvature
# bends. Its right panel is a picture at the panel's own pixels: a grid of
# lines one pixel wide, a white disc and a gray ramp. A build without
# pictures draws the panel in cells instead. Last, a block moves along its
# track, so an animated look, such as ADR-1305's afterglow, shows its
# motion: r on the page draws the card, and moves the block, again. The
# page blinks no text, so the blink style plays no part in it.
#
# References:
# - ADR-1304 D8: the filters and the crt preset's chain, scanlines,
#   curvature, glow and mask; D4's notes of 2026-11-19 and 2026-11-30: the
#   presets and what each does on the CPU path.
# - ADR-1304 D3: the CPU path draws a look's color filters, and scanlines
#   and mask from the package's shader files, and skips the other spatial
#   filters.
# - ADR-1305, its notes of 2026-12-01: crt-afterglow is crt with an
#   afterglow, and an animated look shows its motion only on the console.
# shellcheck source=tools/vt/sections/common.inc
. "$(dirname "$(readlink -f "$0")")/common.inc"

look=${ACCEPT_LOOK:-}
[[ $look =~ ^[A-Za-z0-9._+-]{1,64}$ ]] || look=
path=${ACCEPT_RENDER_PATH:-}

# What the vtlook LOOK does to the card on render path PATH, in one line.
# The CPU path draws a look's color filters, and its scanlines and mask
# when their shader files are the package's, and skips its other spatial
# filters.
look_for() {
	local crt='dark scanlines on every third pixel row, the frame bowed outward with darker corners, a soft glow around the white bar and the disc, and fine colored stripes on the flat colors'
	local crt_cpu="dark scanlines on every third pixel row and fine colored stripes on the flat colors, from the package's shaders; the CPU path skips curvature and glow, so the frame stays straight"
	local plain='no effect: a straight frame, even rows, true colors and no glow'
	case $1:$2 in
	:*) printf '%s, since the pass names no vtlook.' "$plain" ;;
	default:*) printf '%s, since the built-in vtlook changes no pixel.' "$plain" ;;
	crt:cpu) printf '%s.' "$crt_cpu" ;;
	crt:*) printf '%s.' "$crt" ;;
	crt-afterglow:cpu) printf '%s, and skips the afterglow too.' "$crt_cpu" ;;
	crt-afterglow:*) printf "crt's scanlines, bowed frame, glow and stripes, and a trail that fades behind the moving block; r moves the block again." ;;
	sharpen:cpu) printf '%s, since sharpen needs the GPU path and the CPU path draws the built-in vtlook.' "$plain" ;;
	sharpen:*) printf 'crisper letters and lines, each stroke with a thin bright edge; colors and shapes unchanged.' ;;
	amber:*) printf 'every color a shade of amber, white as bright amber and black still black, with a little more contrast.' ;;
	green:*) printf 'every color a shade of green, white as bright green and black still black.' ;;
	white:*) printf 'every color a shade of one white phosphor, as on a monochrome monitor, black still black.' ;;
	protanopia:*) printf 'reds and greens moved apart in hue and brightness, so their blocks differ for someone who sees red weakly.' ;;
	deuteranopia:*) printf 'reds and greens moved apart in hue and brightness, so their blocks differ for someone who sees green weakly.' ;;
	tritanopia:*) printf 'blues and yellows moved apart in hue and brightness, so their blocks differ for someone who sees blue weakly.' ;;
	night:*) printf 'a warmer screen: white turns orange-white and blues darken; shapes unchanged.' ;;
	high-contrast:*) printf "darks darker and lights lighter, the gray ramp's middle steps spread toward black and white." ;;
	dim:*) printf 'the whole card darker, its middle grays lifted, so dim text stays readable.' ;;
	*) printf 'what the comments at the top of %s.vtlook say its filters do.' "$1" ;;
	esac
}

case $path in
gpu) on='on the GPU path' ;;
cpu) on='on the CPU path' ;;
*) on='on an unnamed render path' ;;
esac
if [ -n "$look" ]; then
	printf 'vtlook %s %s, which the pass'"'"'s vtium.conf names.\n' "$look" "$on" | fold -s -w 80
else
	printf 'No vtlook %s: the pass'"'"'s vtium.conf names none.\n' "$on"
fi
printf 'Look for: %s\n' "$(look_for "$look" "$path")" | fold -s -w 80

# The card's frame: 44 columns of samples, then the picture's 31.
rule() { printf '%s' "$1"; printf '─%.0s' {1..44}; printf '%s' "$2"; printf '─%.0s' {1..31}; printf '%s\n' "$3"; }
# The picture panel's row R drawn in cells: a grid of lines, clear of the
# frame, with a disc of blocks over it, the cells taken as twice as tall as
# they are wide.
cells_row() {
	local r=$1 c dx dy out=''
	for ((c = 0; c < 31; c++)); do
		dx=$((c - 15)) dy=$(((r - 4) * 2))
		if ((dx * dx + dy * dy <= 30)); then out+='█'
		elif ((r % 4 == 2 && c % 6 == 3)); then out+='┼'
		elif ((r % 4 == 2)); then out+='─'
		elif ((c % 6 == 3)); then out+='│'
		else out+=' '; fi
	done
	printf '%s' "$out"
}
colors=''
for c in 40 41 42 43 44 45 46 47 100 101 102 103 104 105 106 107; do colors+="${esc}[${c}m  "; done
grays=''
for ((c = 232; c < 256; c++)); do grays+="${esc}[48;5;${c}m "; done
white=$(printf '%30s' '')
samples=(
	"$(printf '%-44s' ' The quick brown fox jumps over a lazy dog')"
	"${esc}[1m$(printf '%-44s' ' Sphinx of black quartz, judge my vow. 0189')${esc}[0m"
	" Colors $colors${esc}[0m    "
	" White  ${esc}[107m$white${esc}[0m      "
	" Grays  $grays${esc}[0m            "
	" Lines  ────────────────  ════════  ┃┃┃┃┃┃  "
	" Boxes  ┌──┬──┐ ╔══╦══╗ ╭──╮ ░░▒▒▓▓██       "
	" Moving ·····························       "
	" ${esc}[2mDim text${esc}[0m and ${esc}[3mitalic text${esc}[0m beside plain text "
)
pictures=
kitty_shown && pictures=1
rule '┌' '┬' '┐'
for r in "${!samples[@]}"; do
	if [ -n "$pictures" ]; then
		printf '│%s│%31s│\n' "${samples[r]}" ''
	else
		printf '│%s│%s│\n' "${samples[r]}" "$(cells_row "$r")"
	fi
done
rule '└' '┴' '┘'

# The picture, raw RGB of W by H pixels on standard output: a grid of white
# lines one pixel wide every 16 pixels on black, a white disc in the middle,
# and a gray ramp from black to white along the bottom. Each row is a printf
# format of \ooo escapes, 12 characters a pixel, so a disc row is the grid
# row with its middle cut out and white put in.
picture() {
	local w=$1 h=$2 x y v px grid='' white ramp='' row half dy band cx cy rad
	band=$((h / 8 > 2 ? h / 8 : 2))
	cx=$((w / 2)) cy=$(((h - band) / 2))
	rad=$(((w < h - band ? w : h - band) / 4))
	printf -v white '%*s' "$w" ''
	white=${white// /'\377\377\377'}
	for ((x = 0; x < w; x++)); do
		if ((x % 16 == 0 || x == w - 1)); then grid+='\377\377\377'; else grid+='\000\000\000'; fi
		v=$((x * 255 / (w - 1)))
		printf -v px '\\%03o\\%03o\\%03o' "$v" "$v" "$v"
		ramp+=$px
	done
	for ((y = 0; y < h; y++)); do
		row=$grid
		dy=$((y - cy))
		if ((y >= h - band)); then
			row=$ramp
		elif ((y % 16 == 0 || y == h - band - 1)); then
			row=$white
		elif ((dy * dy <= rad * rad)); then
			half=$rad
			while ((half * half > rad * rad - dy * dy)); do half=$((half - 1)); done
			row=${grid:0:$(((cx - half) * 12))}${white:0:$(((2 * half + 1) * 12))}${grid:$(((cx + half + 1) * 12))}
		fi
		# shellcheck disable=SC2059 # the row is a format of \ooo escapes alone
		printf "$row"
	done
}

if [ -n "$pictures" ]; then
	# At the panel's own pixels when the terminal gives its cell size, so a
	# filter acts on lines one pixel wide; else scaled into the panel.
	cell_size
	keys="a=T,i=63,q=2,C=1,f=24"
	if ((cw > 0)); then
		pw=$((31 * cw)) ph=$((9 * ch))
		keys+=",s=$pw,v=$ph"
	else
		pw=248 ph=144
		keys+=",s=$pw,v=$ph,c=31,r=9"
	fi
	mapfile -t chunks < <(picture "$pw" "$ph" | base64 -w 4096)
	# up to the panel's first row, and back down after
	printf '%s[10A%s[47G' "$esc" "$esc"
	for i in "${!chunks[@]}"; do
		more=$((i < ${#chunks[@]} - 1 ? 1 : 0))
		if ((i == 0)); then
			printf '%s_G%s,m=%d;%s%s\\' "$esc" "$keys" "$more" "${chunks[i]}" "$esc"
		else
			printf '%s_Gm=%d;%s%s\\' "$esc" "$more" "${chunks[i]}" "$esc"
		fi
	done
	printf '%s[10B\r' "$esc"
	printf ' Picture: a grid of lines one pixel wide, a white disc and a gray ramp.\n'
else
	printf ' Picture, in cells, since this build shows no pictures: lines and a disc.\n'
fi

# The block moves along its track, from the left end to the right, one
# column every 50 ms on a terminal, so an animated look shows its motion.
printf '%s[4A%s[10G██' "$esc" "$esc"
for ((c = 10; c < 37; c++)); do
	printf '%s[%dG·%s[%dG██' "$esc" "$c" "$esc" "$((c + 1))"
	[ ! -t 1 ] || sleep 0.05
done
printf '%s[4B\r' "$esc"
