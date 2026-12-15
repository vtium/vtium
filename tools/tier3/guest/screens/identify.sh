# covers: ADR-1401 D12
# vtium identify, run with no --vt by the session's user, for tier 3's
# identify check (ADR-1401 D12). The command asks the vtium on the VT on
# screen to label each of its displays for 5 seconds. Two empty lines come
# first, so the label's box at the display's top covers no text. It writes
# on the event port, one line each:
#   T3-IDENTIFY-EXIT CODE   vtium identify's exit status
#   T3-IDENTIFY-SAID TEXT   what it said, one line
# and prints what it said on the screen. The check runs it; it is no screen
# of the scenario's.
# screen-text: none, the check runs it in the guest alone, since on the host it would ask the host's vtium
out=${T3_EVENTS:-/dev/stdout}
printf '\n\n'
said=$(vtium identify 2>&1)
echo "T3-IDENTIFY-EXIT $?" > "$out"
printf 'T3-IDENTIFY-SAID %s\n' "$(printf '%s' "$said" | tr '\n' ' ')" > "$out"
printf '%s\n' "$said"
