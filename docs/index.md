# VTium

![The VTium logo: vt in white character cells and an amber block cursor that blinks, on blue-green glass seen through red, green and blue subpixels.](assets/logo/vtium-logo-blink-site-light-128.gif#only-light){ width="128" }
![The VTium logo: vt in white character cells and an amber block cursor that blinks, on blue-green glass seen through red, green and blue subpixels.](assets/logo/vtium-logo-blink-site-dark-128.gif#only-dark){ width="128" }

**vtium is a terminal for the Linux console.** You can use a mouse in your editor, view images at the command line, and run tmux in 24-bit color, even without a desktop.

!!! tip "Try vtium in your browser"

    A small Linux system boots straight into vtium, inside your browser tab, with nothing to install.

    [Try it in your browser](try-in-browser.md){ .md-button .md-button--primary } [Open the demo](https://vtium.github.io/vtium-demo/){ .md-button }

Press Ctrl+Alt and a function key to switch to a Linux virtual terminal (VT). On that screen, vtium can replace getty, the program that normally displays the login prompt. You log in with your usual username and password. vtium uses [KMS/DRM](https://en.wikipedia.org/wiki/Direct_Rendering_Manager), the Linux graphics interface, to render on the CPU or GPU.

**Before you install** — vtium is alpha software. The latest release is 0.1.0-alpha.15.1. The Arch package enables vtium on **every free VT**. Each VT starts using vtium the next time it opens. Without a display manager, this includes VT 1, where you see the boot messages. To limit your first trial to one screen, follow [Try vtium on one VT](tutorial-try-vtium.md).

![A shell session on a Linux console in a smooth monospaced font: a colored prompt, a directory listing, a git log with a branch graph, a row of six images with their file names, greetings in several languages and scripts with emoji, and a line of underline and text styles.](showcase/hero.png)

*A shell session rendered by vtium on a 1920×1080 display. [The showcase](showcase/README.md) has more screenshots and explains how they were captured.*

## If something goes wrong

- **Switch away.** Press Ctrl+Alt and the function key for your desktop or another VT. If the keyboard stops responding, [systemd's watchdog](systemd.md#a-hung-vtium-and-the-watchdog) ends a hung vtium after 30 seconds. You can also connect over SSH from another machine.
- **Get a login prompt.** If vtium fails, systemd normally starts getty on that VT. A closed policy or a conflict with another service can prevent this. See [Security and the system](home/security-and-system.md#with-systemd-and-logind-and-without-them).
- **Restore the previous VT assignments.** From another VT or over SSH, run `sudo vtium console disable --all`. The change takes effect the next time each VT starts. For a single VT, see [Giving vtium a VT](install.md#giving-vtium-a-vt).
- **Boot once without vtium.** Add `vtium.enable=0` to the kernel command line in your boot loader.
- **Uninstall on Arch.** Log out of all vtium sessions first. From your desktop or over SSH, run `sudo systemctl stop 'vtium@*'`, then `sudo pacman -R vtium`. If you installed `vtium-git`, use that package name instead.

See [Find out what went wrong](troubleshooting.md) and [Upgrading and removing](install.md#upgrading-and-removing) for details.

## What vtium does

- [Text in any script](home/text.md) covers right-to-left text, shaping for complex scripts, and color emoji. You can combine bitmap and outline fonts in a single font set.
- vtium can draw [Symbols for Legacy Computing](https://arewelegacycomputingyet.com/) from both Unicode blocks even when your font lacks them.
- [Looks and effects](concepts/looks.md) let you choose a font set, size, and color scheme for each display group. You can add an amber tint, adjust colors for color blindness, or run Ghostty shaders on the GPU.
- [A terminal on each display](home/displays.md) lets several people share one machine. Each person can have a separate keyboard, mouse, and terminal.
- [Image support](home/images.md) includes sixel, the kitty graphics protocol, and iTerm2 inline images.
- [Keyboards and mice](home/input.md) explains which keys control the machine and what programs receive when you type or click.

For technical details, see [The terminal's language](home/language.md), [Where vtium runs](home/where-it-runs.md), and [Security and the system](home/security-and-system.md). For links, split panes, and window management, see [What vtium leaves to other tools](home/leaves-to-other-tools.md).

## Where to start

On Arch Linux, install `vtium` from the Arch User Repository (AUR) for the [latest release](https://github.com/vtium/vtium/releases). Choose `vtium-git` for the latest commit on `main`. Both packages enable GPU rendering by default. For other distributions and source builds, see [Install vtium and give it VTs](install.md).

These instructions follow `main`, which can be ahead of the release. Run `vtium config tui` to open the full-screen configuration tool. You can also use `vtcfg tui`. Bash, zsh, and fish support Tab completion for the commands.

1. In **Flow**, follow the connections from your displays to the terminals, keyboards, and mice they use. A display group lets several screens share a terminal.
2. In **Fonts**, browse by family or writing system. Press Space to activate an inactive family or style in your draft. If it's already active, Space deactivates it.
3. In **Looks**, choose a font set for your look. The set assigns fonts to roles such as regular text, symbols, and emoji. On a vtium console, press `u` to try the look. Press `k` within 10 seconds to keep the look for this session, or wait to go back.
4. Press Ctrl+S to review your draft. Press Ctrl+S again to save the changes for future sessions. If the console asks you to confirm a live trial, press `k` there.

You can undo changes before you save. Hiding a font only removes it from the usual lists. Any font set that uses it keeps working. Open **Problems** with Alt+P to find a setting that needs attention. When saving requires administrator access, vtium-config uses sudo.

If you prefer to edit files directly, start with `/etc/vtium/vtium.conf`. The lists in `/etc/vtium/batch.conf` and the `batch.d` directories control which fonts and color schemes vtium can use. Run `vtium check-config` to check your edits.

Run `vtium status` to see how vtium assigned your devices. To match names to physical screens, run `vtium identify` for a five-second label on each display. [Identifying a keyboard by pressing a key](https://github.com/vtium/vtium/issues/367) is still on the roadmap.

| If you want to | Start here |
|---|---|
| set vtium up quickly on an Arch desktop with KDE Plasma and SDDM | [Set up vtium on an Arch desktop](express-setup.md) |
| try vtium on one VT and get back to your desktop afterward | [Try vtium on one VT](tutorial-try-vtium.md) |
| install vtium, configure it, choose a font, connect displays and keyboards, or fix a problem | [Install vtium and give it VTs](install.md), [Configure vtium](configure.md), [Choose a font](fonts.md), [Set up displays and keyboards](heads.md), or [Find out what went wrong](troubleshooting.md) |
| change a font, a size or another setting with vtium-config, step by step | [Change vtium's configuration](change-the-configuration.md) |
| get back a console that a font or size made hard to use | [Get a usable console back](get-a-usable-console-back.md) |
| look up a feature, a key, or a setting | [What vtium does](features.md), [Keys](keys.md), [Configuration keys](config.md), [The head file](head-file.md), [Modes](modes.md), or [systemd, logind and PID 1](systemd.md) |
| understand how vtium works and why | [VTium in depth](vtium-in-depth.md), [Why vtium](why-vtium.md), and [Concepts](concepts/index.md) |
| read the reasoning behind a decision | [Decision records](architecture/INDEX.md) |
| contribute | [For contributors](architecture.md), [CONTRIBUTING.md](https://github.com/vtium/vtium/blob/main/CONTRIBUTING.md), and [AGENTS.md](https://github.com/vtium/vtium/blob/main/AGENTS.md) |

vtium began as a Rust port of two C programs. See [Provenance](vtium-in-depth.md#provenance) for the history. The source is at [github.com/vtium/vtium](https://github.com/vtium/vtium).
