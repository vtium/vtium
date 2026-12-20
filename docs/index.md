# VTium

![The VTium logo: vt in white character cells and an amber block cursor that blinks, on blue-green glass seen through red, green and blue subpixels.](assets/logo/vtium-logo-blink-site-light-128.gif#only-light){ width="128" }
![The VTium logo: vt in white character cells and an amber block cursor that blinks, on blue-green glass seen through red, green and blue subpixels.](assets/logo/vtium-logo-blink-site-dark-128.gif#only-dark){ width="128" }

**vtium is a terminal for the Linux console.** You can use a mouse in your editor, view images at the command line, and run tmux in 24-bit color, even without a desktop.

!!! tip "Try vtium in your browser"

    A small Linux system boots straight into vtium, inside your browser tab, with nothing to install.

    [Launch the demo](https://vtium.github.io/vtium-demo/){ .md-button .md-button--primary } [Demo instructions](try-in-browser.md){ .md-button }

Press Ctrl+Alt and a function key to switch to a Linux virtual terminal (VT). On that screen, vtium can replace getty, the program that normally displays the login prompt. You log in with your usual username and password. vtium uses [KMS/DRM](https://en.wikipedia.org/wiki/Direct_Rendering_Manager), the Linux graphics interface, to render on the CPU or GPU.

**Before you install** — vtium is alpha software. The latest release is 0.1.0-alpha.17. The Arch package enables vtium on **every free VT**. Each VT starts using vtium the next time it opens. Without a display manager, this includes VT 1, where you see the boot messages. To limit your first trial to one screen, follow [Try vtium on one VT](tutorial-try-vtium.md).

![A shell session on a Linux console in a smooth monospaced font: a colored prompt, a directory listing, a git log with a branch graph, a row of six images with their file names, greetings in several languages and scripts with emoji, and a line of underline and text styles.](showcase/hero.png)

*A shell session rendered by vtium on a 1920×1080 display. [The showcase](showcase/README.md) has more screenshots and explains how they were captured.*

## What vtium does

- **Read and write in several languages.** Mix Arabic, English, and emoji on one line. A [font set](home/text.md) can pair bitmap letters with outline fonts for other scripts. vtium can render [Symbols for Legacy Computing](https://arewelegacycomputingyet.com/) even when your fonts lack them.
- **Customize each screen.** A [look](concepts/looks.md) combines a font set, size, color scheme, and effects. Try larger text on a laptop or a high-contrast palette on a projector.
- **Share a machine.** Mirror a terminal on [multiple displays](home/displays.md) or give each person a separate login with a dedicated [keyboard and mouse](home/input.md).
- **Preview files in the terminal.** File managers and plotting tools can show [inline images](home/images.md) using sixel, kitty graphics, or iTerm2.

For application support, see [Escape sequences and protocols](home/language.md) and [Links, clipboard, and panes](home/leaves-to-other-tools.md). Before deploying vtium, check the [hardware requirements](home/where-it-runs.md) and [permissions](home/security-and-system.md).

## Where to start

[See how TetronOS uses vtium](projects.md) and find packages for your own machine.

On Arch Linux, install `vtium` from the Arch User Repository (AUR) for the [latest release](https://github.com/vtium/vtium/releases). Choose `vtium-git` for the latest commit on `main`. Both packages enable GPU rendering by default. For other distributions and source builds, see [Install vtium on a virtual terminal](install.md).

## Configure your console

Open `vtium config tui` (or `vtcfg tui`). The instructions here follow `main`, which may be ahead of the latest release.

1. Start in **Flow** to see which displays, keyboards, and mice share a terminal. Select a display group to see which look it uses.
2. To add a font, open **Fonts** and browse by family or writing system. Press Space to activate a font in your draft. Hiding a font tidies the list without affecting any font sets that use it.
3. In **Looks**, choose a font set for your look. You can use different fonts for regular text, symbols, and emoji. Press `u` on a vtium console to try the look. Press `k` within 10 seconds to keep it for this session, or let the trial expire.
4. Press Ctrl+S to review your changes and Ctrl+S again to save. If vtium needs administrator access, it prompts you through sudo. If a trial banner appears, press `k` to confirm.

You can undo edits before saving. Press Alt+P to open **Problems** and find the setting that needs attention.

If you prefer to edit files directly, start with `/etc/vtium/vtium.conf`. The lists in `/etc/vtium/batch.conf` and the `batch.d` directories control which fonts and color schemes vtium can use. Run `vtium check-config` to check your edits.

Run `vtium status` to see how vtium assigned your devices. To match names to physical screens, run `vtium identify` for a five-second label on each display. [Identifying a keyboard by pressing a key](https://github.com/vtium/vtium/issues/367) is still on the roadmap.

## If something goes wrong

- **Switch away.** Press Ctrl+Alt and the function key for your desktop or another VT. If the keyboard stops responding, [systemd's watchdog](systemd.md#a-hung-vtium-and-the-watchdog) ends a hung vtium after 30 seconds. You can also connect over SSH from another machine.
- **Get a login prompt.** If vtium fails, systemd normally starts getty on that VT. A closed policy or a conflict with another service can prevent this. See [Security and the system](home/security-and-system.md#with-systemd-and-logind-and-without-them).
- **Restore the previous VT assignments.** From another VT or over SSH, run `sudo vtium console disable --all`. The change takes effect the next time each VT starts. For a single VT, see [Giving vtium a VT](install.md#giving-vtium-a-vt).
- **Boot once without vtium.** Add `vtium.enable=0` to the kernel command line in your boot loader.
- **Uninstall on Arch.** Log out of all vtium sessions first. From your desktop or over SSH, run `sudo systemctl stop 'vtium@*'`, then `sudo pacman -R vtium`. If you installed `vtium-git`, use that package name instead.

See [Find out what went wrong](troubleshooting.md) and [Upgrading and removing](install.md#upgrading-and-removing) for details.

## Guides and reference

| Task | Guide |
|---|---|
| Try vtium without changing your usual login | [Browser demo](try-in-browser.md) or [Try vtium on one VT](tutorial-try-vtium.md) |
| Install vtium | [Arch desktop setup](express-setup.md) or [Installation guide](install.md) |
| Change the text size or colors | [Edit a look](change-the-configuration.md) |
| Combine fonts for different languages | [Choose a font](fonts.md) and [Fonts for other scripts](fonts-for-scripts.md) |
| Assign a keyboard to a screen | [Connect displays and input devices](heads.md) |
| Fix a problem | [Troubleshooting](troubleshooting.md) or [Recover a readable console](get-a-usable-console-back.md) |
| Find a shortcut in the editor | [Editor screens and keys](reference/vtium-config-keys.md) |
| Look up a command or setting | [Configuration](configure.md), [Keys](keys.md), [Configuration keys](config.md), and [vtium.conf file format](head-file.md) |
| Check application compatibility | [Features](features.md), [Modes](modes.md), and [Escape sequences](sequences/index.md) |
| Understand the design | [VTium in depth](vtium-in-depth.md), [Concepts](concepts/index.md), and [Decision records](architecture/INDEX.md) |
| Contribute | [Architecture](architecture.md) and [Contribution guidelines](https://github.com/vtium/vtium/blob/main/CONTRIBUTING.md) |

vtium began as a Rust port of two C programs. See [Provenance](vtium-in-depth.md#provenance) for the history. The source is at [github.com/vtium/vtium](https://github.com/vtium/vtium).
