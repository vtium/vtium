# Install VTium on a virtual terminal

<a id="install-vtium-and-give-it-vts"></a>

Installing `vtium` brings the console, its configuration editor `vtium-config`, and `vtium-tools`, a set of small terminal programs. The console runs on a virtual terminal (VT), a full-screen Linux console that you reach with Ctrl+Alt and a function key. It needs an x86-64 machine with Linux 6.12 or later. Check your kernel with `uname -r`.

**The install gives vtium every free VT.** Each one switches to vtium the next time it starts. On a machine without a display manager, that includes VT 1. See [What the install does to your VTs](#what-the-install-does-to-your-vts). To try vtium on just one, follow [Try VTium on one VT](tutorial-try-vtium.md).

## Install everything

On **Arch Linux**, use a helper for the Arch User Repository (AUR), such as yay or paru:

```
$ yay -S vtium
```

On **Debian, Ubuntu, Fedora, and openSUSE**, download the packages first:

1. Choose your distribution under [Linux packages](https://packages.vtium.org/#packages), and download the packages of vtium, vtium-config, and vtium-tools.
2. Check the files as their release pages describe. Compare the full [signing key fingerprint](https://packages.vtium.org/#signing-keys) before you import the key.
3. Put all the packages in one folder, and run the command for your distribution in that folder.

| Distribution | Command |
|---|---|
| Debian 13, Ubuntu 24.04 and 26.04 | `sudo apt install ./vtium*.deb` |
| Fedora 44 | `sudo dnf install ./vtium*.rpm` |
| openSUSE Tumbleweed | `sudo zypper install ./vtium*.rpm` |
| Arch Linux, without the AUR | `sudo pacman -U ./vtium*.pkg.tar.zst` |

On Debian and Ubuntu, leave out the file `vtium-tools-vt` if you use the package `vt`. Both packages have a command of that name.

Try the packages in a disposable VM first, and keep a separate login available so that you can [restore the console](get-a-usable-console-back.md). On Fedora and openSUSE, read [the SELinux and removal notes](https://github.com/vtium/vtium-rpm/blob/main/selinux/README.md) before installing.

In the commands on this page, `#` marks a command that you run as root, for example with sudo. `$` marks a command that you run as your own user.

### What each package holds

| Package | What it holds |
|---|---|
| `vtium-console` on Arch Linux, `vtium` on the others | The console, its helpers, its systemd units, and its default fonts |
| `vtium-terminfo` | `xterm-vtium`, the terminal description that programs look up. Install it alone on a machine that you reach over SSH from vtium. |
| `vtium-config` | The [configuration editor](configure.md), which runs as `vtium config`, `vtium-config`, or `vtcfg` |
| `vtium-tools` | [Small programs for any terminal](https://github.com/vtium/vtium-tools): a markdown reader, an [ANSI art viewer](ansi-art.md), and a command that copies text from a script. The copy command also has the names `vtium-clipboard` and `vticlip`. |
| `vtium-tools-vt` | `vt`, the short name of `vtium-tools` |

On Arch Linux, `vtium` holds no program and depends on all of these. On the others, `vtium` is the console and recommends `vtium-config` and `vtium-tools`.

These pages write `vt copy` and `vt art`. On a machine without `vtium-tools-vt`, type `vtium-tools copy` and `vtium-tools art`.

### The console alone

vtium runs without the editor and the tools, from an `/etc/vtium/vtium.conf` that you write by hand. [Configuration keys](config.md) lists what the file can hold, and `vtium check-config` checks it.

On Arch Linux, install `vtium-console` in place of `vtium`. On the others, download only `vtium` and `vtium-terminfo`, and tell the package manager to skip recommended packages:

| Distribution | Command |
|---|---|
| Arch Linux | `yay -S vtium-console` |
| Debian and Ubuntu | `sudo apt install --no-install-recommends ./vtium*.deb` |
| Fedora | `sudo dnf install --setopt=install_weak_deps=False ./vtium*.rpm` |
| openSUSE | `sudo zypper install --no-recommends ./vtium*.rpm` |

On Debian and Ubuntu, that option also leaves out Mesa, and vtium then renders on the CPU. To keep GPU rendering, add `libegl1 libegl-mesa0 libgbm1` to the command.

## Arch Linux

The AUR has a recipe called a `PKGBUILD` for each package, and your helper builds them. Besides `vtium`, you can choose:

| You want | Command |
|---|---|
| Everything, with all of vtium's font sets and their fonts | `yay -S vtium-full` |
| Everything, with the console from the latest commit on `main` | `yay -S vtium vtium-git` |
| The console from `main` alone | `yay -S vtium-git` |
| More font sets for an existing installation | `yay -S vtium-fonts` |
| The terminal description alone | `yay -S vtium-terminfo` |

Name `vtium-git` in the same command as `vtium`, because yay otherwise builds the released console. The console packages conflict with each other, so a machine holds one of them.

If another package on your machine owns `/usr/bin/vt`, pacman refuses `vtium` and names the file. Run `yay -S vtium-console vtium-config vtium-tools` instead, which leaves out the short name `vt`.

Each console package depends on the matching terminfo package. Release builds use `vtium-terminfo` and development builds use `vtium-terminfo-git`.

vtium sets `TERM=xterm-vtium`. SSH forwards that value, so remote applications may display incorrectly if the host lacks this terminfo entry. You can install the entry on a host you manage or have SSH send `xterm-256color`. See [SSH from vtium](https://github.com/vtium/vtium/blob/main/crates/vtium/README.md#ssh-from-vtium).

The `vtium-console` and `vtium-git` recipes enable all nine features below. Run `vtium --version` to check your installed build.

- The `images` feature renders sixel, kitty graphics and iTerm2 inline images.
- The `logind` feature lets the suspend key ask logind, systemd's login manager, to suspend the machine.
- The `gpu` feature builds in the path that renders through the GPU.
- The `bidi` feature lays out right-to-left text, such as Arabic and Hebrew.
- `filters` adds effects such as an amber tint. See [Looks and effects](concepts/looks.md).
- `libseat` lets vtium obtain displays and input devices through seatd in direct mode. Seat mode uses logind and requires both `libseat` and `logind`. See [Direct mode and seat mode](#direct-mode-and-seat-mode).
- `scroll-pan` lets the CPU renderer move existing pixels as you scroll. With three buffers at 1920×1080, it uses about 24 MiB of extra memory. See `scroll-draw` in [Configuration keys](config.md).
- `split` separates device and session management from rendering. A small root process manages the VT and starts sessions. The renderer runs under the `vtium` system account. See [Permissions and security](home/security-and-system.md) for seat mode and exceptions.
- `session-processes` includes `split` and starts a separate process as `vtium-session` for each console. That process interprets application output and maintains the screen. The shared renderer receives screen updates. This requires Linux 6.12 or later with Landlock ABI 6 and both system accounts. Otherwise vtium runs as one root process and logs the reason.

To customize the build, set `VTIUM_FEATURES` when you install, and again for each upgrade. For example, to omit effects, use `VTIUM_FEATURES='images logind gpu bidi libseat scroll-pan session-processes' yay -S vtium`. For source builds, see [From a checkout](#from-a-checkout).

The desktop packages enable hardware acceleration and use three display buffers. If GPU initialization fails, vtium renders the affected display group on the CPU. To disable acceleration, add `no-hwaccel` to `/etc/vtium/vtium.conf`. The packages depend on `libglvnd`, `mesa`, and `seatd` for their shared libraries. Installing `seatd` does not enable its daemon.

The default look uses Cullet Mono when the display has room for it. Smaller screens and minspec builds use bitmap Terminus first. All builds install both fonts and GNU Unifont. The `FONT` setting in `/etc/vconsole.conf` does not select vtium's font. Run `vtium config fonts` to check which fonts your sets still need. See [Choose a font](fonts.md).

### Build with makepkg

Without a helper, build the packages in this order. Review the `PKGBUILD` in each directory before running `makepkg`.

```
$ for p in vtium-terminfo vtium-console vtium-config vtium-tools vtium; do
>     git clone https://aur.archlinux.org/$p.git && (cd $p && makepkg -si) || break
> done
```

Each recipe that builds a release checks the tag's SSH signature against the public key in `allowed_signers`. The recipe `vtium-tools` also builds `vtium-tools-vt`.

The `-git` recipes build from the latest commit on `main`. See the [Arch packaging notes](https://github.com/vtium/vtium-arch#readme) for details about release verification.

### The files

A console package and its terminfo package install these files:

| File | What it is |
|---|---|
| `/usr/bin/vtium` | vtium itself, with its subcommands `vtium console`, `vtium check-config`, `vtium config`, `vtium blank` and `vtium wake` |
| `/usr/bin/vtium-font-helper` | the font helper, which vtium starts to read the fonts of a font set and draw their characters, in a sandbox and never as root. vtium-config starts it too, for its previews. Nobody runs it by hand. |
| `/usr/lib/systemd/system/vtium@.service` | the unit that runs vtium on one VT in place of its getty |
| `/usr/lib/systemd/system/vtium-getty@.service` | the fallback that starts a getty on the VT when vtium fails |
| `/usr/bin/vtium-image` | the image helper, in a build with `images`. It reads an image that a program names by its file. |
| `/usr/lib/sysusers.d/vtium-image.conf` | the image helper's account, in a build with `images` |
| `/usr/lib/sysusers.d/vtium-split.conf` | the accounts `vtium` and `vtium-session`, in a build with `split`. The drawing process runs as `vtium`. With `session-processes`, each console's session process runs as `vtium-session`. |
| `/usr/bin/vtium-gallery` | the image gallery tool, in a build with `images`. It shows PNG images as a grid of thumbnails. |
| `/etc/vtium/vtium.conf.example` | the example configuration. It lists every key at its default, commented out. Then it lists the display groups and rules that vtium runs with when there is no configuration. |
| `/usr/share/vtium/` | vtium's own data. `fonts/` holds the font files of Terminus, Cullet Mono and GNU Unifont, `palettes/` the color schemes, and `looks/` the preset vtlooks. `pointers.svg` holds vtium's pointer pictures. vtium uses these fonts, color schemes and pointer pictures from the first start. See [Choosing what vtium may use](#choosing-what-vtium-may-use) for details. |
| `/etc/vtium/fonts/` | The font sets `terminus`, `cullet-mono`, `jetbrains-mono`, `unifont-icons`, and `unscii-icons`. The `layers/` directory holds the layers they share. |
| `/usr/share/doc/vtium/examples/` | an example udev rule and hwdb fragment. They are documentation, and they are never active. |
| `/usr/share/terminfo/x/xterm-vtium`, `/usr/share/terminfo/v/vtium` | the terminfo entry, under its name and its alias `vtium`, from the terminfo package |
| `/usr/share/licenses/<package>/LICENSE` | the license |
| `/usr/share/licenses/<package>/COPYING` | vtium's authors, and the notices for the third-party code and data that vtium builds in |
| `/usr/share/licenses/<package>/OFL-1.1.txt`, `rgb-license.txt`, `tiny-skia-LICENSE` | the license texts that `COPYING` points to: the SIL Open Font License of Unifont and Terminus, the license of X.Org's color names, and tiny-skia's license. |
| `/usr/share/licenses/<package>/crate-notices.txt` | the copyright and license notices of the crates, the Rust libraries by other authors, that vtium's programs link |

`vtium-config` installs its program, the short name `vtcfg`, a man page, and [completion for three shells](change-the-configuration.md). You can run any `vtium-config` command through `vtium config`. For example, `vtium config tui` and `vtium-config tui` open the same editor.

### Build minspec, the smallest build

minspec is vtium's smallest build. It suits a small machine, such as a single-board computer, a server's screen, or a kiosk. The AUR carries no minspec package. You build minspec from the `vtium-console` recipe instead, or from the `vtium-git` recipe for the tip of `main`. Set `VTIUM_FEATURES` and leave it empty. That build has no images, no logind, no GPU path, and no seat mode:

```
$ VTIUM_FEATURES= yay -S vtium-console
```

minspec renders in the bitmap font set `terminus` when no font is named, because bitmap fonts render fastest. `VTIUM_FEATURES=gpu yay -S vtium-console` builds minspec with the GPU path alone. That build has a feature, so it renders in `cullet-mono` when no font is named, unless its recipe names `DEFAULT_FONT=terminus`. `vtium --version` names the features that vtium was built with, such as `features none` or `features gpu`.

`VTIUM_FEATURES` changes only the features. The package you build keeps everything else that the recipe sets: its dependencies on `libglvnd`, `mesa` and `seatd`, its font sets, and its defaults for `hwaccel` and `display-buffers`. A line in `/etc/vtium/vtium.conf` changes either default. For example, `display-buffers=2` gives each display two buffers. See [config.md](config.md) for the keys.

The repository `vtium/vtium-arch` also keeps four minspec recipes: `vtium-minspec`, `vtium-minspec-gpu`, and their `-git` twins. Its CI builds them to check that minspec still builds.

### vtium-fonts

`vtium-fonts` installs the font sets of vtium's catalog that no console package installs, under `/etc/vtium/fonts/<category>/`, and their layers under `/etc/vtium/fonts/layers/`. It depends on Arch's packages for most of the fonts those sets name, such as `ttf-jetbrains-mono`, `ttf-fira-code`, `noto-fonts` and `terminus-font`. Arch packages four of the fonts nowhere, so `vtium-fonts` carries them in `/usr/share/fonts/vtium/`: Px437 IBM VGA 9×16, Glass TTY VT220, Tiny5 Mono and Unscii-8. Their license texts and a notices file are in `/usr/share/licenses/vtium-fonts/`. The set `dec-vt420` uses the VT420 font, which no vtium package carries, because DEC's glyph designs have no published license. The AUR package `ttf-vt420` installs it, and until then `vtium config` names that package as the one to install. Noto Sans CJK and the Nerd Fonts builds are optional dependencies, because only a few sets use them. The packages that hold vtium list `vtium-fonts` as an optional dependency, so you install it only if you want the whole catalog.

Among its sets are five for scripts whose marks need room above and below the letters: `noto-arabic`, `noto-hebrew`, `noto-indic`, `noto-thai-lao` and `noto-vietnamese`. Four more serve Chinese, Japanese and Korean, one for each region's forms of Han characters: `noto-cjk-sc`, `noto-cjk-tc`, `noto-cjk-jp` and `noto-cjk-kr`. See [Fonts for other scripts](fonts-for-scripts.md) for details.

## From a checkout

Building vtium needs Rust 1.88 or later, and clang. The checkout's `rust-toolchain.toml` names the toolchain that the tests run on. rustup installs that toolchain for you inside the checkout. The first build fetches a Debian sysroot to link against. The sysroot is a copy of a Debian system's libraries, with glibc 2.36. Because vtium links against it, the binaries run on any distribution with that glibc or a newer one. See [tools/arm/README.md](https://github.com/vtium/vtium/blob/main/tools/arm/README.md) for details.

On a machine with systemd and logind, `make vt-shell` builds vtium, picks a free VT, and asks for sudo. Then it runs your own shell in vtium on that VT, until you exit the shell. It installs nothing. [The tutorial](tutorial-try-vtium.md#without-a-package) walks through it. [vt-review.md](vt-review.md) describes it, along with the other runs on a VT that a checkout offers.

```
$ make vt-shell
```

To install a branch of your own as a package, point the `vtium-git` recipe at your checkout. makepkg builds the branch's last commit, so commit first:

```
$ VTIUM_GIT_URL=file:///home/me/src/vtium VTIUM_GIT_BRANCH=my-branch makepkg -si
```

See [Where to find vtium](projects.md) for packages and projects that use vtium. [The issue for Fedora, RHEL, Debian and Ubuntu](https://github.com/vtium/vtium/issues/378) and [the issue for Alpine, Void and Artix](https://github.com/vtium/vtium/issues/377) track other distributions. On another distribution, a package build can call two make targets:

- `make install DESTDIR=DIR PREFIX=/usr` stages under DIR the files of the console package.
- `make install-terminfo DESTDIR=DIR PREFIX=/usr` stages the terminfo entry.

Both targets require a staging directory. They reject an empty `DESTDIR` and any path that resolves to `/`, so they cannot install directly onto the host. See the [Arch packaging recipes](https://github.com/vtium/vtium-arch) for examples.

Use `FEATURES='...'` to select optional features. By default, `make install` enables none. Use `FRITS='...'` to choose font sets. The defaults are `terminus`, `cullet-mono`, `jetbrains-mono`, `unifont-icons`, and `unscii-icons`, with their shared layers. The install includes the Terminus, Cullet Mono, and Unifont files.

`make install-fonts` stages the additional font sets from `vtium-fonts`. It writes the package's activation list to `share/vtium/batch.d/vtium-fonts.conf` under `PREFIX`. The Arch recipe sets `PREFIX=/usr`.

Three build variables set the defaults.

| Variable | Values | Setting |
|---|---|---|
| `HWACCEL` | `on` or `off` | `hwaccel` |
| `DISPLAY_BUFFERS` | `1`, `2`, or `3` | `display-buffers` |
| `DEFAULT_FONT` | `cullet-mono` or `terminus` | Font set to use when none is specified |

If you omit `DEFAULT_FONT`, the default is `cullet-mono` with optional features and `terminus` without them. A plain `cargo build --profile minspec` uses Terminus. The Arch recipes specify `FEATURES`, `HWACCEL`, and `DISPLAY_BUFFERS` and use the default `FRITS` list.

Some package builds run with no network, as Debian's does. Such a build takes the crates that vtium builds with from the release:

- Each GitHub release from v0.1.0-alpha.6 on carries an archive, `vtium-VERSION-vendor.tar.zst`. VERSION is the release's version without its leading v. The archive's SHA-256 is in `vtium-VERSION-vendor.tar.zst.sha256`.
- The archive holds the source of every outside crate in `Cargo.lock`, for every architecture. It also holds a `.cargo/config.toml` that tells Cargo to read those crates from `vendor/`.
- Unpack the archive at the top of the release's source tree, beside `Cargo.toml`, with `tar -xf vtium-VERSION-vendor.tar.zst -C DIR`. It adds `vendor/` and `.cargo/config.toml`, and it replaces none of vtium's files. `make install` and `cargo build --offline --locked` then build with no network.

Each release from 0.1.0-alpha.11 on carries more files, which the same workflow makes from the tagged commit:

- `vtium-VERSION.tar.gz` and `vtium-VERSION.zip` hold the release's source, made with `git archive`. The same commit always gives the same bytes, so a recipe can pin their checksums.
- `vtium-VERSION-dependencies.tsv` lists each crate in the vendor archive with its version, source, license and checksum.
- `SHA256SUMS` lists the SHA-256 of the vendor archive and of each file above.

To check a download, put it beside `SHA256SUMS` and run `sha256sum --check --ignore-missing SHA256SUMS`. Each file also has a build provenance attestation, which shows that vtium's release workflow made the file from the tagged commit. With the [GitHub CLI](https://cli.github.com/), `gh attestation verify vtium-VERSION.tar.gz --repo vtium/vtium` checks a file's attestation. Releases from 0.1.0-alpha.15 on are immutable on GitHub, so once a release is published, its files and its tag never change. GitHub also makes an attestation for each of these releases. `gh release verify vVERSION --repo vtium/vtium` checks the release's attestation, and `gh release verify-asset vVERSION FILE --repo vtium/vtium` checks that a downloaded file is one the release carries. The "Source code" links that GitHub adds to every release page are made on the fly, so `SHA256SUMS` does not list them.

A CI workflow makes these files before the release is published. The workflow builds vtium offline from the vendor archive, then attaches the files to the release. In a checkout, `make vendor-archive` writes the same files for the commit you have checked out. `make vendor-archive-check` also checks them against `SHA256SUMS` and the commit, and builds vtium offline from the vendor archive.

With `split` or `session-processes` in `FEATURES`, `make install` also stages the sysusers file `vtium-split.conf`, from which `systemd-sysusers` creates the accounts `vtium` and `vtium-session`. A package's install runs `systemd-sysusers` for you. Without systemd, create the account `vtium` yourself, as a system account with home `/` and no login shell, and with `session-processes` the account `vtium-session` the same way. See [systemd.md](systemd.md#the-privilege-splits-accounts) for details.

With both `libseat` and `logind` in `FEATURES`, `make install` also stages a second unit, `vtium-seat@.service`, and the PAM file `/etc/pam.d/vtium`. These two files run vtium in seat mode, which [Direct mode and seat mode](#direct-mode-and-seat-mode) describes. See [systemd.md](systemd.md) for details.

`make install-tree` stages the programs, helpers, systemd units, terminfo entry, example configuration, and font sets under `target/install-tree`. You need `tic` to compile the terminfo entry. The VM tests use this tree. The default target is `x86_64-unknown-linux-gnu`. For ARM64, run `make install-tree INSTALL_TARGET=aarch64-unknown-linux-gnu`.

## What the install does to your VTs

- On a machine with no display manager, vtium runs on VT 1 from the next boot, in place of its getty. VT 1 is where the kernel shows the boot messages. So vtium takes over the screen where the boot appeared.
- On a machine with a display manager, VT 1 stays the display manager's. vtium takes only the other free VTs.
- On each other free VT from 2 to 6, vtium also runs from the next boot, and waits at its login prompt there.

From boot, a vtium holds each of these VTs open. Some display managers put a new desktop session on the first VT that nobody holds open, as SDDM 0.20 and later does. Such a display manager passes vtium's VTs by, and uses VT 7 or above. Each of vtium's VTs runs one vtium from boot, and each vtium uses memory while it waits. See [the issue about the display manager that took vtium's VT](https://github.com/vtium/vtium/issues/370).

The install message shows what `vtium console` did. It names each VT that it left alone, and why. An upgrade changes no VT, so if you gave the VTs back, they stay back.

vtium may have taken your VTs in a release that did not yet start vtium at boot on each VT it takes. On such a machine, `vtium console status` names the VTs that nothing holds open at boot. Run `sudo vtium console enable --direct --all` again, and vtium then starts at boot on those VTs. [Giving vtium a VT](#giving-vtium-a-vt) shows how you change the choice.

`vtium console` refuses to change anything in three cases:

- while `kmscon` holds the template link `/etc/systemd/system/autovt@.service`. The template link names the console that logind starts on a VT with no link of its own.
- while `loginctl` cannot say which sessions run.
- on a machine not booted with systemd, such as a chroot that an installer prepares.

The install still succeeds. Its message then says that vtium took no VT, and gives the reason. It also names the command to run once the reason is gone:

```
# vtium console enable --direct --all
```

On a machine where `kmscon` holds the template link, read [Moving from another KMS/DRM VT](#moving-from-another-kmsdrm-vt) first.

### Direct mode and seat mode

vtium can run on a VT in two ways. The install turns on the first:

- In direct mode, vtium opens the screen and the keyboards itself, as root. Where seatd runs, a vtium built with `libseat` gets them from seatd instead. Each login at vtium's prompt gets an active logind session on seat0, just as a login at a getty does. So sound, removable disks, and the actions that polkit allows the active session all work as usual. The unit is `vtium@.service`.
- In seat mode, vtium gets the screen, the keyboards and VT switching from logind, through libseat. logind is the service that manages logins and seats. Each login gets a logind session with no seat. polkit then asks for an administrator's password for more actions, such as powering off. udev gives that session no devices, such as sound cards. The unit is `vtium-seat@.service`, or `vtium-seat-split@.service` where vtium can split into two processes. Only a build with both `libseat` and `logind` ships these units. The console packages are built that way by default. The minspec packages are not, so they do not ship it. When you build from the `vtium-console` recipe with your own `VTIUM_FEATURES`, the package ships this unit only if `VTIUM_FEATURES` names both `libseat` and `logind`.

You can tell which mode a VT runs in from `vtium console status`, and from `loginctl`. See [What you see in each mode](concepts/seats-and-sessions.md#what-you-see-in-each-mode) for examples of both, and for what you see in seat mode.

A VT runs one mode at a time. To ask which mode fits your machine, run `vtium console enable` with no mode. It changes nothing. It says what it finds, which mode it recommends and why, and the command to run. When another program holds the VT you name, the advice names that program, and it offers no command for that VT. `vtium console status` shows you which VTs are free. To move every VT that vtium has to seat mode, and back:

```
# vtium console enable --seat --all
# vtium console enable --direct --all
```

`vtium console enable --seat` refuses, and changes nothing, in these cases:

- on a vtium built without `libseat` and `logind`;
- when `vtium-seat@.service` is missing or masked;
- when `/etc/pam.d/vtium` is missing;
- on a machine where logind manages no seat0.

VT 6 is logind's reserved VT. While vtium runs on VT 6 in one mode, `vtium console enable` does not move VT 6 to the other mode. The next switch to VT 6 would end its sessions. Instead, it tells you how to go ahead.

### When vtium fails on a VT

Each VT that vtium takes keeps its own getty as the fallback. If vtium fails on a VT, the VT's fallback starts that VT's getty, so you have a login prompt there. [VTs that other programs hold](#vts-that-other-programs-hold) describes the one case where the fallback starts nothing.

vtium also steps aside for systemd's rescue and emergency modes, as a getty does. When systemd enters either mode, it first stops vtium on every VT. The rescue shell then asks for root's password on the VT that is shown.

### Turning vtium off for one boot

To start a machine once without vtium, add `vtium.enable=0` to the kernel command line in your boot loader. vtium then exits as soon as it starts, before it touches the screen. Under the open policy, each VT's getty fallback gives you a login prompt.

Under the closed policy, the key still turns vtium off, but no login prompt starts on vtium's VTs. A login prompt would accept any keyboard, which the closed policy forbids. If you run a closed vtium.conf, set a password on your boot loader, so that nobody else can edit the kernel command line. See [Turning vtium off for one boot](systemd.md#turning-vtium-off-for-one-boot) for what vtium does under each policy.

The key also works with or without systemd. Without systemd, your init system chooses what runs on the VT after vtium exits. With systemd, you can instead put `systemd.unit=rescue.target` on the kernel command line. That boots into rescue mode, and vtium steps aside for it.

**Note:** Masking vtium's unit, as with `systemd.mask=vtium@tty2.service`, does not turn vtium off on every VT. logind starts vtium through the template link `autovt@.service`. A mask does not reach a unit that systemd loads through a link. After the install, VT 1 also has no getty enabled. So a mask of `vtium@tty1.service` leaves VT 1 with no console.

### The kernel's messages

The kernel draws its own text on a VT through fbcon, the framebuffer console. vtium renders over fbcon on the VTs that it holds. It leaves fbcon to draw every other VT, so a getty and the rescue shell still show their text. fbcon draws nothing on vtium's VT, so vtium shows the kernel's messages itself. It shows each message from the kernel whose level is warning or more severe. It shows them on the boot display, over the console. It never writes them into a session's screen. `quiet` or `loglevel=3` on the kernel command line lets fewer messages through, and vtium then shows fewer too.

Plymouth, the boot splash program, shows the kernel's messages itself while it runs. The vtium.conf key `kernel-messages` decides who shows them then:

| Value | What vtium does |
|---|---|
| `after-plymouth` | the default: vtium leaves the messages to Plymouth while Plymouth runs, and shows them itself once Plymouth has quit. On a machine without Plymouth, vtium shows them from its start. |
| `always` | vtium shows the messages whether Plymouth runs or not. |

At a kernel panic, the kernel stops every program, vtium included. The screen then shows the kernel's own panic screen, on a kernel and a display driver that support one. [The boot issue](https://github.com/vtium/vtium/issues/266) tracks starting vtium earlier, from the initramfs, so that it shows the boot from its first second.

## Giving vtium a VT

The package's install has already run `vtium console enable --direct --all`. You can change that choice at any time with `vtium console`. It gives one VT or every VT to vtium, and it takes them back. It changes which console systemd starts on a VT at boot. It also changes which console logind starts when you switch to a VT where nothing runs. Each call of `enable` or `disable` takes one VT by its number, or `--all`. `enable` and `disable` need root. `status` runs as any user.

First see what each VT runs now:

```
$ vtium console status
```

[Reading vtium console status](troubleshooting.md#reading-vtium-console-status) explains its columns.

To give vtium only one VT, VT 3 in this example, first take every VT back with `disable --all`, as shown below. Then run:

```
# vtium console enable --direct 3
```

vtium is then VT 3's console from the VT's next start. systemd starts `vtium@tty3` there at boot, in place of the getty that `enable` disables. `enable` prints the command that starts vtium now. Log out of VT 3, and run that command from another VT or over ssh. Then press Ctrl+Alt+F3:

```
# systemctl start vtium@tty3.service
```

**Note:** `vtium console` starts and stops nothing. Starting vtium on a VT stops the getty there, and stopping vtium ends every session on its VT, including the one you type in. Each verb prints the `systemctl` command that makes its change now. A restart of vtium, unlike a stop, keeps the sessions running.

To give vtium every free VT again, as the install does:

```
# vtium console enable --direct --all
```

`enable --all` links the template link, `/etc/systemd/system/autovt@.service`, to vtium. logind follows the template link on every VT without a link of its own. `enable --all` also runs `enable N` on each free VT from 1 to 6. So systemd starts vtium on each of those VTs at boot, in place of the getty that `enable` disables. vtium then holds each of them open from boot. `enable --all` leaves these VTs alone, and names each one:

- a VT that another program uses now, or will claim at the next boot, as the next section describes.
- a VT where `kmscon` is enabled, linked, or running.
- a VT that the development install holds. See [The development VT](vt-review.md#installing-vtium-on-a-vt) for details.
- a VT whose own link, `/etc/systemd/system/autovt@ttyN.service`, names another console.
- a VT above 6. logind starts no console there by itself. `enable N` gives vtium such a VT at boot.

VT 6 is logind's reserved VT. logind starts a console there at every switch, even while the VT is in use. `enable 6` and `enable --all` refuse while someone is logged in on VT 6. They go ahead when that login is inside a vtium running there. A getty that waits at its login prompt on VT 6 holds no session, so both commands go ahead. The next switch to VT 6 then stops that getty. `enable --all` also refuses when VT 6 has no link of its own and `kmscon` or the development install is enabled or running there. It refuses rather than passing VT 6 by.

### VTs that other programs hold

`vtium console` follows common convention. On a machine with a display manager, VT 1 stays the display manager's and its getty's, and vtium takes other VTs. systemd's preset and the display managers' own units leave VT 1 that way.

vtium never takes a VT that your system is set up to give to another program. That program is either a unit enabled at boot that claims the VT, or an enabled display manager. A program running on a VT now holds that VT as well. But what runs now never frees a VT. `enable N` refuses a VT that another program holds, and `enable --all` passes it by. Both say what holds the VT, and how vtium knows. These hold a VT:

- An enabled display manager holds VT 1, whatever VT the display manager uses now. vtium knows that a display manager is enabled in one of two ways. Either `/etc/systemd/system/display-manager.service` links to it, or a unit that starts at boot runs a display manager that vtium knows by name. An example of the second is ly's `ly@tty2`, which ly enables without that link.
- A unit that starts at boot holds a VT when it names the VT's getty in `Conflicts=`. For example, Arch's `sddm.service` names `getty@tty1.service`.
- A graphical session or a greeter on the VT now holds it. vtium asks logind for these.
- A program whose controlling terminal is the VT now holds it, with or without a logind session. An example is the X server that SDDM's X11 greeter runs on VT 2. The controlling terminal is the terminal that the kernel ties a program's session to. vtium reads it from `/proc`. A getty on the VT and a login on the VT do not count.
- Another console running on the VT now holds it, such as `fbterm@tty4.service`.
- A unit that starts at boot and runs on the VT holds it, such as `cage@tty3.service` or a unit with `TTYPath=/dev/tty9`.
- Your display manager's own configuration holds the VT that it starts its greeter on. vtium reads LightDM's `minimum-vt`, which is 7 unless you set it, greetd's `vt`, and SDDM's `MinimumVT`.

More than one reservation can apply. For example, SDDM might show its login screen on VT 2 while still reserving VT 1. Check the reasons below the table in `vtium console status`.

If vtium fails on a VT, its fallback starts that VT's getty again, so that you have a login. The fallback never does this when the getty's start would stop another program. For example, starting `getty@tty1` would stop a display manager whose unit conflicts with it. Then the VT is left without a console, and `journalctl -b -u vtium-getty@tty1.service` says why. To find out why vtium failed, log in on another VT or over ssh. See [A VT that shows a getty](troubleshooting.md#a-vt-that-shows-a-getty) for details.

On a machine where another terminal, such as `kmscon`, holds the template link or runs on your VTs, read [Moving from another KMS/DRM VT](#moving-from-another-kmsdrm-vt) before you run `enable --all`.

Before `enable` changes anything, it records what each VT had, in `/var/lib/vtium/console/`. `disable` puts back exactly that:

```
# vtium console disable 3
# vtium console disable --all
```

`disable 3` takes vtium off VT 3's boot list. It removes VT 3's own link to vtium, and gives VT 3 back the getty it had. `disable --all` does that on every VT. After `enable --all`, though, logind still starts vtium on VT 3 through the template link. It does so whenever you switch to VT 3 while nothing runs there, and `disable 3` tells you so. Only `disable --all` points the template link back where it pointed before.

[crates/vtium/README.md](https://github.com/vtium/vtium/blob/main/crates/vtium/README.md#setting-it-up) gives the full rules. On a machine that was not booted with systemd, `vtium console` changes nothing, and says so. There you replace a VT's getty entry with one that runs `vtium --vt=ttyN --no-switchvt`, in the way your init system runs the getty. [Giving vtium a VT without systemd](systemd.md#giving-vtium-a-vt-without-systemd) shows how for sysvinit, OpenRC, and runit.

## Moving from another KMS/DRM VT

Other terminals also render on a VT through [KMS/DRM](https://en.wikipedia.org/wiki/Direct_Rendering_Manager), the modern graphics interface. `kmscon` is one of them. Such a terminal starts on a VT in one of two ways:

- from a unit enabled at boot for that VT;
- from the template link `/etc/systemd/system/autovt@.service`, which logind follows when you switch to a VT that nothing runs on.

`vtium console` passes by every VT where another terminal is enabled at boot or still runs. See [VTs that other programs hold](#vts-that-other-programs-hold) for details. So take those VTs back from the other terminal first. Do this from a desktop terminal or over ssh, after you log out of each VT where the other terminal runs. With `kmscon`, whose unit is `kmsconvt@.service`:

```
# systemctl disable kmsconvt@.service
$ systemctl list-units 'kmsconvt@*'
# systemctl stop kmsconvt@tty2.service
# vtium console enable --direct --all
```

Run the `stop` line for each VT that `list-units` shows. For another terminal, put its own unit's name in place of `kmsconvt@`. `systemctl disable` stops nothing. Logging out of a VT leaves the terminal running there.

`vtium console enable --direct --all` refuses while the template link names `kmscon`'s unit. So on such a machine, the package's install gives vtium no VT until you do this. The template link may name another terminal's unit instead. Then `enable --all` records the link before it points the link at vtium, and `disable --all` points it back.

You can remove `kmscon` afterwards with `pacman -R kmscon`, if you want to. vtium needs nothing from it. vtium never reads `/etc/kmscon/kmscon.conf`. But vtium takes the keys that `kmscon` used. So you can copy that file to `/etc/vtium/vtium.conf` by hand, and check it with `vtium check-config`. [config.md](config.md) lists every key that vtium reads. [crates/vtium/README.md](https://github.com/vtium/vtium/blob/main/crates/vtium/README.md#sharing-vts-with-kmscon) says when to keep `kmscon-terminfo`.

## Choosing what vtium may use

A file can be installed on your machine without being active in vtium. This applies to fonts, color schemes, color maps, shaders, and pointer themes. An active resource must also pass the [trust checks](concepts/resources.md). Root must own the file and its parent directories. Nobody else can write to them. The path cannot contain symbolic links, and the filesystem must stay mounted.

**To add a font from your home folder**, run `vtium config tui`. Open **Fonts** with Alt+N and press Space on a family or style. Confirm the copy when prompted. Press Ctrl+S to review the draft, then Ctrl+S again to save. Save uses sudo to copy the selected files into `/usr/local/share/fonts` and activate the copies. Your originals stay in place.

![The Fonts tab shows DejaVu Sans Mono Regular, its file location, and the writing systems it supports.](figures/howto-activate-family.png)

Press `h` to hide a family without deactivating it. The setting applies immediately to your lists. Existing font sets keep working. See [Choose a font](fonts.md).

**To use the command line**, run `vtium config fonts --files` to check each file's location, activation state, and permissions. For a system font, supply its full path.

```
$ vtium config activate /usr/share/fonts/TTF/JetBrainsMono-Regular.ttf --install
```

For a font in your home directory, copy it first. The first command requests confirmation before copying or replacing the system file. The copy belongs to root and has mode 0644.

```
$ vtium config fonts --install-system ~/.local/share/fonts/MyMono.ttf
$ vtium config activate /usr/local/share/fonts/MyMono.ttf --install
```

**`--install` installs the whole draft.** Omit it to stage changes, inspect them with `vtium config diff`, and run `vtium config install` when ready. For a pointer theme, supply the directory, such as `/usr/share/icons/Adwaita`.

Use `vtium config activate --needed` or press Shift+A on **Fonts** to activate installed, trusted fonts that your configuration needs. Both leave deliberately deactivated fonts alone. To deactivate a file, run `vtium config deactivate PATH` and review the affected looks. The built-in font is always active.

**To check the active list**, run `vtium config active`. A fresh install uses the packaged resources and the console font named in `/etc/vconsole.conf` until you create `/etc/vtium/batch.conf`. The first activation keeps those defaults. Packages can also supply lists in `/usr/share/vtium/batch.d/`. For example, `vtium-fonts.conf` activates the listed fonts as you install them.

Administrators can override a package's list in `/etc/vtium/batch.d/` or deactivate an individual path with a `-` line in `batch.conf`. See [Active fonts](fonts.md#active-fonts). Each display group rereads the list at the next login or [reload](configure.md#the-file).

## Upgrading and removing

**From 0.1.0-alpha.18 or earlier, remove vtium and install it again.** The packages have changed, and `/etc/vtium/vtium.conf` stays where it is.

On Arch Linux, your AUR helper upgrades vtium with your other packages. Direct downloads bring no updates, so on the others, download the new packages and run the install command again.

Upgrading leaves running sessions on the previous version until vtium restarts on their VT. To use the new build on VT 3 in direct mode, run the command below from another VT or over SSH. A normal restart preserves the session processes, but you may lose scrollback. See [Keeping sessions through a restart](concepts/how-vtium-works.md#keeping-sessions-through-a-restart).

```
# systemctl restart vtium@tty3.service
```

When `/etc/vtium/batch.conf` exists, the upgrade also activates the resources the new version ships, such as a new shader, and keeps the earlier file as `batch.conf.bak`. A resource you deactivated stays inactive. See [After an upgrade](concepts/resources.md#after-an-upgrade) for details.

Before removing vtium, save your work and log out of each vtium session. **Stopping the service ends any remaining sessions.** From your desktop, another VT, or SSH, list the active units and stop each one. The example uses VT 3 in direct mode.

```
$ systemctl list-units 'vtium@*'
# systemctl stop vtium@tty3.service
```

Then remove everything that the install brought:

| Distribution | Command |
|---|---|
| Arch Linux | `sudo pacman -Rs vtium` |
| Debian and Ubuntu | `sudo apt remove 'vtium*'` |
| Fedora | `sudo dnf remove 'vtium*'` |
| openSUSE | `sudo zypper remove 'vtium*'` |

On Arch Linux, `-s` removes the packages that `vtium` brought. Without it, pacman removes the empty package `vtium` and the console stays. pacman also keeps each package that you installed by name, with makepkg, or from a file. List what is left with `pacman -Qq | grep vtium`, and remove those by name.

The removal script runs `vtium console disable --all`. It restores previous VT assignments and removes the saved records, but leaves running services alone. You can remove the empty `/var/lib/vtium/console/` directory. If you replace one console package with another on Arch Linux, the new one enables itself on the free VTs. If you already removed the package, see [Removing vtium](https://github.com/vtium/vtium-arch#removing-vtium).

## Sharing VTs with kmscon

`kmscon` and vtium can each keep VTs of their own on one machine. A VT can have its own link, `autovt@ttyN.service`, and that link wins over the template link. To give `kmscon` a VT that vtium holds, VT 3 in this example, first take VT 3 back from vtium. Then link VT 3 to `kmscon`:

```
# vtium console disable 3
$ vtium console status
# systemctl disable getty@tty3.service
# ln -s /usr/lib/systemd/system/kmsconvt@.service /etc/systemd/system/autovt@tty3.service
# systemctl daemon-reload
```

`disable 3` gives VT 3 back the getty it had. See [Giving vtium a VT](#giving-vtium-a-vt) for details. Run the `systemctl disable getty@tty3.service` line only where `status` then shows a getty at boot on VT 3. A getty that systemd starts at boot holds the VT, and logind then starts nothing there.

The new link does two things. It keeps logind from starting vtium on VT 3 through the template link after `enable --all`. It also gives VT 3 to `kmscon`, whatever the template link names. logind starts `kmscon` the next time you switch to VT 3 while nothing runs there. A vtium that still runs on VT 3 keeps the VT until you stop it. [crates/vtium/README.md](https://github.com/vtium/vtium/blob/main/crates/vtium/README.md#sharing-vts-with-kmscon) gives the way back, and the other direction.
