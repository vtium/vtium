# Get a usable console back

vtium can run as it should and still be hard to use. A look you saved may set a font so large that the console has too few columns, or a font that renders text you cannot read. Nothing is broken: the configuration is only poorly set up, and a few commands put back one that works. This guide gives those commands for three situations, the quickest route first in each.

In the commands below, `#` marks a command that you run as root, for example with sudo. `$` marks a command that you run as your own user.

## The files a recovery changes

| File | What it holds |
|---|---|
| `/etc/vtium/vtium.conf` | the configuration vtium reads when it starts on a VT |
| `/etc/vtium/vtium.conf.bak` | the file the last install replaced, which each install keeps beside the new one |
| `~/.config/vtium/installed/` | the installed history: the files that earlier installs replaced, which `vtium-config history` lists |
| `~/.config/vtium/drafts/` | your drafts, where vtium-config keeps the changes you make before you install them |

vtium reads vtium.conf only when it starts on a VT. So after any route below, vtium shows the change once it starts again on that VT. A restart keeps the sessions on the VT running: your shell and the programs in it are still there afterwards. Each screen is cleared and drawn again, and loses its scrollback. See [Sessions that survive a vtium restart](systemd.md#sessions-that-survive-a-vtium-restart) for how.

`vtium check-config` confirms each result. It reads `/etc/vtium/vtium.conf` the way vtium does when it starts, and prints each problem it finds, with its line. It exits 0 when it finds none, and 6 when the only problems are fonts that a font set needs and the machine lacks. The check does not measure the text on screen, so only the restart shows whether the console is usable again. See [Check a file](configure.md#check-a-file) for details.

## An example: Nimbus Roman at 13 pt

On a test laptop, a look used a font set made from Nimbus Roman, at 13 pt. Nimbus Roman is a proportional font, whose letters have different widths. vtium lets a proportional font fill the text of a font set, and draws each character in its own character cell. The look was saved, and vtium started again with it. The console then had fewer than 80 columns or 25 rows, and `vtium-config tui` refused to start there:

```
$ vtium-config tui
vtium-config: this terminal is 72×22, and vtium-config needs at least 80×25, so it did not start and changed nothing.
To put back the vtium.conf that the last install replaced (2026-11-29 18:04 UTC), run:
  vtium-config restore 1 --apply
vtium-config history lists the earlier files, and vtium-config restore N --apply puts back file N.
If none of them gives a usable console, install vtium's default configuration, which asks you first:
  vtium-config restore --default
```

The look's section of `/etc/vtium/vtium.conf` read like this, with the font set named `nimbus-roman`:

```
[look my-look]
font-name = nimbus-roman
font-size = 13
```

The routes in the next section each bring such a console back.

## On the vtium console, when you can still read it

### Before you keep a look

On a vtium console, `u` on the Looks tab uses a look at once, and asks `Keep this look? [Enter] Keep  [Esc] Go back  (10 s)`. Press Esc, or wait for the 10 seconds to end, and the console goes back to its font. Nothing is written: your draft and vtium.conf stay as they were. A font that root let the console try for Use is tried no more once the console goes back. [Use a look on the console](change-the-configuration.md#use-a-look-on-the-console) shows the steps.

### While vtium-config runs

When the console shrinks below 80×25 while vtium-config runs, it shows only the size it needs, with `[q] Quit`. If a look you used caused the shrink, press `u` on that screen. vtium-config puts back the font and size the console had when it started or last saved, and writes no file. If you kept the look, Ctrl+Z then takes it back out of your draft.

### When vtium-config does not start

On a console below 80×25, `vtium-config tui` changes nothing and prints the way back, as the example shows. Run the command it names:

```
$ vtium-config restore 1 --apply
```

The command copies the file that the last install replaced into your draft, and installs it as a save does. It shows when each part takes effect, and sudo asks for your password. It writes the earlier file as `/etc/vtium/vtium.conf`, keeps the file it replaces as `vtium.conf.bak`, and adds that file to the installed history. It then asks whether to restart vtium where it runs. Type `y`, and vtium starts again on this VT with the earlier file. The font set, color scheme and activation changes that wait in your draft are installed along with it.

When the file the last install replaced was poorly set up too, list the earlier files and pick an older one:

```
$ vtium-config history
1	desk-3.conf	2026-11-29 18:04:05
2	desk-2.conf	2026-11-28 09:12:40
$ vtium-config restore 2 --apply
```

`vtium-config restore 2 --apply --dry-run` shows first what the install would change in `/etc/vtium/vtium.conf`, and installs nothing.

When none of the earlier files gives a usable console, or the history is empty, install vtium's default configuration:

```
$ vtium-config restore --default
```

vtium's default configuration sets no setting, so vtium runs one terminal on every display, in its built-in look `default`. That look renders Cullet Mono where the character cell is at least 8×16 pixels, and bitmap Terminus in smaller cells or in the minspec build. Before it installs, the command shows what it changes in `/etc/vtium/vtium.conf`, and asks `Install vtium's default configuration? [y/N]`. After `y`, it makes a new draft named `default` and installs that draft with sudo. Your other drafts stay as they were. The file it replaces joins the installed history, so `vtium-config restore 1 --apply` brings that file back if you need it. Then it asks whether to restart vtium, as above.

Run `vtium check-config` afterwards. The default configuration always passes the check, so it exits 0.

### Change the file by hand

You can also change the lines yourself. Open the file as root, and change or delete the look's `font-name` and `font-size` lines:

```
$ sudoedit /etc/vtium/vtium.conf
$ vtium check-config
```

A built-in look always loads, because it reads no font set file. So you can also point the head at one. In the head's section, set `look = vt-console` for bitmap Terminus, or `look = builtin` for vtium's own font:

```
[head console]
look = vt-console
```

A built-in look takes its size from the top of the file, so delete a `font-size` line there too if the text is too large.

To go back to the file the last install replaced, copy it back instead:

```
$ sudo cp /etc/vtium/vtium.conf.bak /etc/vtium/vtium.conf
$ vtium check-config
```

Either way, only `/etc/vtium/vtium.conf` changes, and the installed history keeps no copy of the file you change. Then restart vtium on the VT, from the same console. The unit's name holds the VT's number: on VT 3, the unit is `vtium@tty3`. In seat mode it is `vtium-seat@tty3`, and `vtium console status` names the one that runs, in its running column.

```
$ vtium console status
$ sudo systemctl restart vtium@tty3
```

vtium comes back on its VT with the changed file, and your shell is still there. The next time vtium-config installs, it notices the hand edit, and offers to bring the edit into your draft or to install over it. See [A hand edit while a draft is open](change-the-configuration.md#a-hand-edit-while-a-draft-is-open) for details.

## When the console's text cannot be read

A font can leave the text unreadable: letters too large, too small, or drawn from the wrong font. Then work where you can read, and use the same commands there.

### Work from where you can read

- **Another VT.** Press Ctrl+Alt and a function key to reach a VT that vtium does not run on. That may be a kernel console with a login prompt, or your desktop's VT, where a terminal window works too. `vtium console status` lists what runs on each VT. A VT where vtium has not started again since the bad save still renders with the earlier file, so its text may be readable too.
- **Another machine.** Log in over ssh. Your own terminal shows the text in its own font, and vtium-config's TUI starts there when the window is at least 80×25.

Log in as the user who saved the configuration, because vtium-config keeps the history and the drafts in that user's home folder. Then run `vtium-config restore 1 --apply`, or `vtium-config restore --default`, as in [When vtium-config does not start](#when-vtium-config-does-not-start). At the restart question, type `y`. vtium-config then restarts vtium on each VT where it runs, the console with the bad font among them.

### Type the commands without reading the screen

When no other VT and no other machine is at hand, you can type the recovery on the unreadable console itself. vtium still reads the keyboard, so the shell receives what you type. These steps use only keys whose effect you know:

1. Press Ctrl+C, so the shell shows a fresh prompt.
2. Type `sudo -k` and press Enter. sudo then asks for your password in the next step for certain.
3. Type `vtium-config restore --default --yes` and press Enter. `--yes` answers the question before the install.
4. Type your password and press Enter.
5. Type `y` and press Enter, to answer the question whether to restart vtium.

The screen clears for a moment. vtium then starts again on this VT in its built-in look `default`, and your shell's prompt comes back, readable. The session's scrollback is gone. If the screen does not change, a step went wrong, such as a mistyped password. Start again from step 1.

## From another VT or over ssh

From a VT that vtium does not run on, or from another machine over ssh, you can fix the configuration of any vtium console. Each route above works there, and the restart names the console's VT. The number is the function key that reaches the console: Ctrl+Alt+F3 reaches VT 3, whose unit is `vtium@tty3`.

```
$ vtium-config restore 1 --apply
$ vtium check-config
# systemctl restart vtium@tty3
```

vtium-config's restart question restarts vtium on every VT where it runs, so the last line is needed only after a hand edit. In seat mode, the unit is `vtium-seat@tty3`. `vtium console status` names the unit that runs on each VT.

From a terminal of at least 80×25, `vtium-config tui` opens the TUI. There, File › History lists the earlier files, and the Looks tab changes the look itself. [Restore an earlier version](change-the-configuration.md#restore-an-earlier-version) shows the steps. Only on a vtium console can the TUI use a look on the console itself, with `u`.

When vtium.conf leaves no keyboard able to type, you recover the machine as you recover any misconfigured Linux system. See [Recovery from outside](concepts/heads.md#recovery-from-outside) for details.
