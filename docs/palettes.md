# Color schemes

A color scheme defines the 16 basic terminal colors, the default foreground and background, and the cursor and selection colors. In `vtium.conf`, the setting is called `palette`.

A program that asks for color 1 gets the red defined by your scheme. A program that requests a specific RGB value supplies its own color. [Frame filters](looks.md) apply afterward to the entire image. For example, an amber tint affects both the scheme's red and the program's RGB color.

## Built-in palettes and palette files

Nine palettes are built into vtium, so they need no file: `legacy`, `nord`, `solarized`, `solarized-black`, `solarized-white`, `soft-black`, `base16-dark`, `base16-light` and `vga`. The name `custom` takes its colors from vtium.conf's `palette-*` keys. See the Colors section of [Configuration keys](config.md#colors) for those keys.

Every other color scheme is a palette file, `NAME.palette`, in one of two folders:

| Folder | What it holds |
|---|---|
| `/usr/share/vtium/palettes` | The color schemes vtium installs |
| `/etc/vtium/palettes` | Your own color schemes |

When both folders hold a file of the same name, vtium reads the one in `/etc/vtium/palettes`. A name has 1 to 64 of the characters `A-Z a-z 0-9 . _ + -`, so `Catppuccin Mocha` ships as `catppuccin-mocha`. A file may not take the name of a built-in palette or `custom`. vtium never reads such a file, and `vtium check-config` reports it.

