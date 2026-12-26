# Why VTium

A laptop with a desktop, a kiosk with two keyboards, and a small board with a 320×240 panel can all run the same Linux console. What you need from that console varies. You might want to read a graph over SSH, use a mouse in your editor, or keep a kiosk separate from an operator's shell.

## What vtium gives the console

Switch to a Linux virtual terminal (VT) with Ctrl+Alt and a function key. On a VT managed by vtium, you log in as usual. Your programs can display 24-bit color, styled text, and color emoji. When the screen width changes, vtium rewraps the scrollback so you can still read earlier output.

The [packaged console](install.md) supports images through sixel, the kitty graphics protocol, and iTerm2 inline images. For example, a file manager can show image previews next to filenames. See [Features](features.md) and the [release notes](https://github.com/vtium/vtium/releases).

![A shell session on a Linux console in a smooth monospaced font: a colored prompt, a directory listing, a git log with a branch graph, a row of six images with their file names, greetings in several languages and scripts with emoji, and a line of underline and text styles.](showcase/hero.png)

[More screenshots](showcase/README.md)

vtium renders directly through the kernel's KMS/DRM graphics interface or the older fbdev framebuffer. You can use it before a desktop starts, alongside a desktop on another VT, or on a machine with no desktop at all.

## Built for the console

On a shared machine, [display groups](concepts/heads.md) let you assign a monitor and keyboard to each person. For a kiosk, `policy = closed` makes vtium ignore input devices that no rule matches. Check the [recovery options](concepts/heads.md#the-operators-way-back-in) before switching policies.

A console handles the login prompt and eventually displays output from programs running under different accounts. The [security model](concepts/security.md) separates these tasks. For example, a sandboxed helper reads font files and sends the rendered glyphs back to the console.

The [test suite](concepts/how-vtium-is-judged.md) boots vtium under systemd and sysvinit. It checks the size of the smallest build and measures peak memory in a virtual machine with one CPU and 512 MB of RAM.

## Where vtium sits in a machine's boot

At boot, the kernel's console shows the first messages. The init system starts services, including vtium on the VTs you selected. There vtium replaces getty, which normally provides the login prompt. The system's login program authenticates you and starts your shell.

![Two columns, the kernel's console alone and with vtium, in five steps. 1, power on: the kernel starts, and its own console, fbcon, shows its messages. 2, init starts the services: systemd, sysvinit or another init. 3, on each text VT: on the left, getty prints a login prompt and fbcon draws it; on the right, vtium takes the VT and the display and starts login, with a dashed arrow to the left box. 4, after login: a shell drawn by the kernel's console, or a shell drawn by vtium in its own fonts and colors. 5, a desktop, if there is one, runs on a VT of its own, and Ctrl-Alt and a function key switch VTs. A note says the dashed arrow means that when vtium cannot start, for example with no display, a getty takes its VT.](figures/why-vtium-boot.svg)

The built-in bitmap font lets vtium show text while the font helper loads your chosen fonts. You can plug in another display later. vtium checks its routing rules to decide what to show there.

If vtium fails, systemd normally starts getty on the same VT. Two exceptions matter. A fallback login would bypass a closed input policy, and it could conflict with a display manager. In either case, the fallback stays off. With another init system, your service configuration determines what happens next. See [systemd, logind, and PID 1](systemd.md).

## From a small board to a large monitor

The smallest build, *minspec*, renders on the CPU. Its built-in font comes in three sizes. On a 320×240 panel, the smallest size gives you 40 columns and 30 rows. The same build can use outline fonts and color emoji on a larger monitor.

The [test card](specimens/README.md) shows how the same content fits five displays. The diagram compares their sizes, cell dimensions, and grids. The memory measurements come from a run on 1 November 2026. See [Small machines](features.md#small-machines) for details.

![Five displays drawn to scale, one pixel for twelve. 320x240, a small panel: 8x8 cells, 40 by 30, 5.8 MiB. 640x480, an old monitor: 7x16 cells, 91 by 30, 7.8 MiB. 1366x768, a laptop: 8x19 cells, 170 by 40, 12.1 MiB. 1920x1080, a desktop monitor: 11x24 cells, 174 by 45. 2560x1440, a large monitor: 14x32 cells, 182 by 45. MiB is vtium's peak memory with minspec, measured in a virtual machine with 512 MB. Beneath, the test card uses the built-in font on the first, the font set cullet-mono that every build installs on the next two, and a frit of outline and color fonts on the last two. A bar under all five says that minspec, the default build, draws every size on the CPU through KMS/DRM, frits included. A dashed bar under all five says that at every size, a build with more features adds images, right-to-left text, and the GPU path.](figures/why-vtium-spectrum.svg)

A [font set](concepts/fonts.md) can combine a fixed-width font for code, a symbol font, and a color emoji font. In the editor, you choose the fonts by role. In a configuration file, the same set has a `.vtfrit` extension.

## Why glass

The name vtium echoes *vitrum*, Latin for glass. Early video terminals such as DEC's VT05 earned the nickname [glass TTY](https://en.wikipedia.org/wiki/Computer_terminal) because their screens replaced the paper on teletypes. Linux still calls its terminal devices `tty`, and the [VT100](https://en.wikipedia.org/wiki/VT100) lives on in the control sequences that applications send.

The project started as a Rust port of two C programs under the working name kmscon-rust. See [Provenance](vtium-in-depth.md#provenance). The glass theme also explains *frit*, the older term you still see in filenames and commands such as `vtium config new-frit`.

A glassmaker melts [frit](https://en.wikipedia.org/wiki/Frit), a mixture that has already been fused, cooled, and ground. A vtium font set lists the ingredients without containing the font data. In vtium, `vtium-config` edits the set and `vtium-font-helper` renders its glyphs.

![Two rows side by side. Above, in glassmaking: raw materials (sand and fluxes), then frit (the mix, fused, cooled and ground), then melting (the frit vitrifies: it turns to glass), then glass (clear, and set in its shape). Below, in vtium, each joined to the step above it by a dotted line: font files (PSF, BDF, kbd and outline fonts), then NAME.vtfrit (fonts, characters and the cell), then vtium-font-helper (reads the fonts and renders their glyphs), then glyphs (bitmaps at the cell, on the screen). A note says a glassmaker's frit is the material itself, and a vtium frit is a short text file that names the fonts to melt down and holds no font data.](figures/why-vtium-glass.svg)
