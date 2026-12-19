# Build and run vtium locally

Run every command on this page from the top of your checkout, as yourself. Only the runs on a virtual terminal need root, and they ask sudo for it themselves.

## Build the workspace

Building needs Rust and clang. The checkout's `rust-toolchain.toml` names the Rust toolchain, and rustup installs it the first time you run cargo in the checkout. See [From a checkout](../install.md#from-a-checkout) for the rest of what a build needs.

```sh
cargo build --workspace
```

The debug binaries land in `target/debug/`, or in `$CARGO_TARGET_DIR/debug/` when you set that variable. `vtium` is the console, and `vtium-config` is the tool that sets up its fonts and settings. CONTRIBUTING.md lists the other [commands you'll use](https://github.com/vtium/vtium/blob/main/CONTRIBUTING.md#commands-youll-use).

## Run vtium-config against a throwaway configuration

vtium-config reads `/etc/vtium/vtium.conf`, and it keeps your drafts under `~/.config/vtium/` and `~/.local/state/vtium/`. To try a change without touching either, point it at a scratch directory. The option `--configdir` takes the place of `/etc/vtium`, and the XDG variables move the drafts:

```sh
scratch=$(mktemp -d)
mkdir "$scratch/etc"
export XDG_CONFIG_HOME=$scratch/config XDG_STATE_HOME=$scratch/state XDG_DATA_HOME=$scratch/data XDG_CACHE_HOME=$scratch/cache
cargo run -q -p vtium-config -- --configdir "$scratch/etc" tui
```

The last command opens the full-screen tool, the TUI, in your terminal. Leave `HOME` as it is, because rustup finds its toolchains under `HOME`. With a new `HOME`, the first `cargo run` downloads the whole toolchain again.

The commands of the command line take the same option. For example, this writes a draft in the scratch directory and reads the setting back:

```sh
cargo run -q -p vtium-config -- --configdir "$scratch/etc" set font-size 20
cargo run -q -p vtium-config -- --configdir "$scratch/etc" get font-size
```

`cargo run -q -p vtium-config -- --help` lists every command. Save in the TUI and the command `install` both run `sudo vtium-config apply` to write the configuration as root, so leave them out of a throwaway run. A draft is enough to see every screen. Remove the scratch directory with `rm -rf "$scratch"` when you are done.

`make tui-demo` is a quicker way to look at every screen with sample data. It opens the TUI on the machine the screen tests use, in a throwaway home directory that it removes when the TUI quits. `FIXTURE=large` opens a machine with many displays and fonts, and `FIXTURE=book` the laptop of the design notes. See [tools/tui-review/README.md](https://github.com/vtium/vtium/blob/main/tools/tui-review/README.md) for details.

## Run the console on a VT

The console runs on a Linux virtual terminal (VT), one of the text screens you switch to with Ctrl+Alt and a function key. It cannot run inside a terminal window on your desktop. A run on a VT needs sudo, systemd and logind, and a VT that nothing else holds. Run each of these targets as yourself, never under sudo. Each target asks sudo for the steps that need root, and `make vt-install` refuses to start as root.

| Command | What it does | What it needs |
|---|---|---|
| `make vt-shell` | Builds the console, takes a free VT, and runs your own shell in vtium there until you exit the shell. It installs nothing. | sudo, a free VT |
| `make vt-login` | Runs vtium with a login prompt on a free VT, until the first logout. | sudo, a free VT |
| `make vt-dev-console` | Builds the console that `make vt-install` installs, into `target/vt-dev/x86_64-unknown-linux-gnu/minspec/vtium`. It runs nothing. | clang |
| `make vt-install VT=N` | Installs a development build as `vtium-dev` on VT N in place of its login prompt, started at every boot. `make vt-uninstall VT=N` puts the login prompt back. | sudo, a VT you give up to it |

A run takes the VT that `make vt-install` set up, when there is one. Otherwise it takes the first free VT of 5, 6, 4, 3 and 2, and `VT=N` names another. The run prints which VT to switch to, and which key brings you back. `DRY_RUN=1` prints each command without running it. See [Running it](../vt-review.md#running-it) and [Installing vtium on a VT](../vt-review.md#installing-vtium-on-a-vt) for details.

## Run the console in tier 3's virtual machine

Tier 3 installs vtium in a pinned Arch Linux guest under QEMU/KVM and starts it on a VT, as a real system would. It then compares screen captures with their baselines, the saved results a test expects. It needs no root and no free VT, so it shows the console starting without giving up a VT of your own. The host needs `qemu-system-x86_64` with `/dev/kvm`, `qemu-img`, `xorriso`, `gpg`, `curl`, `tic`, `git` and Python 3.12 or later.

The install tree carries font files that two targets stage first, once. `make font-files` fetches Terminus and Unifont, and `make cullet-mono` builds the font Cullet Mono, which needs FontForge and Python. Both need the network the first time.

```sh
make font-files cullet-mono
make tier3-minimal
make tier3 VARIANTS="2d-1280x800"
```

`make tier3-minimal` runs the smallest machine, with 1 vCPU and 512 MB, and takes a few minutes. `make tier3` runs the five default variants, and `VARIANTS` names others. The first run fetches and prepares the guest image. The report lands in `target/tier3/report.json`, and each variant's captures in `target/tier3/run/<variant>/`. See [tools/tier3/README.md](https://github.com/vtium/vtium/blob/main/tools/tier3/README.md) for every variant.

To test vtium-config on VT 5 in the guest, use `make tier3 CASE=looks/` for all Looks cases or `make tier3 CASE=looks/try-a-size-of-a-look-on-the-console` for the size trial. The name matches the start of a path under [the acceptance cases](https://github.com/vtium/vtium/tree/main/crates/vtium-config/tests/acceptance), without the `.case` suffix.

## Install a branch on a test machine

vtium's Arch packages are built from recipes kept in the repository [vtium/vtium-arch](https://github.com/vtium/vtium-arch). Its `vtium-git` recipe can build any branch of any clone. makepkg builds the branch's last commit, so commit first. On the test machine, in the folder of the `vtium-git` recipe, run:

```sh
VTIUM_GIT_URL=file:///home/me/src/vtium VTIUM_GIT_BRANCH=my-branch makepkg -si
```

`VTIUM_GIT_URL` can also name a clone that the test machine fetches over the network, such as your fork on GitHub. The package then needs a VT, which [Giving vtium a VT](../install.md#giving-vtium-a-vt) describes. On a distribution other than Arch, `make install DESTDIR=DIR PREFIX=/usr` stages the files a package ships. See [From a checkout](../install.md#from-a-checkout) for details.

Next: [Find a string vtium shows](find-a-string.md). See also [Check a change before it lands](check-a-change.md).
