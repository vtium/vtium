# covers: ADR-1305 D3
# The frame clock's idle screen (t3_clock.py): text in the 16 palette
# colours and a gray ramp, which the frame clock's checks draw and then
# leave idle while they change the vtlook and look-clock (ADR-1305).
# look-for: under t3-roll-afterglow with look-clock = off, the text and the
# look-for: ramp as the CPU path draws them, with roll's bar at time 0,
# look-for: which brightens the rows near the screen's top edge, and near
# look-for: its bottom edge, where the bar wraps, by up to 15 levels at the
# look-for: edge and less further in.
# wrong-looks-like: the bar anywhere else, which is a time other than 0; no
# wrong-looks-like: bar, which is the built-in vtlook; a trail or a fade,
# wrong-looks-like: which is an afterglow drawn from a frame before.
for c in 30 31 32 33 34 35 36 37 90 91 92 93 94 95 96 97; do
    printf '\033[%sm fg%-3s\033[0m' "$c" "$c"
done
printf '\n'
for c in 40 41 42 43 44 45 46 47 100 101 102 103 104 105 106 107; do
    printf '\033[30;%sm bg%-3s\033[0m' "$c" "$c"
done
printf '\n'
for i in $(seq 0 63); do
    printf '\033[48;2;%d;%d;%dm  ' $((i * 4)) $((i * 4)) $((i * 4))
done
printf '\033[0m\n'
printf 'the frame clock on an idle screen\n'
