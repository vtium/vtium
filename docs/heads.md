# Heads, by scenario

To mirror one console on every monitor, leave the default configuration in place. For independent terminals, create a **display group** for each screen or set of screens. A running group is also called a **head**. Each group has a look and one or more consoles, each with its own login.

Open `vtium config tui` and press `4` for [Flow](configure.md#the-flow-tab). Start with the display, follow the arrow to its group, then check which keyboard controls it. Press Enter on the group to change its look, pixel density, or number of consoles. Press `c` to choose a policy.

| I want to… | Example |
|---|---|
| Mirror the same terminal everywhere | [Default configuration](#the-default) |
| Use a monitor and a small panel independently | [Two groups with dedicated keyboards](#two-heads-with-bound-keyboards) |
| Limit a kiosk to one USB port | [Single kiosk](#a-kiosk) |
| Add a local administrator's console | [Kiosk and operator](#a-kiosk-with-an-operators-head) |
| Give three people their own terminals | [Three stations](#stations-one-person-to-each-head) |

**To adapt an example**, run `vtium config flow` to find your monitor IDs and device paths. Replace the example `edid:` and `path:` values with your own. Each example is a complete `vtium.conf`. Keep any global settings above `version = 1`.

Run `vtium check-config FILE` on the target machine before [installing the file](configure.md#the-file). The first matching rule wins, so put rules for individual devices before general ones. See [section syntax](head-file.md) and [keyboard shortcuts](keys.md).

## Under the open policy

### The default

With no configuration file or no sections, vtium mirrors the same console on every display. Most keyboards and pointers follow the active terminal, which here is always `console`. The final rule ignores other devices, such as joysticks.

```ini
# The sections of /etc/vtium/vtium.conf that vtium runs when the file has
# none: the compiled-in configuration, written out. Leaving them out gives
# exactly the same behaviour.
version = 1
policy = open              # open: heads are not isolated, and an input no rule places roams

[display-group console]             # one head, named "console"
                           # every head key is unset, so:
                           #   consoles = 1, look = default,
                           #   when-display-lost = keep, isolated = no

[rules]                    # first match wins, top to bottom
display * -> console       # every display shows the one head, mirrored
input class:keyboard -> roaming      # keyboards type into the active head
input class:mouse -> roaming         # (with one head, that's always "console")
input class:touchpad -> roaming
input class:touchscreen -> roaming
input class:trackball -> roaming
input class:pointingstick -> roaming
input class:key -> roaming # numpads, macro pads, media keys
input * -> ignore          # joysticks, tablets, switches: nothing they send is delivered
```

[heads/default.conf](heads/default.conf)

Unplugging a display leaves the session running, even when the last screen goes dark. Reconnect a display to pick up where you left off. Ctrl+Alt and a function key switch all displays to another virtual terminal (VT).

The [default look](fonts.md#the-built-in-looks) uses Cullet Mono for cells of at least 8×16 pixels and bitmap Terminus for smaller cells. The minspec build tries Terminus first. vtium recognizes device classes even without a running udev daemon. Turning off `mouse` disables the pointer rules.

### Two heads with bound keyboards

Give a large monitor (`desk`) and a small panel (`panel`) separate keyboards. Each display gets its own text size and grid. Replace the sample `desk` and `small` font sets with [sets installed on your machine](fonts.md).

```ini
version = 1
policy = open

[look desk]
font-name = desk           # the frit desk draws with

[look small]
font-name = small

[display-group desk]
look = desk                # its font, from the look named desk

[display-group panel]
look = small
consoles = 2               # two consoles, which the console chords switch
when-display-lost = hangup 30s   # panel unplugged: sessions end after 30 s

[rules]
display edid:AAA:0x0001:LARGE00001 -> desk
display edid:BBB:0x0002:SMALL00001 -> panel
input path:pci-0000:15:00.0-usb-0:3.3 -> desk     # keyboard A: desk only
input path:pci-0000:15:00.0-usb-0:3.4.4 -> desk   # the mouse: desk only
input path:pci-0000:15:00.0-usb-0:3.2 -> panel    # keyboard B: panel only
display * -> desk          # any other monitor mirrors desk
input class:keyboard -> roaming   # a spare keyboard types where the roaming
input class:mouse -> roaming      # chord points it, desk or panel
input * -> ignore
```

[heads/two-heads.conf](heads/two-heads.conf)

- Keyboard A controls `desk`. On keyboard B, press Ctrl+Super+Left or Ctrl+Super+Right to switch between the panel's two consoles.
- On a spare keyboard, Ctrl+Super+Up or Ctrl+Super+Down moves input between groups. Dedicated keyboards send those keys directly to their sessions.
- Switching VTs from any keyboard affects both displays. Unplugging the large monitor leaves the desk session running.
- **If you unplug the panel, keyboard B can still send keystrokes to its hidden console.** Reconnect within 30 seconds to resume. Otherwise vtium ends the panel sessions. A roaming keyboard stays with the panel until you switch groups.
- If no keyboard can reach a visible terminal, vtium temporarily lets all keyboards roam. The [rescue key](head-file.md#terms) makes a keyboard roam for the rest of this boot.

## Under the closed policy

Under the closed policy, vtium ignores input devices that match no rule. Groups are isolated by default. The rescue key and the automatic keyboard fallback are disabled. Arrange [a way back in](concepts/heads.md#the-operators-way-back-in) before you install this configuration.

Protect the boot loader so other users can't change the kernel command line. With this policy, [disabling vtium at boot](systemd.md#turning-vtium-off-for-one-boot) leaves its VTs without a login prompt.

### A kiosk

Run one program on a single display. Plug the keyboard into the designated USB port. A rule for a port also accepts a replacement device on that port. The kiosk program starts as root and must drop privileges itself.

```ini
version = 1
policy = closed            # closed: anything no rule names gets nothing.
                           # Every head is isolated unless it says otherwise.

[display-group kiosk]
consoles = 1               # nothing to switch between
login = /usr/local/bin/kiosk   # runs as root, so it must drop privileges itself
                           # isolated = yes, implied by policy = closed

[rules]
display edid:AAA:0x0001:KIOSK00001 -> kiosk
input path:pci-0000:15:00.0-usb-0:3.1 -> kiosk   # the kiosk's own USB port
# Nothing else is needed: any other display is off, under either policy, and
# under closed any other input is ignored, so a stranger's keyboard does nothing.
```

[heads/kiosk.conf](heads/kiosk.conf)

VT shortcuts reach the kiosk program as keystrokes. No keyboard can switch to another VT. Expect `vtium check-config` to report this even when the check passes.

Unplugging the monitor leaves the program running. Other displays stay blank until the configured monitor returns. Arrange remote access if you need to administer this machine.

### A kiosk with an operator's head

Add a second monitor for administration. The `admin` group allows VT switching because it explicitly sets `isolated = no`. Check the roaming row carefully.

![Flow assigns ports 3.1 and 3.2 to kiosk and admin. A third port follows the active terminal.](figures/concepts-flow-kiosk-admin.png)

```ini
version = 1
policy = closed

[display-group kiosk]
consoles = 1
login = /usr/local/bin/kiosk

[display-group admin]
isolated = no              # the one head with rights: its keyboard can switch
                           # the VT, and it's the active head for roaming input
consoles = 4

[rules]
display edid:AAA:0x0001:KIOSK00001 -> kiosk
input path:pci-0000:15:00.0-usb-0:3.1 -> kiosk
display edid:BBB:0x0002:ADMIN00001 -> admin
input path:pci-0000:15:00.0-usb-0:3.2 -> admin   # the operator's keyboard
input path:pci-0000:15:00.0-usb-0:3.3 -> roaming # a spare port: whatever is
                                                 # plugged in here types at admin
# Without the spare-port line, only the keyboard on port 3.2 reaches admin.
```

[heads/kiosk-admin.conf](heads/kiosk-admin.conf)

**Anyone using port 3.3 can type at the administrator's login prompt.** The spare port roams, and `admin` is the only group that can become active. Either administrative keyboard can switch the VT for both screens, interrupting the kiosk. Remove the final input rule to reserve administration for port 3.2.

### Stations: one person to each head

Connect each keyboard and mouse to a hub on the corresponding USB port. Each person gets a separate screen and two consoles. Check that the monitor and hub on each row belong to the same person.

![Each of three displays has its own group and input devices on a separate USB port. There is no roaming row.](figures/concepts-flow-stations.png)

```ini
version = 1
policy = closed            # every station is isolated: nobody's keys can
                           # switch the VT away from everyone else

[display-group station-1]
consoles = 2
[display-group station-2]
consoles = 2
[display-group station-3]
consoles = 2

[rules]
display edid:AAA:0x0001:MON0000001 -> station-1
display edid:AAA:0x0001:MON0000002 -> station-2
display edid:AAA:0x0001:MON0000003 -> station-3
input path:pci-0000:15:00.0-usb-0:3.1 -> station-1  # a station is a USB port:
input path:pci-0000:15:00.0-usb-0:3.2 -> station-2  # a hub on it carries that
input path:pci-0000:15:00.0-usb-0:3.3 -> station-3  # station's keyboard and mouse
```

[heads/stations.conf](heads/stations.conf)

- Each station has its own login. VT and roaming shortcuts go to that session as keystrokes. No station can become the active target for roaming input.
- Other displays stay blank. vtium ignores devices outside the assigned ports and lists them during `vtium check-config`.
- Replacing a keyboard on the same port preserves the session. Disconnecting a monitor also leaves the session running and accepting input. To end sessions on disconnect, set `when-display-lost = hangup` or `hangup 30s`.
- Raise `consoles-max` if the stations need more than eight consoles in total.

**What stays shared.** All stations use one vtium instance on one VT. Switching VTs from an operator's console switches every station. One process can read every keyboard, so the stations share a [trust boundary](concepts/security.md#heads-and-stations). Logins use pseudo-terminals without a logind seat. Seat-specific devices such as audio interfaces are unavailable. vtium currently supports only the first seat.

**After a restart**, vtium reattaches each session to its station. A systemd host preserves the pseudo-terminals in the service's file descriptor store. Other hosts use a separate process. Under the closed policy, the service also restarts after a crash without handing the VT to a login prompt. Programs can redraw their screens, but earlier contents and scrollback are lost.

Repeated crashes can trigger systemd's start limit of five starts in ten seconds. If that happens, use your remote connection to investigate. After fixing the problem, run `systemctl reset-failed vtium@ttyN` and start the unit again. Substitute your VT number for `N`.

### Everything off

This example illustrates why the configuration check can fail. With no groups or rules, every screen stays dark and every keyboard is ignored. **Do not install this example.**

```ini
version = 1
policy = closed
# No heads and no rules: vtium lights no display and opens no input.
# vtium check-config refuses this file, since no keyboard can reach a
# display, so vtium-config never installs it.
```

[heads/off.conf](heads/off.conf)

To leave just one display dark, omit it from the display rules and make sure no wildcard rule matches it.
