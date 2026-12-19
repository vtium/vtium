# Choose a font

To change the font on your console, start in [vtium-config](#choosing-a-font-with-vtium-config). You can pick one family or [build a font set](tutorial-first-frit.md) from several fonts.

A **font set** combines the fonts you use for text, symbols, emoji, and other characters. A **look** selects a font set and adds a size, colors, and optional effects. In **Flow**, you choose which look each terminal uses.

If you edit the files by hand, a font set file is called a **frit**. The `font-name` key in `vtium.conf` selects a set by name. For example, `font-name=monoid` selects `/etc/vtium/fonts/monoid.vtfrit`. Use `font-frits` to change the directory.

The font helper, `vtium-font-helper`, reads the font files and renders each character to fit its cell on the screen. See [Fonts, generated at run time](concepts/fonts.md) for details. In command examples, `$` marks a command you run as yourself.

When `font-name` is not set, vtium renders text in Cullet Mono, an outline font with Nerd Fonts icons. Where the character cells are too small for Cullet Mono, as on a 640×480 display, it renders bitmap Terminus instead. [The built-in looks](#the-built-in-looks) gives the details.

vtium does not use the console font that `FONT=` in `/etc/vconsole.conf` names. To keep that font, name it in vtium.conf, for example `font-name=ter-v16n`.

## The built-in looks

vtium includes three looks that work even if `/etc/vtium/fonts` is empty. The console looks for the font files where the packages install them. If none are available, you can still use the built-in font.

vtium tries each text font in order. It uses the first active font that fits the cell. The other fonts supply missing characters.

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

If vtium cannot find or read the text font you choose, it tries bitmap Terminus. If no Terminus size fits the cell, vtium uses its built-in font. The font set's own layers stay behind Terminus, with Unifont after them. The look keeps its color scheme, its vtlook and its other keys. vtium logs one line that names the font and the reason.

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

The font helper looks for outline fonts in `/usr/share/fonts` and `/usr/local/share/fonts`. The `font-paths` key replaces those directories with a list of your own. The helper reads the files directly, so you don't need to run `fc-cache` for vtium.

For a font in your home folder, press Space on its family in **Fonts**. Save copies the files to `/usr/local/share/fonts` and activates those copies. Your originals stay in place.

## Active fonts

An active font is one the console has permission to use. The built-in fonts are always active. For a font file, vtium checks both the list of active resources and the file's ownership and permissions.

The main list, `/etc/vtium/batch.conf`, has one absolute path per line. A line starting with `#` is a comment. The list also covers resources such as color schemes.

A package can activate the fonts it ships with a list of its own, `NAME.conf` in `/usr/share/vtium/batch.d`. The `vtium-fonts` package installs `/usr/share/vtium/batch.d/vtium-fonts.conf`, which names the fonts that vtium's font sets use. Upgrading the package activates the fonts it newly ships, and removing it deactivates them. Root keeps lists of its own in `/etc/vtium/batch.d`. An entry there with the name of a package's list turns that list off, and a file there with paths of its own replaces it. A line of `-` followed by a path in `batch.conf` turns that one path off, whichever list names it. `vtium config active` shows which file activates each path.

Until `batch.conf` exists, vtium uses the [defaults for a fresh install](concepts/resources.md#what-a-fresh-install-activates). These include Terminus, GNU Unifont, and Cullet Mono in `/usr/share/vtium/fonts`.

Use **Fonts** or `vtium config activate` to add a font without replacing the other entries. For example, after installing Monoid Nerd Font Mono for everyone, you can activate one file from the command line.

```
$ vtium config activate /usr/local/share/fonts/monoid-nerd-font-mono/MonoidNerdFontMono-Regular.ttf
$ vtium config install
```

Save and `vtium config install` ask running consoles to reload the list. If you edit the list by hand, [request a reload](configure.md#the-file) to apply your change now. Run `vtium check-config` to find out why vtium cannot use a listed file.

A listed font file must also pass four checks:

- Root owns the file and every folder above it.
- Neither the group nor other users can write the file or any of those folders.
- Neither the file nor any folder on its path is a symbolic link.
- The filesystem that holds the file stays mounted while the system runs. A network filesystem, a FUSE filesystem, an automounted filesystem and a removable disk, such as a USB stick, fail this check.

vtium treats a font that is not listed, or that fails a check, as missing. vtium then renders the font's characters from the next font in the frit. It logs one line for the file, once a boot, which names the file and the check it failed.

Adding your home folder to `font-paths` cannot satisfy these checks. You own that folder and can change its contents. Use the [system copy](#an-outline-font) instead. See [the trust rule issue](https://github.com/vtium/vtium/issues/438) and [the font-paths issue](https://github.com/vtium/vtium/issues/441).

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

`vtium-config preview FONT` ends its preview with a line of superscripts and subscripts. That line shows x2 + y2 = z2 and H2O with the digits small. The command also says how the font makes them. See [the superscript and subscript issue](https://github.com/vtium/vtium/issues/37).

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

Install the font from your distribution's packages or download the files to your own font folder. Open **Fonts** in vtium-config and press F5 to scan again. Activate the family with Space if needed, then save your changes. Run `vtium config fonts` again to check that vtium finds the font. The set can keep its original name and sources.

[crates/vtium-config/README.md](https://github.com/vtium/vtium/blob/main/crates/vtium-config/README.md#what-a-source-needs) describes each of the four lines in full.

## Size

The `font-size` key in `vtium.conf` sets the size in points. A point is 1/72 of an inch. vtium converts points to pixels at the display's density. A frit for an outline font may set its own starting size with a `size=` line. vtium chooses the size like this:

- When `font-size` is above 0, it wins over the frit's `size=`.
- When `font-size` is 0, the default, the frit's `size=` sets the size.
- When `font-size` is 0 and the frit has no `size=`, vtium picks a size from the display. For example, it uses 8×16 character cells at 640×480.

A bitmap font has a limited set of sizes, called strikes. The **Size** list in Looks offers point sizes that match the available strikes at your display's density. A bitmap can also scale by a whole multiple of its cell size.

## Choosing a font with vtium config

Run `vtium config tui` on your vtium console to try a look live. From a desktop terminal you can edit, preview, and save a look.

1. Press `1` for **Fonts**. Press Ctrl+F, type part of a family name, and press Enter to keep the filter. Alternatively, switch **Organize by** to **Writing system** and open a group such as **West Asia → Arabic**.
2. Check the family's state. If the family is already **active**, you can use it now. Otherwise, press Space to activate it. For a family marked **user**, Save installs a system copy before the console can use it.
3. Press `3` for **Looks** and open the look marked **this console**. Choose **Font set** to use an existing set. To start with a family, choose **Text font**, type part of its name, and press Enter. vtium-config finds a matching set or makes one.
4. Choose **Size**. If the terminal supports kitty graphics, the preview shows the look without changing the console.
5. Press `u` to try the look on the console. If the look needs a file that only Save can install, vtium-config asks you to save first. Otherwise, press `k` during the countdown to keep the look for this session. Any other key or the end of the countdown restores the previous look.
6. Press Ctrl+S to review the changes. Press Ctrl+S again to save. Enter your password if sudo asks. If a trial of the configuration starts, press `k` to confirm the changes.

**Text font** lists active families whose regular face covers every printable ASCII character. To choose a different face for a particular role, press `e` on the look's card. **Regular** can be a font for any writing system. **Scripts** adds fonts for characters the other fonts lack. See [Your first frit](tutorial-first-frit.md) for a worked example.

Under **Drawing**, each row controls a group of characters, such as box drawing or Braille. **Font set** uses the fonts you selected. **vtium sprites** uses built-in shapes. **Auto** uses those shapes only for missing characters. **None** displays the missing character marker for the whole group. An inherited row follows the set's default. A [glyph-source setting](config.md) in `vtium.conf` takes priority.

Hidden families still work in existing sets. Press Ctrl+A in a font picker to include them. Hiding a family updates your personal preferences immediately. Ctrl+Z undoes changes to the draft, such as activating a family.

Press `s` in **Fonts** to switch between a terminal sample and one for the selected group. For example, **West Asia → Arabic → Monospaced** and **Monospaced → West Asia → Arabic** both show Arabic characters. In **Looks**, `s` cycles through test cards for a look or font set. In either list, `p` switches between the sample and a preview of the console.

The Fonts sample enlarges characters to fit and skips those the font lacks. To check for gaps, run `vtium config preview FONT`. The command shows characters from the built-in font in gray and marks missing characters with an empty box.

On a running vtium console, a reload applies the saved look and active fonts together. If a program has switched the console font, the switch can last until the session ends. See [When a change takes effect](concepts/resources.md#when-a-change-takes-effect) and [When vtium-config asks for sudo](configure.md#when-vtium-config-asks-for-sudo).

`vtium config new-frit` makes a frit, and `vtium config remove-frit` removes one, without the full-screen tool. Like the tool, each command keeps its change in your draft and installs nothing. `vtium config install` then installs the draft with its font sets. When `remove-frit` names a font set that only your draft adds, it takes that font set back out of the draft. A removal waits in the draft even while a look uses the font set. The check then names the look, and `install` refuses the draft until the look uses another font.

## Switching and zooming

Run `vtium config look use NAME` inside vtium to try a look, just as you would with `u` in Looks. For example, if you already have the `monoid` font set installed and its fonts active, try a new look that uses it.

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

If vtium cannot read a font key, it logs the problem and skips the key. To keep your choice across logins, save the look's `font-name` and `font-size`. See [Size](#size) and [how vtium reloads the configuration](configure.md#the-file).
