# Using VTium

## The configuration

Run `vtium config tui` to open the editor. In **Flow**, check which [display group](heads.md) your monitor belongs to. A display group shares one terminal across one or more screens. Its [look](looks.md) determines the font set, size, colors, and effects. Rules route your keyboard and mouse to the right terminal.

### The files

The editor and the command line work with the same system files. vtium reads `/etc/vtium/vtium.conf` at startup. Command-line options override settings in the file. A reload applies most changes without interrupting the session. See [When settings take effect](../configure.md#the-file).

![The configuration files and their folders. Under /etc/vtium, which root owns: vtium.conf holds the settings, display groups, looks and rules. fonts/NAME.vtfrit are the font sets, with the layers they share in fonts/layers/. looks/NAME.vtlook are your own vtlooks, the files of frame filters. palettes/NAME.palette are your own color schemes. batch.conf and the lists in batch.d/ say which resources are active. Under /usr/share/vtium, which the packages install: the preset vtlooks in looks/, the shipped color schemes in palettes/, and the packages' lists of active resources in batch.d/. vtium reads each file at start, and the font sets, vtlooks and color schemes take their names from vtium.conf's lines.](../figures/config-files.svg)

| File | What it holds |
|---|---|
| `/etc/vtium/vtium.conf` | Global settings, display groups, looks, and routing rules |
| `/etc/vtium/fonts/NAME.vtfrit` | A font set selected by `font-name` |
| `/etc/vtium/looks/NAME.vtlook` | An effect selected by `vtlook` |
| `/etc/vtium/palettes/NAME.palette` | A color scheme selected by `palette` |
| `/etc/vtium/batch.conf` and `/etc/vtium/batch.d/` | Lists of [active resources](resources.md) |

Packages also install font sets in subdirectories of `/etc/vtium/fonts`, plus effects, color schemes, and resource lists under `/usr/share/vtium`. System configuration files must [belong to root](security.md#a-configuration-only-root-can-change). If you edit a file by hand, run `vtium check-config FILE` to validate the main configuration.

### Changing them with vtium-config

Edit the configuration as yourself. Your draft lives in `~/.config/vtium/drafts/`. Ctrl+Z undoes an edit and Ctrl+Y redoes it. You can undo past a save, then save again to put the earlier version back.

![Edits go into a draft. Save reviews and installs the draft. History lets you load an earlier version.](../figures/config-document.svg)

Press Ctrl+S to review the changes to the file, font sets, and active fonts. Check the differences carefully if someone else edited `/etc/vtium/vtium.conf`. The editor compares your draft with the file on disk and replaces that file when you save.

Press Ctrl+S again to install the draft. If sudo asks for your password, enter it. On a vtium console you may need to confirm a live trial. See [How an install reaches the VTs](../configure.md#how-an-install-reaches-the-vts) for reloads and restarts.

To take a break, press Ctrl+C. Your draft and undo history will be there next time. **Pressing `q` twice discards unsaved changes.**

To recover an earlier configuration, open **File › History** and choose **Use this snapshot**. This loads the snapshot into the draft as one edit. Review and save to install it.

On the command line, `vtium config install` stops if the file on disk has changed. Run `vtium config update` to merge the changes into your draft or `vtium config install --overwrite` to replace them. See [Change VTium's configuration](../change-the-configuration.md) for examples.

## Selection and the clipboard

The console has no system clipboard. Instead, vtium holds one selection: the text you last selected with the pointer. vtium pastes the selection into the session.

A program in the session can set the selection with the standard clipboard control sequence, OSC 52. That sequence passes through ssh, so a program on a remote machine can copy text to the console.

`vtium-clipboard`, also installed as `vticlip`, lets a script make the same copy from the command line, as `pbcopy` does on macOS. It writes its input to the selection by sending OSC 52 to its own terminal. vtium-clipboard cannot paste yet, because vtium refuses a program's request to read the selection. How paste works is not decided yet. See [the paste issue](https://github.com/vtium/vtium/issues/415).

## Links and prompts

A program can mark text as a link, and a shell can mark its prompts. vtium keeps the links and the prompt marks. When you Ctrl+click a link, vtium copies its address so that you can paste it. You can also copy a link with the keyboard alone: press Ctrl+Shift+O, and vtium puts a short label of letters on each link. The labels never overlap. A help line at the bottom of the screen says what to type. It moves to the top row while a label sits on the bottom row, and it goes away while labels sit on both rows. Type a link's label, and vtium copies that link's address. See [the keyboard link mode issue](https://github.com/vtium/vtium/issues/106). Ctrl+Shift+Up and Ctrl+Shift+Down move the view from one prompt to the next. While you hold Ctrl over a link, vtium shows the link's address on the bottom row of the screen. When the pointer is on the bottom row, vtium shows the address on the top row instead.

## Keys

vtium reads the keyboard itself and passes the keys to the session. It keeps some keys for itself, such as the keys that switch VTs.

The configuration can bind keys to reboot, power off or suspend the machine. The reboot and power-off keys ask PID 1, the init system, to act, and PID 1 stops the services first. There is one exception. When the `kernel.ctrl-alt-del` setting is not zero, the reboot key restarts the machine at once. The suspend key asks logind to suspend the machine, or asks the kernel directly, and a suspend stops no service. See [systemd.md](../systemd.md) for details.

## Blanking

vtium turns its displays off after a period with no key press and no pointer action. A pointer action is a move, a button press or a turn of the wheel. The next key press or pointer action turns the displays on again. Output from a program never keeps the displays on by itself.

A program can set the timeout, or wake the screen, with the Linux console's own escape sequences. Setting the timeout also wakes the screen, as it does on the Linux console. A setting decides whether programs may do this. It is on by default, and the administrator can turn it off. No program can turn the screen off at once. See [the screen blanking issue](https://github.com/vtium/vtium/issues/79).

You can also blank and wake the displays from outside the session, with signals. `SIGRTMIN+1` blanks the displays at once, and `SIGRTMIN+2` wakes them. A script or a power daemon can send them without writing to the session's terminal. The commands `vtium blank --vt N` and `vtium wake --vt N` find the vtium running on VT N and send it the signal. Root, or the user that vtium runs as, may send these signals. See [the issue that blanks and wakes from outside the session](https://github.com/vtium/vtium/issues/116).
