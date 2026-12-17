#!/bin/bash
# covers: ADR-1204 D16
# The probe row of font-probe.sh drawn with the reference set cullet-alone,
# which holds Cullet Mono Regular alone (t3_fonts.py). The variant's
# vtium.conf has the look alone, which names that set. vtium-config look use
# alone uses the look on this console, as a person does from the command
# line: vtium's banner counts down, the case types k there, and the console
# keeps the look for this login session. The script reports look use's exit
# status and what it printed on the event port, so the case knows that the
# console kept the look. The screen is cleared once look use is done.
said=$(vtium-config look use alone 2>&1)
status=$?
printf 'T3-LOOK-USE %s %s\n' "$status" "$(printf '%s' "$said" | tr '\n' ' ')" \
    > "${T3_EVENTS:-/dev/null}"
clear
bash "$(dirname "$0")"/font-probe.sh
