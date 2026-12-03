# What vtium does

This page lists what vtium renders and does, and what is still to come. [Concepts](concepts/index.md) explains how its parts fit together, and [Why vtium](why-vtium.md) explains why vtium suits the console of every kind of machine.

## Status

This page describes vtium's `main` branch, which may be ahead of [the latest release](https://github.com/vtium/vtium/releases). A checkout of `main` builds and runs everything on this page. These parts are not built yet, and each has an issue that tracks it:

- An input method for composing Chinese, Japanese, or Korean text. See [the input method issue](https://github.com/vtium/vtium/issues/45).
- Two parts of vtium-config, vtium's setup tool: identifying a device from a keypress on it, and trying a whole configuration on the console before installing it. See [the vtium-config issue](https://github.com/vtium/vtium/issues/367).
- Reading a changed vtium.conf without a restart, apart from the font keys that [The file](configure.md#the-file) names. See [the reload issue](https://github.com/vtium/vtium/issues/86).

The plan and its order are in [the tracker issue](https://github.com/vtium/vtium/issues/47).

## Displays

- vtium renders into DRM dumb buffers. A dumb buffer is a plain memory buffer that the display reads its picture from. vtium sets display modes with atomic modesetting where the graphics card offers it, and with the legacy calls where it does not. On fbdev, vtium renders at 32, 24 or 16 bits per pixel, or at 1 bit per pixel for monochrome panels.
- vtium follows displays as they are plugged in and out. It powers displays down after an idle time, and it renders in four orientations. When a monitor is swapped for another on a connector without a disconnect in between, vtium sets it up again as a new display. When a connector lists new modes, vtium chooses its mode again. When the card refuses a mode, the display keeps the mode it has and vtium holds the refused mode back. The display does not freeze, and vtium does not flood the card with retries. When only the refresh rate changes, vtium paces the display's frames to the new rate. See [crates/vtium-platform/README.md](https://github.com/vtium/vtium/blob/main/crates/vtium-platform/README.md) for details.
- The CPU renderer is the default build's renderer, and it works on every machine. In a build with the `gpu` feature, the GPU renderer renders each head whose `hwaccel` setting is on, through OpenGL ES 3.0 with Mesa's EGL and GBM. [The GPU path](home/where-it-runs.md#the-gpu-path) says which drivers it works with, and how to tell which renderer a display uses. `hwaccel` is off unless the build turns it on. The AUR's `vtium` and `vtium-git` packages turn it on, so a newly installed `vtium` renders on the GPU. A head whose GPU set-up fails renders on the CPU. See [Configuration keys](config.md) for the `hwaccel` key. A display larger than the GPU's largest texture renders on the GPU too, in tiles that each fit that texture. The GPU renderer produces the same pixels as the CPU renderer. Tier 2, vtium's pixel tests, renders each screen with both renderers, the GPU one under llvmpipe, a software GPU driver. Tier 2 requires the same bytes from both, except for images scaled with filtering.

## Sharing the display

vtium shares the graphics card with every other program that draws on the machine. vtium runs on one VT. The program on another VT may be a Wayland compositor, an X server, a getty, or another vtium. [Deployment and start-up](concepts/start-up.md#switching-vts) explains what happens when you switch between them.

Only one program at a time is the card's DRM master, which is the program allowed to set display modes. A program can drop master and take it again later ([kernel DRM documentation](https://docs.kernel.org/gpu/drm-uapi.html)). vtium hands the card over in the same way, whatever runs on the other VT:

- vtium takes control of its VT's switching from the kernel (`VT_PROCESS`). When the kernel asks to switch away, vtium does these things in order. It blanks its buffers. It waits for a frame still on its way to the display, for at most 1 second (`FLIP_WAIT_MS`). It hides its cursor and overlay planes where they show something. It drops DRM master. Only then does it let the kernel switch.
- When its VT comes back, vtium takes DRM master again and sets up every display. If the other program still holds master, vtium tries again every 50 ms, up to 40 times. After that, vtium tries again once a second for as long as its VT is shown. A key press, a pointer action or a hotplug also tries again at once. So a display with no keyboard, such as a kiosk's, lights up about a second after the other program lets go.
- Where the card offers atomic commits, vtium presents each frame with an atomic commit. The commit carries the frame's damage, the regions that changed, as `FB_DAMAGE_CLIPS`. The kernel calls this an "optional plane property to mark damaged regions" ([KMS documentation](https://docs.kernel.org/gpu/drm-kms.html)). Where the card does not offer atomic commits, vtium uses the legacy calls and presents whole frames. Where there is no DRM, it presents through fbdev.
- vtium.conf's rules can leave a display dark. vtium turns such a display off each time it sets the display modes, so a frame that another DRM master left on it goes dark. On a card with only the legacy calls, such a display still shows that frame.

A graphical program can also take the display without a VT switch, such as a video player or a kiosk application started from a console. The program sends `setBackground`, an OSC string that asks vtium to hand over the display. vtium then lets go of the graphics cards that drive that program's head. vtium accepts the string only from the console that its head is showing at that moment. The `setForeground` string from the same console takes the cards back, and so does the end of that console's session. If the program still holds a card when the hand-over ends, vtium keeps trying to wake the card. The head then lights up again soon after the program lets go. A program that turns on focus reporting gets a focus-out when its head stops drawing, and a focus-in when the head draws again. The `allow-display-ops` setting turns the hand-over off. See [Configuration keys](config.md) for details. When a seat manager, seatd or logind, gives vtium its devices, vtium ignores `setBackground`.

With systemd, vtium runs on a VT in a getty's place, and `pam_systemd` registers the login with logind. If vtium fails, a fallback unit starts a getty. The fallback unit starts no getty when vtium.conf's policy is closed, or when starting the getty would stop another program, such as a display manager.

The package and `make install` both install the unit as `vtium@.service`, with its fallback `vtium-getty@.service`. The package's install script then gives vtium every free VT, as [What the install does to your VTs](install.md#what-the-install-does-to-your-vts) explains. `make install` only stages files, so it gives vtium no VT. `vtium console enable N` gives vtium VT N, and `vtium console enable --all` gives it every free VT. systemd then starts vtium on those VTs at boot, where it would otherwise start a getty. After `enable --all`, logind also starts vtium when you switch to a VT from 1 to 6 where nothing runs. `make install-tree` makes the install tree that tier 3, vtium's virtual machine tests, installs in its guest. That tree installs the same two units. Tier 3 gives vtium the guest's VTs with `vtium console enable --all`, as a user does.

Without systemd, another init system runs `vtium --vt=ttyN --no-switchvt` where it ran a getty: from an inittab line, a script, or a supervisor. A person can also start vtium by hand. Where elogind runs, it registers the login in logind's place. Of the other init systems, only sysvinit is tested, and OpenRC, runit, s6, and busybox init are not. elogind is not tested either. busybox init does not catch `SIGRTMIN+4`, so under busybox init the power-off key does not power the machine off.

Tier 3 boots vtium under sysvinit on Debian 13, with no logind, from an inittab line. It boots vtium once with the udev daemon running (`sysvinit-640x480`) and once with it stopped (`sysvinit-no-udev`). There, vtium's reboot and power-off keys go through sysvinit. The screens vtium renders there match vtium's own goldens to the pixel. A golden is a saved expected result, and the maintainer has reviewed these goldens. [systemd.md](systemd.md) lists each place vtium touches systemd, logind or PID 1, and what it does without them.

vtium runs on a VT in one of two modes. In direct mode, vtium opens the VT, the graphics cards, and the input devices itself. Where seatd runs, a vtium built with the `libseat` feature gets them from seatd instead. In seat mode, vtium gets them from logind through libseat. libseat is the seat management library "allowing applications to use whatever seat management is available" ([seatd's README](https://git.sr.ht/~kennylevinsen/seatd/blob/master/README.md)). Seat mode needs a vtium built with both `libseat` and `logind`, and `vtium console enable --seat N` moves VT N to it. In both modes, the vtium process runs as root, so that it can start `/bin/login`. [Direct mode and seat mode](install.md#direct-mode-and-seat-mode) explains how to choose.

## Heads: a terminal per display

One vtium process runs on one VT and drives every display it finds. A head is a terminal for one or more displays, with its own grid, its own font and its own consoles. A console is one session, with its own login, screen and scrollback. A head shows one of its consoles at a time.

With no configuration, vtium runs one head across every display, with its grid sized for the smallest display. vtium's configuration file is `/etc/vtium/vtium.conf`. Below its settings, sections of the file declare the heads, the look each head renders with, and an ordered list of rules. A look is a head's font set and its font settings.

vtium checks each display, keyboard and pointer against the rules from the top, as a firewall checks a packet against its rules. The first rule that matches decides what happens to the device. The rule can put the device in a head. It can make the device roam, which means it types into whichever head is active. It can make vtium ignore the device, or switch it off. A rule names a device by its port, by the monitor that its EDID names, by its DisplayPort multi-stream hub port, or by its name. The EDID is the identity data that a monitor reports.

The file's policy, `open` or `closed`, decides what vtium does with any device the rules do not mention. Under `policy = closed`, vtium ignores any input device that no rule names. It also isolates every head unless the file says otherwise. An isolated head keeps its keyboards to itself: their VT-switch keys reach its session as plain keys, and no roaming keyboard types into it. The closed policy is the setup a kiosk needs. Under `policy = open`, a keyboard that no rule names types into the active head, and vtium guards against locking every keyboard out. [Heads](concepts/heads.md#two-policies-open-and-closed) explains the two policies.

vtium shows which head is active in a small on-screen display at the top of each head. It tells you about a problem, such as an error in vtium.conf, in a notice. The `osd` setting chooses how much of this vtium draws, down to `silent`, which hides even the notices. See [The on-screen display and notices](concepts/osd-and-notices.md) for details.

`vtium check-config FILE` checks a vtium.conf before you install it. It uses the same parser and rules that vtium uses when it starts. It refuses a file that leaves no keyboard able to reach a display. [heads.md](heads.md) gives the sections for each setup. The setups are the default, two heads with their own keyboards, a kiosk, a kiosk with an operator's head, one person at each head, and everything off. [head-file.md](head-file.md) is the reference for the sections.

## Input

vtium reads keyboards and pointers directly from their devices. It uses libxkbcommon for the keymap. Where vtium.conf sets no layout, vtium takes the system's layout from `/etc/vconsole.conf` or `/etc/default/keyboard`. A build with the `logind` feature then asks localed, and follows localed when the layout changes.

A program can ask for the [kitty keyboard protocol](https://sw.kovidgoyal.net/kitty/keyboard-protocol/), which editors such as Neovim and Helix and shells such as fish use. Under it, the program can tell every key and modifier apart, Escape from the start of an escape sequence and Ctrl+I from Tab among them. It can also ask for a key's repeats and releases, for every key as an escape code, and for the text a key types. A program can ask for xterm's modifyOtherKeys instead. On a non-Latin layout it gets each key's place on the US layout too, so a shortcut such as Ctrl+C works there.

You select text with the pointer. The middle button and Shift+Insert paste it. A program can copy text into the same selection with OSC 52. `vtium-clipboard`, also installed as `vticlip`, copies text from a script or a pipe into the selection the same way. A program cannot read the selection back.

You can bind keys to reboot, power off or suspend the machine. See [systemd.md](systemd.md) for details.

- The reboot key sends PID 1 the kernel's Ctrl+Alt+Del signal, so systemd or sysvinit stops the services before the restart. Where the kernel's `ctrl-alt-del` setting is not 0, vtium instead syncs the disks and restarts the machine at once, with no shutdown.
- The power-off key sends PID 1 `SIGRTMIN+4`. systemd and sysvinit take that signal as a clean power-off. When vtium starts, it warns if PID 1 neither catches nor blocks that signal.
- In a build with the `logind` feature, the suspend key asks logind to suspend the machine. In other builds, vtium writes `mem` to `/sys/power/state`. A suspend stops no service.

## Fonts

vtium's main process never parses a font file. A frit is a font set file, `/etc/vtium/fonts/NAME.vtfrit`. It lists a font's sources in order, and each later source fills in the characters that the earlier ones lack. A helper program, `vtium-font-helper`, reads the sources and rasterizes them while vtium runs. It sends vtium ready-to-draw glyphs, the drawn shapes of the characters, at vtium's character cell size. vtium checks each answer from the helper, and keeps the glyphs in memory until the next boot.

- When vtium runs as root, the helper runs as `nobody`. When one font makes the helper crash or hang, vtium leaves that font out until vtium restarts, and the font set's other fonts go on drawing. The helper gets 3 chances a boot to recover from failures, and after that the built-in fonts draw the whole font set. Until the helper is back, vtium draws with its built-in fonts.
- The helper reads PSF and raw console fonts, kbd font names, BDF fonts, and the kernel's own VT font. It also reads outline fonts, by family or by file, including color emoji (COLR version 0, CBDT, and sbix). It rasterizes outlines with swash. It shapes each grapheme cluster, a character as a reader sees it, with HarfRust.
- vtium draws a programming font's ligatures, such as `->` and `!=`, across the cells of their characters, unless `font-ligatures` is `off`. Each character keeps its own cell, so the cursor and what programs count do not change. A ligature splits into its characters while the cursor is on one of them. Bitmap fonts show no ligatures.
- One small font is built into the vtium binary, cut from Unscii-8 and Terminus. It draws vtium's own notices and on-screen display, the first frame, and every character of its list that a frit lacks. Every other character that no font holds draws as a hollow box.
- vtium renders only the fonts that root has activated in `/etc/vtium/batch.conf`, and only from root-owned files on a filesystem that stays mounted. A fresh install activates the fonts vtium ships and the console font. See [Active resources and the trust rule](concepts/resources.md) for details.
- `vtium config use-frit` switches the running console's font through OSC 50. Ctrl+= and Ctrl+- zoom the font. A switch or a zoom lasts until the session ends. Then vtium returns the head to the font and size that vtium.conf names.
- `vtium config tui`, run at a terminal, opens vtium-config's full-screen tool. The tool opens on its Flow tab, which draws the configuration as paths, from the displays through each terminal to the keyboards and mice. The tab places the devices that are plugged in now. The tool treats the configuration as one document: every change goes into a draft of your own, Ctrl+Z undoes it, and only Save writes `/etc/vtium/vtium.conf`. Save runs one `sudo vtium-config apply DIR`, the only step that runs as root. For scripts, the `vtium config` commands make the same changes, with fixed exit statuses. The tool needs a terminal of at least 80 by 25 cells.
- The tool's Fonts tab lists the font files on this machine, with what each covers and the sizes it supplies, and sets which of them vtium may use. Its Looks tab lists the looks and the font sets. In a vtium console, `u` in the Looks tab applies the highlighted look to the live console through OSC 50 and asks whether to keep it. So you judge each look on the real console before you save it.
- `vtium config new-frit` makes a frit of the fonts you name, in the order you name them. Run with no fonts at a terminal, it opens the same tool at the Looks tab's form for a new font set. `vtium config preview` draws a sample of each font you name, as the helper would draw it, and writes nothing. [configure.md](configure.md) walks through the draft and the Flow tab, and [fonts.md](fonts.md) walks through the fonts.

## Images

vtium shows images in a build with the `images` feature. The default build, minspec, leaves that feature out. The `vtium` and `vtium-git` packages build it unless `VTIUM_FEATURES` names other features. See [Arch Linux](install.md#arch-linux) for details. A build with images handles four kinds of image. It also ships `vtium-gallery`, a tool that shows PNG images as a grid of thumbnails:

- **Sixel.**
- **The kitty graphics protocol.** A program sends the pixels directly, or names a file, a temporary file or a shared-memory object that holds them. A placement, one showing of an image on the screen, can sit relative to another placement (the `P`, `Q`, `H` and `V` keys). A program can also show a virtual placement by writing Unicode placeholder cells (`U=1`).
- **Kitty animation.** A store keeps each frame as the program sent it. It composes the pixels only when they are needed, within its own allowance for frames. The vtium binary's animation clock plays the frames. The clock sets no timer while nothing plays, or while the console is hidden.
- **iTerm2's inline images** (OSC 1337 `File=`, and the `MultipartFile`, `FilePart` and `FileEnd` form for a transfer in parts). An animated GIF sent this way plays through kitty animation.

vtium keeps each console's images and their placements in one store, which has a limit on its memory. It draws them with the CPU compositor. A placement is anchored to the line that holds its top row, so it moves with the text. Each protocol's own rules decide what erases a placement and how it scrolls. The `login-image` key shows a PNG or JPEG picture at each login prompt, as a background beneath the text or as a banner.

vtium's main process never opens a file that a program names. It never decodes PNG, JPEG, GIF or zlib data itself. A separate program, the image helper (`/usr/bin/vtium-image`), does both. The image helper runs as the session's user, never as root. A seccomp filter and a landlock domain limit what it can do.

When an image changes, vtium redraws only the cells it covers. Tier 3's `img-tmux-pane` screen measures this on a tmux grid of sixel panes, with one pane playing through mpv's sixel output. In that test, vtium redrew a mean of 58,101 pixels a frame. That is 83.1 percent of the 69,888 pixels of the playing pane, and 18.9 percent of the screen.

## The terminal

- vtium renders 24-bit color and the 256-color palette. It renders bold, italic, faint, strike, overline, blink, reverse and concealed text, and superscripts and subscripts. It renders underline in five styles (single, double, curly, dotted, dashed), each in a color of its own. An underline leaves a small gap where a descender, such as the tail of g, crosses it.
- Each look takes a color scheme: one of the nine built into vtium, one of the 13 that vtium installs, or a palette file of your own. A build with the `filters` feature also applies a look's vtlook, which changes the finished picture with filters such as gamma, a tint, a color-blind correction or a color map. See [Looks and effects](concepts/looks.md) for details.
- It draws double-width and double-height lines (DECDWL and DECDHL). It draws box drawing, blocks, Braille, sextants and octants itself, so they fill each cell exactly. It supports the DEC character sets, DEC special graphics among them.
- It interprets kitty's text sizing protocol (OSC 66), and draws each sized run from the font's glyphs scaled up. An outline font does not draw a run at its true size yet. See [the text sizing issue](https://github.com/vtium/vtium/issues/60).
- It splits Unicode text into extended grapheme clusters, the characters as a reader sees them. It draws wide characters and emoji presentation. When a program resets mode 2027, vtium measures text width with the codepoint-width method instead.
- A vtium built with the `bidi` feature lays out right-to-left text, such as Arabic and Hebrew. It shows the text in the order that the Unicode bidirectional algorithm gives. It draws mirrored characters as their counterparts, and it joins Arabic letters. The cursor, the selection, mouse reports and the arrow keys all move in that same order.
- It reports the mouse with modes 9, 1000, 1002 and 1003, in the SGR, urxvt and pixel encodings. It also reports focus, bracketed pastes, and in-band resizes (mode 2048). It holds frames back for synchronized output (mode 2026).
- It keeps OSC 8 links and OSC 133 prompt marks. vtium draws a dashed underline under the link beneath the pointer. While you hold Ctrl over a link, vtium shows the link's address on the bottom row. When the pointer is on the bottom row, vtium shows the address on the top row instead. Ctrl+click copies a link's address and never opens the link. Ctrl+Shift+O labels each link with letters, and typing a label copies that link's address. Ctrl+Shift+Up and Ctrl+Shift+Down move the view from prompt to prompt.
- Programs set, query and reset colors with OSC 4, 10, 11 and 12, with kitty's color protocol (OSC 21), and with xterm's and kitty's color stacks. They set the cursor's style with DECSCUSR, and the mouse pointer's shape with OSC 22. vtium carries out DEC's rectangular area operations, character protection, XTSAVE, and XTRESTORE. It answers XTGETTCAP, XTVERSION, and DECRQM.
- A reply to a query is built from vtium's own state. It never repeats bytes the program sent, so text a program prints cannot type into the program reading the replies.

[modes.md](modes.md) lists each mode vtium recognizes, with its test. [The index of sequences](sequences/index.md) says whether vtium supports each escape sequence, and links a reference page for each. Both are generated from the code.

## Scrollback and reflow

Each console's scrollback has a limit in bytes, which the `sb-memory` key sets. By default, the limit keeps the minspec build's screens and scrollback within a peak of 16 MiB. The default limit is what remains of that peak once the console's two screens, the main screen and the alternate screen, are counted. A small display has small screens, so more is left for scrollback. A grid of 170 by 48 leaves 5,373,952 bytes (about 5.1 MiB). In a build with images, it leaves 4,915,200 bytes (about 4.7 MiB), because that build counts room in each row for kitty's placeholder cells. A console larger than 170 by 48 characters gets that same default. On a machine that can spare more memory, `sb-memory` raises it. All consoles together stay within a quarter of the machine's memory.

When the width changes, vtium rewraps the main screen and its scrollback. It carries the cursor, the selection and the view along with the text.

## Small machines

The default build, minspec, is the smallest build that is still a complete terminal. It holds the CPU renderer, the three built-in bitmap fonts, the parser and screen, the pty, and input. Like every build, it draws outline fonts and color emoji through the font helper when a frit names them. It is built for a single-board computer with ARM cores of the Cortex-A53 class or older, 512 MB of memory or less, and no GPU. Its smallest display is a 320×240 panel with 8×8 cells, which gives 40 columns by 30 rows. `make arm` builds it for aarch64 and armv7.

Tier 3 measures minspec in a virtual machine guest with 1 vCPU and 512 MB of memory. The memory and install tree figures come from `make tier3-minimal` at commit `c107f9a`, run on 2026-11-01. The binary's size comes from `make tier3-minimal` at commit `e304e2dab`, run on 2026-11-21:

| Measure | Value |
|---|---|
| Console binary | 4,356,352 bytes. A tier 3 run fails past a budget of 4,456,448 bytes (4 MiB + 256 KiB). |
| Install tree, the font helper included | 7.63 MiB |
| Peak resident memory at 320×240, 8×8 cells | 5.81 MiB |
| Peak resident memory at 640×480, 8×16 cells | 7.77 MiB |
| Peak resident memory at 1366×768, 8×16 cells | 12.07 MiB |
