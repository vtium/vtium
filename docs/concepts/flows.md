# From keyboards to displays

Which keyboard controls the kiosk, and which one gets you back to your own shell? Open **Flow** in `vtium config tui` to check. Find the keyboard on the right, follow its connection to the display group in the middle, then look left to see the screens.

## The parts of a path

A **display group** is a terminal shared by one or more monitors. The implementation calls it a *head*. Its [look](looks.md) specifies the font set, size, color scheme, and effects. A group can have several **consoles**, each with its own login and scrollback. Its screens show one console at a time.

A **route** connects a display, a display group, and an input such as a keyboard or mouse. You can edit these connections in **Flow** or write a `[display-group NAME]` section and rules in `/etc/vtium/vtium.conf`. See [Change vtium's configuration](../change-the-configuration.md).

## Rules and the policy

vtium checks the rules under `[rules]` in order, separately for each device. The first match wins, even for a device connected after startup. For example, `input path:pci-0000:15:00.0-usb-0:3.2 -> admin` sends input from USB port 3.2 to the group named `admin`.

| Destination | Result |
|---|---|
| A display group by name | The display shows that group's terminal, or the input controls it. |
| `roaming` | The input follows the active terminal. |
| `ignore` | The input reaches no session. |
| `off` | The display stays off. |

On a roaming keyboard, press Ctrl+Super+Up or Ctrl+Super+Down to change the active terminal. A keyboard assigned to a specific group stays with that group. An isolated group never becomes the active terminal. Its keyboards pass VT switching shortcuts through to the session.

If you supply your own rules, the policy determines what happens to devices that match none of them. Both policies turn off unmatched displays.

| Policy | Unmatched inputs | Isolation |
|---|---|---|
| `open` (default) | Follow the active terminal | Only groups with `isolated = yes` |
| `closed` | Ignored | All groups except those with `isolated = no` |

Check the policy at the top of **Flow**. Under the open policy, two safeguards help prevent lockouts. See [Two policies](heads.md#two-policies-open-and-closed).

## The default: one head on every display

When vtium.conf has no sections, vtium runs its built-in configuration. These lines write it out:

```ini
version = 1
policy = open

[display-group console]

[rules]
display * -> console
input class:keyboard -> roaming
input class:mouse -> roaming
input class:touchpad -> roaming
input class:touchscreen -> roaming
input class:trackball -> roaming
input class:pointingstick -> roaming
input class:key -> roaming
input * -> ignore
```

![vtium-config's Flow tab, showing the built-in configuration. The first row joins the box All displays with a solid arrow to the head console, default look, every VT, and a dotted line from the words roaming inputs reaches console. The row ROAMING joins All keyboards and All mice and touchpads with dotted arrows to a dotted box, Active terminal. The last row joins All input devices with a solid arrow to Nowhere: displays off, inputs ignored.](../figures/concepts-flow-default.png)

The `console` group uses the default look on every VT. Its rule `display * -> console` includes displays connected later.

In **Roaming**, follow **All keyboards** and **All mice and touchpads** to **Active terminal**. With only one group, these devices always control `console`. The last rule, `input * -> ignore`, sends all remaining inputs to **Nowhere**. That includes devices such as joysticks and tablets. See [The default setup](../heads.md#the-default).

## A kiosk with an operator's head

A kiosk is a display that runs one program. This file adds a second display, where an operator can log in at the machine. It uses the closed policy.

```ini
version = 1
policy = closed

[display-group kiosk]
consoles = 1
login = /usr/local/bin/kiosk

[display-group admin]
isolated = no
consoles = 4

[rules]
display edid:AAA:0x0001:KIOSK00001 -> kiosk
input path:pci-0000:15:00.0-usb-0:3.1 -> kiosk
display edid:BBB:0x0002:ADMIN00001 -> admin
input path:pci-0000:15:00.0-usb-0:3.2 -> admin
input path:pci-0000:15:00.0-usb-0:3.3 -> roaming
```

![vtium-config's Flow tab, showing the kiosk file, under policy closed. The first row joins the monitor DP-1, KIOSK00001 by EDID, to the head kiosk, default look, every VT, and the keyboards on USB 3.1 to kiosk, with no roaming inputs line. The second row joins the monitor HDMI-A-1, ADMIN00001 by EDID, to the head admin, and the keyboards on USB 3.2 to admin, with a dotted line from the words roaming inputs. The row ROAMING joins the inputs on USB 3.3 to the dotted box Active terminal.](../figures/concepts-flow-kiosk-admin.png)

Here the kiosk monitor on DP-1 has serial number `KIOSK00001`. The keyboard on USB port 3.1 controls it. The operator's monitor on HDMI-A-1 has serial number `ADMIN00001`, and its keyboard uses port 3.2.

What happens if you plug a spare keyboard into port 3.3? The rule for that port lets the keyboard roam. The closed policy isolates `kiosk` by default, while `admin` explicitly sets `isolated = no`. Only `admin` can become the active terminal, so the spare keyboard controls the operator's shell. Keyboards on any other port reach neither terminal.

See [A kiosk with an operator's console](../heads.md#a-kiosk-with-an-operators-head).

## Stations: one person at each head

Several people can work at once on one machine, each at their own display, keyboard and mouse. Each person's set is a station, and each station is a head. This file also uses the closed policy.

```ini
version = 1
policy = closed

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
input path:pci-0000:15:00.0-usb-0:3.1 -> station-1
input path:pci-0000:15:00.0-usb-0:3.2 -> station-2
input path:pci-0000:15:00.0-usb-0:3.3 -> station-3
```

![vtium-config's Flow tab, showing the stations file, under policy closed. Three rows each join one monitor, DP-1, DP-2 and HDMI-A-1, with the serials MON0000001, MON0000002 and MON0000003 by EDID, to the heads station-1, station-2 and station-3, each with the default look on every VT. Each head takes the inputs on its own USB port, 3.1, 3.2 or 3.3. There is no ROAMING row.](../figures/concepts-flow-stations.png)

Each station has a USB hub for its keyboard and mouse. A `path:` rule ending at the hub's port also matches the devices plugged into that hub. For example, **inputs on USB 3.1** includes both the keyboard and the mouse at the first station.

There is no **Roaming** row because every station is isolated and no rule lets an input roam. See [Stations](../heads.md#stations-one-person-to-each-head) for what the users still share.

## Two heads on two VTs

To use the same screens for two different groups, put each group on a separate VT. The `vt` key limits a group to the VTs you specify. In this example, `desk` runs on VT 3 and `panel` on VT 4.

```ini
font-size=12
version = 1
[look big]
font-name = proof
[display-group desk]
look = big
vt = 3
[display-group panel]
vt = 4
[rules]
display * -> desk
display * -> panel
input path:pci-0:3.3 -> panel
input class:keyboard -> roaming
```

![vtium-config's Flow tab, showing two heads on two VTs, under policy open. The first row joins All displays to the head desk, look big, VT 3, and a dotted line from roaming inputs reaches desk. The second row joins All displays to the head panel, default look, VT 4, and the port pci-0:3.3, not connected, to panel, with a dotted line from roaming inputs. The row ROAMING joins every keyboard to the dotted box Active terminal.](../figures/concepts-flow-two-vts.png)

Switch to VT 3 and all displays show `desk` with the `big` look and `proof` font set. On VT 4, the same displays show `panel` with the default look.

Port 3.3 is empty in this example. Plug a keyboard into it and the keyboard belongs to `panel`. On VT 3 it cannot type into `desk`, but Ctrl+Alt+F4 still switches to VT 4. Setting `switch-on-enter = yes` for `panel` also lets Enter on that keyboard switch to VT 4. All other keyboards follow the active terminal on each VT. See [Terms](../head-file.md#terms).

## When a keyboard reaches no screen

Under the open policy, two guards keep you from locking yourself out. The anti-lockout guard and the rescue key each move a keyboard to a head where you can use it. Each one shows a notice over the session that says where the keyboard went. See [Notices on the screen](../troubleshooting.md#notices-on-the-screen) for how long a notice stays. [Heads](heads.md) describes both guards.

### Every keyboard now goes to NAME

![vtium's notice over a shell session, 800×480 pixels. A pale red box across the top of the screen holds the notice, wrapped onto two lines: "Every keyboard now goes to desk. No keyboard reached a screen that is on. To send a keyboard elsewhere, change its rule in /etc/vtium/vtium.conf. Run `vtium check-config` after editing the file. Then run `vtium reload --vt N` for each affected VT, replacing N with its number." Below the box, the shell session goes on.](../figures/concepts-notice-anti-lockout.png)

**Every keyboard now goes to NAME. No keyboard reached a screen that is on.**

**Why.** The anti-lockout guard shows this notice. A head is lit when at least one of its displays is on. The guard acts while keyboards are connected, but no keyboard reaches a lit head. For example, the rules send your only keyboard to a head whose monitor is unplugged, while another head's monitor is on. The guard then makes every keyboard roam, and it makes a lit head, NAME, the active head. So every keyboard types into NAME.

**What to do.** As soon as a keyboard reaches a lit head through its own rule, the guard stops. Each keyboard then goes back to where its rule sends it. For example, the guard stops when you plug the monitor back in.

To send a keyboard somewhere else for good, change its rule in vtium.conf. Run `vtium check-config` after editing the file. Then run `vtium reload --vt N` for each affected VT, replacing N with its number. See [Change vtium's configuration](../change-the-configuration.md) for how.

**How to avoid it.** Before you install a file, run `vtium check-config` with your keyboards and displays connected. It notes when the rules ignore every keyboard, and when a head's only keyboard is one device. Keep a rule below your own rules that sends every keyboard somewhere you can use it, such as `input class:keyboard -> roaming`, as the built-in configuration does.

### The rescue key sent keyboard DEVICE to NAME, the active screen

![vtium's notice over a shell session, 800×480 pixels. A pale red box across the top of the screen holds the notice, wrapped onto two lines: "The rescue key sent keyboard /dev/input/event3 to desk, the active screen, until the next boot. To keep the keyboard on desk, add a rule for the keyboard in /etc/vtium/vtium.conf." Below the box, the shell session goes on.](../figures/concepts-notice-rescue.png)

**The rescue key sent keyboard DEVICE to NAME, the active screen, until the next boot.**

**Why.** You pressed the rescue key, and the rescue key shows this notice. The rescue key is `Ctrl-Alt` and the function key of the VT that is already on screen, such as `Ctrl-Alt-F2` on VT 2. The rescue key makes the keyboard that pressed it roam, so that keyboard types into the active head, NAME. DEVICE is the keyboard's device file, such as `/dev/input/event3`.

**What to do.** Nothing, unless you want the keyboard somewhere else. To keep the keyboard there after the next boot, give the keyboard a rule in vtium.conf. See [Rules and the policy](#rules-and-the-policy) for details.

**How to avoid it.** Give each keyboard a rule that sends it where you want it. You then need the rescue key only when a rule goes wrong.

### The rescue key sent keyboard DEVICE to the active screen

![vtium's notice over a shell session, 800×480 pixels. A pale red box across the top of the screen holds the notice, wrapped onto two lines: "The rescue key sent keyboard /dev/input/event3 to the active screen until the next boot. No screen is active. Press Ctrl+Super+↑ to choose a screen." Below the box, the shell session goes on.](../figures/concepts-notice-rescue-no-head.png)

**The rescue key sent keyboard DEVICE to the active screen until the next boot. No screen is active.**

**Why.** The rescue key moved the keyboard, as above, but no head is the active head at that moment. A head can be the active head only when it is not isolated. So this happens when every head sets `isolated = yes`, or when no head that can be the active head is lit. The keyboard types into nothing until a head becomes the active head.

**What to do.** The notice names the roaming chord, `Ctrl-Super-Up` by default. Press the roaming chord on this keyboard to make a lit head the active head. While no head that can be the active head is lit, the first such head becomes the active head as soon as it lights.

**How to avoid it.** Leave at least one head without `isolated = yes`, and give that head a display that is on. There is then always an active head for the rescue key to send a keyboard to.

### The rescue key sent keyboard DEVICE to the active screen, and no terminal runs on this VT

**The rescue key sent keyboard DEVICE to the active screen until the next boot. No terminal runs on this VT. Press Ctrl-Alt and a function key to switch to a VT with a terminal.**

**Why.** The rescue key moved the keyboard, as above, on a VT where no head runs. One vtium runs on each VT that vtium is enabled on, and it builds only the heads that run there. Here every head's `vt` line names other VTs, so the keyboard has no head to type into.

**What to do.** Press Ctrl-Alt and the function key of a VT that runs a head, such as `Ctrl-Alt-F3` for a head with `vt = 3`.

**How to avoid it.** Give every VT where vtium runs a head. A head with no `vt` line runs on every VT. `vtium console status` shows where vtium is enabled.

## Where the details are

- [Heads](heads.md) explains the policies, the guards, and what happens when a display goes away.
- [Heads, by scenario](../heads.md) gives complete files for common setups, with what to expect from each one.
- [The sections of vtium.conf](../head-file.md) is the reference for the heads, looks, rules and match keys.
