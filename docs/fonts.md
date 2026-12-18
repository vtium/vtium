# Choose a font

This guide shows you how to set the font that vtium renders text in. [Fonts, generated at run time](concepts/fonts.md) explains how a font reaches the screen.

In the commands below, `#` marks a command you run as root, for example with sudo. `$` marks a command you run as your own user.

vtium takes its fonts from font set files, called frits. A frit is a short text file, `/etc/vtium/fonts/NAME.vtfrit`, that lists a font's sources in order. The `font-name` key in vtium.conf chooses a frit by its NAME. The `font-frits` key names a directory to use in place of `/etc/vtium/fonts`.

The console does not read any font file itself. Instead, it starts the font helper, `vtium-font-helper`. The font helper reads the frit's sources and turns them into ready-made glyphs, the images of the characters. It sends the console glyphs at the size of the console's character cell, the box on the screen that holds one character.

When `font-name` is not set, vtium renders text in Cullet Mono, an outline font with Nerd Fonts icons. Where the character cells are too small for Cullet Mono, as on a 640×480 display, it renders bitmap Terminus instead. [The built-in looks](#the-built-in-looks) gives the details.

vtium does not use the console font that `FONT=` in `/etc/vconsole.conf` names. To keep that font, name it in vtium.conf, for example `font-name=ter-v16n`.

## The built-in looks

A look is what a terminal renders with: its fonts, its size, its color scheme and its vtlook (a file of frame filters). vtium has three looks compiled in. Each one names its fonts by the paths where vtium's packages install them, and reads no frit or layer file from `/etc/vtium/fonts`. So a built-in look always loads, even from the vtium binary alone, where it renders everything in vtium's built-in font.

A look's text fonts form a list that vtium tries in order. vtium renders the text in the first font whose files are installed and active, and whose cell is large enough. The fonts after the list fill in the characters that the text font lacks:

| Look | Its text fonts, in order | The fonts behind them |
|---|---|---|
| `default` | Cullet Mono, where the cell is at least 8×16 pixels; then bitmap Terminus; then the built-in font | Cullet Mono's icons and segmented digits, Symbols Nerd Font Mono, Noto Color Emoji, and GNU Unifont |
| `vt-console` | bitmap Terminus, in nine sizes from 12 to 32 pixels; then the built-in font | GNU Unifont |
| `builtin` | vtium's built-in font | none |

Every build installs Cullet Mono, Terminus and Unifont in `/usr/share/vtium/fonts`. Noto Color Emoji and Symbols Nerd Font Mono render once you install and activate them, as [Install a missing font](#install-a-missing-font) shows.

Cullet Mono needs a cell of 8×16 because Unifont's narrow glyphs are 8 pixels wide and 16 high. Unifont is the one font for Chinese, Japanese and Korean that every build installs. Cullet Mono's cell is narrow: at 16 pixels high it is 7 pixels wide, and it reaches 8×16 at 18 pixels. So on a 640×480 or 800×480 display, where vtium picks 16-pixel rows, `default` renders text in Terminus, with Chinese, Japanese and Korean from Unifont. Zoom to 18 pixels and Cullet Mono comes back. Below 16 pixels, no installed font draws those scripts, so they show as hollow boxes in every look.

The minspec build puts Terminus first in `default`, because bitmap fonts render fastest. Cullet Mono then renders the text only where Terminus's files are missing, and its icons fill in behind Terminus.

Cullet Mono also holds the segmented digits of Symbols for Legacy Computing, 🯰 to 🯹 (U+1FBF0 to U+1FBF9), which vtium draws in the style of Cullet Mono's own figures. In `default` they come from Cullet Mono at every size, behind Terminus too, and they sit on the baseline beside the ASCII digits. `vt-console` renders them from Unifont.

A head is one terminal of vtium. A head that names no look renders `default`, and so does a head whose look has no `[look NAME]` section. A head names another built-in look with `look = vt-console` or `look = builtin`, and needs no section for it. See [Heads, by scenario](heads.md) for the sections.

`default` names no font of its own, so the `font-name` key at the top of vtium.conf wins over its list. `vt-console` and `builtin` name their fonts, so they win over the top level's `font-name`, as any look that names a font does.

A section named after a built-in look adjusts that look and never replaces it. For example, a `[look default]` section with `font-size = 9` gives the default look that size. A `font-name` in such a section goes first in the look's list, with the built-in fonts behind it. When the section has an error, vtium ignores the section and renders the built-in look as compiled.

## When a font cannot render

A font you choose falls back the same way. Say the font that `font-name` names, at the top of vtium.conf or in a look of your own, is missing or cannot be read. vtium then renders the text in bitmap Terminus, and in the built-in font where no Terminus size fits the cell. The font set's own layers stay behind Terminus, with Unifont after them. The look keeps its color scheme, its vtlook and its other keys. vtium logs one line that names the font and the reason.

A look can also state the smallest cell its font may render in, with `min-cell`. This look renders JetBrains Mono where its cell is at least 8×16 pixels, and Terminus in smaller cells:

```
[look mine]
font-name = jetbrains-mono
min-cell = 8x16
```

vtium checks the cell when it starts, at each zoom, and when a display joins the head. So the look's own font comes back once a zoom makes the cell large enough. vtium logs one line each time a font misses its `min-cell`, for example `look default: terminus draws in place of cullet-mono because the 7x16 character cell of cullet-mono is smaller than min-cell 8x16.` The value `any`, which is also the default, accepts every cell. [The configuration reference](config.md) describes the key.

## An outline font

An outline font stores each character as a shape, so it can be rendered at any size. This frit uses Monoid Nerd Font Mono. For the emoji that Monoid does not have, it uses Noto Color Emoji. Save it as `/etc/vtium/fonts/monoid.vtfrit`:

```
name=monoid
license=MIT
source=font:Monoid Nerd Font Mono
source=font:Noto Color Emoji
```

Then set it in `/etc/vtium/vtium.conf`:

```
font-name=monoid
```

The font helper tries the sources in order. A later source supplies only the characters that the earlier sources do not have. vtium's built-in font draws each character that no source has and that its list holds, and every other character draws as a hollow box.

The `name=` line gives the frit its name. Without it, the frit takes the file's name, here `monoid`. The `license=` line records the font's license.

A `source=font:FAMILY` line looks in two places. First, the font helper looks for a kbd console font with that name. A kbd console font is one of the Linux console's own fonts, from the kbd package. If there is none, the font helper looks for an outline font file: a `.ttf`, `.otf`, `.ttc` or `.otc` file. A file matches when its own name table gives that family name, in any language. The family name is the one that `fc-scan --format '%{family}\n' FILE` prints. The match ignores case, spaces, `-` and `_`.

The file itself may have any name. For example, `font:Monoid Nerd Font Mono` finds `MonoidNerdFontMono-Regular.ttf`. `font:JetBrains Mono` finds the variable font `JetBrainsMono[wght].ttf` too.

Several files can give the same family. The font helper then chooses one in this order:

1. A file named for the family, such as `MonoidNerdFontMono.ttf` or `MonoidNerdFontMono-Regular.ttf`, whose name table gives the family. The font helper takes this file whatever its style.
2. Otherwise, the first file whose subfamily is `Regular`. The subfamily is the style that the file's name table names.
3. Otherwise, the first file of the family.

Here, "first" means the file in the font directory that is listed first, and within that directory, the first by path.

[crates/vtium-config/README.md](https://github.com/vtium/vtium/blob/main/crates/vtium-config/README.md#frits) lists every source form and frit key.

vtium ships ready-made frits for Arabic, Hebrew, the Indic scripts, Thai, Lao and Vietnamese, whose marks need room above and below the letters. It also ships four frits for Chinese, Japanese and Korean, one for each region's forms of Han characters. See [Fonts for other scripts](fonts-for-scripts.md) for details.

vtium's service unit runs vtium as root. When vtium runs as root, it starts the font helper as the user `nobody`. The font helper looks for outline fonts under `/usr/share/fonts` and `/usr/local/share/fonts`, and renders only the fonts that are active. The `font-paths` key in vtium.conf replaces those two folders with a list of your own, in the order you give. A font installed in your home directory, for example under `~/.local/share/fonts`, is never active. To use such a font, install it as a system font, then activate it. [Choosing a font with vtium config](#choosing-a-font-with-vtium-config) gives the steps in order. To copy the files by hand instead, run these two lines, then activate the fonts as [Active fonts](#active-fonts) describes:

```
$ sudo install -Dm644 -t /usr/local/share/fonts/monoid-nerd-font-mono ~/.local/share/fonts/monoid-nerd-font-mono/*.ttf
# fc-cache -f
```

The first line runs through sudo from your own shell on purpose. Your shell turns `~` and `*.ttf` into the files in your home directory before sudo runs. In a root shell, `~` would be root's home directory. The font helper reads the font directories itself and does not use the fontconfig cache. The second line, `fc-cache -f`, updates that cache for the other programs on the machine.

## Active fonts

vtium renders only the fonts that are active. A font is active when `/etc/vtium/batch.conf` lists its file, or when a list in one of the two `batch.d` folders names it. The file holds one absolute path on each line, and a line that starts with `#` is a comment. Only root can change the file, so only root decides which fonts the console renders. The same file lists the other resources that a look uses, such as color schemes.

A package can activate the fonts it ships with a list of its own, `NAME.conf` in `/usr/share/vtium/batch.d`. The `vtium-fonts` package installs `/usr/share/vtium/batch.d/vtium-fonts.conf`, which names the fonts that vtium's font sets use. Upgrading the package activates the fonts it newly ships, and removing it deactivates them. Root keeps lists of its own in `/etc/vtium/batch.d`. An entry there with the name of a package's list turns that list off, and a file there with paths of its own replaces it. A line of `-` followed by a path in `batch.conf` turns that one path off, whichever list names it. `vtium config active` shows which file activates each path.

A fresh install activates the fonts that vtium ships in `/usr/share/vtium/fonts`: Terminus, GNU Unifont and Cullet Mono. It also activates the console font that `FONT=` names in `/etc/vconsole.conf`, the color schemes in `/usr/share/vtium/palettes`, the shaders in `/usr/share/vtium/shaders`, and vtium's pointer file, `/usr/share/vtium/pointers.svg`. vtium uses this list while `batch.conf` does not exist, so the built-in looks work with no setup. The built-in fonts are always active.

vtium-config's Fonts tab and `vtium config activate` write `batch.conf` for you, as [Choosing a font with vtium config](#choosing-a-font-with-vtium-config) shows. To deactivate a font that a package's list names, vtium-config writes a `-` line for it. [Change vtium's configuration](change-the-configuration.md) shows each change both ways. To activate another font by hand, add the path of each of its files to `batch.conf`. Once the file exists, vtium uses the paths it lists and the lists in the `batch.d` folders, and no longer the list of a fresh install. So when you create the file, list the fonts, color schemes and pointer file that vtium ships too:

```
$ ls -d /usr/share/vtium/fonts/* /usr/share/vtium/palettes/* /usr/share/vtium/pointers.svg | sudo tee /etc/vtium/batch.conf
$ echo /usr/local/share/fonts/monoid-nerd-font-mono/MonoidNerdFontMono-Regular.ttf | sudo tee -a /etc/vtium/batch.conf
```

When `/etc/vconsole.conf` names a console font, list that font's file as well, because your new file replaces the list that held it. For `FONT=ter-v16n`, kbd keeps the file in its `consolefonts` folder, which is `/usr/share/kbd/consolefonts` on many distributions:

```
$ ls /usr/share/kbd/consolefonts/ter-v16n.* | sudo tee -a /etc/vtium/batch.conf
```

vtium reads `batch.conf` and the lists when it starts and again each time a session ends. A font you activate or deactivate therefore takes effect at the next login, and vtium needs no restart. `vtium check-config` reads the same files, and names each listed path that it cannot use and why.

A listed font file must also pass four checks:

- Root owns the file and every folder above it.
- Neither the group nor other users can write the file or any of those folders.
- Neither the file nor any folder on its path is a symbolic link.
- The filesystem that holds the file stays mounted while the system runs. A network filesystem, a FUSE filesystem, an automounted filesystem and a removable disk, such as a USB stick, fail this check.

vtium treats a font that is not listed, or that fails a check, as missing. vtium then renders the font's characters from the next font in the frit. It logs one line for the file, once a boot, which names the file and the check it failed.

A font in your home folder never renders, even when you name its folder in the `font-paths` key of `vtium.conf`. You own that folder, not root, so the font fails the first check. A program you run as yourself could change that font while the console uses it. Install the font as a system font instead, and then activate it, as [Choosing a font with vtium config](#choosing-a-font-with-vtium-config) shows. See [the trust rule issue](https://github.com/vtium/vtium/issues/438) and [the font-paths issue](https://github.com/vtium/vtium/issues/441).

## A console font

A kbd console font from `/usr/share/kbd/consolefonts` needs no frit. When no frit has the name that `font-name` gives, vtium looks the name up as a kbd font. So this line makes vtium use `eurlatgr`:

```
font-name=eurlatgr
```

## Layers that frits share

Several frits often want the same extra fonts, such as a symbol font for the icons in prompts and color emoji. A layer holds those fonts once, so each frit can add them by name. A layer is a file `/etc/vtium/fonts/layers/NAME.vtlayer`. Its first line says the layer's role: `script`, `symbols`, `emoji` or `fallback`. Its other lines are `source=` lines, each with the lines that describe that source, such as `cover=`. Save this layer as `/etc/vtium/fonts/layers/noto-emoji.vtlayer`:

```
role=emoji
source=font:Noto Color Emoji
```

A frit adds the layer with a `layer=` line. The layer's sources take the place of that line, so this frit tries Monoid first and then Noto Color Emoji:

```
source=font:Monoid Nerd Font Mono
layer=noto-emoji
```

A layer holds sources alone. A frit's own lines, such as `cell=` and `size=`, apply to the layer's sources too, and a layer cannot hold them. A frit holds one `symbols`, one `emoji` and one `fallback` layer at most, and as many `script` layers as you need. vtium reads a layer under the same ownership check as a frit. When a layer is missing or vtium does not read it, vtium draws the frit without that layer and logs why. `vtium check-config` reports it too.

A layer for Chinese, Japanese or Korean, such as `cjk-jp`, renders only where its font is installed and its glyphs fit the cell. So add the `unifont` layer after it, which every build installs. Unifont then draws those characters wherever the first layer cannot, in cells from 16 pixels high. A font set that names such a layer without `unifont` after it is partial. `vtium check-config` notes each partial font set that vtium.conf uses, with the file and line that use it. For a look `own` whose font set `jp` names the layer `cjk-jp`, the note reads:

```
/etc/vtium/vtium.conf:4: Look "own": its font set jp names the layer cjk-jp and no unifont layer after cjk-jp. Han, kana and Hangul then draw as hollow boxes where cjk-jp cannot draw them. Add the layer unifont after cjk-jp to complete the font set. vtium still draws the look.
```

vtium-config marks the same look with `cjk-jp without unifont`. The note is advice, not an error, so it leaves check-config's exit status as it is. The look still loads, and its Chinese, Japanese and Korean characters show as hollow boxes where the layer cannot draw them.

`vtium-config new-frit` adds layers with `--layer`. It writes them in the order of their roles, whatever order you give them in: scripts, then symbols, then emoji, then the fallback.

```
$ vtium-config new-frit "Iosevka Term" --layer noto-emoji --layer nerd-symbols
```

## A bitmap font with an outline for larger cells

Some fonts come both as bitmap files, drawn pixel by pixel for a few sizes, and as an outline font of the same design. A `strike=` line under the outline font's `source=` line names one bitmap file. The bitmap files draw the small cells, and the outline draws the larger ones:

```
source=outline:/usr/share/fonts/terminus/TerminusTTF-4.49.3.ttf
strike=bdf:/usr/share/fonts/terminus/ter-u14n.bdf
strike=bdf:/usr/share/fonts/terminus/ter-u16n.bdf
```

A cell up to 16 pixels high, the tallest bitmap file's height, draws the tallest bitmap file that fits it. So a 15-pixel cell draws the 14-pixel file, and a 16-pixel cell draws the 16-pixel file. A cell of 17 pixels or more draws the outline. A character that the bitmap files lack, such as a Nerd Fonts icon, comes from the outline at every size.

## Outline fonts behind a bitmap font

A bitmap font often lacks characters you need, such as Chinese characters or icons. You can list an outline font after it to supply them. This frit uses Terminus, and takes the characters Terminus lacks from Noto Sans CJK:

```
source=kbd:ter-v16n
source=font:Noto Sans CJK SC
```

When a frit's first source is a bitmap font, vtium renders the outline fonts after it the way it renders the bitmap font. It fits each character to the pixel grid, and each pixel is either fully on or fully off. The added characters then have the same sharp edges as the bitmap font's own. Color emoji keep their color.

A `render=` line under an outline font's `source=` line chooses how vtium renders that font. With `render=smooth`, vtium renders it antialiased, with soft edges, as it renders outline fonts elsewhere:

```
source=kbd:ter-v16n
source=font:Noto Sans CJK SC
render=smooth
```

With `render=bitmap`, vtium renders an outline font with sharp edges even when it comes first in the frit. A bitmap font always has sharp edges, so vtium refuses a frit with a `render=` line under a bitmap font's `source=` line. See [the issue about outline fonts behind a bitmap font](https://github.com/vtium/vtium/issues/311).

## Superscripts and subscripts in a bitmap font

A program can ask for superscript and subscript text. For example, it can write x2 or H2O with ordinary digits and ask for the digit to be raised or lowered, as in x² or H₂O. vtium renders each superscript and subscript character smaller, against the top or the bottom of its row.

A bitmap font stores each character as a fixed grid of pixels. In a bitmap font, vtium takes superscripts and subscripts from a smaller size of the same font, where it finds one. That way every pixel stays fully on or off, and the characters keep the font's design. vtium finds a smaller size in these places:

- When vtium shows a bitmap font at two or more times its size, as on a high-DPI display, it uses the same font at a smaller multiple.
- A CPI font file holds several heights of the same font, and vtium can use one of the other heights.
- You can name a smaller font of the same family with a `script-source=` line under the font's `source=` line.

For example, this frit uses Terminus at 16 pixels, and Terminus at 12 pixels for its superscripts and subscripts:

```
source=kbd:ter-116n
script-source=kbd:ter-112n
```

The smaller font's characters must be from half to three quarters as high as the main font's characters. `vtium-config check --verbose /etc/vtium/fonts/NAME.vtfrit` tells you when a `script-source=` font is outside that range.

A bitmap font with no smaller size shows its superscripts and subscripts scaled to two thirds. An outline font renders them at two thirds of its size.

`vtium-config preview FONT` ends its preview with a line of superscripts and subscripts, and so does the preview in the Fonts tab of `vtium config tui`. That line shows x2 + y2 = z2 and H2O with the digits small. Both also say how the font makes them. See [the superscript and subscript issue](https://github.com/vtium/vtium/issues/37).

## Install a missing font

A frit can say which font each source needs, so that vtium-config can name the font when it is missing. Four lines can follow a `source=` line:

- `version=` gives the lowest version of the font that the frit was written for, such as `3.4.0`.
- `check=` names a character that only the right font holds, such as `U+E0B0`. A Nerd Fonts build holds that character, and the plain font of a similar name does not.
- `sha256=` gives the SHA-256 of a font file that the frit names by its path. On the lines after a `strike=` line, it gives the hash of that strike's file.
- `url=` gives the font's page on the web, where you can get it.

For example, this frit names the Nerd Fonts build of Fira Code precisely:

```
name=fira-code-nerd
source=font:FiraCode Nerd Font Mono
version=3.4.0
check=U+E0B0
url=https://github.com/ryanoasis/nerd-fonts/releases/tag/v3.4.0
```

When a font is missing, vtium renders its characters from the next font in the frit that has them. A font that lacks the `check=` character counts as missing too. vtium logs one line for each missing font, once a boot. An older version of a font, or a font file with another SHA-256, still renders.

To see which fonts your frits need, run:

```
$ vtium config fonts
```

After the list of frits, the command names each missing font, with the version the frit asks for and the font's page. It also names each installed font that is older than the frit asks for, and each font file whose SHA-256 differs.

To install a missing font, use one of these two ways:

- Search your distribution's packages for the font's name, and install the package that provides it. Many distributions package common fonts, such as JetBrains Mono, Noto Color Emoji and the Nerd Fonts builds.
- Download the font from its page, and copy its files into `/usr/local/share/fonts`. The font helper looks for fonts under `/usr/share/fonts` and `/usr/local/share/fonts`, or in the folders that `font-paths` names instead. See [An outline font](#an-outline-font) for details.

Then list the font's files in `/etc/vtium/batch.conf`, as [Active fonts](#active-fonts) describes. vtium uses the font from the next login. You don't need to change the frit. Run `vtium config fonts` again to check that the font is found.

[crates/vtium-config/README.md](https://github.com/vtium/vtium/blob/main/crates/vtium-config/README.md#what-a-source-needs) describes each of the four lines in full.

## Size

The `font-size` key in `vtium.conf` sets the size in points. A point is 1/72 of an inch. vtium converts points to pixels at the display's density. A frit for an outline font may set its own starting size with a `size=` line. vtium chooses the size like this:

- When `font-size` is above 0, it wins over the frit's `size=`.
- When `font-size` is 0, the default, the frit's `size=` sets the size.
- When `font-size` is 0 and the frit has no `size=`, vtium picks a size from the display. For example, it uses 8×16 character cells at 640×480.

Points do not apply to a bitmap font. A bitmap font renders at its own character cell size, or at a whole multiple of it.

## Choosing a font with vtium config

Run this command inside a vtium console to open vtium-config's full-screen tool:

```
$ vtium config tui
```

Two of the tool's tabs work with fonts. The Fonts tab lists the font files on this machine as a tree, and sets which of them vtium may use. The Looks tab combines fonts into font sets, and gives each look a font set and a size. The tool opens on its Flow tab. Press `1` or Alt+N for the Fonts tab, and `3` or Alt+L for the Looks tab. [The TUI](configure.md#the-tui) describes every tab and its keys.

To render text in a font you have not used yet, take these steps:

1. Skip this step unless the font is in your own folder, such as `~/.local/share/fonts`. vtium cannot use such a font, because root does not own the file, so vtium-config installs it as a system font. In the Fonts tab, highlight the font's family or one of its styles and press Space. vtium-config shows what it copies into `/usr/local/share/fonts` and asks first. Press `y` to install the font and activate it in one step, and skip step 2. Save copies the files through sudo in step 4.
2. In the Fonts tab, find the font's family in the tree. The tree goes from Bitmap or Outline to the class, such as Monospace, then to the family and its styles. Enter or Right opens a level, and Ctrl+F searches the names. Press Space on the family to activate every style of it, so that the console renders the family's own bold and italic. Press Space on one style to activate only that file. A font you installed and activated in step 1 is active already. Active fonts, below a divider at the end of the tree, lists every font vtium may use, with where its activation comes from.
3. In the Looks tab, highlight a font set and press `n` to open the form for a new font set. Press Enter on the text font's field and pick the font from the list, or pick Other… and type the font's family name, such as `JetBrains Mono`. Press Enter on the name to type it, then Enter on the form's last row to add the font set.
4. Press Ctrl+S. Save shows a review of what it changes: the new font set, the fonts it activates, and the lines of `vtium.conf`. Press Ctrl+S again to save.
5. Log out and back in, because the console reads the list of active fonts again at the next login. Then run `vtium config tui` again.
6. In the Looks tab, highlight a look and press Enter to open its card. Choose the new font set on its Font set line, and a size on its Size line. For a bitmap font, the Size line offers only the point sizes that draw the font's bitmap sizes. When your displays have different densities, these sizes are for the display with the lowest density.
7. Press Esc to close the card, and `u` to use the look on the console. The console draws the look at once and asks whether to keep it.
8. Press Enter to keep it. Save's review opens, and Ctrl+S saves. The look's color scheme and vtlook take effect once Save has saved them, when vtium reloads the new file.

Moving the highlight never changes the console's font. `u` (Use) on a look in the Looks tab switches the console to the look's font set at its size, and asks whether to keep it for 10 seconds. Esc, any other key, or the end of the 10 seconds puts back the font the console used before. So a font that makes the screen unreadable undoes itself. Enter keeps the look: the console's terminal gets it in your draft, and Save's review opens, so one Save makes it the configuration's. Use needs a vtium console with the `allow-font-ops` key on.

Under the list, both tabs preview the highlighted item, and `p` switches the preview between the sample characters and a picture of the console. What the preview shows depends on where the tool runs:

- In a vtium console with `allow-font-ops` on, the preview is text that the console draws in the font it uses now. To see a font set there, use a look in it with `u`.
- Anywhere else, the preview shows the highlighted font. If the terminal can show kitty graphics images, the preview is an image. Otherwise, the tool describes the character cell and the grid in words. The grid is the number of columns and rows of characters that fit on the display.

An image of the sample characters is a specimen, a sample of every character the font covers, at its real size. A character that the font itself does not have shows in grey where the built-in font supplies it. It shows as an empty box where no font supplies it. `vtium config preview FONT` prints the same specimen. The Looks tab previews a look at the look's size. A vtium console shows images when vtium is built with the `images` feature.

A head is one terminal of vtium, on one or more displays, and a look is what a head draws with: its font set, size, color scheme and vtlook. To give one head a font of its own, give that head a look of its own. See [The sections of vtium.conf](head-file.md#reading-the-sections) for details.

Every change you make in the tool waits in its draft of the configuration until you save, and Ctrl+Z undoes the last one. Save's review lists the lines of vtium.conf that change, the font sets and active fonts that change with them, and any problems the check finds. Saving runs the one command that needs root, `sudo /usr/bin/vtium-config apply DIR`. sudo asks for your password once.

That command checks each frit, each color scheme, the list of active fonts and the new vtium.conf with vtium's own checks. It writes the color schemes first, then the frits, then the list, and vtium.conf last. It keeps each old file beside the new one as `NAME.bak`, such as `vtium.conf.bak`. vtium-config changes only the lines that need to change, so your comments stay. [When vtium-config asks for sudo](configure.md#when-vtium-config-asks-for-sudo) describes each step.

A font set that a look names takes effect when vtium reloads the new vtium.conf, which Save and `vtium config install` ask each running vtium to do. The sessions keep running. A font you activate takes effect sooner, at the next login. [The file](configure.md#the-file) says what vtium reads when.

You can also run the tool in a terminal that is not vtium, such as a desktop terminal. There it shows the same lists and saves the same way. It does not send that terminal a font, and it tells you so. When the `allow-font-ops` key is off, the tool tells you that too, and says how to turn the key on in the Settings tab.

`vtium config new-frit` makes a frit, and `vtium config remove-frit` removes one, without the full-screen tool. Like the tool, each command keeps its change in your draft and installs nothing. `vtium config install` then installs the draft with its font sets. When `remove-frit` names a font set that only your draft adds, it takes that font set back out of the draft. A removal waits in the draft even while a look uses the font set. The check then names the look, and `install` refuses the draft until the look uses another font.

## Switching and zooming

`vtium config look use NAME` uses the look NAME on the console it runs in, as `u` does in the Looks tab. To switch the console to a font set, use a look that names the font set. A look you add to your draft can be used at once:

```
$ vtium config look add mono --frit monoid
$ vtium config look use mono
```

vtium's banner then counts down across the top of the display. Press `k` in the banner to keep the look until you log out. Any other key, or the end of the countdown, puts the console back. A look you keep also goes into your draft as the look of the console's display group, a change that waits for Save or `vtium config install`.

`vtium config look use` first asks the terminal what it is. It sends nothing more to a terminal that is not vtium, such as a desktop terminal, and says so there. Run it inside a vtium console.

Ctrl+= zooms the console on screen in, and Ctrl+- zooms it out. Ctrl with the mouse wheel zooms too. Outside the minspec build, a zoom in the built-in look `default` can also change the text font: Cullet Mono renders from 18 pixels up, and Terminus below that. See [The built-in looks](#the-built-in-looks) for details.

A look you keep, a font switch that a program sends with OSC 50, and a zoom last until you log out. When the session in a console ends, vtium reads `font-name`, `font-size`, `font-engine` and `font-line-spacing` from `vtium.conf` again. It returns that console to the font, size and line spacing those keys give, before the next login prompt appears. So the next login sees the font you installed with `vtium config`, and a font you only tried is gone.

A screen can have several consoles. Logging out of one of them returns the font in only two cases. In the first, the switch came from that console. In the second, that console is the only one left. Two other events return the font too:

- You close the console the switch came from with Ctrl+Super+Backspace.
- vtium hangs up a screen's sessions because the screen's last display is gone, under `when-display-lost = hangup`.

When vtium cannot read one of these font keys, it logs the key and skips it, as it does at start. vtium reads the other keys of `vtium.conf` only when it starts again. For a font and size that last, set `font-name` and `font-size`. See [Size](#size) for details.
