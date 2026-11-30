# VTium in depth

Using a computer means giving it instructions and seeing the results. You provide **input**, the computer **processes** it, and it produces **output**.

The way we interact with computers has changed over time. On early home computers such as the Apple II and Commodore 64, you typed on a keyboard and saw your words appear on the screen. On an IBM PC, you entered commands at the `C:\>` prompt. On a Macintosh, you could open a folder by clicking its icon. An iPhone responds to touch, while a VR headset changes your view as you turn your head. Each interface looks and feels different, but all follow the same pattern.

A terminal is a text-based version of this interaction. You type on a keyboard, a program reads what you enter, and its response appears as text on a screen.

Terminals have been central to Unix, and later Linux, from the beginning. You enter commands into a program called a shell, which runs them and displays the results. This way of working predates computer screens: early terminals were teletypes, electric typewriters connected to a computer. Linux still uses the name TTY, short for teletype, for its terminal devices.

What a terminal can display depends on its design. A teletype struck metal type against paper, so it could print only the characters built into its mechanism. Later terminals, such as DEC’s [VT102](https://en.wikipedia.org/wiki/VT100#Variants), displayed text on a screen using a fixed set of character shapes stored in a chip. That set included letters, digits, and line-drawing symbols, but it was still limited.

A terminal emulator draws a terminal in software, so it can show many fonts, millions of colors, and emoji. On a desktop, it draws in a window. Underneath the desktop, Linux also provides several virtual terminals, or VTs. The desktop itself runs on one of them; others usually provide a text login prompt.

You can switch between VTs with Ctrl+Alt and a function key. Ctrl+Alt+F3 usually takes you to a text login prompt. The key that returns you to the desktop depends on your distribution; F1, F2, and F7 are common choices.

On a VT with a text login prompt, the kernel draws the text itself, with its built-in console. A machine also falls back to that console when other parts of the system fail.

vtium is a terminal that runs on the Linux console as an ordinary program. It takes the place of getty, the program that normally displays the login prompt on a VT, and adds full Unicode support, color emoji, and 24-bit color. It also supports the escape sequences that programs use to control terminal output, a convention dating back to terminals such as the VT100. If vtium fails under systemd, a getty takes its VT back. [Security and the system](home/security-and-system.md#with-systemd-and-logind-and-without-them) names the two setups where no getty starts.

vtium is written in Rust. Its code began as a port of two programs written in C, a history that [Provenance](#provenance) tells in full.

## What it does

vtium renders directly to the display using one of two Linux interfaces. One is [KMS/DRM](https://en.wikipedia.org/wiki/Direct_Rendering_Manager), the modern graphics interface. The other is the older [fbdev framebuffer](https://en.wikipedia.org/wiki/Linux_framebuffer), which remains useful on some older or smaller machines.

vtium renders the screen itself, straight to the display. It can render entirely on the CPU, so a GPU is optional, and a build with the `gpu` feature can also render on the GPU.

Programs running in vtium get these features:

- 24-bit color and the 256-color palette; bold, faint, italic, and reversed text; and five underline styles.
- Unicode support, including double-width Chinese, Japanese, and Korean text and color emoji, using bitmap or outline fonts.
- Right-to-left text such as Arabic and Hebrew, when vtium is built with the `bidi` feature. vtium lays out the text with the Unicode bidirectional algorithm and joins Arabic letters, and the cursor and selection follow the text.
- Mouse reporting, bracketed paste, synchronized output, OSC 8 hyperlinks, and OSC 52 clipboard copying.
- Scrollback with a configurable byte limit and text that rewraps when the screen width changes.
- Images sent through sixel, the kitty graphics protocol, or iTerm2’s inline image protocol, when built with the `images` feature.

A single vtium process manages every display it finds. By default, it shows the same terminal on all of them. You can use `/etc/vtium/vtium.conf` to assign displays and keyboards to separate terminals, called *heads*. For example, one monitor could run a kiosk while another provides an operator’s shell. See [Set up heads](heads.md) for details.

vtium's main process never opens font or image files directly. Instead, two helper programs handle them: `vtium-config serve` reads and rasterizes fonts, and `vtium-image` decodes images. Both run in sandboxes without root privileges. vtium validates their output before rendering it.

The default build, called *minspec*, is intended for small machines. It renders on the CPU and carries three bitmap fonts of its own. Like every build, it draws outline fonts and color emoji through the font helper when a frit names them. It is tested in a virtual machine with one CPU, 512 MB of memory, and a display as small as 320×240.

![vtium on a 320×240 display with 40 columns and 30 rows, showing a colored directory listing, 16 background colors, text styles, CPU and memory figures, a progress bar, and a prompt.](showcase/small/small-console.png)

*The minspec build on a 320×240 display, using an 8×8 bitmap font.*

[What vtium does](features.md) provides the full feature list, along with measured sizes and memory usage. [Why vtium](why-vtium.md) explains why vtium suits the console of every kind of machine.

## Status

See [the releases](https://github.com/vtium/vtium/releases) for the latest version and what changed in it.

- vtium runs as root, as getty does, so it can start the system’s login program. By default, it opens the VT, graphics cards, and input devices directly. A build with the `libseat` feature gets them from seatd instead, where seatd runs. In seat mode, such a build gets them from logind. See [Direct mode and seat mode](install.md#direct-mode-and-seat-mode) for details.
- CPU rendering is the default. Builds with the `gpu` feature can use GPU rendering on heads where `hwaccel` is enabled.
- vtium is tested with systemd and sysvinit. Other init systems have not been tested. See [systemd, logind and PID 1](systemd.md).
- Input methods and configuration reloads without a restart are not built yet. See [Status](features.md#status) for the full list, with the issue that tracks each one.

## Requirements

To run vtium, you need Linux with VTs enabled, a display supported through KMS/DRM or fbdev, and the `libxkbcommon` and `libudev` libraries. Builds with the `gpu` feature also require `libEGL` and `libgbm`, both provided by Mesa. Builds with the `libseat` feature also require `libseat`, which seatd provides.

To build vtium, you need Rust 1.88 or later, clang, and `tic` from ncurses. The first build downloads a Debian sysroot for linking, allowing the resulting binaries to run on distributions with glibc 2.36 or newer.

## Try it

[Try vtium on one VT](tutorial-try-vtium.md) walks you through running vtium on a spare VT and restoring it afterward, while your desktop keeps running.

On Arch Linux, install the `vtium` package from the AUR. Installing the package gives vtium every free VT from each VT's next start, VT 1 included on a machine with no display manager, and starts nothing. [What the install does to your VTs](install.md#what-the-install-does-to-your-vts) explains which VTs it takes. To give every VT back what it had before the install, and then give vtium VT 3 alone, use:

```sh
# vtium console disable --all
# vtium console enable --direct 3
```

To restore getty on VT 3, use:

```sh
# vtium console disable 3
```

On another distribution, you can run `make vt-shell` from a checkout of this repository. It builds vtium, selects a free VT, and runs your shell there until you exit. This method requires systemd and logind, prompts for sudo, and does not install anything. See [Without a package](tutorial-try-vtium.md#without-a-package) for details.

[Install vtium and give it VTs](install.md) covers other packages, build features, and installation from a repository checkout.

## Configuration

vtium reads its configuration from `/etc/vtium/vtium.conf`. If the file does not exist, it uses the defaults. Packages include `/etc/vtium/vtium.conf.example`, which lists every setting and its default value.

Run `vtium config tui` to open vtium-config, vtium's setup tool, in its full-screen view. It lets you change settings, preview fonts and effects, and use a look on the running console before you keep it. Changes stay in a draft until you save them.

You can also validate a configuration file before installing it with `vtium check-config FILE`. [Configure vtium](configure.md) explains both tools.

## Testing

vtium’s tests compare screen output and responses to terminal queries against saved expected results, using both text comparisons and pixel-by-pixel image checks.

The tests run in tiers, from unit tests to virtual machine tests that boot vtium on a real VT and capture its screen. [How vtium is judged](concepts/how-vtium-is-judged.md) explains each tier.

## Provenance

vtium began as a Rust port of two C projects. The first is `kmscon`, a Linux console terminal written by David Herrmann and contributors. The second is `libtsm`, its terminal library, by Aetf, David Herrmann, and Ran Benita.

The console and libraries now consist of Rust code written for vtium. [COPYING](https://github.com/vtium/vtium/blob/main/COPYING) preserves the original author credits and notices.
