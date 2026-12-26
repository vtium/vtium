# Configure VTium

Run `vtium config tui` as your regular user. It opens on **Flow**, where you can see which displays and keyboards belong to each terminal. Each terminal and its displays form a **display group**.

To change the typeface on one screen, follow the group's **look**. The look sets the size, colors, and effects and uses a **font set**. That set can use different fonts for regular text, bold text, symbols, and emoji.

A **draft** is your working copy. You can preview changes before you install them for everyone. Press Ctrl+S to review the draft and Ctrl+S again to save. Leave with Ctrl+C to pick up where you left off.

![Flow shows all displays connected to the console group. Keyboards and pointers follow the active terminal.](figures/concepts-flow-default.png)

| I want to… | Start here |
|---|---|
| Use a new font | [Activate the family](#the-fonts-tab), then [add it to a set](tutorial-first-frit.md) |
| Make text larger on one monitor | [Choose a size](#the-looks-tab) or [set the display group's DPI](#a-display-groups-card) |
| Give each screen its own keyboard | [Build routes in Flow](#the-flow-tab) |
| Check what Save will do | [Review changes](#saving) and [see when they take effect](#how-an-install-reaches-the-vts) |
| Automate a change | [Use the commands](#the-commands) or [replay a macro](#macros) |
| Edit `/etc/vtium/vtium.conf` | [Check the format](#the-file) and [test the file](#check-a-file) |

In the commands below, `#` marks a command that you run as root, for example with sudo. `$` marks a command that you run as your own user.

## Find a setting in vtium-config {#the-tui}

Start `vtium config tui` in a terminal with at least 80 columns and 25 rows. At 100×30 you can see more of each card. If a trial font leaves too few rows or columns, press `u` on the size warning to restore the starting font and size. [The commands](#the-commands) work at any size.

The editor opens on **Flow**. Use Tab and Shift+Tab to move between tabs, or jump straight to one with Alt and the underlined letter. The number keys work when no card or menu is open.

| Tab | Keys | Use it to |
|---|---|---|
| Fonts | 1 or Alt+N | Activate a font or check which characters it covers |
| Effects | 2 or Alt+E | Preview a filter |
| Looks | 3 or Alt+L | Edit a look, font set, or color scheme |
| Flow | 4 or Alt+O | Assign displays, inputs, and looks to display groups |
| Settings | 5 or Alt+S | Change defaults for the whole machine |
| Help | 6 or Alt+H | Look up a screen or command |

Press Ctrl+F to filter the current list. Press Ctrl+F again to search all tabs. F1 explains the highlighted item. If the bottom row ends in **More**, press `.` for the remaining actions. Esc closes a card or menu.

Changes go straight into your draft. Ctrl+Z undoes a change and Ctrl+Y redoes it. **Ctrl+C leaves the draft for later. Pressing `q` twice discards unsaved changes.** See [Saving](#saving) and [Screens and keys](https://github.com/vtium/vtium-config/blob/main/docs/reference/vtium-config-keys.md).

### The Fonts tab

Use Fonts to install fonts and choose which ones vtium can use. If you know the name, press Ctrl+F and type part of the family or file name. The search covers all groups and lists each matching family once.

Press Home to reach **Organize by**. Each press of Enter moves to the next view in this table. After the fourth view, Enter returns to **Family**.

| View | What to open |
|---|---|
| **Family** | Choose a feature such as **Bitmap**, **Monospaced**, or **Nerd Fonts**. |
| **Writing system** | Open **West Asia → Arabic** to see all families that cover Arabic. |
| **Family → Writing system** | Open **Bitmap** and then **Latin** to see bitmap fonts that cover Latin. |
| **Writing system → Family** | Open **Latin** and then **Bitmap** or **Outline** to compare the two kinds of font. |

Only groups with matching families appear. Latin is first. Highlight a region to see its available scripts on the right. The number beside a region counts each visible family once, even if it covers several scripts. Regions and their scripts appear in alphabetical order. Open **Symbols and notation** for Braille, emoji, mathematics, and music. Under **East Asia**, **CJK** combines Han, Hangul, Hiragana, and Katakana. You can also open each of those groups separately. When the font helper identifies no script, vtium-config checks the characters the font covers for other writing systems. Fonts it still cannot classify appear under **Other**.

Press Enter on a group to open or close it. Opening another group at the same level closes the previous one. Right opens a group or moves to its first row if it's already open. From a family, Left closes the nearest group and returns to its heading. Enter on a family opens its card, which shows the available styles and the looks that use the family.

The sample under the list shows why a font belongs to the group. Open **Box drawing** to compare the lines and corners. Choose **Europe → Greek → Outline** or **Outline → Europe → Greek** to see Greek letters, even in a font that also covers Latin.

Press `s` in the list or on a family's card to switch between that sample and a terminal sample with Latin letters, code, and box drawing. **All families**, **File types**, and search results start with the terminal sample. Press `s` there to see characters specific to the font. The preview uses characters the font covers and can enlarge them to fit. Press `p` in the list to see the console at actual size or return to the sample.

In either view that starts with **Family**, open **All families** to see each visible family once. This group comes after **File types**, just above **Hidden fonts** if you've hidden any families.

A family marked **system** is installed for everyone. A family marked **user** needs a system copy. Press Space on either to activate it. You can choose **active** families in Looks. For **active on save**, save before trying the font on the console.

Press `h` to hide a family from all four views. Press End to reach **Hidden fonts**, then Enter to open it. Highlight a family and press `h` or Enter to show it again. vtium-config remembers each hidden family in your `vtium-config.conf` across drafts. Hiding a family leaves its activation and the font sets that use it unchanged.

A reserved family stays visible. By default, vtium-config reserves the families in the font list that ships with vtium. To reserve another family too, edit `$XDG_CONFIG_HOME/vtium/vtium-config.conf` (usually `~/.config/vtium/vtium-config.conf`). Use the name shown in Fonts.

```ini
always-show-font = @shipped
always-show-font = DejaVu Sans Mono
```

Remove the `@shipped` line to reserve only the families you name. A single empty `always-show-font =` reserves none. Removing every such line restores the shipped list. A reservation overrides Hide but leaves activation up to you.

**Find out which file vtium uses.** Open **File types**, then the format, class, family, and style. **Active fonts** shows why a file is active. A package may already supply a font you copied to `/usr/local/share/fonts`. If the package's copy is active, vtium uses that copy.

![Under File types, DejaVu Sans Mono Regular is active. Its details show the file, supported scripts, and activation source.](figures/howto-activate-family.png)

- Press Space on a family to activate its eligible files together, or on a style to activate just that file. If all are active, Space deactivates them. You'll see which looks use the font before you confirm.
- Press `A` to activate all the installed, trusted fonts your configuration needs. This leaves fonts you explicitly disabled in `batch.conf` alone.
- Press `a` on an active font to choose a set and a role. To change the main typeface directly, open the family's card and press `u` for **Use in a look**. This needs a regular face with every printable ASCII character.

**Using a font from your home folder?** Save lists the copies it needs in `/usr/local/share/fonts` and asks before replacing a file. You can undo the activation with Ctrl+Z before saving. To install a font without activating it, choose **Actions › Install as a system font** and press `i` for **Install only**.

Save records activation changes in `/etc/vtium/batch.conf`. See [Active resources and the trust rule](concepts/resources.md) for the file permissions and when changes take effect.

### The Effects tab

Preview an effect on your draft's console without changing the live display. Use the filter above the list to show one group. Press Enter on an effect to inspect its settings, dependencies, and the looks that use it.

- **Vtlooks** combine filters in a file. Choose **No filter** for the original image, a preset, or a file in `/etc/vtium/looks`. A local file with the same name as a preset takes precedence.
- **Color maps** are `.cube` files for the `cube` filter. Press Space to activate or deactivate a map or a shader. If a look uses the resource, the editor asks before deactivating it.
- **Shaders** can change the appearance of the whole screen. See [Use a shader written for Ghostty](ghostty-shaders.md).
- **Filters** lists individual operations, including planned filters that vtium recognizes but doesn't apply yet.

The preview needs a terminal that supports images. If vtium can't apply an effect, the preview shows the unfiltered console and explains why. See [Looks and effects](concepts/looks.md).

### The Looks tab

Choose the look marked **this console** to adjust the terminal you're using. Press Enter to see which display groups share the look. To make a separate look, press `n` in the list of looks.

![The look my-look uses the jetbrains-mono set and inherits its size and color scheme. The preview shows the current console font.](figures/howto-jetbrains-mono.png)

| To change | On the look's card |
|---|---|
| All the fonts together | Open **Font set** and choose a set. Press `e` to edit its roles. The editor makes a private copy for this look if the set is shared or shipped with vtium. |
| A set by typeface | Open **Text font**, type part of a family name, and press Enter. The editor finds a matching set or creates one. To keep every other role, edit **Regular** instead. |
| Text size | Open **Size** and move through the choices to preview each size. For a bitmap font, each point size corresponds to a bitmap the font supplies. |
| Colors and filters | Choose a **Color scheme** and an option under **Effects**. Check the [Effects tab](#the-effects-tab) for missing resources. |
| Mouse pointer | Open **More details** and choose an active pointer theme or inherit the system setting. |

Only active families with a regular face covering printable ASCII appear under **Text font**. For a missing family, press Ctrl+A to include hidden fonts or check its status in [Fonts](#the-fonts-tab).

In the list, press `s` on a look or font set to cycle through shell output, text styles, symbols, and writing systems. Move between entries to compare the same sample. Press `p` to switch between the sample and the console preview. Inside a look's card, `p` opens the previous look instead.

On a vtium console, [try the look](change-the-configuration.md#use-a-look-on-the-console) with `u`. Press `k` during the countdown to keep it for this session. Save to make the change permanent.

The `w` shortcut controls whether programs can resize the terminal grid. This setting (`allow-window-ops`) is off by default. Press `y` at the prompt to enable it in your draft.

**Edit a set across several looks.** Under **Font sets**, press Enter to check the roles, missing fonts, and affected looks. Press `e` here to edit the set itself, or `c` to copy it first. Editing a shipped set always starts a copy. F2 renames your set and updates its references. Press `r` on an unused set to mark it for removal, or again to cancel.

For box drawing, blocks, Braille, and legacy symbols, **Font set** uses the fonts you picked. **vtium sprites** uses shapes built into the terminal. **Auto** fills gaps in the fonts with sprites. **None** shows the missing character marker for that group.

![Compare corners, line weights, Braille dots, and blocks on the terminal test screen.](showcase/boxes.png)

**Edit colors and pointers.** Press Enter for details or Space to activate or deactivate a scheme or pointer theme. Built-in schemes are always available. Under **Color schemes**, use `n` to create, `c` to copy, `e` to edit, F2 to rename, and `r` to remove a scheme. See [Color schemes](palettes.md).

### The Flow tab

A **route** connects displays and input devices to a display group. The group chooses the look. Read each row from left to right to see where the terminal appears and which devices control it.

- **CONFIGURATION** shows the routes in your draft.
- **NEW ROUTE** holds the route you are building. Dashed borders mark the parts you picked. A double border marks an empty place.
- **PARTS** lists displays, display groups, inputs, and looks. Press Space to add a part to the new route or take it out again. Press `a` to add the route to your draft.

The **Active terminal** row collects roaming input devices. These follow you when you switch between groups. **Nowhere** lists displays that stay off and input devices vtium ignores.

Press `c` to choose the policy for input devices that match no rule. Under **open**, they follow the active terminal. Under **closed**, vtium ignores them. Check that at least one keyboard can reach a visible terminal before you save. See [example configurations](heads.md).

Flow updates when you connect or disconnect a device. A disconnected device stays in your route, marked **not connected**. Press `d` to rescan. An amber border marks a connected device outside any route. A gray border marks an unavailable part. A check mark identifies a selection. You can set `NO_COLOR` to use the editor without color.

#### Making a part

Press Enter on an empty slot in **New route** to fill it. You can also create reusable parts under **Parts** with **Add display**, **Add display group**, **Add input**, or **Add look**.

| Selection | Choice | Description |
|---|---|---|
| `ADD A DISPLAY`: `Which displays should this route include?` | `All displays` | Every display, connected now or later |
| | `This display` | One display by its EDID, on any port |
| | `Connector` | Display on one connector, such as HDMI-A-1 |
| | `Hub port` | Display on one port of a DisplayPort hub |
| | `Graphics card` | Every display on one graphics card |
| `ADD A DISPLAY GROUP`: `Where should this route go?` | `New display group…` | Separate display group with its own consoles and look |
| | `Active terminal` | Terminal on screen, following you as you switch |
| | `Nowhere` | Displays off, inputs ignored |
| `ADD AN INPUT`: `Which input devices should this route include?` | `No input` | Display only, with no keyboard or mouse |
| | `All keyboards` | Every keyboard, connected now or later |
| | `All mice and touchpads` | Mice, touchpads and trackballs |
| | `All input devices` | Keyboards, pointers and every other kind of input |
| | `USB port` | Devices plugged into one USB port |
| | `This one device` | One device by its serial number, in any port |
| | `Model` | Every device of one make and model |
| | `Bluetooth device` | One paired Bluetooth device |
| | `Device name` | Devices that report a given name |
| | `Device type` | Touchscreens, tablets, joysticks and other kinds |
| | `udev property` | Devices with a given udev property (advanced) |
| `ADD A LOOK`: `Which look should the display group use?` | `default look` | What vtium.conf sets |
| | each look the draft holds | look |
| | `vt-console` and `builtin` | built-in look |

For a specific port, model, or device, choose from the connected hardware or select **Other…** to enter a value by hand. The list shows which devices each choice matches. A part created under **Parts** needs Space to join your route.

#### Building and adding a route

For a second monitor with a dedicated keyboard, select the display by its ID, create a display group, then select the keyboard by USB port. Choose a look for that group. You can also add just a display to a group, or route an input to **Active terminal**. Send an input or display to **Nowhere** to disable it.

Press `a` when the editor says the route is complete. If a name or device conflicts with another route, correct the highlighted problem and try again.

On one VT, each display belongs to one group. Adding the same input device to two groups makes the device roam. On different VTs, groups can share hardware. In this example, switching from VT 3 to VT 4 changes which terminal fills the same screens.

![Both desk on VT 3 and panel on VT 4 use all displays. The keyboard follows the active terminal.](figures/concepts-flow-two-vts.png)

#### A display group's card

Press Enter on a display group. Use Up and Down to move between settings, Left and Right to browse choices, and Enter to select one. You can rename the group, choose a look, set the number of consoles, and configure login and switching.

**Pixel density (DPI)** changes how large a point size appears on this group's displays. For example, 12 pt at 144 DPI gives a nominal size of 24 pixels. Enter a value from 20 to 1000, or clear the field to inherit the density. See [The sections of vtium.conf](head-file.md#reading-the-sections) for the order vtium uses.


**Login** inherits the system login command, normally `/bin/login -p`. Select **Other…** to enter an executable's full path or a variable such as `$SHELL`. vtium expands the variable when the console starts.

Enable **Switch on Enter** to jump to this group's VT by pressing Enter on a keyboard assigned to the group. This requires the open policy, a non-isolated group, and a specific VT from 1 to 12.

To change which VT or devices a route uses, revise the route. In **New route**, open the group's card to choose a VT or disconnect a part.

#### Revising a route

Press `e` to move a route from **Configuration** into **New route**. Change the parts and press `a` to put the route back. **Esc removes the route from the draft.** If you meant to leave the route unchanged, add it back with `a` instead.

#### Labels

In **Parts**, press Enter on a display or input device and edit **Label**. Your label appears above the system name. Clear the field to remove the label. The editor stores labels in the `[labels]` section.

#### Saving

From any tab, press Ctrl+S to review the whole draft. Check the changed lines, font sets, and active fonts. Press Esc to keep editing or Ctrl+S again to save. [How an install reaches the VTs](#how-an-install-reaches-the-vts) explains the trial and restart prompts.

The File menu holds the rest of the document's actions. Show changes lists what is not saved, Edit as text opens the configuration in your editor, and Revert to saved drops the changes after a question. History loads a snapshot that an earlier save replaced, as one change. New starts a configuration from what is saved or from vtium's defaults.

To quit, press `q`. If you have unsaved changes, choose what to do with them.

| Key | Result |
|---|---|
| `s` | Review and save, then quit |
| `q` | Discard unsaved changes and quit |
| Esc | Return to the editor |

To resume later with your changes and undo history intact, press Ctrl+C from the editor.

#### The keys

Esc closes what is open, such as a card or a list box. Esc on NEW ROUTE clears it, and when you were revising a route, the route leaves the configuration. `d` reads the connected displays and input devices again. [vtium-config's screens and keys](https://github.com/vtium/vtium-config/blob/main/docs/reference/vtium-config-keys.md) lists what each key does on each screen.

The mouse selects a box with a click and opens it with a second click.

### The Settings tab

Open a section with Enter and select a setting. Press Enter again to choose from a list or type a value. Enter accepts the change and Esc cancels it. **Changed settings** shows the old and new values side by side.

### The Help tab

Use Help to look up keys for a tab, menu actions, mouse controls, or command-line options. Press F1 on a highlighted item for help in context.

### Macros

Save a sequence of keystrokes in a `.vtmacro` text file to repeat a task. Put one step per line. This example opens Settings and searches for the font size.

```
# Find the font size among the settings.
Alt+S
Expect At settings
Type "?font-size"
Enter
Expect At any.filter
```

`Expect At` checks the [screen name](https://github.com/vtium/vtium-config/blob/main/docs/reference/vtium-config-keys.md). If the editor lands on a different screen, playback stops before sending the next key. Use `Type` to enter text, `Click` to select a label, `Sleep` to pause, and `Screenshot` to capture a screen.

Run `vtium config tui --macro FILE` to rehearse on a temporary copy of your draft. Save reports what would change. Press any key to stop playback. Use `--macro -` to read from standard input or `--macro-debug DIR` to record each screen. The command returns 0 on success, 1 for a failed or refused run, and 2 for a syntax error.

`--live` plays the macro on the real configuration and runs the real commands, Save through sudo included. The macro must also start with the line `Set Live`, so that a macro written for a test never runs live by accident. vtium-config logs each real command in the system journal before it runs it. `no-allow-macro-live` in `/etc/vtium/vtium.conf` turns live runs off for the whole machine. Each problem's `[f] Fix` is a macro too, which vtium-config plays on your open configuration.

## Edit and reload vtium.conf {#the-file}

vtium reads `/etc/vtium/vtium.conf`. If the file is missing, vtium uses its built-in configuration. The package includes a commented example at `/etc/vtium/vtium.conf.example`.

Put global settings first, one per line. Use `key=value` for a value, the key alone to enable a switch, or `no-` followed by the key to disable it. A `#` starts a comment except in a `#rrggbb` color. You can also start with a copy of `kmscon.conf`.

For example, these settings select a font, use a German keyboard layout, and turn off mouse support.

```
font-name=monoid
xkb-layout=de
dpms-timeout=300
bell
no-mouse
```

To configure individual displays, add `version = 1` above the first section.

- `[look NAME]` sets the font set, size, colors, and effects.
- `[display-group NAME]` creates a display group and selects its look.
- `[rules]` assigns displays and input devices to groups.

With no sections, every display mirrors the same terminal. See [The sections of vtium.conf](head-file.md) for the syntax and [display configurations](heads.md) for complete examples.

Every setting is also an option on vtium's command line, such as `--font-name=monoid` or `--no-mouse`. The command line wins over the settings at the top of the file. A look's or a display group's own section wins over both. When you run vtium by hand, `--configdir=DIR` tells it to use a directory other than `/etc/vtium`.

vtium reads the file only when root owns it. Neither the file's group nor other users may be able to write to the file, or to any directory above it. When a file fails this check, vtium refuses it:

- vtium reads none of the file.
- vtium runs its built-in configuration.
- Every display group shows `vtium.conf not used: running the built-in configuration.` with the next step, `To see why, run vtium check-config /etc/vtium/vtium.conf.`

`vtium check-config` names the file or directory that fails the check. It also gives the `chown` or `chmod` command that fixes it.

vtium reads the file and the font sets it names at startup and on reload. After a manual edit, run `vtium reload --vt 3` as root or as a user logged in on VT 3. The command prints that VT's response. Sending SIGHUP also reloads the file, as `systemctl reload vtium@tty3.service` does. See [How an install reaches the VTs](#how-an-install-reaches-the-vts) for what happens after Save.

A reload preserves your sessions, screens, and scrollback. Check the **Reload** column in the [configuration reference](config.md) to see when a particular change applies.

| Reload class | What to expect |
|---|---|
| In place | Fonts, colors, filters, pointers, key bindings, timeouts, and resource activations update immediately, even on hidden consoles. A program can override colors or fonts until it resets them or the session ends. |
| Next session | A new login picks up settings such as `login`, `term`, `backspace-delete`, `text-direction`, `cluster-width`, `blink`, and a smaller scrollback limit. |
| Head restarts | Changes to routing, labels, modes, console counts, or `mouse` restart the display groups. If another VT is visible, this happens when you switch back. |
| Restart | Changes to `vt`, `display-wait`, `font-helper`, `font-paths`, and `font-frits` wait for vtium to restart on that VT. |

Sessions stay with a display group of the same name. If you rename or remove a group, the old group keeps running until its last session ends. Lowering a console limit prevents new consoles above the limit without closing existing ones.

The reload report lists settings that still need a restart. For example, `systemctl restart vtium@tty3.service` restarts vtium on VT 3. A restart can preserve [running sessions](concepts/how-vtium-works.md#keeping-sessions-through-a-restart) but clears scrollback.

If you're upgrading from an older version, move settings from `heads.conf` or `seat0.seat.conf` into `vtium.conf`. vtium ignores those older files.

## Check a file

`vtium check-config` reads the configuration the way vtium does when it starts. It applies nothing, and prints each problem it finds. When you give it a file, it checks that file in place of the installed one. So you can check a file before you install it:

```
$ vtium check-config
$ vtium check-config ./vtium.conf
```

`vtium check-config` exits 0 when it finds no error or warning. It exits 6 when its only warnings are about missing fonts. A font is missing when a font set needs it and it is not installed, or when the installed font lacks a character that the font set checks for. vtium draws the font set without that font, so `vtium config install` installs such a file anyway. Any other error or warning makes `vtium check-config` exit 1. Both 1 and 6 are failures to a script that accepts only 0.

It also refuses a file that leaves nobody at the machine able to type. Such a file has no complete route. A complete route is two things together:

- a display that is connected, which the rules send to a display group, and
- a keyboard that is connected and reaches that display group, through an input rule or by roaming.

A keyboard that roams types into whichever display group is on screen. When the check refuses a file, the message says what is missing, such as `No connected display reaches a display group`.

Sometimes no display or no keyboard is connected, as in a container. `check-config` then judges the rules alone, and says so. `vtium check-config --no-devices FILE` asks for that reading on any machine. Use it for a file written for another machine, whose monitors and keyboards are not plugged in here. The configuration that vtium ships always passes the check.

## Change a setting from the command line {#change-it-with-vtium-config}

The [full-screen editor](#the-tui) and the commands both work on your draft. You can switch between them. For example, change a look in the editor, leave with Ctrl+C, and run `vtium config diff` to see what changed.

| To | In the editor | On the command line |
|---|---|---|
| Review changes | File › Show changes | `vtium config diff` |
| Install the draft | Ctrl+S, then Ctrl+S to confirm | `vtium config install` |
| Load an earlier version into the draft | File › History › Use this snapshot | `vtium config restore N` |

### The draft

The editor and the CLI start from a copy of the installed file, including comments. The draft takes the machine's hostname, with `-2`, `-3`, and so on to avoid overwriting an existing draft.

On a fresh install, the draft contains just a comment. Your first edit to a look, display group, or route adds `version = 1`, the `console` group, and the default rules.

| Default location | Contents |
|---|---|
| `~/.config/vtium/drafts/NAME.conf` | A complete configuration |
| `~/.config/vtium/drafts/NAME.batch`, `NAME.frits/`, `NAME.palettes/` | Pending changes to active resources, font sets, and color schemes |
| `~/.config/vtium/vtium-config.conf` | Personal preferences, including the current draft (`draft = NAME`) and number of snapshots (`history = N`, default 10) |
| `~/.config/vtium/library.conf` | Looks, display groups, and rules you can reuse in different drafts |
| `~/.config/vtium/installed/DRAFT-N.conf` | Previous versions of the installed configuration |
| `~/.local/state/vtium/bases/NAME.base` | The checksum used to detect changes to the installed file |
| `~/.local/state/vtium/drafts/` | Files prepared for [installation](#when-vtium-config-asks-for-sudo) |
| `~/.cache/vtium-config/fonts` | Cached font details so only new or changed files need scanning |

The editor follows `XDG_CONFIG_HOME`, `XDG_STATE_HOME`, and `XDG_CACHE_HOME` if you use custom locations.

You can leave the draft unfinished. A command that changes it reports problems and shows how the draft differs from the installed file.

```
draft north: 3 lines added, 1 removed · 1 problem
```

You'll see `same as installed` when the files match. If someone edits the installed file separately, you'll see `made before the installed file changed`. Check the difference with `vtium config diff` before you install.

### The commands

`vtium config --help` lists every command, and `vtium config --help COMMAND` explains one.

| Command | What it does |
|---|---|
| `vtium config flow [--json]` | shows connected devices, the rules that match them, and selectors you can use with `rule add` |
| `vtium config diff [--verbose]` | compares your draft with the installed files. Use `--verbose` to list individual font activations. |
| `vtium config get KEY` | prints a setting's value in the draft, or its default |
| `vtium config set KEY VALUE`, `set --unset KEY` | sets a setting at the top of the draft, or leaves it at its default. When `font-name` names an installed font, such as `'Cascadia Code NF'`, `set` also finds or makes a font set for the font and activates its files. |
| `vtium config rule add [--before N] 'KIND SELECTOR -> TARGET'` | adds a rule, such as `'input path:pci-0000:15:00.0-usb-0:3.3 -> desk'` |
| `vtium config rule set N ...`, `rule move N --before M`, `rule move N --last`, `rule rm N` | replaces rule N or changes its selector or target, moves it, or removes it |
| `vtium config display-group add NAME [--look L]`, `display-group set NAME ...`, `display-group rm NAME` | adds a display group, changes its keys or its name, or deletes it |
| `vtium config look add NAME [--frit F] [--size PT]`, `look set NAME ...`, `look rm NAME [--force]` | adds a look, changes its keys or its name, or deletes it. `--frit` takes an installed font's name too, as `set font-name` does. |
| `vtium config edit [--install]` | opens the draft in your editor, as `visudo` opens sudoers |
| `vtium config install [--overwrite] [--force]` | checks the draft and installs it as `/etc/vtium/vtium.conf` |
| `vtium config update` | brings into the draft a change that someone made to the installed vtium.conf |
| `vtium config revert` | throws away the draft's changes, its font set and color scheme changes among them, and copies the installed file back over it |
| `vtium config new` | empties the draft to the short comment, `version = 1` and one look, `[look default]`, so that it sets no setting |
| `vtium config history`, `restore [N] [--apply]`, `restore --default` | lists snapshots, restores one, or reinstates the defaults. See [restore options](#after-an-install). |
| `vtium config draft list`, `draft new [NAME]`, `draft switch NAME`, `draft rename NAME NEW`, `draft rm [NAME]` | lists the drafts, makes one, makes another the one you work on, renames one, or deletes one |
| `vtium config library ...` | copies looks, display groups and rules between the draft and the library |

Run `vtium config flow` to find rule numbers, starting at 1. Without `--before`, `rule add` puts a new rule before broader rules of the same kind (`display` or `input`).

- Individual matches (`edid`, `connector`, `connector-path`, `serial`, `path`, `bluetooth`, or `name`) go before group matches.
- Group matches (`class`, `id`, `card`, or `udev`) go before the first `*` rule.
- Otherwise, the new rule goes last.

Rename a group or look with `--name` on `display-group set` or `look set`. The editor updates references automatically.

Removing a group with `display-group rm` leaves its rules in place. Redirect or remove the rules listed in the report. To remove a look, first reassign the groups using it. Alternatively, `look rm NAME --force` switches those groups to the default look.

Each command that changes the draft also takes two options:

- `--dry-run` prints the change as a difference and what the check finds, and writes nothing.
- `--install` installs the draft after the change.

For example, to create a 14 pt look using an installed `monoid` set and assign it to `console`, run the following commands.

```
$ vtium config look add big --frit monoid --size 14
$ vtium config display-group set console --look big
$ vtium config diff
$ vtium config install
```

**Use your own editor.** `vtium config edit` opens a temporary copy in `$VISUAL`, then `$EDITOR` if unset, then `vi`. When you exit, the copy becomes the draft. Check the reported line numbers if something needs correcting. Use `--install` to install after editing.

**Move a draft to another machine.** This works even if the destination screen is too small for the full-screen editor.

1. Check the rules on the source machine with `vtium check-config --no-devices FILE`.
2. Copy `NAME.conf` from `~/.config/vtium/drafts/` to the same directory on the destination. Include `NAME.batch`, `NAME.frits/`, and `NAME.palettes/` if present. The folders hold new files and empty `.removed` markers for deletions.
3. Run `vtium config draft switch NAME` on the destination. Check the hardware with `vtium config flow` and the file paths with `vtium config diff --verbose`. Install any missing fonts.
4. Run `vtium config install` when you're ready.

The commands exit with a fixed status, so a script can tell the outcomes apart:

| Exit status | Meaning |
|---|---|
| 0 | success, including a draft edit with outstanding problems |
| 1 | the check stopped installation and left the draft intact |
| 2 | the command could not be used: an unknown option, a rule, display group or look that does not exist, or a value its key cannot take |
| 3 | the installed vtium.conf changed since the draft was made from it, and nothing is installed |
| 4 | sudo refused or is missing, and nothing is installed |
| 5 | file access failed or vtium could not start the configuration check |

For status 3, review the [changes on disk](change-the-configuration.md#a-hand-edit-while-a-draft-is-open). Use `vtium config update` to bring them into the draft, or `vtium config revert` to discard your edits. Use `vtium config install --overwrite` only if you intend to replace the other changes.

### After an install

Run `vtium config history` to list previous versions of `vtium.conf`, newest first. An alternate `--configdir DIR` has its own history. Use the same directory when you restore.

- `vtium config restore N` puts version N in your draft. Inspect the result with `vtium config diff`.
- `vtium config restore N --apply --dry-run` previews the change. Remove `--dry-run` to install. **This overwrites intervening hand edits and installs pending font, color scheme, and activation changes too.**
- `vtium config restore --default` creates a separate draft with the default settings. It asks before installing and leaves your other drafts alone. Add `--dry-run` to preview or `--yes` to confirm in a script.

The replaced file joins your history. Use `vtium config restore 1 --apply` to bring it back. See [Get a usable console back](get-a-usable-console-back.md).

## When vtium-config asks for sudo

Run the editor as yourself. You can change the draft without root access. Save needs permission to write to `/etc/vtium` and copy any fonts from your home folder. Some Flow previews need permission too.

While **sudo active** appears at the bottom, vtium-config can reuse your authorization. Click the indicator or choose **Actions › Forget sudo authorization** to clear it. If authorization expires, sudo can ask again the next time you need root access.

**Before installation**, the CLI checks for conflicting edits, then runs `vtium check-config`. Missing fonts alone produce warnings. For other problems, press `p` to inspect them, `e` to edit, or Enter to stop and keep the draft. Press `y` to accept the problems. Without an interactive terminal, the command stops with status 1 unless you explicitly pass `--force`.

**During installation**, vtium-config prepares the files and records the checksums of the versions it will replace. It runs `sudo /usr/bin/vtium-config apply DIR` on that bundle. The privileged process checks the files, permissions, and checksums again before writing. It installs system fonts before activating them and writes `vtium.conf` after the resources it references. You can find the previous version of a replaced file beside it with a `.bak` suffix.

**After installation**, vtium-config saves the previous configuration in your history and records the installed version as the new starting point for your draft. If sudo fails, retry `vtium config install`. Running `apply` by hand skips the history and draft updates.

The full-screen editor refuses to run as root. CLI commands run directly as root use root's own drafts, normally in `/root/.config/vtium/drafts/`.

## When changes take effect on each VT {#how-an-install-reaches-the-vts}

**On a vtium console**, Save may ask you to try the configuration before writing it. Switch to the VT shown on screen and press `k` during the countdown to accept it. If the trial ends without confirmation, the installed file stays as it was and your changes remain in the draft.

**In a desktop terminal or over SSH**, Save installs the files without a live trial. Running sessions keep their current configuration. The new settings take effect at the next login on each VT. To apply them sooner, [reload the configuration](#the-file).

When you save on the console or run `vtium config install`, vtium-config checks what each VT needs.

1. **Reload.** Each running vtium with a control socket reads the new files without losing sessions, screens, or scrollback. The report lists what changed and what needs a new session or a restart.
2. **Enable.** A group with `vt = 12` needs vtium on VT 12. If vtium is missing there, vtium-config tries to enable it. It uses [seat mode](install.md#direct-mode-and-seat-mode) if all enabled VTs use it, and direct mode otherwise. If a graphical session holds the VT, the install still stands. Free the VT and run the command shown in the report.
3. **Start or restart.** Read the list of affected VTs before agreeing. Starting vtium replaces a login prompt on that VT. If you decline, the report gives you the commands to run later.

The editor asks about restarts before sudo runs. After saving, press `o` on the results screen for the full report. If you activated fonts from your home folder, check how many vtium-config copied and activated.

On the command line, `vtium config install` asks about restarts after the reload. With no interactive terminal, or with another command's `--install` option, it prints the commands instead. An install to another directory with `--configdir` leaves the VTs alone.

## Edit the file as root

If you already have a configuration, edit `/etc/vtium/vtium.conf` with `sudoedit`. On a fresh install you can start from the packaged example. The `-n` option prevents overwriting an existing file.

```
# cp -n /etc/vtium/vtium.conf.example /etc/vtium/vtium.conf
# vtium check-config /etc/vtium/vtium.conf
```

[Reload the file](#the-file) when the checks pass. Use `vtium config update` to bring the changes into an older draft.

## Blank the screen from a script {#blanking-from-a-script}

`vtium blank --vt N` turns off the displays of the vtium on VT N at once. `vtium wake --vt N` turns them on again, as a key press does. Root and the user that vtium runs as may send these commands:

```
# vtium blank --vt 3
```

## Keep your own cursor style

A session starts with the cursor that vtium.conf sets: a block, which blinks while `blink` is on. A program can change the cursor's style, and many programs reset it when they exit. Programs such as vim send terminfo's `Se` capability as they exit, and vtium's terminfo entry makes `Se` return to the cursor vtium.conf sets. So after you quit vim, the cursor is the one the session started with.

To keep a style of your own, have your shell send it each time it shows a prompt. The sequence is `ESC [ N SP q`. N picks the style: 0 or 1 a blinking block, 2 a steady block, 3 a blinking underline, 4 a steady underline, 5 a blinking bar, 6 a steady bar. 7 returns to the cursor vtium.conf sets. A style you choose blinks or stays steady as its number says, whatever `blink` says.

For bash, this line in `~/.bashrc` asks for a blinking bar at each prompt:

```sh
PROMPT_COMMAND="printf '\e[5 q'; $PROMPT_COMMAND"
```

For zsh, these lines go in `~/.zshrc`:

```zsh
cursor_bar() { printf '\e[5 q' }
precmd_functions+=(cursor_bar)
```

For fish, these lines go in `~/.config/fish/config.fish`:

```fish
function cursor_bar --on-event fish_prompt
    printf '\e[5 q'
end
```

## Remove the login picture when you log in

A picture that `login-image` names stays on the screen after you log in, until it scrolls away or a screen clear removes it. To remove it as soon as you log in, add one line to the startup file that your login shell reads.

For bash, the line goes in `~/.bash_profile`, or in `~/.profile` when you have no `~/.bash_profile`. For zsh, the same line goes in `~/.zprofile`:

```sh
[ "$TERM_PROGRAM" = vtium ] && printf '\033_Ga=d,d=Z,z=-2147483648,q=2\033\\'
```

For fish, the line goes in `~/.config/fish/config.fish`:

```fish
status is-login; and test "$TERM_PROGRAM" = vtium; and printf '\033_Ga=d,d=Z,z=-2147483648,q=2\033\\\\'
```

fish's single quotes turn `\\` into one backslash, so the fish line doubles the last pair to send the same bytes.

The line sends a [kitty graphics](https://sw.kovidgoyal.net/kitty/graphics-protocol/) delete command. `a=d` deletes, and `d=Z` with `z=-2147483648` names every picture at that depth. The login picture always sits at -2147483648, the lowest depth there is, beneath every picture a program sends. The capital `Z` also frees the picture's memory at once. `q=2` asks vtium to send no answer, so nothing appears on the screen.

The line first checks that vtium is the terminal, since your startup file also runs when you log in on other terminals and other machines. vtium sets `TERM_PROGRAM=vtium` in every session, and its default login command, `/bin/login -p`, keeps it. When `reset-env` is off, the default command is `/bin/login` without `-p`, which keeps only `TERM`. Test `TERM` in that case instead:

```sh
[ "$TERM" = xterm-vtium ] && printf '\033_Ga=d,d=Z,z=-2147483648,q=2\033\\'
```

The line only deletes. No program can read the login picture's pixels or its file.
