# Set up VTium on an Arch desktop

You can keep your desktop running and switch to vtium for a full-screen terminal. This setup assumes Arch Linux with systemd, a GPU, and a display manager such as SDDM. You can use it with KDE Plasma or another desktop.

A virtual terminal (VT) is one of the screens you reach with Ctrl+Alt and a function key. The package enables vtium on every free VT, usually among VTs 2 through 6 on a desktop. If you want to try just one, follow [Try vtium on one VT](tutorial-try-vtium.md).

## Before you start

Open a terminal on your desktop, such as Konsole. Run `loginctl list-sessions` and find the TTY for your desktop session. Write down how to switch back. For example, if your desktop runs on `tty2`, press Ctrl+Alt+F2 to return.

If you already use vtium, back up your configuration before making changes. Pick a new name for the backup if `/root/vtium-before` already exists.

```
$ sudo cp -a /etc/vtium /root/vtium-before
```

The backup covers the system files. Your personal draft is separate. Run `vtium config diff` to check for unsaved work. Use `vtium config revert` only if you want to discard that work and start from the installed configuration.

## Install vtium and its fonts

With an Arch User Repository (AUR) helper such as paru or yay, install the following packages.

```
$ paru -S vtium vtium-fonts ttf-nerd-fonts-symbols-mono
```

If you prefer makepkg, build the terminfo package first so that programs recognize vtium. The release recipes verify the [SSH signature on the release tag](releases/0.1.0-alpha.15.1.md).

```
$ git clone https://aur.archlinux.org/vtium-terminfo.git
$ (cd vtium-terminfo && makepkg -si)
$ git clone https://aur.archlinux.org/vtium.git
$ (cd vtium && makepkg -si)
$ git clone https://aur.archlinux.org/vtium-fonts.git
$ (cd vtium-fonts && makepkg -si)
$ sudo pacman -S ttf-nerd-fonts-symbols-mono
```

The `vtium` package includes Cullet Mono, the default font. The optional `vtium-fonts` package adds more font sets and installs fonts such as JetBrains Mono. The symbols package supplies icons for shell prompts.

A **font set** combines fonts for different roles, such as regular text, bold text, symbols, and emoji. The `vtium-fonts` package activates the fonts it lists in `/usr/share/vtium/batch.d/vtium-fonts.conf` once their files are installed. See [Choose a font](fonts.md) for details.

Installation leaves your current sessions running. vtium reserves VT 1 for the display manager, even if the login screen appears on another VT. Your desktop keeps its VT. Each free VT switches to vtium the next time it starts. See [VTs that other programs hold](install.md#vts-that-other-programs-hold).

## Choose the font (optional)

Skip this step to start with Cullet Mono. To use the `monoid` font set instead, run the following command from your desktop.

```
$ vtium config set font-name monoid --install
```

`vtium config` edits your personal draft. The `--install` option checks and installs the **whole draft**, including earlier changes. You may need to enter your password for sudo. The system configuration lives in `/etc/vtium/vtium.conf`.

By default, the Arch desktop package enables GPU rendering and sizes the text to fit the display. See [Configure vtium](configure.md) and [Configuration keys](config.md) to adjust these settings.

## Start vtium and log in

Choose a VT that your desktop and login screen leave free. For example, press Ctrl+Alt+F3 for VT 3. On an idle VT, logind starts vtium and you see a login prompt. Log in with your usual username and password. From the next boot, vtium starts automatically on its assigned VTs.

If you still see the old text login prompt on VT 3, getty is already running there. Make sure nobody is logged in on that VT. Return to your desktop and replace that prompt with vtium.

```
$ sudo systemctl start vtium@tty3.service
```

Press Ctrl+Alt+F3 again to log in. If you chose a different VT, substitute its number in both the command and the key combination. See [Installation and upgrades](install.md) for other setups.

## Try other fonts

Run `vtium config tui` on the vtium console. Press Alt+L for **Looks**, select a look, and press `u` to try it. If you can't read the result, wait 10 seconds. The console restores the previous look. You can also press Esc to go back immediately.

Press `k` during the countdown to keep the look for this session. The display group's choice goes into your draft. Press Ctrl+S to review the changes and Ctrl+S again to save them for future logins.

![The Looks tab shows the selected look and its font set, with a prompt to keep the trial or return to the previous look.](figures/howto-use-look.png)

Older versions may use Enter to keep a trial. Follow the prompt on your screen.

You can also try a look from the command line. For example, create a look named `jetbrains` that uses the `jetbrains-mono` font set.

```
$ vtium config look add jetbrains --frit jetbrains-mono
$ vtium config look use jetbrains
```

Press `k` to keep the look, or let the timer expire. Either way, the new look definition stays in your draft. To save a look you kept, review the changes with `vtium config diff`, then run `vtium config install`.

For a temporary size change, press Ctrl+= to zoom in or Ctrl+- to zoom out. Zoom lasts until you log out.

To change the default font set for displays that inherit it, run `vtium config set font-name jetbrains-mono --install`. A display group or look with its own font set still uses that set. See [Change vtium's configuration](change-the-configuration.md) for more examples.

## Restore the machine

To keep the packages but restore your previous VT assignments, run `sudo vtium console disable --all` from your desktop. The change takes effect the next time each VT starts.

To uninstall, save your work and log out of every vtium session first. **Stopping vtium ends any remaining sessions.** Run the following commands from your desktop. Remove only the packages you installed for this setup.

```
$ sudo systemctl stop 'vtium@*'
$ sudo pacman -Rs vtium vtium-fonts vtium-terminfo
```

Removing vtium restores the previous VT assignments. Review pacman's removal list before you confirm. The `-s` option also removes unused dependencies. You can keep the shell icons for other terminals or remove `ttf-nerd-fonts-symbols-mono` separately.

Uninstalling leaves your personal draft and any configuration files you created. If you made a backup, compare it with `/etc/vtium` before restoring any files. Your desktop and SDDM need no changes.

To boot once without vtium, add `vtium.enable=0` to the kernel command line in your boot loader. With the default open policy, systemd normally starts a plain login prompt. A closed policy prevents that fallback. See [Find out what went wrong](troubleshooting.md) for other recovery options.
