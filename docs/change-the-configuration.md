# Change vtium's configuration

vtium reads its configuration from files that root owns, most of them under `/etc/vtium`. You can change those files with any editor as root, and vtium reads the result. This guide shows how to make the common changes with vtium-config, vtium's setup tool. It keeps your changes in a draft, shows you what they do to the files before you save, and installs them with one sudo. Each section names the files and the exact lines a change writes, and gives the same change by hand, checked with `vtium check-config`.

[Configure vtium](configure.md) describes the configuration file and `vtium config`'s commands. [vtium-config's screens and keys](reference/vtium-config-keys.md) lists every screen of the TUI and its keys.

## The files vtium reads

| File | What it holds | Who writes it |
|---|---|---|
| `/etc/vtium/vtium.conf` | the settings, and the looks, display groups and rules | you, through vtium-config's Save or as root |
| `/etc/vtium/batch.conf` | the active resources: one absolute path a line, for each font, color scheme, color map, shader or pointer theme vtium may use | you, through vtium-config's Save or as root |
| `/usr/share/vtium/batch.d/NAME.conf` | a package's list of the resources it activates, such as `vtium-fonts.conf` | the package manager |
| `/etc/vtium/batch.d/NAME.conf` | lists of your own, and a file that turns off the package's list of the same name | root |
| `/etc/vtium/fonts/NAME.vtfrit` | the font sets (frits), each a font and the fonts that fill in the characters it lacks | the packages, and Save for a font set you make |
| `/etc/vtium/looks/NAME.vtlook` | vtlooks, the frame filters a look applies | root |
| `/etc/vtium/palettes/NAME.palette` | color schemes of your own | Save, or root |

A resource is active only while one of the lists names it, and only when it passes the trust rule. The rule asks that root owns the file and every folder above it, that nobody else can write them, and that the file lives on a filesystem that stays mounted. See [Active resources and the trust rule](concepts/resources.md) for details.

