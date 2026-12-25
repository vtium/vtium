# VTium

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo/vtium-logo-blink-on-dark-128.gif"><img src="docs/assets/logo/vtium-logo-blink-on-light-128.gif" alt="The VTium logo: vt in white character cells with an amber block cursor that blinks, on blue-green glass with red, green and blue subpixels" width="128" height="128"></picture></p>

[![CI](https://github.com/vtium/vtium/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/vtium/vtium/actions/workflows/ci.yml)
[![Docs](https://github.com/vtium/vtium/actions/workflows/docs.yml/badge.svg?branch=main)](https://vtium.org/)
[![Release](https://img.shields.io/github/v/release/vtium/vtium?include_prereleases&label=release)](https://github.com/vtium/vtium/releases)
[![Platform](https://img.shields.io/badge/platform-Linux%20console%20(KMS%2FDRM%2C%20fbdev)-informational)](docs/features.md#displays)
[![Architectures](https://img.shields.io/badge/arch-x86__64%20%7C%20aarch64%20%7C%20armv7-informational)](docs/features.md#small-machines)
[![Rust](https://img.shields.io/badge/rust-1.88%2B-orange)](Cargo.toml)
[![License](https://img.shields.io/github/license/vtium/vtium)](LICENSE)

[![AUR](https://repology.org/badge/version-for-repo/aur/vtium.svg)](https://repology.org/project/vtium/versions)

**vtium is a terminal for the Linux console.** You can use a mouse in your editor, view images at the command line, and run tmux in 24-bit color, even without a desktop.

[Try vtium in your browser](https://vtium.github.io/vtium-demo/) or [read the documentation](https://vtium.org/). The demo boots a small Linux system in a browser tab. The first visit downloads about 52 MB.

Press Ctrl+Alt and a function key to switch to a Linux virtual terminal (VT). On that screen, vtium can replace getty, the program that normally displays the login prompt. You log in with your usual username and password. vtium uses [KMS/DRM](https://en.wikipedia.org/wiki/Direct_Rendering_Manager), the Linux graphics interface, to render on the CPU or GPU.

**Before you install** — vtium is alpha software. The Arch package enables vtium on **every free VT**. Each VT starts using vtium the next time it opens. Without a display manager, this includes VT 1, where you see the boot messages. To limit your first trial to one screen, follow [Try vtium on one VT](docs/tutorial-try-vtium.md).

[![Nine parts of vtium's showcase screens, in three rows of three. The first row shows lines of letters and digits in double width and double height, rows of color emoji with skin tones, flags and keycaps, and the Mandelbrot set drawn in sixel. The second row shows Tamil, Hindi and Kannada syllables, a shell prompt above a gallery of pictures, and three cubes of the 256 colors. The third row shows Rust code with programming ligatures and four boxes drawn in light, heavy, double and round lines. Last comes one sentence in Chinese, Japanese, Korean, Thai, Vietnamese, Hindi and Bengali.](docs/showcase/grid.png)](docs/showcase/README.md)

*Parts of nine showcase screens rendered by vtium, each cropped at full size with no scaling. [The showcase](docs/showcase/README.md) has the whole screens and explains how they were captured.*

## New in [Alpha 18](docs/releases/0.1.0-alpha.18.md)

[View ANSI art](docs/ansi-art.md), play [Spectrum](https://github.com/vtium/vtium-config) with `vtium-config --help about`, or [run the terminal engine from Rust](docs/api/getting-started.md).

## What vtium does

- **Read and write in several languages.** Mix Arabic, English, and emoji on one line. A [font set](https://vtium.org/home/text/) can pair bitmap letters with outline fonts for other scripts. vtium can render [Symbols for Legacy Computing](https://arewelegacycomputingyet.com/) even when your fonts lack them.
- **Customize each screen.** A [look](https://vtium.org/concepts/looks/) combines a font set, size, color scheme, and effects. Try larger text on a laptop or a high-contrast palette on a projector.
- **Share a machine.** Mirror a terminal on [multiple displays](https://vtium.org/home/displays/) or give each person a separate login with a dedicated [keyboard and mouse](https://vtium.org/home/input/).
- **Preview files in the terminal.** File managers and plotting tools can show [inline images](https://vtium.org/home/images/) using sixel, kitty graphics, or iTerm2.

For application support, see [Escape sequences and protocols](https://vtium.org/home/language/) and [Links, clipboard, and panes](https://vtium.org/home/leaves-to-other-tools/). Before deploying vtium, check the [hardware requirements](https://vtium.org/home/where-it-runs/) and [permissions](https://vtium.org/home/security-and-system/).

## Where to start

[See how TetronOS uses vtium](docs/projects.md) and find packages for your own machine.

On Arch Linux, the Arch User Repository (AUR) offers `vtium` for the [latest release](https://github.com/vtium/vtium/releases) and `vtium-git` for the latest commit on `main`. Both enable GPU rendering by default. Each package needs a matching terminfo entry so programs can recognize the terminal.

With an AUR helper such as paru, run `paru -S vtium`. If you use makepkg directly, build the terminfo package first. The release recipes verify the [SSH signature on the release tag](docs/releases/0.1.0-alpha.15.1.md).

```
$ git clone https://aur.archlinux.org/vtium-terminfo.git
$ (cd vtium-terminfo && makepkg -si)
$ git clone https://aur.archlinux.org/vtium.git
$ (cd vtium && makepkg -si)
```

For other distributions and source builds, see [Install vtium on a virtual terminal](docs/install.md).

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

- **Switch away.** Press Ctrl+Alt and the function key for your desktop or another VT. If the keyboard stops responding, [systemd's watchdog](docs/systemd.md#a-hung-vtium-and-the-watchdog) ends a hung vtium after 30 seconds. You can also connect over SSH from another machine.
- **Get a login prompt.** If vtium fails, systemd normally starts getty on that VT. A closed policy or a conflict with another service can prevent this. See [Security and the system](https://vtium.org/home/security-and-system/#with-systemd-and-logind-and-without-them).
- **Restore the previous VT assignments.** From another VT or over SSH, run `sudo vtium console disable --all`. The change takes effect the next time each VT starts. For a single VT, see [Giving vtium a VT](docs/install.md#giving-vtium-a-vt).
- **Boot once without vtium.** Add `vtium.enable=0` to the kernel command line in your boot loader.
- **Uninstall on Arch.** Log out of all vtium sessions first. From your desktop or over SSH, run `sudo systemctl stop 'vtium@*'`, then `sudo pacman -R vtium`. If you installed `vtium-git`, use that package name instead.

See [Find out what went wrong](docs/troubleshooting.md) and [Upgrading and removing](docs/install.md#upgrading-and-removing) for details.

## Guides and reference

| Task | Guide |
|---|---|
| Try vtium without changing your usual login | [Browser demo](docs/try-in-browser.md) or [Try vtium on one VT](docs/tutorial-try-vtium.md) |
| Install vtium | [Arch desktop setup](docs/express-setup.md) or [Installation guide](docs/install.md) |
| Change the text size or colors | [Edit a look](docs/change-the-configuration.md) |
| Combine fonts for different languages | [Choose a font](docs/fonts.md) and [Fonts for other scripts](docs/fonts-for-scripts.md) |
| Assign a keyboard to a screen | [Connect displays and input devices](docs/heads.md) |
| Fix a problem | [Troubleshooting](docs/troubleshooting.md) or [Recover a readable console](docs/get-a-usable-console-back.md) |
| Find a shortcut in the editor | [Editor screens and keys](docs/reference/vtium-config-keys.md) |
| Look up a command or setting | [Configuration](docs/configure.md), [Keys](docs/keys.md), [Configuration keys](docs/config.md), and [vtium.conf file format](docs/head-file.md) |
| Check application compatibility | [Features](docs/features.md), [Modes](docs/modes.md), and [Escape sequences](docs/sequences/index.md) |
| Understand the design | [VTium in depth](docs/vtium-in-depth.md), [Concepts](docs/concepts/index.md), and [Decision records](docs/architecture/INDEX.md) |
| Contribute | [Architecture](docs/architecture.md) and [Contribution guidelines](https://github.com/vtium/vtium/blob/main/CONTRIBUTING.md) |

## Contributing

vtium began as a Rust port of two C programs, kmscon and libtsm. See [Provenance](docs/vtium-in-depth.md#provenance) for the history.

The maintainer uses large language models to write code for vtium, reviews the results, and evaluates them with the project's tests. The [decision records](docs/architecture/INDEX.md) give the reasoning behind each decision in the maintainer's own words.

Contributions are welcome, whether you write them by hand or with a large language model. Each pull request must say how its code was written, and every change goes through the same tests and review. See [CONTRIBUTING.md](CONTRIBUTING.md) for details.

## License

vtium is licensed under the [MIT License](LICENSE). The bundled Unifont glyphs and the parts of Terminus Font in vtium's built-in font are licensed under the SIL Open Font License 1.1, and Unscii-8 is in the public domain. See [COPYING](COPYING) for third-party notices and [the font library](crates/vtium-font/README.md) for details about the built-in fonts.
