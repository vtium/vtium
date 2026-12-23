# The sections of vtium.conf

In `/etc/vtium/vtium.conf`, put settings that apply to the whole machine first. Add sections for the looks you want, the displays that share each terminal, and the rules that connect devices to terminals. The **Flow** tab in `vtium config tui` shows these connections.

See [Terms](#terms) for the difference between a console, a display group, and a VT. Before sharing a machine, check [which devices can reach each session](#which-input-can-reach-whose-session).

For complete examples, see [Connect displays and input devices](heads.md). To edit the file or use the full-screen tool, see [Configure vtium](configure.md).

## Terms

A **display group** is one terminal on one or more screens. Each group has its own look, grid of character cells, and consoles. Mirrored displays share a grid sized for the smallest display. Larger screens show the same text at a larger size.

A **console** is a session with its own login, screen, and scrollback. A group shows one console at a time. All the groups and consoles in one vtium instance share a single Linux virtual terminal (VT).

A **look** combines a font set and size with optional colors, effects, and other settings. A group selects a look with `look = NAME`. Without that line, it uses `default`. You can customize any [built-in look](fonts.md#the-built-in-looks) by adding a section such as `[look vt-console]`. The section overrides only the settings you include.

### Default configuration

Without sections, vtium mirrors one display group across all screens. Keyboards, pointing devices, and keypads follow the active group. See [default.conf](heads/default.conf) for the equivalent rules. vtium itself never writes the file. [Saving a draft](configure.md#change-it-with-vtium-config) in vtium-config installs your changes.

The **boot display** is the screen that's on when vtium starts. If none are on, vtium uses the first connected display on the boot graphics card. If that card has no connected displays, it uses the first one on another card.

### Device policy

With explicit rules, a display that matches no rule stays off. The [policy](concepts/heads.md#two-policies-open-and-closed) determines what happens to unmatched inputs.

| Policy | Unmatched inputs | Default isolation |
|---|---|---|
| `open` (default) | Follow the active display group | `isolated = no` |
| `closed` | Ignored | `isolated = yes` |

An **isolated** group keeps its keyboards even during recovery. Its VT shortcuts reach the session as ordinary keys. The group cannot become active, so a roaming keyboard cannot type into it.

### Groups on specific VTs

By default a group runs on every VT where vtium starts. See [Startup on Linux](systemd.md) for how services claim VTs. Set `vt = 12` to limit a group to VT 12. On other VTs, its displays show which VT to use and its keyboards send no input to sessions.

With `switch-on-enter = yes`, pressing Enter on an assigned keyboard switches to the first of that group's VTs running vtium. This works only under the open policy, for groups without isolation, and for VTs 1 through 12. The setting defaults to `no`.

When you connect a matching keyboard, the display explains how to switch. If vtium runs on none of the group's VTs, the display gives an enable command such as `sudo vtium console enable --direct 12`. The command uses `--seat` if every enabled VT already uses seat mode. Other keys wake the notice, except that Ctrl+Alt and a function key still switch VTs on keyboards outside isolated groups.

### Active group and keyboard shortcuts

A dedicated keyboard always controls its assigned group. A **roaming** keyboard follows the **active group**. At startup, the group on the boot display is active unless it's isolated. Otherwise vtium selects the first group in file order with a display on and isolation off.

If no group qualifies, vtium waits until one does. In the meantime a roaming keyboard can switch VTs but cannot type into a session. Disconnecting a display doesn't automatically move focus. A roaming keyboard can still type into a session you can't see.

The **on-screen display** (OSD) marks the active group after a switch. With `osd = minimal`, a filled dot marks the active group and hollow dots mark the others. Use `full` for the group name and console number, `off` to hide status, or `silent` to suppress problem notices too. Set `osd-timeout` to change the default three seconds or `never` to keep it visible. See [Status and notices](concepts/osd-and-notices.md).

| Default shortcut | Action |
|---|---|
| Ctrl+Super+Up or Down | On a roaming keyboard, activate the next or previous visible group that accepts roaming input. |
| Ctrl+Super+Right or Left | Show the next or previous console in the same group. |
| Ctrl+Super+Return | Open a console after the current one. At the limit, vtium shows a notice instead. |
| Ctrl+Super+Backspace | Close the current console and switch to the next one. Programs in the closed console receive a hangup. The last console stays open. |

Under the closed policy, vtium consumes the open and close shortcuts without changing the consoles or passing the keys to a program. See [Keys](keys.md) for the full list.

### Recovery

- **Rescue key.** Press Ctrl+Alt and the function key for the current VT, for example Ctrl+Alt+F2 on VT 2. Under the open policy, this makes the keyboard roam until reboot. The shortcut can't take a keyboard from an isolated group.
- **Lockout protection.** Under the open policy, if no keyboard reaches a visible group, vtium temporarily makes all keyboards roam and shows a notice. Normal routing resumes when a keyboard can reach a visible group.
- **Display protection.** If the file contains errors and no rule lights a display, vtium turns on the boot display. Under the open policy it shows the first group, or a default login and error message if no group runs on this VT. Under the closed policy it shows only the error or panic screen. This safeguard applies only to invalid configurations.

## Reading the sections

Put `version = 1` above the first section. You can also set `policy` there. After the first section heading, every setting belongs to the section above it.

Here's a complete example. All displays mirror the `desk` terminal. The `reading` look sets 14 pt text. The open policy sends unmatched input to the active group.

```ini
version = 1
policy = open

[look reading]
font-size = 14

[display-group desk]
look = reading

[rules]
display * -> desk
```

| Section | Purpose |
|---|---|
| `[look NAME]` | Define the font set, size, color scheme, effects, pointer theme, and login image. |
| `[display-group NAME]` | Select a look, set the initial console count and login command, and control VT assignment, isolation, and display loss. |
| `[rules]` | Match each display or input device to a target. The first match wins for each device. |

The `font-name` setting selects a [font set](concepts/fonts.md#the-frit). In a look, `cell` sets the width and height in pixels, for example `8x16`. A `font-size` in the same look takes precedence. Set `min-cell` to the smallest acceptable dimensions, or leave it at `any`. If the font is too small, vtium tries Terminus and then the built-in font. See [When a font cannot render](fonts.md#when-a-font-cannot-render).

See [Configuration keys](config.md) for font, display, scrolling, and login image settings and their allowed locations. Use `palette` to select a [color scheme](palettes.md) and `vtlook` to select [effects](looks.md).

Write each rule as `display MATCH -> TARGET` or `input MATCH -> TARGET`. The target can be a group name, `off` for displays, or `roaming` or `ignore` for input devices.

Older files may use `[head NAME]` and `head-consoles-max`. Since alpha 16, the current names are `[display-group NAME]` and `display-group-consoles-max`. Run `vtium check-config` to locate the old spellings. Saving in vtium-config updates them.

A display group's setting takes precedence over its look, which takes precedence over the top level. For example, set `display-dpi` on a group to adjust text size for its screens without changing other groups that share the look. With no override, vtium uses the lowest density in the group and counts displays with no reported size as 96 DPI.

A key in a section always takes the form `key = value`. The switches, written as a key alone or as `no-` and the key, belong to the top level.

A `#` at the start of a line or after whitespace begins a comment. Inside a word, as in `cmd --x#1`, it belongs to the value. Use `\#` for a literal hash after whitespace.

The [annotated example](heads/reference.conf) starts with the default configuration. Uncomment individual examples to try other rules and settings.

### Disconnecting a display

The `off` target disables a display connector. The `ignore` target blocks input from a device. Under the open policy, vtium still watches ignored keyboards for the rescue key. Under the closed policy, it never opens those devices.

Set `when-display-lost` in a display group to control what happens when its last display disconnects.

| Value | Sessions |
|---|---|
| `keep` (default) | Keep running in the background. Reconnect a matching display to resume. |
| `hangup` | End immediately. |
| `hangup 30s` | Resume if a display returns within 30 seconds. Otherwise end the sessions. Use `s`, `m`, or `h` for seconds, minutes, or hours. A bare number means seconds. |

After a hangup, reconnecting a display starts fresh consoles at the login prompt.

### Device matches

Use `*` to match every device of the given kind, or specify one or more `key:value` pairs. A device must match every pair. Without a udev daemon, matches that need its database fail and `vtium check-config` flags the affected rules.

| Key | Matches | Needs udev's database |
|---|---|---|
| `path:` | a USB port, by udev's `ID_PATH` up to the port | yes |
| `serial:` | one unit wherever it is plugged, `VENDOR:PRODUCT:SERIAL` | yes |
| `bluetooth:` | one Bluetooth device, by its address | no |
| `id:` | every unit of a model, `VENDOR:PRODUCT` | no |
| `name:` | a device by the name it reports, a glob | no |
| `class:` | a kind of input: `keyboard`, `key`, `mouse`, `touchpad`, `touchscreen`, `trackball`, `pointingstick`, `tablet`, `tablet-pad`, `joystick`, `accelerometer`, `switch` | no: vtium derives the class itself where no udev daemon runs |
| `edid:` | one monitor, `MAKER:PRODUCT:SERIAL` from its EDID | no |
| `connector:` | a port of a graphics card, `CARD/CONNECTOR` (`pci-0000:03:00.0/DP-1`), globs allowed | no: where udev gives the card no `ID_PATH`, vtium reads the same path from sysfs |
| `connector-path:` | one port of a DisplayPort multi-stream hub, by the connector's `PATH` (`mst:...`), globs allowed. The `PATH` stays the same across a replug or a resume, but its first number can change across a kernel or firmware update | no |
| `card:` | every output of a graphics card, by its `ID_PATH`, a glob | no: where udev gives the card no `ID_PATH`, vtium reads the same path from sysfs |
| `udev:` | any udev property of an input, `NAME=VALUE`, a glob on the value | yes |

To identify a particular device, use its port (`path:`), serial number (`serial:`), or monitor identity (`edid:`). Matching by model or name can select several devices.

A `path:` value matches exactly, or as a prefix that ends at a port. For example, `...usb-0:3.1` takes every interface of the device in port 3.1 (`...usb-0:3.1:1.0`). It also takes every device on a hub plugged into that port (`...usb-0:3.1.2:1.0`). It never takes port 3.10.

`serial:` binds the unit wherever it is plugged in.

A graphics card's `ID_PATH` describes its position in the machine. PCI cards use `pci-` followed by the PCI address. Platform devices use `platform-` followed by the device name. USB display adapters use the host controller path followed by `-usb-0:` and the port.

If udev supplies no path, vtium and its configuration tools try to reconstruct it from sysfs. A card without a path cannot match `card:` or `connector:`. A framebuffer (`fb`) also lacks a card path. Use a rule such as `display * -> desk` to include those displays.

Two monitors with the same EDID match the same `edid:` rule. This can happen when both report a serial number of zero. To separate them, use `connector:` or, for monitors on different graphics cards, `card:`.

Run `vtium config flow` to list each connected device's match keys, strongest first. Copy a key directly into `vtium config rule add`. You can also check a device manually.

- `path:` is udev's `ID_PATH` up to the port. For example, `udevadm info -q property -n /dev/input/event5 | grep ID_PATH=` prints `ID_PATH=pci-0000:15:00.0-usb-0:3.3:1.0`, and the rule takes `path:pci-0000:15:00.0-usb-0:3.3`. `ls -l /dev/input/by-path/` maps the ports to event nodes.
- `edid:` is `MAKER:PRODUCT:SERIAL` from the monitor's EDID, which `/sys/class/drm/card*-*/edid` holds. A decoder such as `edid-decode /sys/class/drm/card1-DP-8/edid` prints the manufacturer, the product code and the serial.

A wrong value is not an error. For example, a `path:` of an empty port or an `edid:` of another monitor matches nothing. vtium then checks the device against the next rule, and when no rule matches, the file's policy decides. See [the two policies](concepts/heads.md#two-policies-open-and-closed). `check-config` notes that the rule matches no device present.

A misspelt key, such as `pth:` for `path:`, is an error, and vtium drops the rule. The file is then partly broken. The console shows `vtium.conf contains errors. vtium is using only the valid parts of the file.`, and `check-config` exits 1.

If no later rule matches, a keyboard follows the active group under the open policy. The closed policy ignores it. An open configuration with invalid sections can also lose isolation. See [Invalid files](#invalid-files).

### Ownership and validation

Root must own `/etc/vtium/vtium.conf` and its parent directories. Neither the group nor other users may have write permission, even if the group is `root`. [Saving with vtium-config](configure.md#when-vtium-config-asks-for-sudo) sets the required permissions.

To install the file manually, run these commands as root after checking your draft.

```sh
install -d -o root -g root -m 0755 /etc/vtium
install -o root -g root -m 0644 vtium.conf /etc/vtium/vtium.conf
```

Run `vtium check-config FILE` before installation. The checker reports ownership and permissions as notes because installation can change them. Run `vtium check-config` without a filename to check the installed file, including ownership.

The checker exits with status 1 for errors or warnings about the file itself, including

- a line it cannot parse,
- a missing or unknown `version`,
- an unknown key, match key or value,
- a duplicate key, display group, or `[rules]` section,
- a target of the wrong kind,
- a rule naming an unknown display group,
- a rule that an earlier rule shadows,
- a look naming a missing font set,
- a group naming an undefined look other than `default`, `vt-console`, or `builtin`,
- a `consoles` value past its cap, and
- an installed file that fails the ownership check.

Notes alone leave the exit status at 0. For example, a rule might match no connected device or a group might have only one keyboard. The report also identifies groups that no rules target, permissions the policy removes, and the destinations of unmatched devices.

If a group's VTs have no vtium service, the report suggests a command such as `sudo vtium console enable --direct 12`. The `--no-devices` option skips this check.

### Logins and console limits

Each console runs its display group's `login` command as root. Groups without an override use the top-level `login`. For a kiosk, use a launcher that drops privileges or an application that drops them itself.

Each group starts with one console unless you set `consoles`. The default limits are four per group and eight in total. You can change them with `display-group-consoles-max` and `consoles-max`, up to 50 each. They also apply when you open a console with Ctrl+Super+Return.

If a group requests more than its limit, vtium uses the limit and logs a warning. Each group keeps its first console. vtium allocates the rest in file order until it reaches the total limit. A file can define up to 16 groups.

At login, vtium sets `VTIUM_HEAD` to the display group name and `VTIUM_CONSOLE` to the console ID.

Each group assigns IDs starting at 1. Restarting a session keeps the console's ID. Opening a new console assigns the next unused ID. vtium never reuses an ID within the group until restart.

The on-screen display shows the position in the group, which can differ from the ID. For example, start with consoles 1, 2, and 3. Close console 2 and open another from console 1. The new console has ID 4 but appears as `console 2 of 3`. Under the closed policy, the order stays fixed.

To track the visible console, a program can enable focus reports with `printf '\033[?1004h'`. On a group with keyboard input, switching consoles or VTs sends focus-out to the old session and focus-in to the new one. Handing all the group's displays to a graphical application also sends focus-out. Focus returns when the application releases them.

The default command `/bin/login -p` preserves these variables. Turning off `reset-env` removes `-p`, so the login clears them. A custom login program can receive them as arguments even if it clears the environment. vtium substitutes the value of any argument that consists entirely of `$VTIUM_HEAD` or `$VTIUM_CONSOLE`.

## Which input can reach whose session

Check these routes before sharing one machine between users. A dedicated keyboard uses its assigned group's permissions. A roaming keyboard uses those of the active group.

| Action | What limits it |
|---|---|
| Switch VTs with Ctrl+Alt+F1 through F12 or `XF86Switch_VT_<n>` | This affects every display. An isolated group cannot switch VTs. Under the closed policy, only keyboards explicitly assigned to a nonisolated group or to `roaming` can switch. A roaming keyboard can switch without an active group. |
| Switch consoles | Only consoles in the keyboard's group are accessible. The closed policy fixes the number at startup. |
| Change the active group | Only roaming keyboards can switch focus. Isolated groups never receive roaming input. |
| Press Enter to switch to another VT | Requires `switch-on-enter = yes`, an open policy, and a nonisolated group. |
| Make a keyboard roam with the rescue key | Requires the open policy. Applies to ignored keyboards too, but cannot take a keyboard from an isolated group. |
| Temporarily make all keyboards roam | Lockout protection applies only under the open policy. |
| Connect an unmatched keyboard | Under the open policy, the keyboard follows the active group. An explicit `input * -> ignore` rule blocks it. The closed policy ignores unmatched keyboards. |

## Invalid files

vtium checks ownership, then the policy, then the remaining settings. Errors in sections don't invalidate unrelated [top-level settings](config.md), and an unknown top-level setting doesn't invalidate a section. vtium leaves the file untouched.

**1. Ownership.** If vtium cannot open the file or the ownership check fails, it uses the built-in configuration. The console displays `vtium.conf not used: running the built-in configuration.` **Deleting a closed configuration or making it writable by other users restores the open policy at the next start.**

**2. Policy.** Before the first section, any line beginning with `policy` in any letter case counts as a policy line.

An invalid policy line disables all input and puts the first error on the panic screen. This happens if the line

- contains invalid UTF-8 or a control character,
- runs past 8192 bytes,
- is cut by the 65536-byte bound, or
- says anything but `policy = open` or `policy = closed`, such as `Policy = closed`, `policy = opne` or `policy` alone.

vtium reads the first 65,536 bytes of the file. It recognizes a truncated policy line only if all six letters of `policy` fall within that limit.

A misspelling such as `policies` or a hidden prefix such as a zero-width space produces an unknown key instead. vtium warns and ignores that line. The warning escapes hidden characters.

Among valid policy lines, `policy = closed` takes precedence. Duplicate declarations and policy lines inside sections count as errors.

**3. Sections.** The effect of an error depends on where it occurs.

- vtium logs unknown or misplaced keys and ignores those lines. The console shows no notice for these keys, but `vtium check-config` reports them.
- An invalid value in a display group removes that group from the running configuration.
- An invalid look falls back to the default look. An invalid override of a built-in look leaves that built-in look unchanged.
- A malformed rule affects only that rule.
- A missing or unsupported `version`, or a structural error that prevents parsing, invalidates every section. The policy still applies.

If at least one group remains, vtium shows `vtium.conf contains errors. vtium is using only the valid parts of the file.` Under the open policy, vtium removes isolation from the remaining groups and appends the built-in input rules. Unmatched keyboards, pointers, and keypads then roam. Other unmatched devices are ignored. Under the closed policy, the remaining groups keep their isolation settings.

If no groups remain, an open configuration falls back to the built-in configuration. A closed configuration shows the [panic screen](concepts/start-up.md#vtiumconf-has-errors-and-counts-as-closed-all-input-is-off).

The panic screen means vtium started but cannot provide a session. The boot display shows

- `vtium.conf has errors and counts as closed: all input is off.`
- an explanation of why no display group can run
- the first three errors, with their lines
- `More errors: N`, when there are more
- a last line that gives the next step

If space permits, the display also shows Tux, the Linux penguin. The error text takes priority on small screens.

Run `vtium check-config` over SSH for the full report. From a live USB system, mount the disk and pass the installed configuration file's path to the checker.

vtium keeps no backup configuration for automatic recovery. Run `vtium check-config FILE` or `vtium config check FILE` before installing a closed configuration. When installing on a running vtium console, [the live trial](https://github.com/vtium/vtium/issues/331) gives you a chance to press `k` to confirm the change.
