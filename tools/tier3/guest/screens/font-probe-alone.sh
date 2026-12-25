#!/bin/bash
# covers: ADR-1204 D16
# The probe row of font-probe.sh drawn with the reference set cullet-alone,
# which holds Cullet Mono Regular alone (t3_fonts.py). The variant's
# vtium.conf has the look alone, which names that set. The script asks vtium
# for the live trial of that look with OSC 50, as any program in the console
# can: vtium's banner counts down, the case types k there, and the console
# keeps the look for this login session. The request carries the look's
# section as vtium.conf holds it, and the font size and the density of the
# file's top level, so the trial draws in the cell the console draws in. The
# script asks vtium how the trial goes until it has ended, and reports
# the outcome and the look on the event port, so the case knows that the
# console kept the look. The screen is cleared once the trial has ended.
conf=${T3_CONF:-/etc/vtium/vtium.conf}
esc=$'\033'

# The value of the key $1 at the top level of vtium.conf, before its first
# section.
top_level() { sed -n "/^\[/q; s/^$1 *= *//p" "$conf"; }

look=$(printf 'version = 1\n'
    awk '/^\[/ { on = $0 == "[look alone]" } on' "$conf"
    printf '%s\n' "font-size = $(top_level font-size)" "display-dpi = $(top_level display-dpi)")

mode=$(stty -g < /dev/tty)
stty -echo < /dev/tty
printf '%s]50;trial:look:%s%s\\' "$esc" "$(printf '%s\n' "$look" | base64 -w0)" "$esc" > /dev/tty
while :; do
    printf '%s]50;trial:?%s\\' "$esc" "$esc" > /dev/tty
    reply=
    IFS= read -rsd '\' -t 3 reply < /dev/tty
    # the reply is OSC 50 ; trial:OUTCOME:LOOK ST
    reply=${reply##*]50;trial:}
    reply=${reply%"$esc"}
    [ "${reply%%:*}" = running ] || break
    sleep 0.5
done
stty "$mode" < /dev/tty
printf 'T3-LOOK-TRIAL %s\n' "${reply:-no answer}" > "${T3_EVENTS:-/dev/null}"
clear
bash "$(dirname "$0")"/font-probe.sh
