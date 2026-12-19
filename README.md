# VTium

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo/vtium-logo-blink-on-dark-128.gif"><img src="docs/assets/logo/vtium-logo-blink-on-light-128.gif" alt="The VTium logo: vt in white character cells with an amber block cursor that blinks, on blue-green glass with red, green and blue subpixels" width="128" height="128"></picture></p>

[![CI](https://github.com/vtium/vtium/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/vtium/vtium/actions/workflows/ci.yml)
[![Docs](https://github.com/vtium/vtium/actions/workflows/docs.yml/badge.svg?branch=main)](https://vtium.github.io/vtium/)
[![Release](https://img.shields.io/github/v/release/vtium/vtium?include_prereleases&label=release)](https://github.com/vtium/vtium/releases)
[![Platform](https://img.shields.io/badge/platform-Linux%20console%20(KMS%2FDRM%2C%20fbdev)-informational)](docs/features.md#displays)
[![Architectures](https://img.shields.io/badge/arch-x86__64%20%7C%20aarch64%20%7C%20armv7-informational)](docs/features.md#small-machines)
[![Rust](https://img.shields.io/badge/rust-1.88%2B-orange)](Cargo.toml)
[![License](https://img.shields.io/github/license/vtium/vtium)](LICENSE)

[![AUR](https://repology.org/badge/version-for-repo/aur/vtium.svg)](https://repology.org/project/vtium/versions)

**vtium is a terminal for the Linux console.** You can use a mouse in your editor, view images at the command line, and run tmux in 24-bit color, even without a desktop.

[Try vtium in your browser](https://vtium.github.io/vtium-demo/) or [read the documentation](https://vtium.github.io/vtium/). The demo boots a small Linux system in a browser tab. The first visit downloads about 52 MB.

Press Ctrl+Alt and a function key to switch to a Linux virtual terminal (VT). On that screen, vtium can replace getty, the program that normally displays the login prompt. You log in with your usual username and password. vtium uses [KMS/DRM](https://en.wikipedia.org/wiki/Direct_Rendering_Manager), the Linux graphics interface, to render on the CPU or GPU.

**Before you install** — vtium is alpha software. The latest release is 0.1.0-alpha.15.1. The Arch package enables vtium on **every free VT**. Each VT starts using vtium the next time it opens. Without a display manager, this includes VT 1, where you see the boot messages. To limit your first trial to one screen, follow [Try vtium on one VT](docs/tutorial-try-vtium.md).

[![Nine parts of vtium's showcase screens, in three rows of three. The first row shows lines of letters and digits in double width and double height, rows of color emoji with skin tones, flags and keycaps, and the Mandelbrot set drawn in sixel. The second row shows Tamil, Hindi and Kannada syllables, a shell prompt above a gallery of pictures, and three cubes of the 256 colors. The third row shows Rust code with programming ligatures and four boxes drawn in light, heavy, double and round lines. Last comes one sentence in Chinese, Japanese, Korean, Thai, Vietnamese, Hindi and Bengali.](docs/showcase/grid.png)](docs/showcase/README.md)

*Parts of nine showcase screens rendered by vtium, each cropped at full size with no scaling. [The showcase](docs/showcase/README.md) has the whole screens and explains how they were captured.*

## If something goes wrong

- **Switch away.** Press Ctrl+Alt and the function key for your desktop or another VT. If the keyboard stops responding, [systemd's watchdog](docs/systemd.md#a-hung-vtium-and-the-watchdog) ends a hung vtium after 30 seconds. You can also connect over SSH from another machine.
- **Get a login prompt.** If vtium fails, systemd normally starts getty on that VT. A closed policy or a conflict with another service can prevent this. See [Security and the system](https://vtium.github.io/vtium/home/security-and-system/#with-systemd-and-logind-and-without-them).
- **Restore the previous VT assignments.** From another VT or over SSH, run `sudo vtium console disable --all`. The change takes effect the next time each VT starts. For a single VT, see [Giving vtium a VT](docs/install.md#giving-vtium-a-vt).
- **Boot once without vtium.** Add `vtium.enable=0` to the kernel command line in your boot loader.
- **Uninstall on Arch.** Log out of all vtium sessions first. From your desktop or over SSH, run `sudo systemctl stop 'vtium@*'`, then `sudo pacman -R vtium`. If you installed `vtium-git`, use that package name instead.

See [Find out what went wrong](docs/troubleshooting.md) and [Upgrading and removing](docs/install.md#upgrading-and-removing) for details.

## What vtium does

- [Text in any script](https://vtium.github.io/vtium/home/text/) covers right-to-left text, shaping for complex scripts, and color emoji. You can combine bitmap and outline fonts in a single font set.
- vtium can draw [Symbols for Legacy Computing](https://arewelegacycomputingyet.com/) from both Unicode blocks even when your font lacks them.
- [Looks and effects](https://vtium.github.io/vtium/concepts/looks/) let you choose a font set, size, and color scheme for each display group. You can add an amber tint, adjust colors for color blindness, or run Ghostty shaders on the GPU.
- [A terminal on each display](https://vtium.github.io/vtium/home/displays/) lets several people share one machine. Each person can have a separate keyboard, mouse, and terminal.
- [Image support](https://vtium.github.io/vtium/home/images/) includes sixel, the kitty graphics protocol, and iTerm2 inline images.
- [Keyboards and mice](https://vtium.github.io/vtium/home/input/) explains which keys control the machine and what programs receive when you type or click.

For technical details, see [The terminal's language](https://vtium.github.io/vtium/home/language/), [Where vtium runs](https://vtium.github.io/vtium/home/where-it-runs/), and [Security and the system](https://vtium.github.io/vtium/home/security-and-system/). For links, split panes, and window management, see [What vtium leaves to other tools](https://vtium.github.io/vtium/home/leaves-to-other-tools/).

## Where to start

On Arch Linux, the Arch User Repository (AUR) offers `vtium` for the [latest release](https://github.com/vtium/vtium/releases) and `vtium-git` for the latest commit on `main`. Both enable GPU rendering by default. Each package needs a matching terminfo entry so programs can recognize the terminal.

With an AUR helper such as paru, run `paru -S vtium`. If you use makepkg directly, build the terminfo package first. The release recipes verify the [SSH signature on the release tag](docs/releases/0.1.0-alpha.15.1.md).

```
$ git clone https://aur.archlinux.org/vtium-terminfo.git
$ (cd vtium-terminfo && makepkg -si)
$ git clone https://aur.archlinux.org/vtium.git
$ (cd vtium && makepkg -si)
```

For other distributions and source builds, see [Install vtium and give it VTs](docs/install.md).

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
| set up an Arch desktop with a display manager | [Set up vtium on an Arch desktop](docs/express-setup.md) |
| try vtium on one VT and get back to your desktop afterward | [Try vtium on one VT](docs/tutorial-try-vtium.md) |
| install vtium, configure it, choose a font, connect displays and keyboards, or fix a problem | [Install vtium and give it VTs](docs/install.md), [Configure vtium](docs/configure.md), [Choose a font](docs/fonts.md), [Set up displays and keyboards](docs/heads.md), or [Find out what went wrong](docs/troubleshooting.md) |
| change a font, a size, or another setting | [Change vtium's configuration](docs/change-the-configuration.md) |
| recover from an unreadable font or size | [Get a usable console back](docs/get-a-usable-console-back.md) |
| look up a feature, a key, or a setting | [What vtium does](docs/features.md), [Keys](docs/keys.md), [Configuration keys](docs/config.md), [The head file](docs/head-file.md), [Modes](docs/modes.md), or [systemd, logind and PID 1](docs/systemd.md) |
| understand how vtium works and why | [VTium in depth](docs/vtium-in-depth.md), [Why vtium](docs/why-vtium.md), and [Concepts](docs/concepts/index.md) |
| read the reasoning behind a decision | [Decision records](docs/architecture/INDEX.md) |
| contribute | [Architecture](docs/architecture.md), [CONTRIBUTING.md](CONTRIBUTING.md), and [AGENTS.md](AGENTS.md), which lists all required checks and test commands |

## Contributing

vtium began as a Rust port of two C programs, kmscon and libtsm. See [Provenance](docs/vtium-in-depth.md#provenance) for the history.

The maintainer uses large language models to write code for vtium, reviews the results, and evaluates them with the project's tests. The [decision records](docs/architecture/INDEX.md) give the reasoning behind each decision in the maintainer's own words.

Contributions are welcome, whether you write them by hand or with a large language model. Each pull request must say how its code was written, and every change goes through the same tests and review. See [CONTRIBUTING.md](CONTRIBUTING.md) for details.

## License

vtium is licensed under the [MIT License](LICENSE). The bundled Unifont glyphs and the parts of Terminus Font in vtium's built-in font are licensed under the SIL Open Font License 1.1, and Unscii-8 is in the public domain. See [COPYING](COPYING) for third-party notices and [the font library](crates/vtium-font/README.md) for details about the built-in fonts.
