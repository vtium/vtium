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

The install gives vtium every free VT, but it starts nothing. Each of those VTs changes at its next start, so nothing on your screen changes yet. The install message lists the VTs that vtium now holds. Step 3 takes them back, so do steps 2 and 3 before you next restart the machine.

## 2. Find your desktop's VT and a free one

Ask vtium what each VT runs now:

```
$ vtium console status
```

It first prints a line or two about the machine as a whole. The first line says which console logind starts on a VT that has no setting of its own. A display manager is the program that shows the desktop's login screen. Where the machine has one, the second line names it.

Then it prints a table, with a row for each of VTs 1 to 6, and for any other VT that has something on it. The first column is the VT's number. The other three columns say what systemd starts there at boot, what logind starts when you switch to it, and what runs there now. A dash means nothing. After the install, the **at boot** column names `vtium@ttyN` on each VT that vtium now holds. Your desktop's row says `graphical session of` and your user name, in its **running** column. That row is your desktop's VT. Remember its number, since you switch back to it in step 6.

Pick a VT that runs no graphical session and that nobody is logged in on. This tutorial uses VT 3. If VT 3 is your desktop's, use another number from 2 to 6 everywhere the steps say 3.

## 3. Give vtium VT 3

The install gave vtium every free VT. First take them all back, then give vtium VT 3 alone:

```
$ sudo vtium console disable --all
$ sudo vtium console enable --direct 3
```

`disable --all` gives every VT back what it had before the install. `enable --direct 3` makes vtium the console that starts on VT 3. It takes effect the next time something starts on VT 3, so nothing changes yet. Before it changes anything, vtium writes down what VT 3 had, so that it can put it back in step 7. It refuses a VT that a desktop or a display manager is using, so it cannot take yours. It ends by printing the command that starts vtium on VT 3 now, which is the next step.

## 4. Start vtium on VT 3

```
$ sudo systemctl start vtium@tty3.service
```

This starts vtium on VT 3, in place of the login prompt that was there. Nothing changes on your desktop.

## 5. Switch to VT 3 and log in

Press Ctrl+Alt+F3.

The desktop disappears, and you see a `login:` prompt, drawn by vtium. It is drawn in the machine's console font. Where the machine names no console font, it is drawn in Cullet Mono, vtium's default font set. Log in with your user name and password, as you would on any text console.

You are now in a shell that vtium renders. Try a few things:

```
$ ls --color /etc
$ printf '\e[38;2;255;120;0morange in 24-bit color\e[0m\n'
$ printf '\e[4:3mcurly\e[0m \e[4:2mdouble\e[0m \e[4:4mdotted\e[0m underlines\n'
$ printf '中文 日本語 한국어\n'
```

- The directory listing is in color. The second line is in exactly the orange that it names. The third line shows three styles of underline.
- The last line shows Chinese, Japanese and Korean, each character two character cells wide.
- Ctrl+= makes the text larger, and Ctrl+- makes it smaller again.
- Shift+PageUp scrolls back through what has scrolled off the top, and Shift+PageDown returns.
- Select some text with the mouse. The middle button then pastes it at the prompt.

You may see a plain login prompt drawn by the kernel instead of vtium's. That means vtium could not start, and a fallback gave you the kernel's login, so that the VT is never dead. Switch back to your desktop and read [Find out what went wrong](troubleshooting.md).

## 6. Switch back to your desktop

Press Ctrl+Alt and the function key of your desktop's VT, the number you found in step 2. Your desktop is there as you left it.

vtium keeps running on VT 3, and so does your shell there. Ctrl+Alt+F3 takes you back to it. Ctrl+Alt and your desktop's key return you to the desktop.

## 7. Take vtium off again

Switch to VT 3 once more, type `exit` to log out, and switch back to your desktop. Then give VT 3 back, and stop vtium there:

```
$ sudo vtium console disable 3
$ sudo systemctl stop vtium@tty3.service
```

`disable` puts back what VT 3 had before `enable` took it in step 3, from the VT's next start. `stop` ends vtium on VT 3 now. The next time you switch to VT 3, you find the machine's own login prompt there again. Now remove the packages. Their removal script runs `vtium console disable --all` once more. vtium holds no VT by then, so it gives nothing back:

```
$ sudo pacman -R vtium vtium-terminfo
```

After removal, the `vtium` and `vtium-terminfo` source folders, Cargo's download cache, and the empty `/var/lib/vtium/console/` directory may remain.

## What next

- [Choose a font](fonts.md) sets the font that vtium renders in. In `vtium config tui`, you can use a look on the live console and keep it, or let the console go back.
- [Install vtium and give it VTs](install.md) covers giving vtium every VT, upgrading, and moving to vtium from another terminal on a KMS/DRM VT.
- [What vtium does](features.md) lists what vtium renders. [Concepts](concepts/index.md) explains how its pieces fit together.

## Without a package

On a distribution with no vtium package, you can run vtium from a checkout of its source. This runs your own shell in vtium on a free VT, until you exit the shell. It installs nothing. You need systemd and logind, Rust 1.88 or later, clang, git, and the password for sudo. The first build also downloads a Debian system image that vtium links against.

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

Press the first key it names. You are in your own shell, rendered by vtium, with no login. Try the commands from step 5 there.

Type `exit` to end the run. vtium stops, and `make` returns. The console that ran on that VT before the run starts there again. So on a VT where nothing ran, the screen stays blank. Press the key it named to return to your desktop.

If you want a login prompt on that VT, switch to it once more, and logind starts one. You can also start one yourself with `sudo systemctl start getty@tty5.service`, using the VT's number. Nothing was installed, so there is nothing to remove. Delete the checkout when you no longer want it.
