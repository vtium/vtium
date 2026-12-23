# Get a usable console back

If a new font makes your console unreadable, wait for the trial countdown to end. vtium restores the previous look automatically.

If you already saved the change, choose the first option that fits.

- **You can still read the console.** [Restore a previous configuration](#when-vtium-config-does-not-start), even if the screen is too small for the editor.
- **You can't read the console.** [Use another VT or SSH](#from-another-vt-or-over-ssh). Don't type a password at a prompt you can't read.
- **You edited the file yourself.** [Undo the edit or restore the backup](#change-the-file-by-hand).

Run the commands marked `$` as the user who saved the configuration. Each user has a separate history.

## The files a recovery changes

| File | What it holds |
|---|---|
| `/etc/vtium/vtium.conf` | the current system configuration |
| `/etc/vtium/vtium.conf.bak` | the previous file, if the last install replaced one |
| `~/.config/vtium/installed/` | the installed history: the files that earlier installs replaced, which `vtium-config history` lists |
| `~/.config/vtium/drafts/` | your drafts, where vtium-config keeps the changes you make before you install them |

When you restore a configuration **on a vtium console**, watch for a countdown on the VT that vtium-config names. Press `k` there to keep the change. Any other key or a timeout cancels the trial and leaves the installed file untouched. If the console already uses those settings, vtium can skip the trial.

After a local restore, vtium reloads the files and keeps your sessions and scrollback. If a change needs a restart, vtium-config tells you which VTs it affects. [Restoring over SSH](#from-another-vt-or-over-ssh) leaves running sessions as they are.

Run `vtium check-config` to check the installed file for errors. The check can't tell whether the text is readable. See [Check a file](configure.md#check-a-file) for details.

## An example: Nimbus Roman at 13 pt

On one laptop, Nimbus Roman at 13 pt left room for only 72 columns and 22 rows. vtium-config needs at least 80×25, so it printed recovery commands instead of opening the editor.

```
$ vtium-config tui
vtium-config: Terminal too small (72×22). vtium-config requires at least 80×25. No changes made.
To restore the vtium.conf that the last install replaced (2026-11-29 18:04 UTC), run:
  vtium-config restore 1 --apply
vtium-config history lists the snapshots. vtium-config restore N --apply restores snapshot N.
If no snapshot gives a usable console, install vtium's default configuration. This command asks you first:
  vtium-config restore --default
```

Here are the settings that produced that result in `/etc/vtium/vtium.conf`.

```
[look my-look]
font-name = nimbus-roman
font-size = 13
```

## On the vtium console, when you can still read it

### Before you keep a look

In Looks, press `u` to try a look. If you can't read the text, press Esc or wait for the countdown to end. Only `k` keeps the look. You still need to save it for future logins. See [Use a look on the console](change-the-configuration.md#use-a-look-on-the-console).

### While vtium-config runs

If the screen shrinks below 80×25, look for `[u] Put the font back`. Press `u` to restore the font and size you had when you opened the editor or last saved. This leaves the file alone. Press Ctrl+Z to undo the change in your draft too.

If the editor still fits, open **File › History** with Ctrl+R. Select a snapshot, press Enter, then press `v` to review the differences.

![The snapshot menu offers View changes and Use this snapshot.](figures/howto-restore-version.png)

Press `a` to restore that version of `vtium.conf` in your draft. Ctrl+Z undoes the restore. Press Ctrl+S to review the whole draft, including any pending font or color changes. Press Ctrl+S again to install it.

### When vtium-config does not start

If the last configuration worked, restore snapshot 1. This replaces the configuration in your current draft and installs it. **Pending changes to font sets, color schemes, and resource activation go with it.** To check what would change first, add `--dry-run`.

```
$ vtium-config restore 1 --apply
```

If sudo asks for your password, enter it. Press `k` during the trial if the console is readable again. The file you replace goes into History.

If you need an older configuration, list the snapshots and choose one by number. This example restores snapshot 2.

```
$ vtium-config history
1	desk-3.conf	2026-11-29 18:04:05
2	desk-2.conf	2026-11-28 09:12:40
$ vtium-config restore 2 --apply
```

If none of the snapshots works, or you have no history, restore the defaults.

```
$ vtium-config restore --default
```

Read the proposed changes and answer `y` to confirm. vtium-config installs a new draft with no settings and leaves your other drafts alone. On the console, press `k` if a trial starts.

The default configuration shows the same terminal on every display. See [The built-in looks](fonts.md#the-built-in-looks) for how vtium chooses the font.

### Change the file by hand

Open the file as root and edit or remove the look's `font-name` and `font-size` lines. Check the result before reloading.

```
$ sudoedit /etc/vtium/vtium.conf
$ vtium check-config
```

You can also assign a built-in look to the affected display group. Use `vt-console` for bitmap Terminus or `builtin` for vtium's built-in font. For example, if the group is named `console`, edit its existing section.

```
[display-group console]
look = vt-console
```

If the text is still too large, check for a top-level `font-size` setting and any overrides in the chosen look's section.

If the backup is the version you want, you can replace the entire file instead.

```
$ sudo cp /etc/vtium/vtium.conf.bak /etc/vtium/vtium.conf
$ vtium check-config
```

A hand edit bypasses History. Check the VT number with `vtium console status` and reload the file with `sudo vtium reload --vt 3`, substituting your VT number. If the response calls for a restart, restart only that unit. The example uses VT 3 in direct mode. In seat mode the unit is `vtium-seat@tty3`.

```
$ vtium console status
$ sudo systemctl restart vtium@tty3
```

A restart clears the screen and scrollback. The systemd service normally keeps your shell and programs running. See [Sessions that survive a restart](systemd.md#sessions-that-survive-a-vtium-restart).

Before saving an older draft, check the review for lines that would undo your hand edit. See [A hand edit while a draft is open](change-the-configuration.md#a-hand-edit-while-a-draft-is-open).

## When the console's text cannot be read

A different login gives you a readable prompt even when the affected VT has too few columns to run the editor.

### Work from where you can read

- **Another VT.** Press Ctrl+Alt and a function key to switch to a Linux console with a login prompt, or open a terminal on your desktop.
- **Another machine.** Connect over SSH using the account that saved the configuration.

Follow the [remote recovery steps](#from-another-vt-or-over-ssh) below.

### Type the commands without reading the screen?

Avoid typing commands or passwords blindly. The next prompt could be a shell, a sudo password request, or a trial countdown. If a trial is still running, wait for it to expire. If you have no readable login, see [Recovery from outside](concepts/heads.md#recovery-from-outside).

## From another VT or over ssh

From a Linux console, a desktop terminal, or an SSH session, restore the last configuration and check the result.

```
$ vtium-config restore 1 --apply
$ vtium check-config
```

If there is no snapshot, use `vtium-config restore --default` instead. When you install from outside vtium, there is no live trial. Each VT picks up the new configuration at its next login.

If the affected session is still unreadable, [identify and restart its unit](#change-the-file-by-hand) from the working terminal. Ctrl+Alt+F3, for example, takes you to VT 3.

In a terminal of at least 80×25, you can also run `vtium-config tui` and press Ctrl+R for History. See [Restore a snapshot](change-the-configuration.md#restore-a-snapshot).
