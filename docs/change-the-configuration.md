# Change vtium's configuration

Run `vtium config tui` as yourself. vtium-config keeps changes in your draft until you save. You can review the changes before sudo asks for permission to install them.

To change the appearance of a console, start with the part you want to change.

- **Fonts** lets you [activate a family](#activate-a-font-family) so you can use it in a font set.
- **Looks** lets you [combine fonts in a set](#edit-a-font-set), then choose a set, size, color scheme, and effects for a look.
- **Flow** lets you [assign the look to a display group](#make-a-look-and-use-it-on-the-console). The group's rules determine which displays use it.

For the command line and configuration file, see [Configure vtium](configure.md). For keyboard shortcuts, see [Screens and keys](reference/vtium-config-keys.md).

## The files vtium reads

| File | What it holds | Who writes it |
|---|---|---|
| `/etc/vtium/vtium.conf` | the settings, and the looks, display groups and rules | you, through vtium-config's Save or as root |
| `/etc/vtium/batch.conf` | the active resources: one absolute path a line, for each font, color scheme, color map, shader or pointer theme vtium may use | you, through vtium-config's Save or as root |
| `/usr/share/vtium/batch.d/NAME.conf` | a package's list of the resources it activates, such as `vtium-fonts.conf` | the package manager |
| `/etc/vtium/batch.d/NAME.conf` | lists of your own, and a file that turns off the package's list of the same name | root |
| `/etc/vtium/fonts/NAME.vtfrit` | a font set, including the fonts for each role and how to render special characters | packages and vtium-config |
| `/etc/vtium/looks/NAME.vtlook` | vtlooks, the frame filters a look applies | root |
| `/etc/vtium/palettes/NAME.palette` | color schemes of your own | Save, or root |

To use a font file, vtium checks both its activation and its location. Root must own the file and its parent directories. Other users must have no write access. The filesystem must stay mounted. See [Active resources and the trust rule](concepts/resources.md).

![The configuration files: who owns each, where it lives, what reads it and when, and vtium-config's draft beside them with the one sudo of Save](figures/config-files.svg)

## How vtium-config changes them

The editor opens on **Flow**. You need a terminal at least 80×25, preferably 100×30 or larger. If your console is too small, open the editor over SSH from a larger terminal.

Press Alt and the underlined letter to switch tabs. From left to right the shortcuts are Alt+N (Fonts), Alt+E (Effects), Alt+L (Looks), Alt+O (Flow), Alt+S (Settings), and Alt+H (Help). When no menu or dialog is open, you can also press `1` to `6`.

### Review and save

1. Make a change. vtium-config updates your draft in `~/.config/vtium/drafts/` and counts unsaved changes in the top row. Ctrl+Z undoes a change and Ctrl+Y redoes it, even after a save.
2. Press Alt+P to check for problems. Press `f` to apply a suggested fix or open the relevant editor. You can undo a fix with Ctrl+Z.
3. Press Ctrl+S to review the changes. Press `w` to see the whole file or Esc to return to editing. Check the list of resources to activate or deactivate.
4. Press Ctrl+S again to save. If `vtium check-config` rejects the file, you can go back and fix it or confirm that you want to save anyway. If a setting needs a restart, the editor asks before restarting vtium on the affected VTs. Enter your sudo password if prompted.
5. **On a vtium console**, watch for a trial countdown. Press `k` on the indicated VT to keep the configuration. Any other key or a timeout cancels the save and leaves your changes in the draft. If you're already running the proposed configuration, vtium can skip the trial.

After a local save, vtium reloads the files. **Over SSH or in a desktop terminal**, the editor installs the files without a live trial. Running sessions keep their settings until the next login on each VT.

### Leave the editor

Press `q` to quit. If you have unsaved changes, press `s` to review and save them before quitting, or Esc to keep editing. **Pressing `q` again discards the unsaved changes.** To leave your draft and undo history intact for later, press Ctrl+C instead.

![The configuration as a document: the installed files, the draft, changes, Undo and Redo, Save's review and its install over a file changed on disk, History, Revert, and quitting](figures/config-document.svg)

For example, the review below shows a change to 11 pt in the look `big`.

![The review shows JetBrains Mono at 11 pt for the look big and a warning about a missing font.](figures/howto-save.png)

You can also edit the system file as root. Run `vtium check-config` afterwards to check the result.

```
$ sudoedit /etc/vtium/vtium.conf
$ vtium check-config
```

`vtium check-config` prints each problem it finds, with its line. It exits 0 when it finds none, and 6 when the only problems are fonts that a font set needs and the machine lacks. See [Check a file](configure.md#check-a-file) for details.

## A fresh install

Without `/etc/vtium/vtium.conf`, vtium shows the same terminal on every display. The [built-in look](fonts.md#the-built-in-looks) chooses Cullet Mono for cells at least 8×16 pixels and bitmap Terminus for smaller cells or the minspec build.

Without `/etc/vtium/batch.conf`, vtium activates the fonts in `/usr/share/vtium/fonts`. Packages can activate additional fonts in `/usr/share/vtium/batch.d`.

To use Cullet Mono even in small cells, set the top-level `font-name` in Settings. The first draft contains only a short header. In this example Noto Color Emoji is installed but inactive.

1. Press Alt+S for the Settings tab, and Enter to open Fonts and text.
2. Press Enter on `font-name`, type `cullet-mono`, and press Enter.
3. Press Esc, then Alt+N for Fonts. Press uppercase `A` for **Activate needed fonts**. This activates Noto Color Emoji in the draft. The command skips fonts you explicitly turned off.
4. Press Alt+P. Wait for the check to finish before reading the result, then press Esc.
5. Press Ctrl+S, read the review, and press Ctrl+S to save.

![The Settings tab with Fonts and text open, a value being typed for font-name](figures/howto-fresh-install.png)

If a package already activates every font the set uses, **Activate needed fonts** makes no changes.

The first save adds this line below the header in `/etc/vtium/vtium.conf`.

```
font-name=cullet-mono
```

If you activated Noto Color Emoji, the first save also creates `/etc/vtium/batch.conf`. It keeps the fonts that ship with vtium active and adds the path to your emoji font.

```
/usr/share/fonts/noto/NotoColorEmoji.ttf
```

To do this by hand on a fresh install, first check the path to Noto Color Emoji on your machine. Put the path in a separate list under `/etc/vtium/batch.d` to keep the default activations.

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

1. Press Alt+L for Looks and Enter on `my-look`. The card shows which font set the look uses and which family supplies its regular text.
2. Press Down to `Font set` and Enter to list the sets.
3. Press Ctrl+F to search the list box, type `cullet`, and press Enter to pick `cullet-mono`.
4. Move down past `Text font` to `Size` and press Enter. Pick `11 pt` and press Enter.
5. Press Esc to go back to the list, with the changes kept. Press Ctrl+S, read the review, and press Ctrl+S to save.

![The Size menu on a look's card with 11 pt highlighted.](figures/howto-cullet-mono-11.png)

If you know the family name, choose **Text font** and type part of the name. Press Enter to select an active family. vtium-config finds or creates a matching font set, which can change the other fonts too. To keep the other fonts, [edit one role](#edit-a-font-set) instead.

Press Ctrl+A in the font picker to include families you hid in Fonts. Press Ctrl+A again to hide them. If a family is still missing, [check its activation](#activate-a-font-family).

The save changes the look's section of `/etc/vtium/vtium.conf`:

```
[look my-look]
font-size = 11
font-name = cullet-mono
```

To make the same change by hand, edit the look's section with `sudoedit /etc/vtium/vtium.conf`, then run `vtium check-config`. Top-level `font-name` and `font-size` supply defaults for looks that leave those keys unset. See [Choose a font](fonts.md).

![Cullet Mono at 11 pt: the look's card, the font set and size lines, and Save writing the look's section](figures/scenario-cullet-mono-11.svg)

## Edit a font set

Choose where to start based on which looks you want to change.

- **One look.** Press `e` for `Edit set` on the look's card. If a package supplies the set or another look shares it, vtium-config makes a copy for this look. The same applies to a set named at the top of `vtium.conf`. Otherwise you edit your own set in place. Ctrl+Z undoes the copy and the assignment together.
- **Every look that uses your set.** Under `Font sets` on the Looks tab, open the set and press `e` for `Edit roles`. Editing your own set changes it in place. Editing a packaged set makes a copy that you can assign to looks yourself.

A font set can combine bitmap and outline fonts. Highlight a role, press Enter, and choose an active font. Ctrl+A includes hidden families here too.

- **Text font** starts with **Regular**, the main font in any writing system. You can change Bold, Italic, and Bold italic independently. **Synthetic** means vtium creates the style from Regular.
- **Additional fonts** supply characters the earlier fonts lack. Use **Scripts** for one or more writing systems, such as Arabic or Devanagari. Select a font again to remove it. You can also choose fonts for **Symbols and icons**, **Emoji**, and **Fallback**. vtium tries the fallback font last.
- **Drawing** controls box drawing, block elements, Braille, sextants, octants, and legacy computing symbols. Choose **Font set** to use the fonts' shapes or **vtium sprites** for built-in shapes. **Auto** uses sprites for missing characters. **None** displays the missing character marker for the entire group. A [`glyph-source` setting](config.md) in `vtium.conf` takes precedence.

Press Enter on the last row to keep your changes in the draft. Back in Looks, highlight a set or look and press `s` to cycle through four test cards. Compare a shell session, text styles and controls, symbols, and writing systems. Press Ctrl+S to review, then Ctrl+S again to save.

## The built-in looks

The Looks tab lists three [built-in looks](fonts.md#the-built-in-looks) after your own looks. They are `default`, `vt-console`, and `builtin`. A look marked `built in, adjusted` has its own section in `vtium.conf`.

You can adjust a built-in look on its card. The first change adds a section such as `[look default]`. You can't rename or remove a built-in look. Press `c` to make an editable copy, such as `vt-console-copy`.

Under **More details**, **Smallest cell** sets the minimum cell size for the look's font. Press Left or Right to choose a common size, or Enter to type one. The following example uses JetBrains Mono for cells at least 8×16 pixels. Smaller cells use bitmap Terminus.

```
[look my-look]
font-name = jetbrains-mono
min-cell = 8x16
```

The Looks tab also marks a look whose font set names a layer for Chinese, Japanese or Korean without the `unifont` layer after it, for example `cjk-jp without unifont`. Save still installs such a look. See [Layers that frits share](fonts.md#layers-that-frits-share) for details.

## JetBrains Mono, whose fonts are not active

Installing a font and activating it for vtium are separate steps. On Arch, for example, `ttf-jetbrains-mono` supplies the files. The `vtium-fonts` package activates fonts through `/usr/share/vtium/batch.d/vtium-fonts.conf`. If your files are installed but inactive, you can activate them from the look's card.

1. Press Alt+L, open `my-look`, and press Enter on `Font set`.
2. Press Ctrl+F, type `^jetbrains-mono` and press Enter to pick `jetbrains-mono`. A search that starts with `^` matches names that start with what follows.
3. Press `f` for `[f] Fix` to activate the installed fonts in the draft.
4. Press Esc, then Ctrl+S. Check the font activations in the review and press Ctrl+S to save.

![The look my-look uses the jetbrains-mono set. The action bar offers Activate and Fix.](figures/howto-jetbrains-mono.png)

If a file is missing, **Fix** can't install its package. Press Alt+P, highlight the problem, and press F1 to check which package supplies the font. A missing optional layer, such as Symbols Nerd Font Mono, leaves the other fonts available.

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
$ sudo mkdir -p /etc/vtium/batch.d
$ ls /usr/share/fonts/TTF/JetBrainsMono-*.ttf /usr/share/fonts/noto/NotoColorEmoji.ttf | sudo tee /etc/vtium/batch.d/jetbrains-mono.conf
$ vtium check-config
```

Run `vtium config active` to check which list activates each font.

![JetBrains Mono: the look's font set changed, the problem on its card, [f] Fix, and the batch.conf lines it writes](figures/scenario-jetbrains-mono.svg)

## Activate a font family

1. Press Alt+N for Fonts. Press Ctrl+F to search by name, or Home and Enter to change [how the list groups families](configure.md#the-fonts-tab).
2. Highlight a family. Press `s` to switch between a terminal sample and a sample for the selected writing system or feature.
3. Press Space to activate the family. You can now choose its fonts in Looks.
4. Press Ctrl+S to review the changes. For fonts in your home folder, check the proposed copies to `/usr/local/share/fonts`. Press Ctrl+S again to install them for everyone.

Press Space again to deactivate a family. If a look uses the family, vtium-config asks you to confirm. Deactivating a family cancels pending copies and leaves installed files on disk.

To tidy the list without changing activation, press `h` to hide a family. Open **Hidden fonts** at the bottom and press `h` or Enter on a family to show it again. Reserved fonts stay visible. vtium-config saves this preference immediately in `vtium-config.conf`.

While **sudo active** appears at the bottom, Save and Flow previews can reuse your authorization. Click the indicator or choose **Actions › Forget sudo authorization** to clear it. If the authorization expires, the next operation that needs root can ask for your password again.

To activate individual styles, open **File types** near the bottom. Press Enter on a family and Space on a style. To assign an active font to a role, press `a` for **Add to set**.

You can also activate a whole family, such as JetBrains Mono, from the file tree.

1. Press Alt+N for the Fonts tab.
2. Move down to **File types** and press Enter.
3. Press Down to `Monospace`, under `Outline`, and Right to open it.
4. Press Down to `JetBrains Mono` and Space. The row reads `● active`.
5. Press Ctrl+S, read the review, and press Ctrl+S to save.

![The Fonts tab shows DejaVu Sans Mono Regular as active, along with its location and supported writing systems.](figures/howto-activate-family.png)

The save adds a line to `/etc/vtium/batch.conf` for each file of the family that is installed and passes the trust rule, such as:

```
/usr/share/fonts/TTF/JetBrainsMono-Regular.ttf
/usr/share/fonts/TTF/JetBrainsMono-Bold.ttf
```

Space on an active family deactivates it. When a package's list activates the family, vtium-config writes a line that starts with `-`, such as `-/usr/share/fonts/TTF/JetBrainsMono-Bold.ttf`, which turns that file off whichever list names it.

To make the same change by hand, list the family's files in a file of your own in `/etc/vtium/batch.d`, as the previous section shows. `vtium config active` then lists them as active.

![Activate a font family: Space on a family in the Fonts tree, every trusted style activated, and the batch.conf lines](figures/scenario-activate-family.svg)

## Fix a problem with [f] Fix

Press Alt+P or choose **File › Problems**. Problems that prevent a normal save appear first, followed by warnings. Highlight a problem and press F1 for details. For a missing font, the details may name the package to install.

Press `f` to apply a suggested fix to the draft. If the fix needs a choice, vtium-config opens the relevant screen.

Try this example with JetBrains Mono installed but inactive.

1. Press Alt+S, then Enter on **Fonts and text**. Press Enter on `font-name`, type `jetbrains-mono`, press Enter, then Esc.
2. Press Alt+P and find the warning about inactive fonts. The count depends on which files you already activated.
3. Press `f` to activate the fonts in your draft.
4. Press Ctrl+Z to undo the fix and Ctrl+Y to redo it.
5. Press Ctrl+S to review the changes, then Ctrl+S again to save.

If JetBrains Mono is **missing** rather than inactive, the suggested fix opens the font set for editing. Choose another font there or install JetBrains Mono first.

![The Problems screen reports that the proof set needs JetBrains Mono and offers Edit the font set.](figures/howto-fix.png)

The save writes `font-name=jetbrains-mono` at the top of `/etc/vtium/vtium.conf` and adds the newly activated files to `/etc/vtium/batch.conf`.

By hand, `vtium check-config` lists the same problems, each with its file and line. Change the line it names with `sudoedit`, and run `vtium check-config` again until it exits 0.

![Fix a problem: the Problems screen, [f] Fix changing the draft, Undo taking it back, and Save making it real](figures/scenario-fix.svg)

## Make a look and use it on the console

Create the look in **Looks**, then assign it to a display group in **Flow**. Run the editor on a vtium console to try the result before you save.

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

To try a look without saving, open vtium-config on the vtium console you want to change. A desktop terminal can show previews but can't run a live trial.

1. Press Alt+L for Looks and highlight a look, such as `my-look`.
2. Press `u` for **Try it now**. The console applies the font set, size, color scheme, and effects. A banner at the top counts down.
3. Press Esc to return to the previous look. Any key except `k` has the same effect, as does letting the countdown finish. Your draft returns to its previous state.
4. Press `u` again, then press `k` to keep the look for this session. vtium-config assigns the look to the console's display group in your draft.
5. To keep the look for future logins, press Ctrl+S to review and Ctrl+S again to save.

![The message below the list of looks says to press k in the banner to keep the look.](figures/howto-use-look.png)

Trying a look needs no sudo. You can try a trusted system font you just activated in the draft. If a font needs a system copy, vtium-config asks you to save first.

From the command line, run `vtium config look use NAME` on the console to try a look.

## A hand edit while a draft is open

If someone edits `/etc/vtium/vtium.conf` while your draft is open, Save compares the draft with the latest file on disk. **Saving replaces the file with your draft.** The editor keeps the old file in History.

For example, suppose you set `my-look` to 12 pt and someone else adds `dpms-timeout = 300` to the installed file. The review shows your size change and warns that the timeout returns to its default. Press `w` to inspect the whole file. To keep the new timeout, press Esc and add it to your draft before saving. If the file changes again during the review, vtium-config shows the updated review before installing.

On the command line, `vtium config install` refuses to overwrite a file that changed since you made the draft. Use `vtium config update` to merge the edit or `vtium config install --overwrite` to replace it. To start over from the installed file, run `vtium config revert`.

## Restore a snapshot

Each save keeps the `vtium.conf` it replaces in `~/.config/vtium/installed/`.

1. Press Ctrl+R or choose **File › History**. The newest snapshot appears first.
2. Select a snapshot and press Enter. Press `v` to view the changes.
3. Choose `[a] Use this snapshot` to put the earlier configuration in your draft. Ctrl+Z undoes the restore.
4. Press Ctrl+S to review and Ctrl+S again to save.
![The snapshot menu offers View changes and Use this snapshot.](figures/howto-restore-version.png)

The save writes the snapshot as `/etc/vtium/vtium.conf`, and the file it replaces joins History in turn.

Run `vtium config history` to list snapshots. Use `vtium config restore N` to copy snapshot N into your draft. Add `--apply` to install the draft, including any pending changes to font sets, color schemes, and activations.

To restore the last backup by hand, copy the backup over the installed file and check the result.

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