![The configuration files: who owns each, where it lives, what reads it and when, and vtium-config's draft beside them with the one sudo of Save](figures/config-files.svg)

## How vtium-config changes them

Run `vtium config tui` in a terminal. The TUI is laid out for 100×30 and works from 80×25. A machine whose own console is smaller can be set up over ssh from a larger terminal. vtium-config opens on the Flow tab. Alt and the underlined letter go to each tab: Alt+N for Fonts, Alt+E for Effects, Alt+L for Looks, Alt+O for Flow, Alt+S for Settings and Alt+H for Help. The keys 1 to 6 do the same while nothing is open.

vtium-config treats the configuration as one document, the way an editor treats a file:

- Each change you make writes your draft at once, in `~/.config/vtium/drafts/`. The top row counts the changes not saved, as in `● 2 not saved`, and the problems the check finds. Each change is one step that Ctrl+Z takes back.
- Ctrl+Z undoes the last change and Ctrl+Y redoes it. Both keep working after a save.
- Ctrl+S opens Save's review, titled `Save to /etc/vtium/vtium.conf`. It shows the lines of vtium.conf that change, what the save activates or deactivates, and the problems the check reports. Each kind of resource it activates has its own heading, such as `Fonts that Save activates or deactivates` or `Pointer themes that Save activates or deactivates`. Ctrl+S again saves, and Esc cancels.
- When `vtium check-config` refuses the file, the review says what you can do. You can fix the problems, or stop and come back later, because the draft already keeps every change. You can also save anyway: Ctrl+S then asks first. If vtium cannot use the file when it starts, it may fall back to its defaults, and History keeps the file the save replaced.
- To save, vtium-config runs sudo once, so sudo asks for your password on the terminal. Each running vtium then reloads the new file and keeps its sessions. vtium-config asks first whether to restart vtium only where a change waits for a restart, and the question names those changes.
- `q` quits. With changes that are not saved, it asks first: `[s]` saves them, then quits, `[q]` quits and the draft keeps them, and Esc stays. The draft keeps every change, and vtium-config opens it again next time.
- Alt+P lists the problems. Each one offers `[f] Fix`, which takes you to the place and, where it can, makes the change as one change that Ctrl+Z takes back. A fix never saves.

![The configuration as a document: the installed files, the draft, changes, Undo and Redo, Save's review and its install, a file changed on disk, History, Revert, and quitting](figures/config-document.svg)

This is Save's review of one change, the size 11 pt added to the look `big`:

![Save's review: the title Save to /etc/vtium/vtium.conf, the line the look big gains, the warning the check reports, and the action bar with Ctrl+S Save, w Whole file and Esc Cancel](figures/howto-save.png)

To make the same change by hand, edit the file as root, then check it the way vtium reads it when it starts:

```
$ sudoedit /etc/vtium/vtium.conf
$ vtium check-config
```

`vtium check-config` prints each problem it finds, with its line. It exits 0 when it finds none, and 6 when the only problems are fonts that a font set needs and the machine lacks. See [Check a file](configure.md#check-a-file) for details.

## A fresh install

On a fresh install there is no `/etc/vtium/vtium.conf`, so vtium runs its defaults: one terminal on every display, in the built-in look `default`. That look renders Cullet Mono where the character cell is at least 8×16 pixels, and bitmap Terminus in smaller cells or in the minspec build. See [The built-in looks](fonts.md#the-built-in-looks) for details. There is no `/etc/vtium/batch.conf` either, so vtium uses the list of a fresh install. That list activates the fonts in `/usr/share/vtium/fonts`, and the lists that packages install in `/usr/share/vtium/batch.d` add to it.

The first time you open vtium-config, it makes a draft from a short header, which says what the file is. You made no change yet, so the top row counts none. These steps name the font set `cullet-mono` at the top of vtium.conf, so that the console renders it at every size, and save the first configuration. In a cell under 8×16, Cullet Mono then leaves Chinese, Japanese and Korean characters as hollow boxes, where the built-in look would render Terminus.

1. Press Alt+S for the Settings tab, and Enter to open Fonts and text.
2. Press Enter on `font-name`, type `cullet-mono`, and press Enter.
3. Press Esc, then Alt+N for the Fonts tab, and press `A` for Activate needed fonts. It activates each font that the configuration uses and that is installed but not active. Here that is Noto Color Emoji, which the font set's emoji layer names. Activate needed fonts skips a font you turned off on purpose.
4. Press Alt+P. The Problems screen says `No problems found.` Press Esc.
5. Press Ctrl+S, read the review, and press Ctrl+S to save.

![The Settings tab with Fonts and text open, a value being typed for font-name](figures/howto-fresh-install.png)

When vtium-fonts' list already activates every font of the set, Activate needed fonts says `Every font that the configuration uses is active.` and changes nothing.

The save writes `/etc/vtium/vtium.conf` for the first time: the header, then this line.

```
font-name=cullet-mono
```

It writes `/etc/vtium/batch.conf` for the first time too. The file starts with the list of a fresh install, so the fonts vtium ships stay active, and adds the font that Activate needed fonts activated:

```
/usr/share/fonts/noto/NotoColorEmoji.ttf
```

To make the same change by hand, write the line into vtium.conf, and give the font a list of its own in `/etc/vtium/batch.d`. A list there only adds to what is active, so you need not copy the list of a fresh install:

```
$ echo font-name=cullet-mono | sudo tee /etc/vtium/vtium.conf
$ sudo mkdir -p /etc/vtium/batch.d
$ echo /usr/share/fonts/noto/NotoColorEmoji.ttf | sudo tee /etc/vtium/batch.d/emoji.conf
$ vtium check-config
$ vtium config active
```

`vtium config active` lists each active resource and the file that activates it.

![A fresh install: what vtium uses with no files, font-name set in Settings, Activate needed fonts, and the first Save writing vtium.conf and batch.conf](figures/scenario-fresh-install.svg)

## Cullet Mono at 11 pt

A look says what a terminal renders with: its font set, size, color scheme and vtlook. This section starts from a configuration with one look, `my-look`, which the display group `console` uses:

```
[look my-look]
font-name = terminus

[display-group console]
look = my-look
```

These steps give the look the font set `cullet-mono` at 11 pt:

1. Press Alt+L for the Looks tab. The looks come first in its list, and the tab opens on `my-look`, the first look of your own. Press Enter on `my-look` to open its card.
2. Press Down to `Font set` and Enter. A list box opens under the line.
3. Press Ctrl+F to search the list box, type `cullet`, and press Enter to pick `cullet-mono`.
4. Press Down to `Size` and Enter. Pick `11 pt` and press Enter. Left and Right also step a line through its choices, where the line shows ◂ ▸.
5. Press Esc to go back to the list, with the changes kept. Press Ctrl+S, read the review, and press Ctrl+S to save.

![A look's card with the list box of its font sets open under the Font set line](figures/howto-cullet-mono-11.png)

The card lists the fonts the look draws, by role. With `cullet-mono` it says `1 font not active` when Noto Color Emoji, for the emoji layer, is not active. Save still works with that warning. `[A] Activate` on the card activates the font, as the next section shows.

The save changes the look's section of `/etc/vtium/vtium.conf`:

```
[look my-look]
font-size = 11
font-name = cullet-mono
```

A look's font set and size apply as soon as Save has saved them, when each running vtium reloads the new file.

To make the same change by hand, edit the look's section with `sudoedit /etc/vtium/vtium.conf`, then run `vtium check-config`. The `font-name` and `font-size` keys at the top of vtium.conf set the font of every terminal whose look does not set it. See [Choose a font](fonts.md) for those keys.

![Cullet Mono at 11 pt: the look's card, the font set and size lines, and Save writing the look's section](figures/scenario-cullet-mono-11.svg)

## The built-in looks

The Looks tab lists vtium's three built-in looks first: `default`, `vt-console` and `builtin`. Each is marked `built in`, and the mark reads `built in, adjusted` when vtium.conf has a section of the look's name. A built-in look's card shows the fonts vtium compiles in for it, such as `cullet-mono, then terminus, built in`. [The built-in looks](fonts.md#the-built-in-looks) describes each look.

A built-in look stays in vtium: `r` on one says so, and its name cannot be changed. You can still change a built-in look's keys on its card. The first change writes a section of the look's name, such as `[look default]`, which adjusts the built-in look and never replaces it. To start a look of your own from any look, press `c`. The copy is named after the look, such as `vt-console-copy`, and holds every key the look sets.

The card's last line, `Smallest cell`, sets the look's `min-cell`: the smallest character cell its font may render in. Left and Right step through `any` and the common cells, such as 8x16, and Enter lets you type a size. Where the font's cell is smaller, vtium renders the look's text in bitmap Terminus. For example, this section keeps JetBrains Mono for cells of at least 8×16 pixels:

```
[look my-look]
font-name = jetbrains-mono
min-cell = 8x16
```

The Looks tab also marks a look whose font set names a layer for Chinese, Japanese or Korean without the `unifont` layer after it, for example `cjk-jp without unifont`. Save still installs such a look. See [Layers that frits share](fonts.md#layers-that-frits-share) for details.

## JetBrains Mono, whose fonts are not active

vtium renders a font only while it is active. The vtium-fonts package activates the fonts of the catalog's font sets with its list, `/usr/share/vtium/batch.d/vtium-fonts.conf`. On a machine without vtium-fonts, nothing activates JetBrains Mono, even when Arch's `ttf-jetbrains-mono` package installed it.

These steps give the look `my-look` the font set `jetbrains-mono`, and activate its fonts:

1. Press Alt+L, Enter on `my-look`, Down to `Font set` and Enter.
2. Press Ctrl+F, type `^jetbrains-mono` and press Enter to pick `jetbrains-mono`. A search that starts with `^` matches names that start with what follows.
3. The card's fonts read `3 fonts not active · [A] Activate`. Press `f` for `[f] Fix`. It activates the fonts and says `Activated 3 fonts that the configuration uses. Press [Ctrl+Z] to undo.`
4. Press Esc, then Ctrl+S. The review lists the fonts under `Fonts that Save activates or deactivates`. Press Ctrl+S to save.

![A look's card with the font set jetbrains-mono: two fonts not active, one missing, and [f] Fix on the action bar](figures/howto-jetbrains-mono.png)

A font that is not installed shows as `✗ missing`, and Enter on its line says why. Fix and Activate needed fonts activate only fonts that are installed and pass the trust rule. A missing font in a layer, such as Symbols Nerd Font Mono, is no problem: the font set renders without it.

The save changes one line of the look in `/etc/vtium/vtium.conf`:

```
[look my-look]
font-name = jetbrains-mono
```

It adds a line to `/etc/vtium/batch.conf` for each font file it activates, such as these:

```
/usr/share/fonts/TTF/JetBrainsMono-Regular.ttf
/usr/share/fonts/TTF/JetBrainsMono-Bold.ttf
/usr/share/fonts/noto/NotoColorEmoji.ttf
```

To make the same change by hand, edit the look with `sudoedit /etc/vtium/vtium.conf`, and list the fonts in a file of your own:

```
$ ls /usr/share/fonts/TTF/JetBrainsMono-*.ttf /usr/share/fonts/noto/NotoColorEmoji.ttf | sudo tee /etc/vtium/batch.d/jetbrains-mono.conf
$ vtium check-config
```

`vtium check-config` names each font a font set uses that is not active. vtium reads the lists again when a session ends, so the fonts render from the next login.

![JetBrains Mono: the look's font set changed, the problem on its card, [f] Fix, and the batch.conf lines it writes](figures/scenario-jetbrains-mono.svg)

## Activate a font family

The Fonts tab lists every font on the machine as a tree: bitmap or outline fonts, then a class such as Monospace, then each family, then its styles. Right or Enter opens a branch. Space activates or deactivates a family, with every style of it, or one style. On the groups above a family, Space activates nothing, so you never activate every font of a kind by accident. Activating the whole family lets a font set render the family's real bold and italic instead of making them up.

These steps activate the family JetBrains Mono:

1. Press Alt+N for the Fonts tab.
2. Press Down to `Monospace`, under `Outline`, and Right to open it.
3. Press Down to `JetBrains Mono` and Space. The row reads `● active`.
4. Press Ctrl+S, read the review, and press Ctrl+S to save.

![The Fonts tab's tree: Bitmap and Outline, Monospace open, the family DejaVu Sans Mono open on its style Regular, and the style's detail beside the list](figures/howto-activate-family.png)

The save adds a line to `/etc/vtium/batch.conf` for each file of the family that is installed and passes the trust rule, such as:

```
/usr/share/fonts/TTF/JetBrainsMono-Regular.ttf
/usr/share/fonts/TTF/JetBrainsMono-Bold.ttf
```

Space on an active family deactivates it. When a package's list activates the family, vtium-config writes a line that starts with `-`, such as `-/usr/share/fonts/TTF/JetBrainsMono-Bold.ttf`, which turns that file off whichever list names it.

To make the same change by hand, list the family's files in a file of your own in `/etc/vtium/batch.d`, as the previous section shows. `vtium config active` then lists them as active.

![Activate a font family: Space on a family in the Fonts tree, every trusted style activated, and the batch.conf lines](figures/scenario-activate-family.svg)

## Fix a problem with [f] Fix

vtium-config checks the document after each change. Alt+P, or Problems in the File menu, opens the Problems screen, which shows each problem the check finds in full, with where it is and what to do. Problems that make `vtium check-config` refuse the file come first, then warnings. Save saves a file with warnings, and asks first before it saves a file the check refuses. Each problem offers `[f] Fix`. A fix plays a short sequence of keys on the open document: it goes to the place of the problem and, where vtium-config can resolve it, makes the change. A problem it cannot resolve, such as a font that is not installed, is only shown, with what to do there. For a font that a font set names and that is not installed, the screen says to make the font files available on this machine. Where vtium knows the package that installs the font, the screen names it too, such as `ttf-jetbrains-mono`.

These steps set `font-name` to `jetbrains-mono`, whose fonts are not active, and fix the problem:

1. Press Alt+S, Enter on Fonts and text, Enter on `font-name`, type `jetbrains-mono`, and press Enter. Press Esc.
2. Press Alt+P. The Problems screen lists, under Fonts, `3 fonts that the configuration uses are not active`.
3. Press `f`. The fix opens the Fonts tab and runs Activate needed fonts: `Activated 3 fonts that the configuration uses. Press [Ctrl+Z] to undo.`
4. Ctrl+Z takes the fix back, as `Undid Activate needed fonts (3).` says, and Ctrl+Y makes it again.
5. Press Ctrl+S, read the review, and press Ctrl+S to save.

![The Problems screen: one warning about a font that is not installed, what to do, the package that installs it, and [f] Fix](figures/howto-fix.png)

The save writes `font-name=jetbrains-mono` at the top of `/etc/vtium/vtium.conf`, and the three font lines of the previous section to `/etc/vtium/batch.conf`.

By hand, `vtium check-config` lists the same problems, each with its file and line. Change the line it names with `sudoedit`, and run `vtium check-config` again until it exits 0.

![Fix a problem: the Problems screen, [f] Fix playing on the open document, Undo taking it back, and Save making it real](figures/scenario-fix.svg)

## Make a look and use it on the console

A look is made in the Looks tab and given to a display group in the Flow tab. Save then tries it on the console before it installs it.

<!-- The site rewrites the video's src and the link's href from this page's folder, and leaves the poster as written, so the poster names the path from the built page. -->
<figure>
<video src="figures/howto-make-a-look.webm" poster="../figures/howto-make-a-look.png" width="1280" height="800" autoplay loop muted playsinline aria-describedby="howto-make-a-look-caption"></video>
<figcaption id="howto-make-a-look-caption">vtium-config on a 1280×800 vtium console, one screen a second: the Looks tab, the new look big and its card, the Flow tab with the display group console, and Save's review. After k keeps the new configuration, the console redraws in the look's 16×32 font, 80 columns by 25 rows, and shows what Save did. <a href="figures/howto-make-a-look.webm">Open the video at its full size</a>, 1280×800.</figcaption>
</figure>

1. Press Alt+L for the Looks tab, and press `n` for a new look.
2. Erase the name, type `big`, and press Enter. The look's card opens with its name, font set, size and color scheme.
3. Set Font set to `mono`, Size to `24 pt` and Color scheme to `vga`. Press Esc to go back to the list.
4. Press Alt+O for the Flow tab, choose the display group `console`, and set its Look to `big`. Press Esc.
5. Press Ctrl+S to see what saving changes, and Ctrl+S again to save.
6. The console tries the new configuration and shows a countdown. Press `k` on the console to keep it.

Save writes the look's section and gives it to the display group in `/etc/vtium/vtium.conf`:

```
[look big]
palette = vga
font-size = 24
font-name = mono

[display-group console]
look = big
```

## Use a look on the console

On a vtium console, vtium-config can apply a look to the console at once, and save it only if you keep it:

1. Press Alt+L for the Looks tab, and highlight a look, such as `my-look`.
2. Press `u` for Use. The console draws the look's font set at the look's size, and the message row asks `Keep this look? [Enter] Keep  [Esc] Go back  (10 s)`. If the look draws a font that only your draft activates, vtium-config first runs `sudo vtium-config apply` to let the console try that font, and sudo may ask for your password.
3. Press Esc, or wait for the end of the 10 seconds, and the console goes back. Nothing is written: your draft and vtium.conf stay as they were.
4. Press `u` again, and this time press Enter. The look becomes the look of the console's terminal, as one change, and Save's review opens at once.
5. Press Ctrl+S to save. The look is now saved and in use.

![Use's question on the message row over the Looks tab: Keep this look, Enter to keep it, Esc to go back, and the seconds left](figures/howto-use-look.png)

Save writes your whole draft, so its review lists your other unsaved changes too. If you leave Save's review, or the save fails, the console goes back and the change stays in your draft. The look's color scheme and vtlook take effect when vtium starts again with the saved look, which Save offers to do.

vtium-config says why Use is off where it cannot run. In a terminal that is not a vtium console, such as one on your desktop, it says `Use requires a vtium console. This terminal is not one. [F1] Details` When the configuration turns `allow-font-ops` off, it says `Use is off: allow-font-ops is off. Turn it on in Settings › Fonts and text.`

The Fonts and Effects tabs preview fonts and effects, and send nothing to the console. On the command line, `vtium config use-frit cullet-mono` switches the console you run it in to a font set until you log out.

## A hand edit while a draft is open

Root can edit `/etc/vtium/vtium.conf` with any editor while your draft holds changes. vtium-config notices when you save: the installed file is no longer the one your draft started from.

Say you set `my-look`'s size to 12 pt, and meanwhile someone adds `dpms-timeout = 300` to the installed file with `sudoedit`. When you press Ctrl+S, Save shows `The file changed on disk since you opened it.` with that change, then yours, and says whether the two touch the same lines. You then have three choices:

- `[u] Update` brings the file's change into your document, then shows the review again. Press Ctrl+S there to save both.
- `[o] Overwrite` saves your document over the file's change. The file it replaces stays in History.
- `[r] Revert` asks first, then reloads the file from disk and drops your changes.

![Save's screen for a file changed on disk: the file's change, your change, and Update, Overwrite and Revert](figures/howto-hand-edit-draft.png)

Where both sides changed the same lines, Update lists those lines one by one. `[m]` keeps yours and `[i]` keeps the installed file's, and Save appears once each is settled.

After Update and Save, `/etc/vtium/vtium.conf` holds both changes, among its other lines:

```
dpms-timeout = 300
version = 1

[look my-look]
font-size = 12
font-name = terminus
```

The command line has the same choices. `vtium config update` merges the file's change into the draft, and `vtium config install --overwrite` installs the draft over it. `vtium config revert` starts the draft again from the installed file.

Whoever edits the file by hand checks the edit with `vtium check-config` before vtium next starts. vtium reads vtium.conf only when root owns it and nobody else can write it, and `sudoedit` keeps both true.

![A hand edit while a draft is open: Save's changed-on-disk screen, Update by a three-way merge or Overwrite, and vtium check-config on the hand edit](figures/scenario-hand-edit-draft.svg)

## Restore a snapshot

Each save keeps the file it replaces as a snapshot, in `~/.config/vtium/installed/`. These steps bring one back:

1. Press Alt+F for the File menu, then `h` for History. It lists the snapshots by the time a save replaced each one.
2. Pick a snapshot and press Enter. A sheet names the snapshot and offers `[v] View changes`, which shows what it would change, and `[a] Use this snapshot`.
3. Press `a`. vtium-config loads the snapshot as one change: `Restored the snapshot of 2026-11-27 09:00 as 1 change. Press [Ctrl+Z] to undo.`
4. Press Ctrl+S, read the review, and press Ctrl+S to save.

![The sheet of a snapshot: when a save replaced it, [v] View changes and [a] Use this snapshot](figures/howto-restore-version.png)

The save writes the snapshot as `/etc/vtium/vtium.conf`, and the file it replaces joins History in turn.

On the command line, `vtium config history` lists the same snapshots, newest first. `vtium config restore N` copies one into the draft, and `vtium config restore N --apply` also installs it, with the same sudo as a save. By hand, `sudo vtium-config apply` keeps the file each save replaced as `/etc/vtium/vtium.conf.bak`, so this puts back the previous file:

```
$ sudo cp /etc/vtium/vtium.conf.bak /etc/vtium/vtium.conf
$ vtium check-config
```

`vtium config restore --default` installs vtium's default configuration instead, after it asks you. [Get a usable console back](get-a-usable-console-back.md) covers a console whose font leaves it too small or unreadable.

![Restore a snapshot: History, a snapshot loaded as one change, Save installing it, and Undo](figures/scenario-restore-version.svg)

## Complete the commands in your shell

The packages install completion for zsh, bash and fish. Press Tab while you type a vtium-config command, and the shell offers the commands, options and names that can come next. After `vtium-config look set `, for example, Tab offers the looks of your draft. The packages also install `vtcfg`, a shorter name for vtium-config, and Tab completes it the same way.

Each shell loads its script from where the package puts it:

| Shell | Script | When it takes effect |
|---|---|---|
| zsh | `/usr/share/zsh/site-functions/_vtium-config` | in a new shell that runs `compinit`, as most zsh setups do |
| bash | `/usr/share/bash-completion/completions/vtium-config` | in a new shell, once the bash-completion package is installed |
| fish | `/usr/share/fish/vendor_completions.d/vtium-config.fish` | in a new shell |

At each Tab the script asks vtium-config for the words, so it stays right when vtium-config changes. vtium-config reads your drafts, the library and the font sets for them, and changes nothing.

A vtium-config that you built yourself, or installed under another prefix, prints the script for a folder of your own:

```
$ vtium-config completion fish > ~/.config/fish/completions/vtium-config.fish
```

`vtium-config completion zsh` prints zsh's script, which you save as `_vtium-config` in a folder on your `fpath`. `vtium-config completion bash` prints bash's, which you save as `~/.local/share/bash-completion/completions/vtium-config`. For `vtcfg`, bash and fish need the same file under that name too, as a link.

Tab after `vtium config` completes nothing yet, because the scripts complete vtium-config's own command line.
