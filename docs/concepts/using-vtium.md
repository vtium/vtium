# Using VTium

## The configuration

vtium reads its settings when it starts. It reads one configuration file, `/etc/vtium/vtium.conf`, and then its command line. At the end of each session, it reads the four font keys at the top of the file again. See [The file](../configure.md#the-file) for what vtium reads when. A setting on the command line overrides the same setting in the file.

The settings at the top of the file accept the keys of `kmscon`'s configuration file, and vtium adds keys of its own. So you can copy a `kmscon` configuration to `/etc/vtium/vtium.conf`, and vtium reads it. [config.md](../config.md) lists every setting.

Below the settings, sections of the file declare the display groups, the looks, and the rules. A display group is one terminal, with its VT and its look, that one or more displays show. A look is the font set, size and other font settings that a display group renders with. The rules decide which display group each display and each input device belongs to. See [Heads](heads.md) for details.

### The files

vtium.conf is one of several files that make up the configuration. vtium reads only these files, so they are the source of truth. A change you make in an editor and a change vtium-config makes end up in the same lines of the same files.

![The configuration files and their folders. Under /etc/vtium, which root owns: vtium.conf holds the settings, display groups, looks and rules. fonts/NAME.vtfrit are the font sets, with the layers they share in fonts/layers/. looks/NAME.vtlook are your own vtlooks, the files of frame filters. palettes/NAME.palette are your own color schemes. batch.conf and the lists in batch.d/ say which resources are active. Under /usr/share/vtium, which the packages install: the preset vtlooks in looks/, the shipped color schemes in palettes/, and the packages' lists of active resources in batch.d/. vtium reads each file at start, and the font sets, vtlooks and color schemes take their names from vtium.conf's lines.](../figures/config-files.svg)

| File | What it holds |
|---|---|
| `/etc/vtium/vtium.conf` | The settings, then the display groups, the looks and the rules |
| `/etc/vtium/fonts/NAME.vtfrit` | A font set, a frit, which a look names with `font-name` |
| `/etc/vtium/looks/NAME.vtlook` | A vtlook of your own, the frame filters a look names with `vtlook` |
| `/etc/vtium/palettes/NAME.palette` | A color scheme of your own, which a look names with `palette` |
| `/etc/vtium/batch.conf` and `/etc/vtium/batch.d/` | The fonts, color schemes, color maps, shaders and pointer themes vtium may draw from |

The packages install their own font sets, vtlooks, color schemes and lists of active resources beside these, under `/usr/share/vtium`. Root owns every one of these files, and vtium reads each one under the ownership check that [Security](security.md#a-configuration-only-root-can-change) describes. [Active resources and the trust rule](resources.md) explains `batch.conf` and its lists.

You can edit any of the files by hand as root. `vtium check-config FILE` then checks vtium.conf, with the font sets and color schemes it names, before vtium reads it.

### Changing them with vtium-config

vtium-config is the way these pages show to change the files. It works on a draft of your own, `~/.config/vtium/drafts/NAME.conf`, a copy of vtium.conf. Beside it, the draft keeps its changes to the active resources in `NAME.batch`, its font sets in `NAME.frits/` and its color schemes in `NAME.palettes/`. Nothing in `/etc/vtium` changes until you save.

![vtium-config's draft from first change to installed file. Each change from vtium config tui or a vtium config command writes the draft at once, and the top row counts the changes not saved. Undo and Redo, Ctrl+Z and Ctrl+Y, step back and forth through the changes, past a Save too. Save, on Ctrl+S, shows a review of the lines, font sets and active fonts it changes and the problems the check finds. Ctrl+S again checks the draft with vtium check-config and installs it with one sudo. If the installed file changed on disk since the draft was made, the review counts the draft against the file on disk, and Save installs the draft over it. Each file a save replaces goes into History as a snapshot, and Use this snapshot loads one back into the draft as one change.](../figures/config-document.svg)

In `vtium config tui`, every change writes the draft at once, and the top row counts the changes, as in `● 3 not saved`. Ctrl+Z undoes a change and Ctrl+Y redoes it. Undo goes on past a Save, for as long as vtium-config runs.

Ctrl+S opens Save's review, titled with the file it saves, such as `Save to /etc/vtium/vtium.conf`. The review shows the lines that change, the font sets and active fonts that change, and the problems `vtium check-config` finds. Ctrl+S again installs the draft and its files, and sudo asks for your password once. vtium reads the new vtium.conf when it next starts on a VT, and the list of active resources at the next login. On the command line, `vtium config install` does the same.

Someone may change the installed vtium.conf while you edit, for example by hand. Save installs what vtium-config shows and asks nothing about that change: its review counts your draft against the file on disk, and the save installs your draft over it. History keeps the file the save replaced, so you can bring the other change back. On the command line, `vtium config install` refuses to install over such a change, `vtium config update` merges it into the draft, and `vtium config install --overwrite` installs the draft over it.

Each file a save replaces goes into History as a snapshot, on the File menu. `[a] Use this snapshot` loads a snapshot into the draft as one change, which Ctrl+Z takes back. On the command line, `vtium config history` lists the same snapshots, and `vtium config restore N` copies one into the draft. `vtium config restore N --apply` also installs it.

See [Change vtium's configuration](../change-the-configuration.md) for both ways, and [Configure vtium](../configure.md) for every command.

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
