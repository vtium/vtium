# Heads, by scenario

This page shows the sections of vtium's configuration file, `/etc/vtium/vtium.conf`, in the setups they are made for. The sections come below vtium's settings in vtium.conf. They declare the heads, their looks and the rules. A head is a terminal for one or more displays. A look is what a head draws with: its font set, size and other font settings, its color scheme, and its vtlook (a file of frame filters). [Looks and effects](concepts/looks.md#what-a-look-holds) lists what a look holds, and [A color scheme for each display](palettes.md#a-color-scheme-for-each-display) gives an example with two heads. vtium has three looks built in, which need no section: `default`, `vt-console` for bitmap Terminus, and `builtin` for vtium's own font. A head that names no look, or a look with no section, renders `default`. See [The built-in looks](fonts.md#the-built-in-looks) for their fonts. The rules place each display and each input device in a head.

Each scenario gives its purpose and the sections it needs. It then says what to expect, such as what happens when you unplug something and what stays shared. Each scenario's text is also a whole vtium.conf on its own, which leaves every setting at its default. So you can check it with `vtium check-config FILE`, or add your settings above its `version` line. Each scenario's file is also a file of its own under [heads/](heads/). The `edid:` and `path:` values in the files are illustrative.

[Configure vtium](configure.md) explains how to put a file in place. [head-file.md](head-file.md) is the reference for the sections. It defines [terms](head-file.md#terms) such as the active head and the rescue key, and it gives the syntax and the match keys. [Heads](concepts/heads.md#two-policies-open-and-closed) explains the two policies, open and closed, which sort the scenarios below.

## Under the open policy

### The default

**Purpose.** A console you can type on with no configuration at all.

This is what vtium runs when vtium.conf has no section, or when there is no vtium.conf at all. The shipped example, `/etc/vtium/vtium.conf.example`, lists every setting at its default, commented out. After the settings, it lists these sections.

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

**What to expect.**

- Every display lights as one head, and every keyboard, pointer and other key device types into it.
- The head renders the built-in look `default`. Its text is in Cullet Mono where the character cell is at least 8×16 pixels, and in bitmap Terminus in smaller cells, as on a 640×480 display. The minspec build renders Terminus first.
- The classes are udev's, read from udev's tags. Where no udev daemon runs, vtium derives the same classes itself, so this file means the same either way.
- When you unplug a display, the session keeps running. It comes back when a display returns. With every display gone, vtium keeps running and waits for one.
- `Ctrl-Alt-F<n>` on any keyboard switches the VT, and with it every display.
- When vtium.conf's `mouse` setting is off, vtium drops the pointer rules.

### Two heads with bound keyboards

**Purpose.** Two displays of different sizes, a large monitor and a small panel. Each display has its own grid at its own density, and its own keyboard. The spare devices roam.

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

**What to expect.**

- The large monitor shows head `desk`, and the small panel shows head `panel`. Each head has a grid sized for its display.
- On keyboard A, the console chords do nothing, since `desk` has one console. On keyboard B, they switch between `panel`'s two consoles. A bound keyboard is one that a rule gives to a head. When you press the roaming chord on a bound keyboard, it moves nothing, and it reaches that head's session as a key.
- `Ctrl-Alt-F<n>` on any keyboard switches the VT, and with it both displays.
- When you unplug the monitor, `desk`'s sessions keep running. They come back when the monitor returns. A head comes back only on a display that its rules match.
- When you unplug the panel, keyboard B goes on typing into `panel`'s console, unseen. After 30 s, vtium hangs up `panel`'s sessions. If the panel comes back within the 30 s, it brings the sessions back. If it comes back after 60 s, it shows `panel`'s consoles started afresh, at their login. The anti-lockout guard does not fire, because keyboard A still reaches `desk`, which is lit. If `panel` was the active head, roaming keyboards type into it while it is not lit, until the roaming chord moves them.
- While no keyboard reaches a lit head, the anti-lockout guard makes every keyboard roam and shows a notice. The keyboards roam until one of them reaches a lit head. The rescue key makes the keyboard that pressed it roam for the rest of the boot.

## Under the closed policy

Before you install a closed file, decide how the operator gets back in. See [the operator's way back in](concepts/heads.md#the-operators-way-back-in).

Set a password on your boot loader too, so that nobody else can change the kernel command line. Under the closed policy, `vtium.enable=0` on that line turns vtium off but starts no login prompt on vtium's VTs. Other words on the line, such as `init=`, change what the machine runs at boot. See [Turning vtium off for one boot](systemd.md#turning-vtium-off-for-one-boot) for details.

### A kiosk

**Purpose.** One display that runs one program. Only the kiosk's own keyboard reaches the program, and no keyboard can take the display away from it.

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

**What to expect.**

- The kiosk has one console. `Ctrl-Alt-F<n>` for another VT reaches the program as keys. The rescue key, pressed on the kiosk's keyboard, moves nothing, and vtium swallows it.
- `vtium check-config` exits 0. It notes that no keyboard can switch the VT, that no head can be the active head, and that only one keyboard reaches the kiosk. It also notes the keyboards present on other ports as ignored.
- As written, the operator gets in only from outside, since the machine has one display.
- When you unplug the display, the program keeps running. It comes back when the display returns. If the kiosk's monitor is absent at boot and another display is connected, that display stays blank, because no rule names it. If no display is connected at all, vtium keeps its VT and waits.

### A kiosk with an operator's head

**Purpose.** The kiosk above, with a second display where the operator can log in at the machine.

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

**What to expect.**

- The kiosk behaves as in the file above. `admin` is the active head, and it is the only head that can be.
- A keyboard on the spare port, 3.3, roams. `admin` is the active head, so that keyboard acts as `admin`'s keyboard. It types into `admin`'s login, and its `Ctrl-Alt-F<n>` switches the VT, which takes the kiosk's display away too. Switching the VT is the admin head's right, and the spare-port rule lends it to whatever is plugged into that port.
- `Ctrl-Alt-F<n>` pressed on the operator's keyboard, on port 3.2, switches the VT the same way.
- The rescue key is off under the closed policy, so vtium ignores a keyboard on any other port, and its keys reach no session.

### Stations: one person to each head

**Purpose.** Several people working at once on one machine, each at their own display, keyboard and mouse. This setup is a multi-terminal host, and it needs the closed policy. Without it, `Ctrl-Alt-F<n>` would switch every station's display away, and a roaming keyboard would type into someone's station.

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

**What to expect.**

- Each station's display shows its own head, with its own login. The station's keyboard and mouse work only there. vtium ignores a device that is on no station's port, and it turns off a display that no rule names.
- When you press `Ctrl-Alt-F<n>` or `XF86Switch_VT_<n>` for another VT on a station's keyboard, it reaches that station's session as keys, as a serial terminal sends them. The roaming chord reaches the session the same way. The rescue key moves nothing, and vtium swallows it.
- No station can be the active head, so vtium never moves a keyboard between stations.
- `vtium check-config` exits 0. It notes that no keyboard can switch the VT and that no head can be the active head. It lists the devices present on no station's port as ignored.
- As written, the operator gets in only from outside. An operator's head on a display of its own gives a way in at the machine. The VT keys pressed on that head's keyboard switch every station's display.
- When a station's display is unplugged, its sessions keep running, unseen, because `when-display-lost = keep` is the default. The station's keyboard still reaches them, and they come back when that display returns. For stations that people walk away from, `hangup` or `hangup 30s` ends the sessions when the display goes.
- When a station's keyboard is unplugged, its session keeps running. When the keyboard is plugged into the same port again, it returns to that session.
- When the stations' consoles add up to more than 8, raise vtium.conf's `consoles-max`.

**What stays shared.**

- One vtium on one VT serves every station. It runs as a root process and a drawing process, or as one process, as root. [Root for the console](concepts/security.md#root-for-the-console-fewer-rights-for-the-helpers) explains which. In both shapes, one process holds every station's sessions and reads every station's keyboard. So the people at the stations share one trust domain. See [Heads and stations](concepts/security.md#heads-and-stations) for what that means.
- vtium gives a copy of each session's pty to a keeper that outlives vtium. With systemd, the keeper is systemd's file-descriptor store for vtium's unit. On a host without systemd, the keeper is a holder process of vtium's own. So the stations' sessions keep running when vtium is restarted, under either policy.
- Under the closed policy, the stations' sessions also keep running when vtium crashes. vtium's unit starts vtium again after 100 ms, and no getty takes the VT. The vtium that starts again puts each session back on its station's console. Each program redraws, but the screen's earlier contents and its scrollback are lost.
- A fault that crashes vtium faster than 5 starts in 10 s trips the unit's start limit, and the unit stays failed. Every station's display then shows no login prompt until vtium starts again. The operator runs `systemctl reset-failed vtium@ttyN` and then starts the unit. Where logind starts vtium as `autovt@ttyN`, switching away from its VT and back also starts vtium again, once the 10 s have passed.
- One kernel VT is shown on every station's display, so anything that switches the VT switches every station.
- A station's login runs on a pty, a pseudo-terminal, and gets a logind session with no seat. So no device that is bound to a seat, such as audio, reaches it.
- A fully independent station would be a logind seat with its own graphics cards and inputs. It would need vtium to run on a seat other than the first, and vtium does not do that yet.

### Everything off

**Purpose.** A machine whose console must show nothing. vtium keeps its VT and draws nothing. It opens no keyboard, so no key can switch the VT.

```ini
version = 1
policy = closed
# No heads and no rules: vtium lights no display and opens no input.
# vtium check-config refuses this file, since no keyboard can reach a
# display, so vtium-config never installs it.
```

[heads/off.conf](heads/off.conf)

The boot display stays dark too. Under the closed policy, a valid file leaves every display that no rule names blank.
