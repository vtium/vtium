# VTium in depth

Type `ls` in a shell and you see a list of files. The shell starts the program, `ls` writes the names, and the terminal decides where each character goes on screen. Even the colors in that listing come from instructions in the program's output.

This division of labor predates computer screens. Early Unix terminals were teletypes, electric typewriters connected to a computer. Linux still calls its terminal devices TTYs. Video terminals such as DEC's [VT102](https://en.wikipedia.org/wiki/VT100#Variants) replaced paper with a screen and stored character shapes in a chip. Programs sent [escape sequences](concepts/escape-sequences.md) to move the cursor and change the appearance of text.

Today a terminal emulator usually runs in a window on your desktop. Linux also provides virtual terminals (VTs). Try Ctrl+Alt+F3 to reach a text login prompt on many systems. The shortcut that returns you to the desktop depends on your distribution. Try Ctrl+Alt+F1, Ctrl+Alt+F2, or Ctrl+Alt+F7.

On a typical text VT, getty provides the login prompt and the kernel renders the text. vtium replaces getty and renders the terminal in software. Your shell and other applications still use the same terminal interface.

## What it does

vtium renders directly to the display using one of two Linux interfaces. One is [KMS/DRM](https://en.wikipedia.org/wiki/Direct_Rendering_Manager), the modern graphics interface. The other is the older [fbdev framebuffer](https://en.wikipedia.org/wiki/Linux_framebuffer), which remains useful on some older or smaller machines.

The CPU can render the entire screen. Builds with the `gpu` feature can use hardware acceleration.

Programs running in vtium get these features:

- 24-bit color and the 256-color palette; bold, faint, italic, and reversed text; and five underline styles.
- Unicode support, including double-width Chinese, Japanese, and Korean text and color emoji, using bitmap or outline fonts.
- Right-to-left text such as Arabic and Hebrew, when vtium is built with the `bidi` feature. vtium lays out the text with the Unicode bidirectional algorithm and joins Arabic letters, and the cursor and selection follow the text.
- Mouse reporting, bracketed paste, synchronized output, OSC 8 hyperlinks, and OSC 52 clipboard copying.
- Scrollback with a configurable byte limit and text that rewraps when the screen width changes.
- Images sent through sixel, the kitty graphics protocol, or iTerm2’s inline image protocol, when built with the `images` feature.

By default, all monitors show the same terminal. [Display groups](concepts/heads.md) let you assign different keyboards and monitors to separate terminals. For example, one monitor can run a kiosk while a second gives the operator a shell. See [Multi-display setups](heads.md).

Two sandboxed helpers handle file formats. `vtium-font-helper` renders characters from font files, and `vtium-image` decodes images. vtium validates their output before displaying it. See [Security](concepts/security.md) for the accounts each helper uses.

The smallest build, *minspec*, includes one bitmap font in three sizes. The font helper can also render outline fonts and color emoji from a [font set](concepts/fonts.md). Tests run this build in a virtual machine with one CPU, 512 MB of memory, and displays as small as 320×240.

![vtium on a 320×240 display with 40 columns and 30 rows, showing a colored directory listing, 16 background colors, text styles, CPU and memory figures, a progress bar, and a prompt.](showcase/small/small-console.png)

*The minspec build on a 320×240 display, using an 8×8 bitmap font.*

[What vtium does](features.md) provides the full feature list, along with measured sizes and memory usage. [Why vtium](why-vtium.md) explains why vtium suits the console of every kind of machine.

## Status

See [the releases](https://github.com/vtium/vtium/releases) for the latest version and what changed in it.

- The root process starts the login program. On supported systems, [separate processes](concepts/security.md#root-for-the-console-fewer-rights-for-the-helpers) handle rendering and terminal output. See [Direct mode and seat mode](install.md#direct-mode-and-seat-mode) for how vtium gets access to devices.
- The Arch packages enable GPU rendering by default. The `hwaccel` setting controls hardware acceleration on supported builds.
- vtium is tested with systemd and sysvinit. Other init systems have not been tested. See [systemd, logind and PID 1](systemd.md).
- Input methods are not built yet. See [Status](features.md#status) for the full list, with the issue that tracks each one.

## Requirements

To run vtium, you need Linux with VTs enabled, a display supported through KMS/DRM or fbdev, and the `libxkbcommon` and `libudev` libraries. Builds with the `gpu` feature also require `libEGL` and `libgbm`, both provided by Mesa. Builds with the `libseat` feature also require `libseat`, which seatd provides.

To build vtium, you need Rust 1.88 or later, clang, and `tic` from ncurses. The first build downloads a Debian sysroot for linking, allowing the resulting binaries to run on distributions with glibc 2.36 or newer.

## Try it

[Try vtium on one VT](tutorial-try-vtium.md) walks you through running vtium on a spare VT and restoring it afterward, while your desktop keeps running.

The Arch package enables vtium on every free VT the next time that VT starts. Without a display manager, that includes VT 1. Installation alone starts no sessions. See [What the install does to your VTs](install.md#what-the-install-does-to-your-vts).

To undo the package's VT assignments and enable vtium only on VT 3, run these commands as root.

```sh
# vtium console disable --all
# vtium console enable --direct 3
```

To remove that assignment, run the following command.

```sh
# vtium console disable 3
```

On another distribution, you can run `make vt-shell` from a checkout of this repository. It builds vtium, selects a free VT, and runs your shell there until you exit. This method requires systemd and logind, prompts for sudo, and does not install anything. See [Without a package](tutorial-try-vtium.md#without-a-package) for details.

[Install vtium and give it VTs](install.md) covers other packages, build features, and installation from a repository checkout.

## Configuration

vtium reads its configuration from `/etc/vtium/vtium.conf`. If the file does not exist, it uses the defaults. Packages include `/etc/vtium/vtium.conf.example`, which lists every setting and its default value.

Open `vtium config tui` to edit a draft. **Flow** shows how your displays and keyboards connect. In **Fonts**, browse by writing system or font family. In **Looks**, choose a font set and color scheme, then try the combination on a running vtium console. Review the changes with Ctrl+S before saving.

If you prefer to edit files directly, validate the configuration with `vtium check-config FILE`. See [Configure vtium](configure.md).

## Testing

vtium’s tests compare screen output and responses to terminal queries against saved expected results, using both text comparisons and pixel-by-pixel image checks.

The tests run in tiers, from unit tests to virtual machine tests that boot vtium on a real VT and capture its screen. [How vtium is judged](concepts/how-vtium-is-judged.md) explains each tier.

## Provenance

vtium began as a Rust port of two C projects. The first is `kmscon`, a Linux console terminal written by David Herrmann and contributors. The second is `libtsm`, its terminal library, by Aetf, David Herrmann, and Ran Benita.

The console and libraries now consist of Rust code written for vtium. [COPYING](https://github.com/vtium/vtium/blob/main/COPYING) preserves the original author credits and notices.