A palette file must be active and pass the same [trust checks](https://github.com/vtium/vtium/issues/438) as a font.

- Root owns the file and every folder above it.
- Neither its group nor other users can write the file or a folder above it.
- Neither the file nor a folder above it is a symbolic link.
- The file sits on a filesystem that stays mounted, not on a removable disk, a network share or a FUSE filesystem.

vtium-config activates a new scheme when you create it. To activate one by hand, add its absolute path to `/etc/vtium/batch.conf`, one path per line. vtium also reads lists from `/usr/share/vtium/batch.d` and `/etc/vtium/batch.d`. Without `batch.conf`, the default list includes all packaged schemes. See [Active resources](fonts.md#active-fonts).

Run `vtium check-config` if a scheme appears to be missing. The checker explains which trust or activation check failed.

A palette file holds at most 16 KiB, and a file that sets all 256 colors takes under 7 KiB.

## Choose a color scheme

The top-level `palette` sets the default for all display groups. A `[look NAME]` section can override it for groups that use that look. The built-in default is `legacy`.

```ini
# /etc/vtium/vtium.conf
palette = solarized
version = 1

[look evening]
font-size = 14
palette = catppuccin-mocha
vtlook = amber
```

Groups that use `evening` start with Catppuccin Mocha and apply an amber tint. All other groups use Solarized.

To change the scheme from a shell, run `vtium-config look set evening --palette catppuccin-mocha`.

## Make and manage color schemes in vtium-config

Open **Looks** in `vtium config tui` and select a color scheme to preview it. Press Enter to see where the scheme comes from, whether it's active and trusted, and which looks use it.

| Key | What it does |
|---|---|
| `n` | Create a scheme using the colors of `legacy`. |
| `c` | Copy any readable scheme under a new name. |
| `e` | Edit a scheme. For a built-in or packaged scheme, name a copy first. |
| F2 | Rename your scheme and update references in `vtium.conf`. |
| `r` | Mark your scheme for removal. Review which looks use it before confirming. Press `r` again to cancel removal. |
| Space | Activate or deactivate a palette file. Deactivation asks for confirmation if a look uses the scheme. Built-in schemes are always active. |

Move between swatches with the arrow keys. Enter lets you choose a named color or type a value. For the cursor and selection, **Not set** uses inverted cell colors. To enter a color directly, press `#` and type six hexadecimal digits, for example `1e90ff` for blue.

Each color change is one undo step. Ctrl+Z reverses the last change. The editor rewrites the palette file and preserves its leading comments.

Press Ctrl+S to review the draft and again to save. Save validates the scheme, installs `/etc/vtium/palettes/NAME.palette`, and adds its path to `/etc/vtium/batch.conf`. In a look, the color picker offers the inherited scheme first, then the built-in schemes and active files.

If you edit files by hand, [check your changes](change-the-configuration.md) with `vtium check-config` before restarting vtium.

## When vtium reads a color scheme

vtium reads `vtium.conf` and the palette files at startup. It also rereads the list of active resources at the end of each session, so activation changes take effect at the next login. See [Configuration files](configure.md#the-file).

If a look's scheme is missing or invalid, vtium uses the top-level scheme. If that also fails, it uses `legacy`. Check the log or run `vtium check-config` for the filename, line, and reason.

## A color scheme for each display

Create a display group for each monitor, then assign a different look to each group. This example uses a light scheme on the left and a dark one on the right.

```ini
# /etc/vtium/vtium.conf
version = 1
policy = open

[look day]
palette = sunny

[look night]
palette = tokyo-night

[display-group left]
look = day

[display-group right]
look = night

[rules]
display edid:AAA:0x0001:LEFT000001 -> left
display edid:BBB:0x0002:RIGHT00001 -> right
display * -> left
input class:keyboard -> roaming
input class:mouse -> roaming
input * -> ignore
```

Run `vtium config flow` to find your monitors' `edid:` values. The keyboard and mouse follow the active display group. Press Ctrl+Super+Up or Ctrl+Super+Down to switch groups. To dedicate a keyboard to each monitor, see [Display and input setups](heads.md).

## Programs that change the colors

Applications can change colors within their console using [escape sequences](sequences/index.md).

| Sequence | Effect |
|---|---|
| OSC 4 | Change one of the 256 indexed colors. |
| OSC 10, 11, 12 | Change the foreground, background, or cursor color. |
| OSC 13, 14 | Change the mouse pointer colors. |
| OSC 17, 19 | Change the selection colors. |
| OSC 104, 110–114, 117, 119 | Reset the corresponding colors to the scheme defaults. |
| OSC 21 | Use kitty's color protocol. |

vtium supports xterm and kitty color stacks for saving and restoring colors. Both RIS (full reset) and DECSTR (soft reset) restore the color scheme. vtium ignores the Tektronix colors OSC 15, 16, and 18.

## The file format

vtium reads Ghostty's theme format as it is, so a color scheme written for Ghostty works unchanged. Each setting is a `key = value` line. A line that starts with `#` is a comment, and blank lines are allowed.

```ini
# /etc/vtium/palettes/example.palette
background = #20242a
foreground = #dcdcd0
cursor-color = #e0a040
selection-background = #3a4250
selection-foreground = cell-foreground
palette = 0=#20242a
palette = 1=#d05050
palette = 2=#70b070
palette = 4=SteelBlue
```

vtium reads these keys:

| Key | Value | What it sets |
|---|---|---|
| `palette` | `N=COLOR`, with N from 0 to 255. You can write N in binary, octal or hexadecimal after `0b`, `0o` or `0x`. | Color N. A color the file leaves unset keeps its value in `legacy`. So colors 16 to 255 stay the standard 256-color cube and gray ramp unless the file sets them. |
| `foreground`, `background` | `COLOR` | The default text and background colors. |
| `cursor-color` | `COLOR` | The cursor's color. |
| `selection-background`, `selection-foreground` | `COLOR` | The colors of selected text. |

A `COLOR` is `#rrggbb`, `rrggbb`, or an X11 color name such as `DarkSlateGray`. In the last three keys, `cell-foreground` and `cell-background` leave the color unset. vtium then draws the cursor or the selection by inverting the cell, as it does when the color scheme sets no cursor or selection color.

When a key appears twice, the later line wins. vtium ignores every other key, such as a font or a cursor style, and `vtium check-config` lists each one as a note. vtium never follows a `config-file` or `theme` line, so a color scheme sets colors and nothing else.

These are errors: a line that is not `key = value`, a color vtium cannot read, a color number past 255, and a file over 16 KiB. Any error makes the whole file count as missing.

## The color schemes vtium installs

The following schemes ship in `/usr/share/vtium/palettes`. Each file's opening comments credit its source and author and identify the license. The package includes the license texts.

| Color scheme | Names | Source | License |
|---|---|---|---|
| Dracula | `dracula` | [dracula/ghostty](https://github.com/dracula/ghostty) | MIT |
| Catppuccin | `catppuccin-latte`, `catppuccin-frappe`, `catppuccin-macchiato`, `catppuccin-mocha` | [catppuccin/ghostty](https://github.com/catppuccin/ghostty) | MIT |
| Tokyo Night | `tokyo-night`, `tokyo-night-storm`, `tokyo-night-moon`, `tokyo-night-day` | [folke/tokyonight.nvim](https://github.com/folke/tokyonight.nvim) | Apache-2.0 |
| Gruvbox | `gruvbox-dark`, `gruvbox-light` | [gruvbox-community/gruvbox](https://github.com/gruvbox-community/gruvbox) | MIT |
| Kiln | `kiln` | vtium's own: a warm near-black background, saturated accents and a light warm foreground | vtium's license |
| Sunny | `sunny` | vtium's own: black text on a white background, like the white consoles of 1990s Unix workstations | vtium's license |
| Ink | `ink` | vtium's own: black and red on white, for a display of three inks such as a three-color e-paper panel | vtium's license |

Ink holds only black, red and white, so a panel that shows those three inks displays every one of its colors. Red, yellow and magenta print in red ink, and the other colors in black, so text a program colors stays readable on white. Colors 7 and 15 are the white of the paper, so text in those colors shows only on a colored background.

Nord and Solarized are built-in palettes, so they need no file. To use a color scheme vtium does not install, copy its Ghostty theme file to `/etc/vtium/palettes/NAME.palette` as root, and add that path to `/etc/vtium/batch.conf`. In vtium-config, Space on the scheme in the Looks tab activates it.
