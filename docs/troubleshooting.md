# Find out what went wrong

If a font change made the screen unreadable, [restore the previous configuration](get-a-usable-console-back.md). For a frozen console, start with [Getting out](#getting-out).

If you can still use the console, run `vtium console status` to identify your virtual terminal (VT) and service. Then check the [font](#a-font-that-does-not-load), [color scheme](#a-color-scheme-that-does-not-apply), [effects](#an-effect-that-does-not-apply), or [image support](#images-that-do-not-show).

In the commands below, `#` marks a command that you run as root, for example with sudo. `$` marks a command that you run as your own user.

## Getting out

1. Press Ctrl+Alt and the function key for your desktop or another VT. If the keyboard stops responding, wait up to 30 seconds for the [systemd watchdog](systemd.md#a-hung-vtium-and-the-watchdog) to end a hung vtium. Then try switching again. If you still can't switch, connect over SSH from another machine.

2. Restart the affected service from another VT, a desktop terminal, or an SSH session. A normal restart [keeps your sessions running](concepts/how-vtium-works.md#keeping-sessions-through-a-restart). This example uses VT 3 in direct mode.

    ```
    # systemctl restart vtium@tty3.service
    ```

    The development install's unit is `vtium-dev@tty3.service`. See [The development VT](vt-review.md#installing-vtium-on-a-vt) for details.

3. If restarting fails, restore the usual login prompt on that VT. **Starting getty ends any sessions still running there.**

    ```
    # vtium console disable 3
    # systemctl start getty@tty3.service
    ```

    `disable` decides what starts on VT 3 from now on. See [Giving vtium a VT](install.md#giving-vtium-a-vt) for details. Starting the getty stops vtium on VT 3, because vtium's unit conflicts with the getty's. That ends every session there.

    On the development VT, `vtium console disable` refuses, because the development install holds the VT. There, the `systemctl start getty@tty5.service` line alone stops `vtium-dev`. `make vt-uninstall VT=5` takes the development install off for good. See [The development VT](vt-review.md#installing-vtium-on-a-vt) for details.

When vtium fails, systemd starts it again. From systemd 254 on, each failure also starts vtium's fallback. The fallback starts the VT's getty, unless vtium.conf's policy is `closed`. So under an open policy, you get a plain login prompt at the first failure instead of a dead screen. The policy is `open` or `closed`, and a vtium.conf without one is open. Under the closed policy, vtium ignores any keyboard that no rule names. See [A VT that shows a getty](#a-vt-that-shows-a-getty) for details.

## Notices on the screen

Most notices appear in a pale red box at the top of the screen. Your session keeps running underneath. A notice disappears after 30 seconds or when you press a key that reaches that screen. Up to four notices fit at once. A fifth replaces the oldest.

With `osd = silent`, vtium displays only the panic screen and `All screens stopped`. The log still records every notice. See [The on-screen display and notices](concepts/osd-and-notices.md#what-silent-changes).

Some notices stay instead:

- `Session ended. vtium does not start the session again.` stays for as long as that console is shown.
- When vtium has no session to show on a display, it can show a notice alone there, on an otherwise black screen. Such a notice stays until the problem is gone, or for as long as vtium runs.

Find the first words of the notice on your screen in this table, and read the section it links:

| The notice starts with | What it means |
|---|---|
| `vtium.conf not used: running the built-in configuration.` | [vtium cannot use vtium.conf at all](concepts/start-up.md#vtiumconf-not-used-running-the-built-in-configuration) |
| `vtium.conf contains errors. vtium is using only the valid parts of the file.` | [vtium.conf has errors, and vtium runs what is left](concepts/start-up.md#vtiumconf-contains-errors-vtium-is-using-only-the-valid-parts-of-the-file) |
| `vtium.conf has errors and counts as closed: all input is off.` | [The panic screen: nothing of a closed vtium.conf can run](concepts/start-up.md#vtiumconf-has-errors-and-counts-as-closed-all-input-is-off) |
| `No keyboard found. Connect a keyboard to type.` | [vtium found no keyboard at start](concepts/start-up.md#no-keyboard-found-connect-a-keyboard-to-type) |
| `Every keyboard now goes to NAME` | [The anti-lockout guard moved every keyboard](concepts/flows.md#every-keyboard-now-goes-to-name) |
| `The rescue key sent keyboard DEVICE to NAME, the active screen` | [The rescue key moved a keyboard](concepts/flows.md#the-rescue-key-sent-keyboard-device-to-name-the-active-screen) |
| `The rescue key sent keyboard DEVICE to the active screen` | [The rescue key moved a keyboard, but no display group is active](concepts/flows.md#the-rescue-key-sent-keyboard-device-to-the-active-screen) |
| `Session ended. vtium does not start the session again.` | [A session ended under `oneshot`](concepts/heads.md#session-ended-vtium-does-not-start-the-session-again) |
| `Console not opened: login could not start.` | [A new console's session could not start](concepts/heads.md#console-not-opened-login-could-not-start) |
| `All screens stopped. A session ended each time that it started.` | [A login kept ending, under the closed policy](concepts/heads.md#all-screens-stopped-a-session-ended-each-time-that-it-started) |
| `CONNECTOR is not configured for any display group.` or `CONNECTOR is not configured for VT N.` | [No display group on this VT uses that display](head-file.md#terms) |

## Reading vtium console status

Start with **running**. This column tells you which program controls each VT right now. A row with `graphical session of` and your username identifies your desktop. Use that VT number with Ctrl+Alt and a function key to return to it.

The other columns tell you what will happen later.

| Column | Meaning |
|---|---|
| **at boot** | The service systemd starts at boot. Look for a getty, a display manager, a unit such as `vtium@tty3`, or another service. |
| **when switched to** | The service logind starts when you switch to an idle VT. A dash on VT 1 or VT 7 and above means logind starts no console there. |

For example, a getty that started at boot normally stays in control when you switch to that VT. [VT 6 is a special case](install.md#giving-vtium-a-vt).

`getty to restore` means `vtium console disable` will restore a previously enabled getty. With `no getty to restore`, the getty stays disabled. `vtium@ttyN masked` means systemd cannot start that unit.

Look below the table for [reasons a VT is reserved](install.md#vts-that-other-programs-hold). For instance, an enabled display manager reserves VT 1 even if the desktop runs on VT 2.

On older installations, you may see `vtium does not start at boot on` followed by some of VTs 2 through 5. Until you switch to one of those VTs, a display manager can claim it for another desktop session. To reserve those VTs at boot, review the suggested command, such as `sudo vtium console enable --direct --all` or its `--seat` equivalent. Logind reserves VT 6 itself. See [What the install does to your VTs](install.md#what-the-install-does-to-your-vts).

## A font that does not load

If the console still uses the previous font, open **Flow** in `vtium config tui`. Check which look your display group uses. In **Looks**, check the font set assigned to that look. A look can override the default font set.

Press Alt+P to open **Problems**. Read the action next to `f` before choosing it. A missing font and an installed but inactive font need different fixes.

![Problems reports a missing JetBrains Mono font and offers to edit the affected font set.](figures/howto-fix.png)

- **Installed but inactive.** Press Shift+A on **Fonts** to activate the installed, trusted fonts your configuration needs. This leaves deliberately deactivated fonts alone. To activate one family or style explicitly, select it and press Space.
- **In your home folder.** Press Space in **Fonts** and confirm the copy. Save installs a root-owned copy in `/usr/local/share/fonts`. See [Choosing what vtium may use](install.md#choosing-what-vtium-may-use).
- **Missing.** Run `vtium config fonts` to find the package, or choose another active font for that role in the font set.
- **Hidden.** A hidden family still works in existing font sets. Press Ctrl+A in the font picker to include hidden families.

Press Ctrl+S to review your draft and Ctrl+S again to save. To see why the installed configuration uses a fallback font, run these commands as your regular user.

```
$ vtium check-config
$ vtium config active
```

The first command reports missing files and [trust problems](concepts/resources.md), such as a writable parent directory. The second identifies the list that activates each path. Check `/etc/vtium/batch.conf` and the lists in `batch.d`. A line starting with `-` disables that path even if a package lists it.

To activate a trusted file from the command line, use its full path. Review your draft first because `--install` saves the whole draft.

```
$ vtium config diff
$ vtium config activate /usr/share/fonts/TTF/JetBrainsMono-Regular.ttf --install
```

A reload or the next login picks up the new list. After a manual edit, run `vtium reload --vt 2` as root or as a user logged in on VT 2. Substitute your own VT number. See [When changes take effect](configure.md#the-file).

If you still see a fallback font, inspect the service log. This example uses VT 2 in direct mode.

```
# journalctl -b -u vtium@tty2.service
```

- **Check the set name.** `font-name=monoid` looks for `monoid.vtfrit` in `/etc/vtium/fonts`. File names are case-sensitive. Run `vtium check-config` to check the file and its `cell=` setting.
- **Check the family name.** For `source=font:NAME`, run `fc-scan --format '%{family}\n' FILE`. The font's internal family names matter here. The comparison ignores case, spaces, hyphens, and underscores.
- **Check the search path.** The helper searches active fonts in `/usr/share/fonts` and `/usr/local/share/fonts`, or the directories in `font-paths`. When several files match, the helper prefers a matching filename, then the Regular style. It searches at most 4096 files. See [An outline font](fonts.md#an-outline-font).
- **Check for a helper failure.** If the log says `leaves out source=... until vtium starts again`, that font caused a crash or timeout. vtium skips it until the next restart.

## A color scheme that does not apply

If vtium cannot load a look's color scheme, it tries the top-level scheme and finally `legacy`.

- Run `vtium check-config`. Verify the spelling of `NAME.palette` in `/etc/vtium/palettes` or `/usr/share/vtium/palettes`. A file cannot override a built-in scheme of the same name.
- Saving a scheme in **Looks** activates it. If you copied a file into the directory yourself, activate it explicitly.

    ```
    $ vtium config activate /etc/vtium/palettes/NAME.palette --install
    ```

- The file must also pass the trust rule. The check names the rule that the file fails, such as a symbolic link on its path.
- After editing the file by hand, [reload the configuration](configure.md#the-file).
- A program can change the colors in its own console, with OSC 4, OSC 10 to 14, OSC 17 and 19, and OSC 21. RIS, the full reset, returns them to the color scheme's. See [Programs that change the colors](palettes.md#programs-that-change-the-colors) for details.
- An effect changes every color after the color scheme applies. Under the vtlook `amber`, for example, every color scheme shows in shades of amber.

## An effect that does not apply

A look selects an effects file (`.vtlook`). If vtium cannot apply the file, that display shows the original image without effects.

- Run `vtium --version` and check for `filters` on the features line. The usual Arch packages include filters. The minspec builds omit them.
- Run `vtium check-config` to find errors in the effects file and to check any color maps it uses. One invalid filter can disable the whole effect.
- Activate any custom color map (`.cube`) before using it.

    ```
    $ vtium config activate /etc/vtium/looks/warm.cube --install
    ```

- Check the journal for a display that fails the file's `[requires]` conditions, such as minimum color depth. Other displays in the same group can still show the effect.
- A file in `/etc/vtium/looks` overrides a packaged preset with the same name. If your copy contains an error, vtium disables the effect rather than loading the preset.
- After changing the `vtlook` setting or editing a preset, [reload the configuration](configure.md#the-file).

## A VT that shows a getty

The unit's fallback, `vtium-getty@ttyN.service`, starts a getty on a VT where vtium fails. You are then not left at a dead screen. The fallback starts no getty when the getty's start would stop another program. An example is a display manager whose unit conflicts with `getty@tty1`. Then the VT stays dark, and `journalctl -b -u vtium-getty@ttyN.service` names the program and says why.

A login prompt where you expected vtium therefore usually means that vtium failed. For example, vtium exits with a failure when no display appears within `display-wait`, which is 10 seconds by default. Find the reason in its unit's state and log:

```
$ systemctl status vtium@tty2.service
# journalctl -b -u vtium@tty2.service
```

A getty that ran on the VT before you gave it to vtium also keeps the VT until it stops. Log out there and start vtium, as in [Giving vtium a VT](install.md#giving-vtium-a-vt).

## A VT that shows nothing

- vtium turns its displays off after `dpms-timeout` passes with no key press and no pointer action. The default is 600 seconds. Press a key.
- Under a vtium.conf whose policy is `closed`, the fallback starts no getty, because a getty's login would take any keyboard. vtium also waits for a display however long it takes. Run `vtium check-config` and read the log.
- A VT whose link still names `vtium@.service` after the package was removed gets no console at all. The [vtium-arch README](https://github.com/vtium/vtium-arch#removing-vtium) gives the commands that clean such links up.

## A VT that stays black after you switch back to it

Sometimes you switch from the desktop back to a VT where vtium runs, and the screen stays black. A key press does not bring it back. Another program may still hold the display. While the VT is shown, vtium tries to wake its displays again once a second, so the screen comes back soon after that program lets go. If the screen stays black, restart that VT's vtium, as [Getting out](#getting-out) shows. The restart keeps the sessions on the VT running. If the screen stayed black until you rebooted, collect a report of the previous boot with `vtium-config report --previous-boot --save`. See [Collecting a report and filing an issue](#collecting-a-report-and-filing-an-issue) for details.

## Images that do not show

A program that draws sixel, kitty graphics or iTerm2 images shows nothing, or shows text where the image should be. Check these in turn:

- vtium renders images only in a build with the `images` feature. In such a build, `vtium --version` names `images` on its `features` line. So does the vtium part of `vtium-config report`, which [Collecting a report and filing an issue](#collecting-a-report-and-filing-an-issue) describes. The `vtium` and `vtium-git` packages are built with this feature, and the minspec packages are not. See [Arch Linux](install.md#arch-linux) for details.
- `image-storage-limit` must be above 0, because `0` turns images off. Neither `sixel` nor `kitty-graphics` may be turned off. See [config.md](config.md) for these keys.
- The program must see that the terminal renders images. vtium tells a program that asks. Its reply to DA1, the terminal's device attributes query, names sixel. It also answers kitty's graphics query. Some programs do not ask, and decide from `TERM` alone, which is `xterm-vtium` in vtium. Such a program offers images only to a terminal it knows by name. Where the program has an option for it, tell it which kind of image to draw, as `chafa -f kitty` does.
- A kitty graphics image sent as a file, as shared memory, or as PNG needs the image helper, `/usr/bin/vtium-image`. A build with images installs it. When vtium cannot start the image helper, its log says why. [A font that does not load](#a-font-that-does-not-load) shows how to read the log.

## vtium console refuses a VT

Each refusal names what holds the VT, and how to free it:

- `systemctl disable --now kmsconvt@ttyN.service` for `kmscon`;
- `make vt-uninstall VT=N` for the development install;
- `systemctl unmask vtium@ttyN.service` for a masked unit.

vtium never takes a VT that another program holds now or claims at boot. That program may be a display manager, a greeter, a graphical session, or another console. Give vtium another VT instead. The refusal names what vtium read to find that program, such as a display manager's configuration file. When vtium could not tell, it says so. See [VTs that other programs hold](install.md#vts-that-other-programs-hold) for details.

## Collecting a report and filing an issue

`vtium-config report` gathers what a bug report needs into one document:

- the vtium builds installed, and the features each was built with;
- the kernel and the distribution;
- the state of each vtium console;
- the displays the kernel sees;
- your configuration;
- this boot's log of each vtium console.

It changes nothing on the machine. Save it to a new file in the current directory:

```
$ vtium-config report --save
```

It prints the file's name, such as `vtium-report-20261103-203044.txt`. `--save=PATH` saves it elsewhere. Without `--save`, it prints the document to the terminal. When the defect forced a reboot, its log is in the boot before this one. `--previous-boot` reads that boot's log in place of this one's.

When you run the report as your user, it marks each part that only root can read, such as the kernel's display state. It also says so when your user cannot read the system's journal. Run it through sudo to fill those parts in. When it runs as root, the report writes no file, and it refuses `--save`. So let your own shell save what it prints, as you:

```
$ sudo vtium-config report > vtium-report.txt
```

The report leaves out the machine's hostname and each monitor's serial number. It can still name user accounts:

- A login writes the user's name to the log.
- `vtium console status` names the user of each graphical session.
- A line of `vtium.conf` can hold a user's name or home directory.

The logs' times also show your time zone. Read the report before you share it, and remove anything you would rather keep to yourself.

File the issue at [the issue tracker](https://github.com/vtium/vtium/issues). Say what you did, what you saw, and what you expected, and attach the report.
