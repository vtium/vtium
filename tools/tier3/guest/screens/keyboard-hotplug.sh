# covers: ADR-1401 D8
# The keyboards the guest has, for tier 3's keyboard-hotplug case
# (t3_devices.py): each by-path name and its event node on the event port as
# T3-KBD NAME NODE, once udev has handled the events queued before, so a
# keyboard just plugged in or pulled out is listed as it is; then the PS/2
# keyboard's interrupts so far, IRQ 1 summed over the CPUs, as T3-I8042 N:
# typing on it raises the count, and typing on a USB keyboard leaves it. The
# case runs it on each keyboard; it is no screen of the scenario's.
# Without a udev daemon nobody makes a by-path link for a keyboard plugged in
# later, so the script lists each USB keyboard from sysfs instead, under the
# name udev's path_id gives it: the PCI address of its USB controller, then
# usb-0: and the port and interface of its USB interface. A keyboard is an
# event node whose device has every key from 1 to 31, Escape through S, as
# udev's input_id rule reads its key bitmap.
# screen-text: none, it lists the guest's keyboards.
out=${T3_EVENTS:-/dev/stdout}
if [ -e /run/udev/control ]; then
    udevadm settle --timeout=10
    for link in /dev/input/by-path/*-event-kbd; do
        [ -e "$link" ] || continue
        echo "T3-KBD $(basename "$link") $(readlink -f "$link")" > "$out"
        basename "$link"
    done
else
    for event in /sys/class/input/event*; do
        path=$(readlink -f "$event")
        port=$(echo "$path" | sed -n 's|.*/[0-9]*-\([0-9.]*:[0-9]*\.[0-9]*\)/.*|\1|p')
        [ -n "$port" ] || continue
        pci=${path%%/usb[0-9]*}
        keys=$(cat "$event/device/capabilities/key")
        low=$(printf '%s' "${keys##* }" | tail -c 8)
        [ $((0x$low & 0xfffffffe)) -eq $((0xfffffffe)) ] || continue
        name="pci-${pci##*/}-usb-0:$port-event-kbd"
        echo "T3-KBD $name /dev/input/${event##*/}" > "$out"
        echo "$name"
    done
fi
count=$(awk '$1 == "1:" { n = 0; for (i = 2; i <= NF && $i ~ /^[0-9]+$/; i++) n += $i; print n }' \
    /proc/interrupts)
echo "T3-I8042 $count" > "$out"
echo "PS/2 keyboard interrupts: $count"
