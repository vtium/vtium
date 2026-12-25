# What vtium does

vtium runs a terminal on a Linux virtual terminal (VT). You can switch between a desktop and a console, mirror a shell on several displays, or give each user a separate keyboard and monitor. See [How vtium works](concepts/index.md) and [Why vtium](why-vtium.md).

## Status

The documentation follows `main`, which may be ahead of [the latest release](https://github.com/vtium/vtium/releases). Run `vtium --version` to check which optional features your build includes.

Two limitations matter when setting up input devices.

- An input method for composing Chinese, Japanese, or Korean text. See [the input method issue](https://github.com/vtium/vtium/issues/45).
- `vtium identify` labels connected displays. [Identifying a keyboard by pressing a key](https://github.com/vtium/vtium/issues/367) is still in development.

See the [project roadmap](https://github.com/vtium/vtium/issues/47) for other planned work.

## Displays

vtium detects displays as you connect and disconnect them, including replacements on the same connector. It supports four orientations and can turn screens off after a period of inactivity. If the graphics driver refuses a mode, vtium keeps the current mode and avoids repeated retries. A refresh rate change adjusts frame timing.

| Renderer | Availability |
|---|---|
| CPU | Every build. Uses DRM dumb buffers or the older Linux framebuffer interface (fbdev). Supports monochrome panels and 16, 24, or 32 bits per pixel on fbdev. |
| GPU | Builds with `gpu` and hardware acceleration enabled. Uses OpenGL ES 3.0 with Mesa's EGL and GBM. Renders very large displays in tiles when they exceed the maximum texture size. |

The Arch packages enable `hwaccel` by default. If GPU setup fails for a display group, vtium renders that group on the CPU. See [Check the renderer](home/where-it-runs.md#the-gpu-path), [Configuration keys](config.md), and the [display backend](https://github.com/vtium/vtium/blob/main/crates/vtium-platform/README.md).

## Sharing the display

Each vtium instance runs on one VT. A Wayland compositor, X server, standard login prompt, or another vtium instance can run on a different VT. Only one program at a time can control a graphics card's display modes. Linux calls that program the [DRM master](https://docs.kernel.org/gpu/drm-uapi.html).

- **Switching away.** vtium blanks its buffers, waits up to a second for the pending frame, hides the cursor and overlays, and releases the card.
- **Switching back.** vtium reclaims the card and configures the displays. If the previous program still holds the card, vtium retries every 50 ms for two seconds, then once a second. Input or a device change triggers an immediate retry.

On cards that support atomic modesetting, vtium tells the [kernel](https://docs.kernel.org/gpu/drm-kms.html) which parts of the frame changed using `FB_DAMAGE_CLIPS`. It also switches off displays disabled by your rules. Older drivers use full frames and may leave the previous image visible on disabled outputs. See [Switching VTs](concepts/start-up.md#switching-vts).

### Graphical applications

A video player or kiosk can take control of a display without switching VTs. Only the visible console can request this with `OSC setBackground ST`. The corresponding `OSC setForeground ST` or the end of the session returns control. Programs that request focus reports receive focus-out and focus-in events as control changes.

To disable this handoff, set `no-allow-display-ops`. vtium ignores the request when seatd or logind manages its devices.

### Startup and login

On systemd, `vtium@.service` replaces the usual login prompt on each enabled VT. If vtium fails, `vtium-getty@.service` normally restores that prompt. The fallback stays off under the closed policy or if it would stop another program, such as a display manager.

The [Arch package](install.md#what-the-install-does-to-your-vts) enables every free VT. A source install with `make install` only installs files. Use `sudo vtium console enable N` for one VT, or `sudo vtium console enable --all` for every free VT. The latter also lets logind start vtium when you switch to an unused VT from 1 to 6.

In direct mode, vtium opens devices itself or obtains them from [seatd](https://git.sr.ht/~kennylevinsen/seatd/blob/master/README.md) when built with `libseat`. In seat mode, logind manages them through libseat. Seat mode requires both `libseat` and `logind`. See [Direct mode and seat mode](install.md#direct-mode-and-seat-mode).

Other init systems can start `vtium --vt=ttyN --no-switchvt` in place of a getty. The VM tests cover sysvinit on Debian 13, with and without udev. OpenRC, runit, s6, BusyBox init, and elogind remain untested. See [systemd, logind, and PID 1](systemd.md) for setup instructions and power-key limitations.

<a id="heads-a-terminal-per-display"></a>

## Display groups and sessions

A **display group** shows one terminal on one or more displays. Each group has its own grid, look, and consoles. Each console has its own login, screen, and scrollback. The group shows one console at a time.

By default, all screens mirror one terminal sized for the smallest display. To separate them, open **Flow** in `vtium config tui`. Use `vtium identify` to label the physical screens. You can assign different looks to groups or adjust the DPI of one group without changing a shared look.

vtium checks each device against the rules in order and uses the first match. A rule can match a connector, monitor identity (EDID), DisplayPort hub port, USB port, or device name.

| Policy | Keyboard without a matching rule | Default for each group |
|---|---|---|
| `open` | Types into the active group | Accepts roaming keyboards |
| `closed` | Ignored | Isolated from roaming keyboards and VT switching |

A dot in the corner shows which group is active. The `osd` setting controls [status and notices](concepts/osd-and-notices.md). See [Device policies](concepts/heads.md#two-policies-open-and-closed) before configuring a kiosk or shared machine.

Run `vtium check-config FILE` to check a draft against connected devices. Review the notes even if the command succeeds. A keyboard with no route to a screen can leave you unable to log in. See [Display setups](heads.md) and the [vtium.conf file format](head-file.md).

## Input

vtium reads Linux input devices directly and uses libxkbcommon to translate key presses. Unless you set a layout, vtium checks `/etc/vconsole.conf` and `/etc/default/keyboard`. Builds with `logind` also query localed and follow layout changes.

Editors and shells can request the [kitty keyboard protocol](https://sw.kovidgoyal.net/kitty/keyboard-protocol/) to distinguish Ctrl+I from Tab, report key releases, or identify repeated keys. vtium also supports xterm's modifyOtherKeys. On non-Latin layouts, programs can use the corresponding US key position to recognize shortcuts such as Ctrl+C.

Select text with the mouse and paste with the middle button or Shift+Insert. Scripts can copy text with `vt copy`, from [vtium-tools](https://github.com/vtium/vtium-tools). Programs can write the selection with OSC 52 unless you disable `clipboard-write`. They cannot read it back.

Power shortcuts are unbound by default. See [Keys](keys.md) and [Power management](systemd.md) before binding one.

- The reboot key sends PID 1 the kernel's Ctrl+Alt+Del signal, so systemd or sysvinit stops the services before the restart. Where the kernel's `ctrl-alt-del` setting is not 0, vtium instead syncs the disks and restarts the machine at once, with no shutdown.
- The power-off key sends PID 1 `SIGRTMIN+4`. systemd and sysvinit take that signal as a clean power-off. When vtium starts, it warns if PID 1 neither catches nor blocks that signal.
- In a build with the `logind` feature, the suspend key asks logind to suspend the machine. In other builds, vtium writes `mem` to `/sys/power/state`. A suspend stops no service.

## Fonts

A look selects a **font set**. The set can combine bitmap and outline fonts, with different faces for regular, bold, italic, and bold italic text. It can also supply symbols, emoji, and characters from other writing systems. A custom set lives in `/etc/vtium/fonts/NAME.vtfrit`.

### Choosing and trying fonts

Open `vtium config tui` in a terminal at least 80 columns wide and 25 rows tall.

- In **Fonts**, press Enter on the first row to group fonts by family, writing system, or both in either order. Press Space to activate a family or style in the draft. Press `a` to add an active font to a role in a font set.
- Press `h` to hide a family without deactivating it. Reserved families stay visible. In a **Looks** font picker, Ctrl+A includes hidden families. Hiding takes effect immediately in your personal settings.
- In **Looks**, select a look and press `u` on a running vtium console. Press `k` in the banner to keep it for this session and assign it to the display group in your draft. Let the trial expire to revert. Ctrl+= and Ctrl+- zoom in and out.
- Save the draft to make a lasting change. Ctrl+Z undoes a draft change. Press Ctrl+S to review the draft and again to save. Save can request administrator access to install font files from your home directory.

From a shell, `vtium config preview` renders samples without changing your settings. Use `vtium config new-frit` to create a set and `vtium config look use NAME` to try a look on the console. See [Choose a font](fonts.md), [Configure vtium](configure.md), and [Active resources](concepts/resources.md).

### Rendering and fallback

The sandboxed `vtium-font-helper` reads active fonts and sends glyphs to vtium. The console checks the results and caches them in memory. Its built-in font, based on Unscii-8 and Terminus, also renders notices, the first frame, and missing characters where possible. A hollow box marks a character no available font can supply.

The helper supports PSF, raw console fonts, kbd font names, BDF, the kernel's VT font, and outline fonts by family or file. Color emoji formats include COLR version 0, CBDT, and sbix. The helper shapes text with HarfRust and rasterizes outlines with swash.

Programming ligatures such as `->` and `!=` span the original cells without changing the cursor position or the width reported to programs. Moving the cursor over a ligature reveals the individual characters. Set `font-ligatures = off` to disable ligatures. Bitmap fonts always show separate characters.

If a font crashes or stalls the helper, vtium excludes that font until restart and continues with the remaining fonts. After three recovery attempts, the built-in font takes over.

## Images

The Arch packages include the `images` feature by default. The minspec build omits it. See [Arch Linux](install.md#arch-linux) for build options. You can display PNG thumbnails with `vtium-gallery` or use an application that supports any of these protocols.

- **Sixel** encodes graphics in terminal output.
- **Kitty graphics** accepts pixels, files, temporary files, and shared memory. An image can appear at several positions, called placements. Placements can be relative to one another (`P`, `Q`, `H`, and `V`) or use Unicode placeholders (`U=1`). Animations compose frames on demand and suspend their timers while hidden.
- **iTerm2 inline images** use OSC 1337 with `File=` or a multipart transfer (`MultipartFile`, `FilePart`, and `FileEnd`). Animated GIFs use the same playback engine as kitty animations.

Each console has a memory limit for images. Placements follow the line containing their top row. The protocol determines how they scroll and when they disappear. You can also set `login-image` to a PNG or JPEG background or banner.

The image helper (`/usr/bin/vtium-image`) opens image files and decodes PNG, JPEG, GIF, and zlib data separately from the terminal. It runs as the session user. See [Helper permissions](home/security-and-system.md#helpers-in-a-sandbox).

When an image changes, vtium redraws only the cells it covers. Tier 3's `img-tmux-pane` screen measures this on a tmux grid of sixel panes, with one pane playing through mpv's sixel output. In that test, vtium redrew a mean of 58,101 pixels a frame. That is 83.1 percent of the 69,888 pixels of the playing pane, and 18.9 percent of the screen.

## ANSI art

You can [view ANSI art](ansi-art.md) with `vt art`, from [vtium-tools](https://github.com/vtium/vtium-tools). On a vtium console, each picture appears in the VGA or EGA font it was drawn for.

## The terminal

- vtium supports 24-bit color and the 256-color palette. Text styles include bold, italic, faint, strike, overline, blink, reverse, concealed, superscript, and subscript. Underlines can be single, double, curly, dotted, or dashed, with an independent color. They leave a small gap around descenders such as the tail of a lowercase g.
- Each look can use a [color scheme](palettes.md) built into vtium, installed with the package, or supplied by you. Builds with `filters` also support effects such as gamma adjustment, tint, color vision correction, and color maps. See [Looks and effects](concepts/looks.md).
- vtium supports DEC character sets and double-width and double-height lines (DECDWL and DECDHL). It renders box borders, blocks, Braille, sextants, and octants directly so they align across cells.
- The kitty text sizing protocol (OSC 66) scales existing glyphs. [Rasterizing outlines at the requested size](https://github.com/vtium/vtium/issues/60) is still in development.
- vtium measures Unicode text in grapheme clusters, including wide characters and emoji. Programs can reset mode 2027 to measure width by code point.
- Builds with `bidi` use the Unicode bidirectional algorithm to display mixed right-to-left and left-to-right text, including Arabic and Hebrew. vtium mirrors paired characters and joins Arabic letters. Cursor movement, selections, mouse reports, and arrow keys follow the visual order.
- It reports the mouse with modes 9, 1000, 1002 and 1003, in the SGR, urxvt and pixel encodings. It also reports focus, bracketed pastes, and in-band resizes (mode 2048). It holds frames back for synchronized output (mode 2026).
- It keeps OSC 8 links and OSC 133 prompt marks. vtium draws a dashed underline under the link beneath the pointer. While you hold Ctrl over a link, vtium shows the link's address on the bottom row. When the pointer is on the bottom row, vtium shows the address on the top row instead. Ctrl+click copies a link's address and never opens the link. Ctrl+Shift+O labels each link with letters, and typing a label copies that link's address. Ctrl+Shift+Up and Ctrl+Shift+Down move the view from prompt to prompt.
- Programs set, query and reset colors with OSC 4, 10, 11 and 12, with kitty's color protocol (OSC 21), and with xterm's and kitty's color stacks. They set the cursor's style with DECSCUSR, and the mouse pointer's shape with OSC 22. vtium carries out DEC's rectangular area operations, character protection, XTSAVE, and XTRESTORE. It answers XTGETTCAP, XTVERSION, and DECRQM.
- A reply to a query is built from vtium's own state. It never repeats bytes the program sent, so text a program prints cannot type into the program reading the replies.

Look up a mode in [Modes](modes.md) or check support for a specific [escape sequence](sequences/index.md). Both references are generated from the code.

## Scrollback and reflow

Set `sb-memory` to limit each console's scrollback in bytes. The default reserves space for the main and alternate screens from a 16 MiB budget. Smaller grids leave more room for scrollback.

At 170×48 cells or larger, the default is 5,373,952 bytes (about 5.1 MiB). Builds with image support reserve space for kitty placeholders, leaving 4,915,200 bytes (about 4.7 MiB). You can raise the limit with `sb-memory`. The combined allowance for all consoles stays within a quarter of the machine's memory.

When the width changes, vtium rewraps the main screen and its scrollback. It carries the cursor, the selection and the view along with the text.

## Small machines

The minspec build targets single-board computers with 512 MB of memory and CPU rendering. At 320×240 pixels, an 8×8 font gives you 40 columns and 30 rows. The font helper still supports outline fonts and color emoji. Use `make arm` to build for aarch64 and armv7.

Tier 3 measures minspec in a virtual machine guest with 1 vCPU and 512 MB of memory. The memory and install tree figures come from `make tier3-minimal` at commit `c107f9a`, run on 2026-11-01. The binary's size comes from `make tier3-minimal` at commit `e304e2dab`, run on 2026-11-21:

| Measure | Value |
|---|---|
| Console binary | 4,356,352 bytes. The current tier 3 limit is 4,521,984 bytes (4 MiB + 320 KiB). |
| Install tree, the font helper included | 7.63 MiB |
| Peak resident memory at 320×240, 8×8 cells | 5.81 MiB |
| Peak resident memory at 640×480, 8×16 cells | 7.77 MiB |
| Peak resident memory at 1366×768, 8×16 cells | 12.07 MiB |
