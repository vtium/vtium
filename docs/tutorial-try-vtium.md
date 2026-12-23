# Try VTium on one VT

Try vtium on a spare virtual terminal (VT) while your desktop keeps running. You'll log in on that VT, try the terminal, switch back to your desktop, and remove vtium.

Allow about fifteen minutes. You'll need Arch Linux with systemd, Git, `base-devel`, and access to sudo. Run the commands from your desktop terminal as your regular user.

**Before you reboot**, finish step 3. The package initially assigns every free VT to vtium at its next start. Step 3 limits vtium to the one you choose.

On another distribution, follow [Without a package](#without-a-package) to run vtium from a checkout. To try it without changing any VTs, [use the browser demo or download the VM](try-in-browser.md).

## 1. Install the package

The Arch User Repository (AUR) has two packages you need. `vtium-terminfo` tells programs what the terminal supports. `vtium` provides the console.

If you use an AUR helper, run `paru -S vtium` or `yay -S vtium`, then go to step 2.

For a manual install, build `vtium-terminfo` first. `makepkg` can install dependencies from Arch's repositories, but you need to build AUR dependencies yourself. Each release recipe includes the SSH public key it uses to verify the release tag.

```
$ git clone https://aur.archlinux.org/vtium-terminfo.git
$ cd vtium-terminfo
$ makepkg -sri
$ cd ..
$ git clone https://aur.archlinux.org/vtium.git
$ cd vtium
$ makepkg -sri
```

Review each recipe before building. `makepkg -sri` installs missing dependencies, builds and installs the package, then removes dependencies needed only for the build. Pacman asks before making changes.

Installation leaves running sessions alone. Check the list of VTs in the install message. Finish steps 2 and 3 before rebooting or switching to another VT.

## 2. Find your desktop's VT and a free one

Run the following command in your desktop terminal.

```
$ vtium console status
```

Find `graphical session of` followed by your username in the **running** column. Write down the VT number from that row so you can return to your desktop.

Pick another VT between 2 and 6 with no desktop, login session, or other user on it. This example uses VT 3. If you choose VT 4 instead, substitute `4`, `tty4`, and F4 throughout the remaining steps.

The **at boot** column shows what systemd starts on each VT. The **when switched to** column shows what logind starts when you switch to an idle VT. See [Reading vtium console status](troubleshooting.md#reading-vtium-console-status) for details.

## 3. Give vtium VT 3

For a fresh installation, restore the previous VT assignments, then enable vtium on VT 3 alone. If you already use vtium elsewhere, skip `disable --all` to keep your existing assignments.

```
$ sudo vtium console disable --all
$ sudo vtium console enable --direct 3
```

`enable` records the previous assignment so you can restore it later. Check that the message names VT 3. If vtium reports that a desktop or display manager uses that VT, choose another one.

## 4. Start vtium on VT 3

**Starting this service ends any existing sessions on VT 3.** Check the **running** column again if someone else could have logged in since step 2.

```
$ sudo systemctl start vtium@tty3.service
```

The service replaces the text login prompt on VT 3. Your desktop keeps running.

## 5. Switch to VT 3 and log in

Press Ctrl+Alt+F3 and log in at the `login:` prompt with your usual username and password. A fresh Arch installation normally uses Cullet Mono. On smaller displays, vtium can use Terminus or the built-in font instead. See [The built-in looks](fonts.md#the-built-in-looks).

In your shell, try these commands.

```
$ ls --color /etc
$ printf '\e[38;2;255;120;0morange in 24-bit color\e[0m\n'
$ printf '\e[4:3mcurly\e[0m \e[4:2mdouble\e[0m \e[4:4mdotted\e[0m underlines\n'
$ printf '中文 日本語 한국어\n'
```

Look for a colored directory listing, orange text, and three different underline styles. The last line prints Chinese, Japanese, and Korean text. Each wide character occupies two cells.

![Console text in several writing systems, including Chinese, Japanese, Korean, and right-to-left Arabic.](showcase/scripts.png)

The [writing system examples](showcase/scripts-and-emoji.md) show how multiple scripts fit the same grid. If you see empty boxes, check [which fonts are active](troubleshooting.md#a-font-that-does-not-load).

Try Ctrl+= to enlarge the text and Ctrl+- to shrink it again. Shift+PageUp and Shift+PageDown scroll through earlier output. Select a word with the mouse and press the middle button to paste it.

If the screen looks unchanged, check `vtium console status` from your desktop. When vtium fails to start, systemd normally restores the standard login prompt. See [A VT that shows a getty](troubleshooting.md#a-vt-that-shows-a-getty).

## 6. Switch back to your desktop

Press Ctrl+Alt and the function key for the desktop VT you recorded in step 2. For example, use Ctrl+Alt+F2 for `tty2`. Your shell keeps running on VT 3. Ctrl+Alt+F3 brings you back.

## 7. Take vtium off again

Switch to VT 3 once more, type `exit` to log out, and switch back to your desktop. Then give VT 3 back, and stop vtium there:

```
$ sudo vtium console disable 3
$ sudo systemctl stop vtium@tty3.service
```

The first command restores VT 3's previous assignment for the next time it starts. The second stops vtium there now.

If you installed these packages just for the tutorial, remove them from your desktop. Removal also runs `vtium console disable --all`, so leave the packages installed if you use vtium on other VTs.

```
$ sudo pacman -R vtium vtium-terminfo
```

After removal, the `vtium` and `vtium-terminfo` source folders, Cargo's download cache, and the empty `/var/lib/vtium/console/` directory may remain.

## What next

If you keep vtium, open `vtium config tui`, press Alt+L for **Looks**, and press `u` to try a look on the console. Let the countdown expire to revert it. See [Choose a font](fonts.md), [Installation and upgrades](install.md), and [Terminal features](features.md).

## Without a package

On a distribution with no vtium package, you can run vtium from a checkout of its source. This starts your own shell on a free VT without installing vtium. You need systemd and logind, Rust 1.88 or later, clang, git, and the password for sudo. The first build also downloads a Debian system image that vtium links against.

```
$ git clone https://github.com/vtium/vtium.git
$ cd vtium
$ make vt-shell
```

`make vt-shell` builds vtium, picks a free VT, and asks for your sudo password. Then it prints which VT to switch to, and the key that brings you back. For example:

```
================================================================
  Switch to VT 5 now: Ctrl-Alt-F5    (Ctrl-Alt-F7 returns to this desktop)
================================================================
```

Use the shortcut shown on your screen. You can try the commands from step 5 in your usual shell without logging in again.

Type `exit` to stop vtium, then use the return shortcut to reach your desktop. If the VT was idle before the test, it may be blank when vtium exits.

If you want a login prompt on that VT, switch to it once more, and logind starts one. You can also start one yourself with `sudo systemctl start getty@tty5.service`, using the VT's number. Nothing was installed, so there is nothing to remove. Delete the checkout when you no longer want it.
