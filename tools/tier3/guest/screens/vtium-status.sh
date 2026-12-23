# covers: ADR-1401 D10, ADR-1401 D12
# What the running vtium wrote into its run directory, and what vtium status
# reads of it, for tier 3's vtium-status case (ADR-1401 D10, D12). The
# session's user, who is no root, runs it, since any user may read the
# state file. It writes on the event port, one line each:
#   T3-STATE-FILE PATH MODE OWNER GROUP  for each VT's state file
#   T3-STATUS-EXIT CODE                  vtium status --json's exit status
#   T3-STATUS-JSON TEXT                  what vtium status --json printed, one line
#   T3-STATUS-TEXT-EXIT CODE             vtium status's exit status, as text
# and prints vtium status's text on the screen. The case runs it; it is no
# screen of the scenario's.
# screen-text: vtium status's text, which names the guest's devices.
out=${T3_EVENTS:-/dev/stdout}
for f in /run/vtium/tty*/state; do
    [ -e "$f" ] || continue
    echo "T3-STATE-FILE $f $(stat -c '%a %U %G' "$f")" > "$out"
done
json=$(vtium status --json 2>&1)
echo "T3-STATUS-EXIT $?" > "$out"
printf 'T3-STATUS-JSON %s\n' "$(printf '%s' "$json" | tr '\n' ' ')" > "$out"
vtium status
echo "T3-STATUS-TEXT-EXIT $?" > "$out"
