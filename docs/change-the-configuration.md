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
| `/etc/vtium/fonts/NAME.vtfrit` | font sets (frits), each with a text font, styles, fonts for other characters, and drawing choices | the packages, and Save for a font set you make |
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
- Save uses sudo and asks for your password if needed. Each running vtium then reloads the new file and keeps its sessions. vtium-config asks first whether to restart vtium only where a change waits for a restart, and the question names those changes.
- `q` quits. With changes that are not saved, it asks first: `[s]` saves them, then quits, `[q]` quits and the draft keeps them, and Esc stays. The draft keeps every change, and vtium-config opens it again next time.
- Alt+P lists the problems. Press `f` to apply the fix or open the editor at the problem. Ctrl+Z undoes a fix. A fix never saves.

![The configuration as a document: the installed files, the draft, changes, Undo and Redo, Save's review and its install over a file changed on disk, History, Revert, and quitting](figures/config-document.svg)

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

A look combines a font set, a size, a color scheme, and effects. Here the display group `console` uses the look `my-look`.

```
[look my-look]
font-name = terminus

[display-group console]
look = my-look
```

To give `my-look` the font set `cullet-mono` at 11 pt, follow these steps.

1. Press Alt+L for Looks and Enter on `my-look`. The card shows both the font set and its text font.
2. Press Down to `Font set` and Enter to list the sets.
3. Press Ctrl+F to search the list box, type `cullet`, and press Enter to pick `cullet-mono`.
4. Move down past `Text font` to `Size` and press Enter. Pick `11 pt` and press Enter.
5. Press Esc to go back to the list, with the changes kept. Press Ctrl+S, read the review, and press Ctrl+S to save.

![A look's card with the list box of its font sets open under the Font set line](figures/howto-cullet-mono-11.png)

If you know the family name, choose `Text font` on the card. Pick a ready family and vtium-config selects a matching set or makes one. This can change the other fonts too. To keep the rest of your set, [edit one role](#edit-a-font-set) instead.

Under `More details`, you can see which fonts the look uses for each role. If Noto Color Emoji is inactive, `[A] Activate` activates it in the draft. You can also save with that warning.

The save changes the look's section of `/etc/vtium/vtium.conf`:

```
[look my-look]
font-size = 11
font-name = cullet-mono
```

A look's font set and size apply as soon as Save has saved them, when each running vtium reloads the new file.

To make the same change by hand, edit the look's section with `sudoedit /etc/vtium/vtium.conf`, then run `vtium check-config`. The `font-name` and `font-size` keys at the top of vtium.conf set the font of every terminal whose look does not set it. See [Choose a font](fonts.md) for those keys.

![Cullet Mono at 11 pt: the look's card, the font set and size lines, and Save writing the look's section](figures/scenario-cullet-mono-11.svg)

## Edit a font set

Choose where to start based on which looks you want to change.

- **One look.** Press `e` for `Edit set` on the look's card. If a package supplies the set or another look shares it, vtium-config makes a copy for this look. The same applies to a set named at the top of `vtium.conf`. Otherwise you edit your own set in place. Ctrl+Z undoes the copy and the assignment together.
- **Every look that uses your set.** Under `Font sets` on the Looks tab, open the set and press `e` for `Edit roles`. Editing your own set changes it in place. Editing a packaged set makes a copy that you can assign to looks yourself.

Choose the role you want to change, such as `Bold`, `Symbols and icons`, or `Emoji`. Press Enter and pick a font. The `Fallback` font supplies characters the earlier fonts lack.

You can also choose how vtium draws box lines, block elements, Braille, sextants, octants, and other legacy computing symbols. For example, select `Box drawing` and choose `vtium sprites` for vtium's own shapes. Choose `Font set` for the fonts' shapes or `Auto` to use sprites only for missing characters. These choices leave the font order unchanged. The [`glyph-source` settings](config.md) in `vtium.conf` take precedence.

Press Enter on the last row to keep the changes in your draft. Press Ctrl+S to review them and Ctrl+S again to save.

## The built-in looks

The Looks tab lists vtium's three built-in looks after the looks of your own: `default`, `vt-console` and `builtin`. Each is marked `built in`, and the mark reads `built in, adjusted` when vtium.conf has a section of the look's name. A built-in look's card shows the fonts vtium compiles in for it, such as `cullet-mono, then terminus, built in`. [The built-in looks](fonts.md#the-built-in-looks) describes each look.

A built-in look stays in vtium: `r` on one says so, and its name cannot be changed. You can still change a built-in look's keys on its card. The first change writes a section of the look's name, such as `[look default]`, which adjusts the built-in look and never replaces it. To start a look of your own from any look, press `c`. The copy is named after the look, such as `vt-console-copy`, and holds every key the look sets.

Under `More details`, `Smallest cell` sets the look's `min-cell`, the smallest character cell its font may render in. Left and Right step through `any` and the common cells, such as 8x16, and Enter lets you type a size. Where the font's cell is smaller, vtium renders the look's text in bitmap Terminus. For example, this section keeps JetBrains Mono for cells of at least 8×16 pixels:

```
[look my-look]
font-name = jetbrains-mono
min-cell = 8x16
```

The Looks tab also marks a look whose font set names a layer for Chinese, Japanese or Korean without the `unifont` layer after it, for example `cjk-jp without unifont`. Save still installs such a look. See [Layers that frits share](fonts.md#layers-that-frits-share) for details.

## JetBrains Mono, whose fonts are not active

vtium renders a font only while it is active. The vtium-fonts package activates the fonts of the catalog's font sets with its list, `/usr/share/vtium/batch.d/vtium-fonts.conf`. On a machine without vtium-fonts, nothing activates JetBrains Mono, even when Arch's `ttf-jetbrains-mono` package installed it.

These steps give the look `my-look` the font set `jetbrains-mono`, and activate its fonts:

1. Press Alt+L, open `my-look`, and press Enter on `Font set`.
2. Press Ctrl+F, type `^jetbrains-mono` and press Enter to pick `jetbrains-mono`. A search that starts with `^` matches names that start with what follows.
3. Press `f` for `[f] Fix` to activate the installed fonts in the draft.
4. Press Esc, then Ctrl+S. Check the font activations in the review and press Ctrl+S to save.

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

1. In Fonts, press Ctrl+F to search all groups by name. To browse, press Home and then Enter to cycle through the [four ways to group families](configure.md#the-fonts-tab).
2. Press Space on a family to activate it. In Looks, you can now add the family to a font set.
3. Press Ctrl+S to review the changes. If a font is in your home folder, Save copies it to `/usr/local/share/fonts` for everyone. Check the copies and press Ctrl+S to save.

Press Space again to deactivate a family. Before Save this also cancels the copies the activation would have made. Installed files stay on disk.

The bottom line shows **sudo active** while sudo can validate your session without asking for a password. Save and Flow previews use that authorization. Click the indicator or choose Actions › Forget sudo authorization to clear it for this session. When it expires the indicator disappears. The next operation that needs root can ask for your password again.

For individual styles, open **File types** near the bottom of the list. Open a family with Enter and press Space on a style. To return to the family list, press Home and Enter. Press `.` for More to see additional commands, including Add to set for choosing a role by hand.

You can also activate a whole family, such as JetBrains Mono, from the file tree.

1. Press Alt+N for the Fonts tab.
2. Move down to **File types** and press Enter.
3. Press Down to `Monospace`, under `Outline`, and Right to open it.
4. Press Down to `JetBrains Mono` and Space. The row reads `● active`.
5. Press Ctrl+S, read the review, and press Ctrl+S to save.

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

vtium-config checks the document after each change. Alt+P, or Problems in the File menu, opens the Problems screen. It shows each problem the check finds in one sentence, with the key that fixes it at the end of its line, such as `[f] Activate the font`. Problems that make `vtium check-config` refuse the file come first, then warnings. Save saves a file with warnings, and asks first before it saves a file the check refuses. Press `f` to apply the fix in one step. When you need to make a choice, vtium-config opens the relevant screen and tells you what to do there. F1 on a problem shows where it is, the check's own words and what to do. For a font that a font set names and that is not installed, F1 says to make the font files available on this machine. Where vtium knows the package that installs the font, F1 names it too, such as `ttf-jetbrains-mono`.

These steps set `font-name` to `jetbrains-mono`, whose fonts are not active, and fix the problem:

1. Press Alt+S, Enter on Fonts and text, Enter on `font-name`, type `jetbrains-mono`, and press Enter. Press Esc.
2. Press Alt+P. The Problems screen lists, under Warnings, `3 fonts that the configuration uses are not active.`
3. Press `f`. The fix activates the fonts in your draft. The message reads `Activated 3 fonts that the configuration uses. Press [Ctrl+Z] to undo.`
4. Ctrl+Z takes the fix back, as `Undone: Activate needed fonts (3).` says, and Ctrl+Y makes it again.
5. Press Ctrl+S, read the review, and press Ctrl+S to save.

![The Problems screen: one warning about a font that is not installed, what to do, the package that installs it, and [f] Fix](figures/howto-fix.png)

The save writes `font-name=jetbrains-mono` at the top of `/etc/vtium/vtium.conf`, and the three font lines of the previous section to `/etc/vtium/batch.conf`.

By hand, `vtium check-config` lists the same problems, each with its file and line. Change the line it names with `sudoedit`, and run `vtium check-config` again until it exits 0.

![Fix a problem: the Problems screen, [f] Fix changing the draft, Undo taking it back, and Save making it real](figures/scenario-fix.svg)

## Make a look and use it on the console

A look is made in the Looks tab and given to a display group in the Flow tab. Save then tries it on the console before it installs it.

<!-- The site rewrites the video's src and the link's href from this page's folder, and leaves the poster as written, so the poster names the path from the built page. -->
<figure>
<video src="figures/howto-make-a-look.webm" poster="../figures/howto-make-a-look.png" width="1280" height="800" autoplay loop muted playsinline aria-describedby="howto-make-a-look-caption"></video>
<figcaption id="howto-make-a-look-caption">vtium-config on a 1280×800 vtium console, one screen a second: the Looks tab, the new look big and its card, the Flow tab with the display group console, and Save's review. After k keeps the new configuration, the console redraws in the look's 16×32 font, 80 columns by 25 rows, and shows what Save did. <a href="figures/howto-make-a-look.webm">Open the video at its full size</a>, 1280×800.</figcaption>
</figure>

1. Press Alt+L for the Looks tab, and press `n` for a new look.
2. Type `big` in place of the suggested name and press Enter.
3. Set Font set to `mono`, Size to `24 pt`, and Color scheme to `vga`. Press Esc to go back to the list.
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

On a vtium console, vtium-config can ask vtium to try a look on your console at once, and you keep it only if you like it:

1. Press Alt+L for the Looks tab, and highlight a look, such as `my-look`.
2. Press `u` for Try it now. The console draws the whole look at once with its font, size, color scheme, and effect. vtium's banner counts down across the top of the display, and the message row says `The console tries the look my-look. [k] in vtium's banner keeps it.`
3. Press any key other than `k`, or let the countdown end, and the console goes back. vtium-config takes back the change it made, so your draft stays as it was.
4. Press `u` again, and this time press `k` in vtium's banner. The console keeps the look until you log out of that VT. The configuration gives the look to the console's display group, as one change that is not saved, and the message row names it: `The look of display group console changed to my-look.`
5. Press Ctrl+S, read the review, and press Ctrl+S to save. The look is then saved too.

![The message row over the Looks tab while vtium's banner asks whether to keep the look](figures/howto-use-look.png)

Trying a look needs no sudo. You can try a trusted system font that you activated in the draft. If the font still needs a system copy, vtium-config asks you to save first. A look you keep stays on the console until you log out, even if you quit vtium-config. The next login starts from the saved configuration.

vtium-config says why Use is off where it cannot run. In a terminal that is not a vtium console, such as one on your desktop, it says `Use requires a vtium console. This terminal is not one. [F1] Details`

The Fonts and Effects tabs preview fonts and effects, and send nothing to the console. On the command line, `vtium config look use NAME` uses the look NAME on the console you run it in, as `u` does.

## A hand edit while a draft is open

Root can edit `/etc/vtium/vtium.conf` with any editor while your draft holds changes. Save installs what vtium-config shows, so a save replaces the hand edit, and History keeps the edited file as a snapshot.

Say you set `my-look`'s size to 12 pt, and meanwhile someone adds `dpms-timeout = 300` to the installed file with `sudoedit`. When you press Ctrl+S, Save's review counts your document against the edited file. It shows `-dpms-timeout = 300` beside `+font-size = 12`, because the save removes the line that the edit added. Save asks nothing about the edit, and Ctrl+S installs your document. To keep the edit's line, add it in vtium-config before you save, or bring the edited file back from History afterwards, as [Restore a snapshot](#restore-a-snapshot) describes.

The command line asks first. `vtium config install` refuses to install over a file that changed after the draft was made. `vtium config update` merges the file's change into the draft, and `vtium config install --overwrite` installs the draft over it. `vtium config revert` starts the draft again from the installed file.

Whoever edits the file by hand checks the edit with `vtium check-config` before vtium next starts. vtium reads vtium.conf only when root owns it and nobody else can write it, and `sudoedit` keeps both true.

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
