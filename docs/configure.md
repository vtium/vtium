# Configure VTium

Run `vtium config tui` as your regular user. It opens on **Flow**, where you can see which displays and keyboards belong to each terminal. Each terminal and its displays form a **display group**.

To change the typeface on one screen, follow the group's **look**. The look sets the size, colors, and effects and uses a **font set**. That set can use different fonts for regular text, bold text, symbols, and emoji.

- To use a font you just installed, activate it in **Fonts**.
- To choose the fonts for a look, open **Looks** and edit its font set. Try [Your first font set](tutorial-first-frit.md) for a walkthrough.
- To give a display group a different look, open its card in **Flow**.

You can also use [the commands](#the-commands) or [edit the file as root](#edit-the-file-as-root). See [Settings](config.md) for defaults and limits, [The sections of vtium.conf](head-file.md) for the file format, and [Set up heads](heads.md) for complete examples.

In the commands below, `#` marks a command that you run as root, for example with sudo. `$` marks a command that you run as your own user.

## The file

vtium reads `/etc/vtium/vtium.conf`. If the file is missing, vtium uses its built-in configuration. The package includes a commented example at `/etc/vtium/vtium.conf.example`.

The file has two parts. The top part is a list of settings, one on each line. vtium takes these settings from `kmscon`'s configuration file, `kmscon.conf`, and adds settings of its own. A setting with a value is written `key=value`. A switch is written as the key alone to turn it on, or as the key with `no-` before it to turn it off. `#` starts a comment, except in a `#rrggbb` color. vtium reads a `kmscon.conf` copied to `/etc/vtium/vtium.conf` as it is. For example:

```
font-name=monoid
xkb-layout=de
dpms-timeout=300
bell
no-mouse
```

The sections come below the settings. Each section starts with a heading in brackets:

- A `[look NAME]` section says what a display group renders with: its frit (a font set file) and font settings, its color scheme, and its vtlook (a file of frame filters).
- A `[display-group NAME]` section declares a display group and names its look.
- One `[rules]` section lists the rules that send each display and each input device to a display group.

A file with sections needs the line `version = 1` among the settings above them. A file with no section runs one display group on every display. [The sections of vtium.conf](head-file.md) describes each section and its keys.

Every setting is also an option on vtium's command line, such as `--font-name=monoid` or `--no-mouse`. The command line wins over the settings at the top of the file. A look's or a display group's own section wins over both. When you run vtium by hand, `--configdir=DIR` tells it to use a directory other than `/etc/vtium`.

vtium reads the file only when root owns it. Neither the file's group nor other users may be able to write to the file, or to any directory above it. When a file fails this check, vtium refuses it:

- vtium reads none of the file.
- vtium runs its built-in configuration.
- Every display group shows `vtium.conf not used: running the built-in configuration.` with the next step, `To see why, run vtium check-config /etc/vtium/vtium.conf.`

`vtium check-config` names the file or directory that fails the check. It also gives the `chown` or `chmod` command that fixes it.

vtium reads the file and the font sets it names at startup and on reload. After a manual edit, run `vtium reload --vt 3` as root or as a user logged in on VT 3. The command prints that VT's response. Sending SIGHUP also reloads the file, as `systemctl reload vtium@tty3.service` does. See [How an install reaches the VTs](#how-an-install-reaches-the-vts) for what happens after Save.

A reload keeps the sessions, their screens and their scrollback. Each key has a class that says when a change to it takes effect:

- **In place.** The reload applies the change at once to every console on the VT, the one shown and the hidden ones. Most keys are in this class: the font keys, the color scheme and the other colors, the vtlook, the pointer keys, the key bindings and the timeouts. The list of active resources, `/etc/vtium/batch.conf`, is read again too, so a font, color scheme or color map that you activate takes effect at once. A color or a font that a program in a console set for itself stays until the program resets it or its session ends. See [When a change takes effect](concepts/resources.md#when-a-change-takes-effect) for the list.
- **Next session.** Each console takes the change when its next session starts, and a running session keeps the value it started with. `login`, `term`, `backspace-delete`, `text-direction`, `cluster-width` and a lowered scrollback cap are in this class. So a reload never drops lines from a screen, or changes the width of text on it. The cursor a session starts with, which `blink` sets, follows a change from each console's next session too.
- **Head restarts.** The reload starts the display groups again in place. vtium places each display and input again by the rules, and sets each display's mode again. Every console stays in the display group of the same name, with its session, screen and scrollback. The display groups, the rules, the labels, the display keys such as `mode`, a display group's `consoles`, the console limits and `mouse` are in this class. A display group you remove or rename while it has sessions keeps running as it was until its last session ends. A lowered console limit closes no console, but no new console opens past it. If another VT is shown, the display groups start again when you switch back to vtium's VT.
- **Restart.** The running value stays until vtium restarts on the VT. `vt`, `display-wait` and `font-helper` are in this class. For now `font-paths` and `font-frits` also wait for a restart.

The Reload column of [the configuration reference](config.md) gives each key's class. The answer to a reload names each changed key that waits, and what it waits for. To apply what waits for a restart, restart vtium, for example with `systemctl restart vtium@tty3.service`. `vtium config install` offers that restart only where a key waits for it, as [How an install reaches the VTs](#how-an-install-reaches-the-vts) describes. A restart keeps the sessions running, but each screen loses its scrollback. See [Keeping sessions through a restart](concepts/how-vtium-works.md#keeping-sessions-through-a-restart) for how.

vtium reads no other configuration file. An earlier version of vtium may have left a `heads.conf` or a `seat0.seat.conf` in `/etc/vtium`. Such a file does nothing, and vtium says nothing about it. Move what it held into vtium.conf by hand.

## Check a file

`vtium check-config` reads the configuration the way vtium does when it starts. It applies nothing, and prints each problem it finds. When you give it a file, it checks that file in place of the installed one. So you can check a file before you install it:

```
$ vtium check-config
$ vtium check-config ./vtium.conf
```

`vtium check-config` exits 0 when it finds no error or warning. It exits 6 when its only warnings are about missing fonts. A font is missing when a font set needs it and it is not installed, or when the installed font lacks a character that the font set checks for. vtium draws the font set without that font, so `vtium config install` installs such a file anyway. Any other error or warning makes `vtium check-config` exit 1. Both 1 and 6 are failures to a script that accepts only 0.

It also refuses a file that leaves nobody at the machine able to type. Such a file has no complete route. A complete route is two things together:

- a display that is connected, which the rules send to a display group, and
- a keyboard that is connected and reaches that display group, through an input rule or by roaming.

A keyboard that roams types into whichever display group is on screen. When the check refuses a file, the message says what is missing, such as `No connected display reaches a display group`.

Sometimes no display or no keyboard is connected, as in a container. `check-config` then judges the rules alone, and says so. `vtium check-config --no-devices FILE` asks for that reading on any machine. Use it for a file written for another machine, whose monitors and keyboards are not plugged in here. The configuration that vtium ships always passes the check.

## Change it with vtium config

The [full-screen editor](#the-tui) and the commands both work on your draft. You can switch between them. For example, change a look in the editor, leave with Ctrl+C, and run `vtium config diff` to see what changed.

| To | In the editor | On the command line |
|---|---|---|
| Review changes | File › Show changes | `vtium config diff` |
| Install the draft | Ctrl+S, then Ctrl+S to confirm | `vtium config install` |
| Load an earlier version into the draft | File › History › Use this snapshot | `vtium config restore N` |

### The draft

The first command that needs a draft makes one, as a copy of the installed file. It names the draft after the machine's hostname. When that name is taken, it adds `-2`, `-3`, and so on, so that no draft is overwritten.

When no vtium.conf is installed, the draft starts as a short comment and nothing else. The comment says what the file is. It also says that `/etc/vtium/vtium.conf.example` and `vtium --help` describe every setting. Each change you make then adds only the lines it needs. A setting you change adds its own line, with no description above it. The first change to the looks, display groups or rules adds three things: `version = 1`, the display group `console`, and the rules that vtium runs when the file has no section. It adds them without the comments of the example file that vtium ships. A draft copied from an installed file keeps every line of that file, your own comments included.

Your drafts and everything else the tool keeps live under your home directory:

| Path | What it holds |
|---|---|
| `~/.config/vtium/drafts/NAME.conf` | each draft, a whole vtium.conf |
| `~/.config/vtium/drafts/NAME.batch`, `NAME.frits/`, `NAME.palettes/` | the draft's changes to the active resources, its font sets and its color schemes, which Save installs with it |
| `~/.config/vtium/vtium-config.conf` | the tool's own settings. `draft = NAME` names the draft you work on. `history = N` sets how many replaced files the installed history keeps, 10 unless you set it. |
| `~/.config/vtium/library.conf` | the library: looks, display groups and rules you keep apart from any draft, in vtium.conf's section syntax |
| `~/.config/vtium/installed/DRAFT-N.conf` | the installed history: each file an install replaced, numbered for each draft |
| `~/.local/state/vtium/bases/NAME.base` | each draft's base: the SHA-256 of the installed file the draft was made from or last installed as |
| `~/.local/state/vtium/drafts/` | the install bundles that an install hands to its root step ([below](#when-vtium-config-asks-for-sudo)) |
| `~/.cache/vtium-config/fonts` | the font helper's description of each font file, so the TUI's Fonts tab asks only about new or changed files when it starts |

`XDG_CONFIG_HOME` moves these files from `~/.config`, `XDG_STATE_HOME` moves them from `~/.local/state`, and `XDG_CACHE_HOME` moves them from `~/.cache`. The tool never keeps drafts in `/etc`. `/etc` holds only the installed file.

A draft may be unfinished. The tool writes every change you make to the draft, whatever the check says. So you can build a configuration in any order. After each change, the tool runs `vtium check-config` on the draft and prints what the check finds. It ends with a state line, such as:

```
draft north: 3 lines added, 1 removed · 1 problem
```

The state line says one of three things:

- `same as installed`,
- the lines that the draft adds and removes, compared with the installed file, or
- `made before the installed file changed`, when someone has changed the installed file since the draft was made from it.

Only an install needs the check to pass.

### The commands

These commands change the draft. `vtium config --help` lists every command, and `vtium config --help COMMAND` explains one.

| Command | What it does |
|---|---|
| `vtium config flow [--json]` | prints the draft's flow, from the displays to the input devices. It places the devices plugged in now on the flow, and numbers each rule. Under each device it prints the match keys that name the device in a rule, and `rule add` takes each key as printed. `--json` prints the flow for scripts. |
| `vtium config diff [--verbose]` | prints the difference between the installed file and the draft, then each font set and color scheme change the draft holds. It counts the fonts an install activates on one line, and `--verbose` lists each one. |
| `vtium config get KEY` | prints a setting's value in the draft, or its default |
| `vtium config set KEY VALUE`, `set --unset KEY` | sets a setting at the top of the draft, or leaves it at its default. When `font-name` names an installed font, such as `'Cascadia Code NF'`, `set` also finds or makes a font set for the font and activates its files. |
| `vtium config rule add [--before N] 'KIND SELECTOR -> TARGET'` | adds a rule, such as `'input path:pci-0000:15:00.0-usb-0:3.3 -> desk'` |
| `vtium config rule set N ...`, `rule move N --before M`, `rule move N --last`, `rule rm N` | replaces rule N or changes its selector or target, moves it, or removes it |
| `vtium config display-group add NAME [--look L]`, `display-group set NAME ...`, `display-group rm NAME` | adds a display group, changes its keys or its name, or deletes it |
| `vtium config look add NAME [--frit F] [--size PT]`, `look set NAME ...`, `look rm NAME [--force]` | adds a look, changes its keys or its name, or deletes it. `--frit` takes an installed font's name too, as `set font-name` does. |
| `vtium config edit [--install]` | opens the draft in your editor, as `visudo` opens sudoers |
| `vtium config install [--overwrite] [--force]` | checks the draft and installs it as `/etc/vtium/vtium.conf` |
| `vtium config update` | brings into the draft a change that someone made to the installed vtium.conf |
| `vtium config revert` | throws away the draft's changes, its font set and color scheme changes among them, and copies the installed file back over it |
| `vtium config new` | empties the draft to the short comment, `version = 1` and one look, `[look default]`, so that it sets no setting |
| `vtium config history`, `restore [N] [--apply]`, `restore --default` | lists the files earlier installs replaced, newest first, and copies one into the draft; `--apply` then installs the draft; `--default` installs vtium's default configuration, after a yes |
| `vtium config draft list`, `draft new [NAME]`, `draft switch NAME`, `draft rename NAME NEW`, `draft rm [NAME]` | lists the drafts, makes one, makes another the one you work on, renames one, or deletes one |
| `vtium config library ...` | copies looks, display groups and rules between the draft and the library |

A rule's number N is its place in `[rules]`, counted from 1, as `flow` prints it.

Without `--before`, `rule add` puts the new rule where a wider rule does not hide it. Each rule is of one kind, `display` or `input`, which is its first word. A rule names either one device or a group of devices. It names one device by `edid`, `connector`, `connector-path`, `serial`, `path`, `bluetooth` or `name`. It names a group of devices by `class`, `id`, `card`, `udev` or `*`. `rule add` places the new rule this way:

- A rule that names one device goes before the first rule of the same kind that names a group of devices.
- A rule that names a group goes before the first `*` rule of the same kind.
- Any other rule goes last.

`display-group rm` removes a display group but keeps the rules that send to it, and names those rules. The check lists them until you point each one at another display group or remove it. `look rm` refuses to remove a look that a display group uses, and names those display groups. With `--force`, it moves those display groups to the default look instead. `--name` on `display-group set` and `look set` renames the section, and every rule or display group that names it.

Each command that changes the draft also takes two options:

- `--dry-run` prints the change as a difference and what the check finds, and writes nothing.
- `--install` installs the draft after the change.

A command asks for no confirmation, because running it is the confirmation. For example, these commands give a display group named `console` a larger look:

```
$ vtium config look add big --frit monoid --size 14
$ vtium config display-group set console --look big
$ vtium config diff
$ vtium config install
```

`vtium config edit` copies the draft to a file under `~/.local/state/vtium/`, and opens the copy in your editor. It uses the editor that `$VISUAL` names. When `$VISUAL` is not set, it uses `$EDITOR`, and when neither is set, it uses `vi`. When the editor exits, your edited copy becomes the draft. If the check then finds an error or a warning, `vtium config edit` prints each one with its line. At a terminal, it then asks the question that an install asks, described in [When vtium-config asks for sudo](#when-vtium-config-asks-for-sudo). There, `e` opens the draft in your editor again, and `y` installs the draft with its problems. A no keeps the draft as the editor left it, and with `--install` it installs nothing, with exit status 1. Without a terminal, `vtium config edit` asks nothing. The draft keeps what the editor left, and with `--install` the command refuses the draft with exit status 1, as `install` does. With `--install` and a draft the check passes, it installs the draft afterwards.

A draft is a complete vtium.conf. So you can build a configuration on one machine and use it on another. For example, the other machine may be a small board whose console is too narrow for the TUI, vtium-config's full-screen view. To use the draft there:

1. Copy the draft into `~/.config/vtium/drafts/` on the other machine.
2. Make it the current draft with `vtium config draft switch NAME`.
3. Install it there.

A draft also keeps its font set changes: the font sets (frits) it adds or replaces, and the installed font sets it removes. They wait in a folder beside the draft, `~/.config/vtium/drafts/NAME.frits/`, so they survive when you leave vtium-config before an install. The TUI writes each font set you make or remove there at once. The folder holds `FRIT.vtfrit` for each font set the draft adds or replaces, and an empty `FRIT.removed` for each one it removes. `vtium config flow` counts these changes in its first line, as in `draft desk: 2 font set changes`. `vtium config diff` prints each one under its file in `/etc/vtium/fonts`. When vtium-config checks the draft, it passes `vtium check-config` a `--with-frit` for each font set the folder adds or replaces and a `--without-frit` for each one it removes. A look that names a font set only the draft adds then gets no warning that the font set is missing. A look that names a removed font set gets that warning. `vtium config install` writes the new font sets first, then vtium.conf, and then removes the removed ones. Copy the folder along with the draft when you carry the draft to another machine. A font set the folder holds with the same text as the installed one is no change. A removal of a font set the other machine does not have removes nothing.

A draft keeps its color scheme changes the same way, in `~/.config/vtium/drafts/NAME.palettes/`. The folder holds `SCHEME.palette` for each color scheme of your own that the draft adds or replaces, and an empty `SCHEME.removed` for each one it removes. `vtium config flow` counts them, as in `draft desk: 1 color scheme change`, and `vtium config diff` prints each one under its file in `/etc/vtium/palettes`. When vtium-config checks the draft, it passes `vtium check-config` a `--with-palette` for each scheme the draft adds or replaces and a `--without-palette` for each one it removes. A look that names a color scheme only the draft adds then gets no warning.

On the machine that built the draft, `vtium check-config --no-devices` checks the draft by its rules alone.

The commands exit with a fixed status, so a script can tell the outcomes apart:

| Exit status | Meaning |
|---|---|
| 0 | done: the draft is written, whatever the check finds; or the flow or the difference is printed; or the draft is installed |
| 1 | the check failed at an install, and nothing is installed; the draft keeps every change |
| 2 | the command could not be used: an unknown option, a rule, display group or look that does not exist, or a value its key cannot take |
| 3 | the installed vtium.conf changed since the draft was made from it, and nothing is installed |
| 4 | sudo refused or is missing, and nothing is installed |
| 5 | a file could not be read or written, or the console that checks the draft could not be started; the message names the path |

An install stops with status 3 when someone changed `/etc/vtium/vtium.conf` after your draft was made from it. For example, someone may have edited the file as root with an editor. `vtium config diff` shows what differs. Then you have three choices. `vtium config update` brings that change into the draft, and `vtium config install --overwrite` installs the draft over it. `vtium config revert` starts the draft again from the installed file. The TUI's Save offers the same three choices, as [A hand edit while a draft is open](change-the-configuration.md#a-hand-edit-while-a-draft-is-open) shows.

### After an install

An install keeps the file it replaced in the installed history, in `~/.config/vtium/installed/`. The history keeps as many files as the `history` setting says. See [The draft](#the-draft) for that setting. `vtium config history` lists the files, newest first. Each vtium.conf has a history of its own. An install into another folder, through `--configdir DIR`, keeps the file it replaced apart from the system's. `history` and `restore` with that `--configdir` list and put back only the files that installs into DIR replaced. `vtium config restore N` copies file N into the draft, in place of the draft's vtium.conf. You can then look at it and install it as usual. Without `--apply`, a restore changes only the draft.

`vtium config restore N --apply` copies the file and then installs the draft, as `vtium config install` does: the same check, the same refusals, and the same sudo. The one difference is an installed file that someone changed by hand since the draft was made. `install` refuses to install over that change, and `restore N --apply` installs over it, as `install --overwrite` does, because putting back an earlier file is the way back from a bad hand edit. The history keeps the file it replaces. Font set, color scheme and activation changes that wait in the draft are installed with it. Before it installs, the command says when each part takes effect, as the TUI's Save does. `vtium config restore N --apply --dry-run` shows what the install would change in `/etc/vtium/vtium.conf`, and installs nothing. The installed file takes effect when vtium next starts on each VT, as [The file](#the-file) says.

`vtium config restore --default` installs vtium's default configuration, the one `vtium config new` starts from, which sets no setting. It is the way back when no earlier file gives a usable console. It makes a new draft named `default` and installs that draft as `--apply` does, so your other drafts stay as they were. Before it installs, it shows the change to `/etc/vtium/vtium.conf` and asks for a yes. `--yes` answers yes for a script. Without a terminal and without `--yes`, it refuses with status 1 and installs nothing. The file it replaces joins the installed history, so `vtium config restore 1 --apply` brings that file back. `--dry-run` shows the change and installs nothing. [Get a usable console back](get-a-usable-console-back.md) gives the steps for each situation.

## When vtium-config asks for sudo

Run vtium-config as yourself. You can edit the draft without root access. Installing it writes to `/etc/vtium`, and activating a font from your home folder also needs a system copy. Save handles both. Some previews in Flow also need root access.

While **sudo active** appears at the bottom, vtium-config can reuse your authorization. Click the indicator or choose **Actions › Forget sudo authorization** to clear it. If it expires, sudo can ask again the next time you need root access.

An install takes three steps:

1. **As you,** vtium-config first checks that the installed file has not changed since the draft was made from it. If it has changed, vtium-config refuses the draft with exit status 3 and asks nothing, unless you give `--overwrite`. It then checks the draft with `vtium check-config`. When the check exits 6 because its only warnings are about missing fonts, vtium-config shows the warnings and installs the draft. When the check finds any other problem, and the command's input and output are both a terminal, it asks one question, such as `Install anyway, with 2 problems? [y/N/p/e]`. `p` prints the problems and asks again. `e` opens the draft in your editor and checks it again when the editor exits. With problems left, it asks again with the new count, and with none it goes on with the install. `y` installs the draft with its problems. A no, or an empty answer, installs nothing, with exit status 1. Without a terminal, vtium-config asks nothing and refuses the draft with exit status 1. `--force` installs the draft with its problems and asks nothing. Every command that installs asks the same way: `install`, each command's `--install`, `edit --install` and `restore N --apply`. Last, it builds an install bundle in a new directory under `~/.local/state/vtium/drafts/`, named for the time. The bundle holds the new vtium.conf and the font sets that the draft's folder adds or replaces, and it lists the font sets the draft removes. When the draft changes which fonts, color schemes or other resources are active, the bundle also holds the new `batch.conf`. That file lists the resources vtium may use, as [Active resources and the trust rule](concepts/resources.md) explains. A font of your own that the draft installs as a system font travels in the bundle too. The bundle also holds a list of each file that it replaces. The list gives the SHA-256 of each of those files as it is when the install starts.
2. **As root,** one command runs: `sudo /usr/bin/vtium-config apply DIR`, where DIR is the bundle's directory. sudo can reuse your authorization. The TUI first runs it as `sudo -n`, which never asks, and steps aside for sudo's prompt only where sudo then needs your password. The command takes no option that names a path or a program, so a sudo rule can allow exactly that command. It asks nothing, even at a terminal, and runs no editor. The bundle records your yes to the question in step 1, or your `--force`. When the check finds problems that the bundle has no yes for, the command refuses the bundle and names `vtium config install`, which asks the question as you. The command reads the bundle without following links. It refuses the bundle, and writes nothing, when a file it would replace has changed since the install started. It checks every file before it writes any. It checks each frit with vtium's frit reader, and the new vtium.conf with the console's own `vtium check-config`, counting the font sets the bundle adds and removes. It checks `batch.conf` with vtium's own reader, and checks each resource that the file adds against the trust rule. It then writes the system fonts first, and checks each copy against the trust rule. Then it writes the frits, then `batch.conf`, then vtium.conf, and removes the removed frits last. So vtium.conf never names a frit or a resource that is not there yet. It writes each new file beside the old one, with mode 0644, and renames it into place. It keeps the old file as `NAME.bak`, such as `vtium.conf.bak`. This step is one short process. It takes about 20 ms on the maintainer's machine, check included. A large vtium.conf or many frits take longer.
3. **As you again,** vtium-config saves the file that the install replaced in your installed history. It records the new installed file as the draft's base. The draft and the installed file are then the same.

When sudo refuses, or is not installed, nothing is installed and the command exits with status 4. Run `vtium config install` again. The bundle stays on disk. You could run `sudo vtium-config apply DIR` on it by hand, but that skips the third step. Nothing is then saved in the installed history. The draft's base stays the old installed file, so the next `vtium config install` stops with exit status 3.

Root needs no sudo. When root runs `vtium config`, it keeps root's own drafts under root's home directory, which is `/root/.config/vtium/drafts/` by default. vtium-config finds root's home directory from the password database. It never takes it from `$HOME`, or from the XDG variables that sudo can carry over from your account. An install as root runs the same checks, and writes the files the same way at once. The TUI does not run as root. Instead, it tells you to run `vtium config` as yourself, since it asks for sudo when it installs.

## How an install reaches the VTs

**On a vtium console**, Save may ask you to try the configuration before writing it. Switch to the VT shown on screen and press `k` during the countdown to accept it. If the trial ends without confirmation, the installed file stays as it was and your changes remain in the draft.

**In a desktop terminal or over SSH**, Save installs the files without a live trial. Running sessions keep their current configuration. The new settings take effect when vtium next starts or you [reload it](#the-file).

When you save on the console or run `vtium config install`, vtium-config checks what each VT needs.

1. **Reload.** Each running vtium with a control socket reads the new files without losing sessions, screens, or scrollback. The report lists what changed and what needs a new session or a restart.
2. **Enable.** A group with `vt = 12` needs vtium on VT 12. If vtium is missing there, vtium-config tries to enable it. It uses [seat mode](install.md#direct-mode-and-seat-mode) if all enabled VTs use it, and direct mode otherwise. If a graphical session holds the VT, the install still stands. Free the VT and run the command shown in the report.
3. **Start or restart.** Read the list of affected VTs before agreeing. Starting vtium replaces a login prompt on that VT. If you decline, the report gives you the commands to run later.

The editor asks about restarts before sudo runs. After saving, press `o` on the results screen for the full report. If you activated fonts from your home folder, check how many vtium-config copied and activated.

On the command line, `vtium config install` asks about restarts after the reload. With no interactive terminal, or with another command's `--install` option, it prints the commands instead. An install to another directory with `--configdir` leaves the VTs alone.

## The TUI

Start `vtium config tui` in a terminal with at least 80 columns and 25 rows. At 100×30 you can see more of each card. If a trial font leaves too few rows or columns, press `u` on the size warning to restore the starting font and size. [The commands](#the-commands) work at any size.

The editor opens on **Flow**. Use Tab and Shift+Tab to move between tabs, or jump straight to one with Alt and the underlined letter. The number keys work when no card or menu is open.

| Tab | Keys | Use it to |
|---|---|---|
| Fonts | 1 or Alt+N | Activate a font or check which characters it covers |
| Effects | 2 or Alt+E | Preview a filter |
| Looks | 3 or Alt+L | Edit a look, font set, or color scheme |
| Flow | 4 or Alt+O | Assign displays, inputs, and looks to display groups |
| Settings | 5 or Alt+S | Change defaults for the whole machine |
| Help | 6 or Alt+H | Look up a screen or command |

Press Ctrl+F to filter the current list. Press Ctrl+F again to search all tabs. F1 explains the highlighted item. If the bottom row ends in **More**, press `.` for the remaining actions. Esc closes a card or menu.

Changes go straight into your draft. Ctrl+Z undoes a change and Ctrl+Y redoes it. **Ctrl+C leaves the draft for later. Pressing `q` twice discards unsaved changes.** See [Saving](#saving) and [Screens and keys](reference/vtium-config-keys.md).

### The Fonts tab

Use Fonts to install fonts and choose which ones vtium can use. If you know the name, press Ctrl+F and type part of the family or file name. The search covers all groups and lists each matching family once.

Press Home to reach **Organize by**. Each press of Enter moves to the next view in this table. After the fourth view, Enter returns to **Family**.

| View | What to open |
|---|---|
| **Family** | Choose a feature such as **Bitmap**, **Monospaced**, or **Nerd Fonts**. |
| **Writing system** | Open **West Asia → Arabic** to see all families that cover Arabic. |
| **Family → Writing system** | Open **Bitmap** and then **Latin** to see bitmap fonts that cover Latin. |
| **Writing system → Family** | Open **Latin** and then **Bitmap** or **Outline** to compare the two kinds of font. |

Only groups with matching families appear. Latin is first. Highlight a region to see its available scripts on the right. The number beside a region counts each visible family once, even if it covers several scripts. Regions and their scripts appear in alphabetical order. Open **Symbols and notation** for Braille, emoji, mathematics, and music. Under **East Asia**, **CJK** combines Han, Hangul, Hiragana, and Katakana. You can also open each of those groups separately. When the font helper identifies no script, vtium-config checks the characters the font covers for other writing systems. Fonts it still cannot classify appear under **Other**.

Press Enter on a group to open or close it. Opening another group at the same level closes the previous one. Right opens a group or moves to its first row if it's already open. From a family, Left closes the nearest group and returns to its heading. Enter on a family opens its card, which shows the available styles and the looks that use the family.

The sample under the list shows why a font belongs to the group. Open **Box drawing** to compare the lines and corners. Choose **Europe → Greek → Outline** or **Outline → Europe → Greek** to see Greek letters, even in a font that also covers Latin.

Press `s` in the list or on a family's card to switch between that sample and a terminal sample with Latin letters, code, and box drawing. **All families**, **File types**, and search results start with the terminal sample. Press `s` there to see characters specific to the font. The preview uses characters the font covers and can enlarge them to fit. Press `p` in the list to see the console at actual size or return to the sample.

In either view that starts with **Family**, open **All families** to see each visible family once. This group comes after **File types**, just above **Hidden fonts** if you've hidden any families.

A family marked **system** is installed for everyone. A family marked **user** needs a system copy. Press Space on either to activate it. You can choose **active** families in Looks. For **active on save**, save before trying the font on the console.

Press `h` to hide a family from all four views. Press End to reach **Hidden fonts**, then Enter to open it. Highlight a family and press `h` or Enter to show it again. vtium-config remembers each hidden family in your `vtium-config.conf` across drafts. Hiding a family leaves its activation and the font sets that use it unchanged.

A reserved family stays visible. By default, vtium-config reserves the families in the font list that ships with vtium. To reserve another family too, edit `$XDG_CONFIG_HOME/vtium/vtium-config.conf` (usually `~/.config/vtium/vtium-config.conf`). Use the name shown in Fonts.

```ini
always-show-font = @shipped
always-show-font = DejaVu Sans Mono
```

Remove the `@shipped` line to reserve only the families you name. A single empty `always-show-font =` reserves none. If you remove every such line or delete the settings file, the shipped families are reserved again. A reservation takes precedence over a previous Hide and leaves activation up to you.

To see individual files, open **File types** near the end of the list. Press Home and Enter to return to families.

The tree splits bitmap fonts from outline fonts. The next level is a class, such as Monospace, Symbols and glyphs, or Built into vtium. Under a class come the families, such as Terminus or JetBrains Mono, and under each family its styles, such as Regular and Bold. A last group, Not installed, lists the fonts that a font set names and this machine lacks. Below a divider at the end, Active fonts lists every font that vtium may use, by family and style. Each one shows where its activation comes from: `batch.conf`, a package's list such as `vtium-fonts.conf`, vtium itself, or your changes not saved. Space on a style or family there deactivates it, as it does in the tree. Right or Enter opens a branch. Each family and style shows whether it is active and whether it passes the trust rule, and each group counts its fonts and how many are active. A font is active when vtium may use it. [Active resources and the trust rule](concepts/resources.md) explains the list of active fonts and the rule each font file must pass.

- Space on a family activates every file of it that passes the trust rule, or deactivates them where they are all active, as one change. Space on a style activates or deactivates its one file. On bitmap or outline fonts and on a class, Space does nothing, because a whole group is too wide to activate. Before it deactivates a font that a look uses, vtium-config asks, and names those looks.
- `A`, Activate needed fonts, activates every font the configuration uses that is installed and trusted but not active, as one change. While there are such fonts, the action bar shows it short, with the count, as in `[A] Activate needed (3)`, and the More menu names it in full. Activate needed fonts skips a font that a `-` line of `batch.conf` turns off on purpose.
- Enter on a style opens the font's detail: its file and folder, its face and version, and the characters and scripts it covers. The detail also shows its sizes, its trust mark, and the looks that use it.
- If the regular face covers every printable ASCII character, press `u` on the family's card for Use in a look. Choose a look to use the family and activate it if needed. To choose a font for a particular role in a font set, press `a` on an active family or style.

Press Space on a family or style in your home folder to activate it. Save lists the files to copy to `/usr/local/share/fonts` for everyone. If a copy would replace a file, vtium-config asks you first. Ctrl+Z undoes the change before you save. To install a font without activating it, choose Install as a system font from Actions and press `i`. See [Choosing a font with vtium config](fonts.md#choosing-a-font-with-vtium-config).

A font in `/usr/local/share/fonts` that a package also installed in `/usr/share/fonts` is marked as a duplicate. While the package's file is active, vtium uses that file.

An activation or a deactivation waits beside the draft, and Save writes it into `/etc/vtium/batch.conf` with the draft. It takes effect once the install's reload applies it, as [When a change takes effect](concepts/resources.md#when-a-change-takes-effect) explains. See [Choose a font](fonts.md#choosing-a-font-with-vtium-config) for how the fonts become a font set.

### The Effects tab

The Effects tab lists the effects that a look can use, in four groups. The vtlooks come first. A vtlook is a file of frame filters that change the picture before the display shows it, such as an amber phosphor. The group starts with No filter, the vtlook built into vtium, which changes no pixel. The presets that vtium installs follow, then the vtlooks in `/etc/vtium/looks`. A vtlook there that has a preset's name hides that preset. After the vtlooks come the color maps, the `.cube` files that a vtlook's `cube` filter reads, and the shaders. Each color map and shader shows whether it is active and whether it passes the trust rule. The last group lists the filters themselves: the color filters vtium draws, and the spatial filters it plans, such as scanlines. A vtlook can already name a planned filter, and vtium reads it and does nothing with it yet. [Looks and effects](concepts/looks.md) explains vtlooks and color maps.

The line above the list is a filter, which shows one group or all four. Enter on the filter line lists the groups.

- Space activates the highlighted color map or shader, or deactivates it when it is active. Before it deactivates one that a look uses, vtium-config asks, and names those looks.
- Enter opens the detail of a vtlook, a color map or a shader. A vtlook's detail shows its file, its first error if it has one, and its filters with their settings. It also lists the color maps and shaders the vtlook names, each marked active or not. Each detail lists the looks that use the effect.

Beside the list, the tab shows a picture of the console in the draft's font and size, with the highlighted effect applied. The live console stays as it is. Where vtium cannot use the effect, such as a color map that is not active, the picture shows the console without the effect. The line beside the picture then says why. The picture needs a terminal that shows images. An activation or a deactivation takes effect once you save, as for a font.

### The Looks tab

The Looks tab lists four groups: the looks in your draft, the font sets, the color schemes, and the installed pointer themes. A look is a `[look NAME]` section of vtium.conf. It sets the font set, size, color scheme and vtlook of the display groups that name it. [Looks and effects](concepts/looks.md) explains what a look holds. Beside the list, the tab previews the highlighted look, font set or color scheme, and `p` switches the preview between the sample characters and a picture of the console.

On a look or font set, press `s` to cycle through four samples. Compare shell output, text styles and controls, symbols, and writing systems. Move to another entry to see the same sample with a different set.

Press Enter on a look to open its card. The card shows which display groups use the look, its name, font set, text font, size, color scheme, and effects. Press Enter on the name to edit it.

- Font set names the set the look uses. Press Enter to choose another set or `e` to edit its roles. If another look uses the same set or the set ships with vtium, keeping the edit gives this look a copy.
- Text font is a shortcut. Type part of a family name and press Enter to choose a matching set. If none fits, vtium-config makes one. The list shows active families whose regular face covers every printable ASCII character. Press Ctrl+A here or in a font set’s role list to include hidden fonts. Press it again to exclude them. Each list opens with hidden fonts excluded. If a font is still missing, check its state in [Fonts](#the-fonts-tab). You can choose a newly activated font for a role before you save.
- The size line offers the sizes that the look's text font supplies. A bitmap font offers the point sizes that draw each of its bitmap sizes. An outline font offers vtium-config's usual sizes, since it can take any size.
- The color scheme line offers the scheme that vtium.conf sets first, then the schemes built into vtium, then the active scheme files.
- The Effects line offers No filter, the presets and the vtlooks in `/etc/vtium/looks`, in the Effects tab's order. A vtlook with an error shows the error, and the look can still choose it.
- Under More details, the pointer theme line offers the theme that vtium.conf sets first, which leaves the look's own unset. Then come the active pointer themes, with vtium's own pictures first.

While the size list is open, a preview of the highlighted size draws below the list and follows the highlight. Enter picks the size.

`allow-window-ops` lets programs resize the console's grid, and it is off by default. Then a size you pick takes effect when vtium next starts, and the card says so. `w` in the Looks tab asks whether to let programs resize the grid. vtium-config writes `allow-window-ops = on` into the draft only when you answer `y`.

More details shows the fonts by role and any fonts this machine lacks. Esc closes the card and keeps its changes for Save. Among the looks, `n` makes a new look and lets you type its name, and `r` deletes a look after a question.

On a vtium console, press `u` to try the look. Press `k` in the banner to keep the look for this session, then save to use it at your next login. See [Use a look on the console](change-the-configuration.md#use-a-look-on-the-console).

Press Enter on a font set to see its roles, any missing fonts, and the looks that use it. Press `e` to edit the roles or `n` to create a set. You can mix bitmap and outline fonts. The picker shows active fonts and normally omits hidden ones. Ctrl+A switches between that list and all active fonts.

For lines, blocks, Braille, and legacy symbols, **Font set** uses the fonts in the set. **vtium sprites** uses vtium's own shapes. **Auto** uses sprites only where the fonts lack a character. **None** shows the missing character marker for the whole group.

Use `c` to copy a set. Editing a set that ships with vtium also makes a copy. F2 renames a set and updates the looks that use it. Press `r` to mark an unused set for removal or press `r` again to keep it. Save applies additions and removals together.

Enter on a color scheme or a pointer theme opens its detail. Space activates or deactivates a color scheme file, a color scheme that only the draft adds, or a pointer theme, and asks first when a look uses it. A pointer theme is activated by its folder, with every file in it. Space does nothing on a color scheme built into vtium. On a color scheme, `n`, `c`, `e`, `F2` and `r` make a new scheme, copy it, edit it, rename it and remove it. They do nothing on a pointer theme, and `u` and `p` do nothing on either. See [Color schemes](palettes.md) for details.

See [When a change takes effect](concepts/looks.md#when-a-change-takes-effect) and [How an install reaches the VTs](#how-an-install-reaches-the-vts).

### The Flow tab

A **route** connects displays and input devices to a display group. The group chooses the look. Read each row from left to right to see where the terminal appears and which devices control it.

- **CONFIGURATION** shows the routes in your draft.
- **NEW ROUTE** holds the route you are building. Dashed borders mark the parts you picked. A double border marks an empty place.
- **PARTS** lists displays, display groups, inputs, and looks. Press Space to add a part to the new route or take it out again. Press `a` to add the route to your draft.

Two special display groups stand for something other than a `[display-group NAME]` section: `Active terminal` and `Nowhere`.

Input devices that roam go to whichever terminal is on screen. CONFIGURATION shows them once, in the row ROAMING. That row's display group is the dotted box `Active terminal`, next to the sentence `These input devices go to the active terminal.`

A route to `Nowhere` holds the displays that vtium leaves off and the inputs that it ignores.

The view follows the devices while it is open. A device you plug in adds a part. When you unplug a device, its part turns grey and reads `not connected`. The device stays in the configuration until you take its part out of its route. Press `d` to read every device again.

The box's title color shows the kind of part: displays are cyan, display groups yellow, inputs green and looks magenta. The border shows the part's state:

- An amber border marks a connected device that is in no route yet.
- A grey border marks a part you cannot pick.
- A check mark `✓` marks a part you picked into NEW ROUTE.

With `NO_COLOR` set, or in a terminal without color, the view draws the same text and borders without color.

#### Making a part

Each group in PARTS starts with its template. A template is a box with a double border that reads `Add display… [Enter]`, `Add display group… [Enter]`, `Add input… [Enter]` or `Add look… [Enter]`. You never put a template in a route. Instead, press Enter on a template, or on an empty place in NEW ROUTE, to open its part maker. A part maker asks one question and lists the choices that answer it, each with a description.

| Part maker and its question | Choice | Description |
|---|---|---|
| `ADD A DISPLAY`: `Which displays should this route include?` | `All displays` | Every display, connected now or later |
| | `This display` | One display by its EDID, on any port |
| | `Connector` | Display on one connector, such as HDMI-A-1 |
| | `Hub port` | Display on one port of a DisplayPort hub |
| | `Graphics card` | Every display on one graphics card |
| `ADD A DISPLAY GROUP`: `Where should this route go?` | `New display group…` | Separate display group with its own consoles and look |
| | `Active terminal` | Terminal on screen, following you as you switch |
| | `Nowhere` | Displays off, inputs ignored |
| `ADD AN INPUT`: `Which input devices should this route include?` | `No input` | Display only, with no keyboard or mouse |
| | `All keyboards` | Every keyboard, connected now or later |
| | `All mice and touchpads` | Mice, touchpads and trackballs |
| | `All input devices` | Keyboards, pointers and every other kind of input |
| | `USB port` | Devices plugged into one USB port |
| | `This one device` | One device by its serial number, in any port |
| | `Model` | Every device of one make and model |
| | `Bluetooth device` | One paired Bluetooth device |
| | `Device name` | Devices that report a given name |
| | `Device type` | Touchscreens, tablets, joysticks and other kinds |
| | `udev property` | Devices with a given udev property (advanced) |
| `ADD A LOOK`: `Which look should the display group use?` | `default look` | What vtium.conf sets |
| | each look the draft holds | look |
| | `vt-console` and `builtin` | built-in look |

The input maker lists the choices from `USB port` on under the heading `OR CHOOSE BY`. Each of these choices opens a picker. So does each display choice after `All displays`. The picker lists each value that the connected devices give, with the devices that each value matches now. Its last line is `Other…`, where you type a value yourself. vtium-config checks a typed value the way vtium reads a rule. When it cannot use the value, it says so in one sentence, such as `This USB port is not a port path. Example: pci-0000:00:14.0-usb-0:3.4.`

A choice makes a part, which joins its group in PARTS. The status line then says, for example, `Added DP-9. Press [Space] to put it in NEW ROUTE.` When you opened the part maker from NEW ROUTE, the new part also goes into the new route.

#### Building and adding a route

Space on a part picks it into NEW ROUTE, and Space on it again takes it out. While you pick, the line beside NEW ROUTE says what the route still needs, such as `Pick an input device and a display. Press [a] to add the route.` or `Add a display to finish this route.` What a complete route needs depends on its display group:

- A route to a display group of its own is complete once it has its display group and at least one display.
- A route to `Active terminal` needs at least one input and no display.
- A route to `Nowhere` needs at least one display or input.

A complete route reads `This route is complete. Press [a] to add it.`

Press `a` to add the route to CONFIGURATION. vtium-config checks the route first. When something conflicts, the route stays in NEW ROUTE and one sentence says what conflicts. For example, vtium-config refuses a name that another display group has.

A display or an input can be in one route for each VT. So two routes can share a display when their display groups run on different VTs. For example, the display group desk on VT 3 and the display group panel on VT 4 can both show `All displays`. Each VT then shows its own display group. Sometimes you pick a display that a route on the same VT already holds. vtium-config then refuses it and names that VT: `The display All displays is already in the display group desk on VT 3. A display can be in one route for each VT.` An input that you put in two routes on the same VT roams instead. Adding the route moves that input to the ROAMING row. The status line says so when you pick the input.

#### A display group's card

Press Enter on a display group. Use Up and Down to move between settings, Left and Right to browse choices, and Enter to select one. You can rename the group, choose a look, set the number of consoles, and configure login and switching.

**Pixel density (DPI)** changes how large a point size appears on this group's displays. For example, 12 pt at 144 DPI gives a nominal size of 24 pixels. Enter a value from 20 to 1000, or clear the field to inherit the density. See [The sections of vtium.conf](head-file.md#reading-the-sections) for the order vtium uses.

The `Login` line sets the program that each console of the display group starts. It has two choices:

- `Default: /bin/login -p` leaves the display group's own `login` key unset. The choice shows the command that runs then: the `login` key at the top of vtium.conf, or vtium's default, `/bin/login -p`.
- `Other…` lets you type a command. vtium-config keeps the command only when its first word is one of two things. It can be the full path of a program that exists and can run. Or it can be a variable such as `$SHELL`. vtium replaces such a variable with its value when the console starts. Otherwise vtium-config says in one sentence what is wrong, such as `The login program login is not a full path. Start the path with /.`

The `Switch on Enter` line sets the display group's `switch-on-enter` key. With `on`, you can press Enter on one of the display group's own keyboards while another VT shows, and vtium switches to the display group's VT. With `off`, the default, vtium-config takes the key's line out of the draft. The switch does nothing in four cases:

- under `policy = closed`, the strict policy, which ignores any keyboard that no rule names,
- on an isolated display group, whose keyboards never switch the VT,
- on a display group that runs on every VT, and
- on a display group whose VTs are all above 12.

While the cursor is on the line, the card says when one of these cases applies, such as `This group uses all VTs. Press [e] and select a VT to use Switch on Enter.` See [The sections of vtium.conf](head-file.md) for details.

Under its settings, the card shows WHAT THIS DISPLAY GROUP DRAWS: the display group's font set, then its look, then its displays, joined left to right.

A route's card in CONFIGURATION changes only the settings above. The card says how to change the rest: `Press [e] to edit this route.` In NEW ROUTE, the display group's card has two more kinds of line. The line `VTs` is where you choose `every VT`, or one VT from `VT 1` to `VT 12`. Each part of the route also has a line, where Enter disconnects that part.

#### Revising a route

Press `e` on a route in CONFIGURATION to revise it. Revising takes the route out of CONFIGURATION and puts it into NEW ROUTE, with its parts picked. You can then change it and add it back with `a`. A route you add back unchanged leaves the draft exactly as it was. To remove a route, revise it and press Esc. The status line then says `Took the revised route out of the configuration.`

#### Labels

Enter on a display or an input in PARTS opens its detail, whose first line is `Label`. A label is a name of your own for the part. A labelled part shows the label as its box's title. Under the label, it shows the name that the system gives the device. Clear the field to remove the label. vtium-config writes each label into the `[labels]` section of the draft.

#### Saving

From any tab, press Ctrl+S to review the whole draft. Check the changed lines, font sets, and active fonts. Press Esc to keep editing or Ctrl+S again to save. [How an install reaches the VTs](#how-an-install-reaches-the-vts) explains the trial and restart prompts.

The File menu holds the rest of the document's actions. Show changes lists what is not saved, Edit as text opens the configuration in your editor, and Revert to saved drops the changes after a question. History loads a snapshot that an earlier save replaced, as one change. New starts a configuration from what is saved or from vtium's defaults.

To quit, press `q`. If you have unsaved changes, choose what to do with them.

| Key | Result |
|---|---|
| `s` | Review and save, then quit |
| `q` | Discard unsaved changes and quit |
| Esc | Return to the editor |

To resume later with your changes and undo history intact, press Ctrl+C from the editor.

#### The keys

Esc closes what is open, such as a card or a list box. Esc on NEW ROUTE clears it, and when you were revising a route, the route leaves the configuration. `d` reads the connected displays and input devices again. [vtium-config's screens and keys](reference/vtium-config-keys.md) lists what each key does on each screen.

The mouse selects a box with a click and opens it with a second click.

### The Settings tab

Open a section with Enter and select a setting. Press Enter again to choose from a list or type a value. Enter accepts the change and Esc cancels it. **Changed settings** shows the old and new values side by side.

### The Help tab

The Help tab has a page for each tab, for the menus and Save, for the mouse, and for the commands, and an About page. Each tab's page lists its keys and what each one does there.

### Macros

A macro is a short text file, usually named `NAME.vtmacro`, that drives the TUI with one step on each line. A step presses a key, such as `Alt+N` or `Ctrl+S`, types text, as in `Type "cullet"`, or clicks a label, as in `Click "built-in"`. `Expect At` makes sure the TUI is where the macro expects it, `Sleep` pauses, and `Screenshot` writes the screen. A line that starts with `#` is a comment. This macro opens the Settings tab and searches its settings for the font size:

```
# Find the font size among the settings.
Alt+S
Expect At settings
Type "?font-size"
Enter
Expect At any.filter
```

A macro acts, as a person at the keyboard does. `Expect At` names a place in the TUI, such as `settings` for the Settings tab or `any.filter` for a filtered list. When the TUI comes to rest somewhere else, the macro stops there, so the keys after it never reach a screen they were not written for. A macro makes sure of its place and checks nothing else. vtium-config's acceptance test cases, in `crates/vtium-config/tests/acceptance/`, check what it gives a person. Each case lists the steps a person takes, then checks the screen, a field, the configuration or a command's exit status.

`vtium config tui --macro FILE` plays the macro in the TUI, and any key you press stops it. A macro plays on a scratch copy of your draft, so its Save and its actions only say what they would do. `--macro -` reads the steps from standard input as they arrive, for example over ssh. `--macro-debug DIR` writes the screen after each step into a new folder DIR. The command exits 0 when every step passed, 1 when a step failed or the run was refused, and 2 when the macro does not parse.

`--live` plays the macro on the real configuration and runs the real commands, Save through sudo included. The macro must also start with the line `Set Live`, so that a macro written for a test never runs live by accident. vtium-config logs each real command in the system journal before it runs it. `no-allow-macro-live` in `/etc/vtium/vtium.conf` turns live runs off for the whole machine. Each problem's `[f] Fix` is a macro too, which vtium-config plays on your open configuration.

## Edit the file as root

Root can still edit `/etc/vtium/vtium.conf` with any editor. Start from the example, check your file, then install it owned by root:

```
# cp /etc/vtium/vtium.conf.example /etc/vtium/vtium.conf
# vtium check-config /etc/vtium/vtium.conf
```

A draft that was made before such an edit shows `made before the installed file changed`. Its install stops with exit status 3 until you revert the draft, or carry the change across by hand.

## Blanking from a script

`vtium blank --vt N` turns off the displays of the vtium on VT N at once. `vtium wake --vt N` turns them on again, as a key press does. Root and the user that vtium runs as may send these commands:

```
# vtium blank --vt 3
```

## Keep your own cursor style

A session starts with the cursor that vtium.conf sets: a block, which blinks while `blink` is on. A program can change the cursor's style, and many programs reset it when they exit. Programs such as vim send terminfo's `Se` capability as they exit, and vtium's terminfo entry makes `Se` return to the cursor vtium.conf sets. So after you quit vim, the cursor is the one the session started with.

To keep a style of your own, have your shell send it each time it shows a prompt. The sequence is `ESC [ N SP q`. N picks the style: 0 or 1 a blinking block, 2 a steady block, 3 a blinking underline, 4 a steady underline, 5 a blinking bar, 6 a steady bar. 7 returns to the cursor vtium.conf sets. A style you choose blinks or stays steady as its number says, whatever `blink` says.

For bash, this line in `~/.bashrc` asks for a blinking bar at each prompt:

```sh
PROMPT_COMMAND="printf '\e[5 q'; $PROMPT_COMMAND"
```

For zsh, these lines go in `~/.zshrc`:

```zsh
cursor_bar() { printf '\e[5 q' }
precmd_functions+=(cursor_bar)
```

For fish, these lines go in `~/.config/fish/config.fish`:

```fish
function cursor_bar --on-event fish_prompt
    printf '\e[5 q'
end
```

## Remove the login picture when you log in

A picture that `login-image` names stays on the screen after you log in, until it scrolls away or a screen clear removes it. To remove it as soon as you log in, add one line to the startup file that your login shell reads.

For bash, the line goes in `~/.bash_profile`, or in `~/.profile` when you have no `~/.bash_profile`. For zsh, the same line goes in `~/.zprofile`:

```sh
[ "$TERM_PROGRAM" = vtium ] && printf '\033_Ga=d,d=Z,z=-2147483648,q=2\033\\'
```

For fish, the line goes in `~/.config/fish/config.fish`:

```fish
status is-login; and test "$TERM_PROGRAM" = vtium; and printf '\033_Ga=d,d=Z,z=-2147483648,q=2\033\\\\'
```

fish's single quotes turn `\\` into one backslash, so the fish line doubles the last pair to send the same bytes.

The line sends a [kitty graphics](https://sw.kovidgoyal.net/kitty/graphics-protocol/) delete command. `a=d` deletes, and `d=Z` with `z=-2147483648` names every picture at that depth. The login picture always sits at -2147483648, the lowest depth there is, beneath every picture a program sends. The capital `Z` also frees the picture's memory at once. `q=2` asks vtium to send no answer, so nothing appears on the screen.

The line first checks that vtium is the terminal, since your startup file also runs when you log in on other terminals and other machines. vtium sets `TERM_PROGRAM=vtium` in every session, and its default login command, `/bin/login -p`, keeps it. When `reset-env` is off, the default command is `/bin/login` without `-p`, which keeps only `TERM`. Test `TERM` in that case instead:

```sh
[ "$TERM" = xterm-vtium ] && printf '\033_Ga=d,d=Z,z=-2147483648,q=2\033\\'
```

The line only deletes. No program can read the login picture's pixels or its file.
