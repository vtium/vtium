# Choose a font

If your shell prompt has gaps, compare the separators, folder icons, and corners below with your own display. A font that works well for text may need a second font for icons.

![The arrows between prompt segments fill the line height. The box edges join, and the file names have distinct icons.](showcase/glyph-fit.png)

A **font set** combines the fonts you use for text, symbols, emoji, and other characters. A **look** selects a font set and adds a size, colors, and optional effects. In **Flow**, you choose which look each terminal uses.

If you edit the files by hand, a font set file is called a **frit**. The `font-name` key in `vtium.conf` selects a set by name. For example, `font-name=monoid` selects `/etc/vtium/fonts/monoid.vtfrit`. Use `font-frits` to change the directory.

The font helper, `vtium-font-helper`, reads the font files and renders each character to fit its cell on the screen. See [Fonts, generated at run time](concepts/fonts.md) for details. In command examples, `$` marks a command you run as yourself.

The [default look](#the-built-in-looks) uses Cullet Mono or bitmap Terminus, depending on your display and build.

To keep the console font from `/etc/vconsole.conf`, set `font-name` explicitly in `vtium.conf`, for example `font-name=ter-v16n`.

## Choosing a font with vtium config

Run `vtium config tui` on your vtium console to try a look live. From a desktop terminal you can edit, preview, and save a look.

1. Press `1` for **Fonts**. Press Ctrl+F, type part of a family name, and press Enter to keep the filter. Alternatively, switch **Organize by** to **Writing system** and open a group such as **West Asia → Arabic**.
2. Check the family's state. If the family is already **active**, you can use it now. Otherwise, press Space to activate it. For a family marked **user**, Save installs a system copy before the console can use it.
3. Press `3` for **Looks** and open the look marked **this console**. Choose **Font set** to use an existing set. To start with a family, choose **Text font**, type part of its name, and press Enter. vtium-config finds a matching set or makes one.
4. Choose **Size**. If the terminal supports kitty graphics, the preview shows the look without changing the console.
5. Press `u` to try the look on the console. If the look needs a file that only Save can install, vtium-config asks you to save first. Otherwise, press `k` during the countdown to keep the look for this session. Any other key or the end of the countdown restores the previous look.
6. Press Ctrl+S to review the changes. Press Ctrl+S again to save. Enter your password if sudo asks. If a trial of the configuration starts, press `k` to confirm the changes.

**Text font** lists active families whose regular face covers every printable ASCII character. To choose a different face for a particular role, press `e` on the look's card. **Regular** can be a font for any writing system. **Scripts** adds fonts for characters the other fonts lack. See [Your first font set](tutorial-first-frit.md) for a worked example.

Under **Drawing**, each row controls a group of characters, such as box drawing or Braille. **Font set** uses the fonts you selected. **vtium sprites** uses built-in shapes. **Auto** uses those shapes only for missing characters. **None** displays the missing character marker for the whole group. An inherited row follows the set's default. A [glyph-source setting](config.md) in `vtium.conf` takes priority.

Hidden families still work in existing sets. Press Ctrl+A in a font picker to include them. Hiding a family updates your personal preferences immediately. Ctrl+Z undoes changes to the draft, such as activating a family.

Press `s` in **Fonts** to switch between a terminal sample and one for the selected group. For example, **West Asia → Arabic → Monospaced** and **Monospaced → West Asia → Arabic** both show Arabic characters. In **Looks**, `s` cycles through test cards for a look or font set. In either list, `p` switches between the sample and a preview of the console.

The Fonts sample enlarges characters to fit and skips those the font lacks. To check for gaps, run `vtium config preview FONT`. The command shows characters from the built-in font in gray and marks missing characters with an empty box.

On a running vtium console, a reload applies the saved look and active fonts together. If a program has switched the console font, the switch can last until the session ends. See [When a change takes effect](concepts/resources.md#when-a-change-takes-effect) and [When vtium-config asks for sudo](configure.md#when-vtium-config-asks-for-sudo).

From the command line, use `vtium config new-frit` to create a set and `vtium config remove-frit` to remove one. Both commands edit your draft. Reassign any looks that still use a removed set before running `vtium config install`.

## The built-in looks

vtium includes three looks that work even if `/etc/vtium/fonts` is empty. The console looks for the font files where the packages install them. If none are available, you can still use the built-in font.

vtium tries each text font in order. It uses the first active font that fits the cell. The other fonts supply missing characters.

| Look | Its text fonts, in order | The fonts behind them |
|---|---|---|
| `default` | Cullet Mono, where the cell is at least 8×16 pixels; then bitmap Terminus; then the built-in font | Cullet Mono's icons and segmented digits, Symbols Nerd Font Mono, Noto Color Emoji, and GNU Unifont |
| `vt-console` | bitmap Terminus, in nine sizes from 12 to 32 pixels; then the built-in font | GNU Unifont |
| `builtin` | vtium's built-in font | none |

Every build installs Cullet Mono, Terminus and Unifont in `/usr/share/vtium/fonts`. Noto Color Emoji and Symbols Nerd Font Mono render once you install and activate them, as [Install a missing font](#install-a-missing-font) shows.

**Why does a small display use Terminus?** The default look leaves room for GNU Unifont's 8×16 glyphs. At a height of 16 pixels, Cullet Mono's characters are only 7 pixels wide. On a 640×480 screen, Terminus gives you 80 columns and 30 rows and leaves room for Chinese, Japanese, and Korean text.

![The 640×480 test card uses Terminus in 8×16 cells. Han characters and Hangul occupy two columns each.](specimens/640x480/screen-1.png)

On a standard build, zooming to 18 pixels makes Cullet Mono wide enough to take over. Below 16 pixels, the supplied fonts may show hollow boxes for characters that need more space. The minspec build favors Terminus for speed. Even when Terminus renders the text, Cullet Mono still supplies icons and segmented digits (🯰 through 🯹) in the default look.

**Which look wins?** A [display group](heads.md) with no look uses `default`. Set `look = vt-console` or `look = builtin` to select a built-in alternative. Neither needs a separate look section. Both specify their own fonts, so they take precedence over a global `font-name`.

You can adjust any built-in look. For example, put `font-size = 9` in `[look default]` to change its size. Setting `font-name` there puts your font first and keeps the built-in choices as fallbacks. If the section is invalid, vtium uses the original built-in look.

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

Each source fills gaps left by earlier sources. vtium then tries the built-in font. A hollow box usually means none of these fonts covered the character.

The optional `name=` overrides the name taken from the file, here `monoid`. The `license=` line records the font's license.

For `source=font:FAMILY`, vtium first checks the Linux console fonts from the kbd package. Next it searches the family names embedded in `.ttf`, `.otf`, `.ttc`, and `.otc` files. To inspect these names, run `fc-scan --format '%{family}\n' FILE`. Names can be in any language. Matching ignores case, spaces, hyphens, and underscores.

The file itself may have any name. For example, `font:Monoid Nerd Font Mono` finds `MonoidNerdFontMono-Regular.ttf`. `font:JetBrains Mono` finds the variable font `JetBrainsMono[wght].ttf` too.

Several files can give the same family. The font helper then chooses one in this order:

1. A file named for the family, such as `MonoidNerdFontMono.ttf` or `MonoidNerdFontMono-Regular.ttf`, whose name table gives the family. The font helper takes this file whatever its style.
2. Otherwise, the first file whose subfamily is `Regular`. The subfamily is the style that the file's name table names.
3. Otherwise, the first file of the family.

Here, "first" means the file in the font directory that is listed first, and within that directory, the first by path.

[The README of vtium-config](https://github.com/vtium/vtium-config/blob/main/crates/vtium-config/README.md#frits) lists every source form and frit key.

vtium ships ready-made frits for Arabic, Hebrew, the Indic scripts, Thai, Lao and Vietnamese, whose marks need room above and below the letters. It also ships four frits for Chinese, Japanese and Korean, one for each region's forms of Han characters. See [Fonts for other scripts](fonts-for-scripts.md) for details.

The font helper looks for outline fonts in `/usr/share/fonts` and `/usr/local/share/fonts`. The `font-paths` key replaces those directories with a list of your own. The helper reads the files directly, so you don't need to run `fc-cache` for vtium.

For a font in your home folder, press Space on its family in **Fonts**. Save copies the files to `/usr/local/share/fonts` and activates those copies. Your originals stay in place.

## Active fonts

An active font is one the console has permission to use. The built-in fonts are always active. For a font file, vtium checks both the list of active resources and the file's ownership and permissions.

The main list, `/etc/vtium/batch.conf`, has one absolute path per line. A line starting with `#` is a comment. The list also covers resources such as color schemes.

Use `vtium config active` to find out which file activates a font. A package can supply a list in `/usr/share/vtium/batch.d/`. For example, `vtium-fonts` installs `vtium-fonts.conf` there.

- To override a package's list, create a file of the same name in `/etc/vtium/batch.d/`. Leave the file empty to disable the list.
- To disable a single font regardless of which list supplies it, prefix the absolute path with `-` in `batch.conf`.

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
- The filesystem that holds the file stays mounted while the system runs. A network filesystem, a FUSE filesystem, an automounted filesystem and a removable disk, such as a USB stick, fail this check. The filesystem mounted on `/` always passes, also on a machine that boots from a server.

vtium treats a font that is not listed, or that fails a check, as missing. vtium then renders the font's characters from the next font in the frit. It logs one line for the file, once a boot, which names the file and the check it failed.

Adding your home folder to `font-paths` cannot satisfy these checks. You own that folder and can change its contents. Use the [system copy](#an-outline-font) instead. See [the trust rule issue](https://github.com/vtium/vtium/issues/438) and [the font-paths issue](https://github.com/vtium/vtium/issues/441).

## A console font

To use a Linux console font from `/usr/share/kbd/consolefonts`, specify the font's name. If no font set has that name, vtium looks for a kbd font.

```
font-name=eurlatgr
```

## Layers that frits share

A **layer** lets several font sets share extra fonts. For example, to use the same emoji across several sets, save the following as `/etc/vtium/fonts/layers/noto-emoji.vtlayer`.

```
role=emoji
source=font:Noto Color Emoji
```

Reference the layer by name in each set. This example tries Monoid first, then Noto Color Emoji.

```
source=font:Monoid Nerd Font Mono
layer=noto-emoji
```

Start the layer file with `role=`, then list sources and any details such as `cover=`. A set can include any number of `script` layers and one each of `symbols`, `emoji`, and `fallback`. Put `cell=` and `size=` in the font set itself. They apply to the layers too.

If a layer is missing or fails the [ownership checks](#active-fonts), vtium skips it and logs the reason. Run `vtium check-config` to diagnose the problem.

After a Chinese, Japanese, or Korean layer such as `cjk-jp`, add `layer=unifont`. GNU Unifont can fill gaps when the first font is unavailable or doesn't fit, starting at a cell height of 16 pixels. Without that fallback, `vtium check-config` reports a message like this one.

```
/etc/vtium/vtium.conf:4: Look "own": its font set jp names the layer cjk-jp and no unifont layer after cjk-jp. Han, kana and Hangul then draw as hollow boxes where cjk-jp cannot draw them. Add the layer unifont after cjk-jp to complete the font set. vtium still draws the look.
```

In Looks you'll see `cjk-jp without unifont`. The look still loads, but some characters may appear as hollow boxes. This advice leaves the check's exit status unchanged.

On the command line, use `--layer` for each shared layer. The command orders them by role, starting with scripts, followed by symbols, emoji, and fallback.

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

In a 15-pixel cell, the 14-pixel bitmap fits. At 16 pixels, vtium uses the larger bitmap. At 17 pixels and above, it switches to the outline. Characters missing from the bitmaps come from the outline at any size.

## Outline fonts behind a bitmap font

A bitmap font often lacks characters you need, such as Chinese characters or icons. You can list an outline font after it to supply them. This frit uses Terminus, and takes the characters Terminus lacks from Noto Sans CJK:

```
source=kbd:ter-v16n
source=font:Noto Sans CJK SC
```

With a bitmap font first, outline characters get sharp edges to match. Color emoji keep their color. To smooth the edges of an outline font, add `render=smooth` underneath its source.

```
source=kbd:ter-v16n
source=font:Noto Sans CJK SC
render=smooth
```

With `render=bitmap`, vtium renders an outline font with sharp edges even when it comes first in the frit. A bitmap font always has sharp edges, so vtium refuses a frit with a `render=` line under a bitmap font's `source=` line. See [the issue about outline fonts behind a bitmap font](https://github.com/vtium/vtium/issues/311).

## Superscripts and subscripts in a bitmap font

Programs can raise or lower ordinary digits to write x² or H₂O. Look for small, legible digits that stay within their rows.

![The terminal test screen shows raised and lowered digits alongside underline styles, italics, and colored text.](showcase/text.png)

A smaller bitmap from the same family keeps the edges sharp. vtium can find one in three ways.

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

Run `vtium config fonts` to identify missing fonts and find their download pages. Install the package or download the files into your font folder. In **Fonts**, press F5 to rescan and Space to activate an inactive family. Save, then run `vtium config fonts` again.

If you maintain a set, add details under each `source=` line to help other people identify the right files.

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

A font without the `check=` character counts as missing. An older version or a different file checksum produces a diagnostic but still allows the font to render.

[The README of vtium-config](https://github.com/vtium/vtium-config/blob/main/crates/vtium-config/README.md#what-a-source-needs) describes each of the four lines in full.

## Size

If the same point size looks much smaller on one display, check the [display group's pixel density](configure.md#a-display-groups-card) in Flow. For example, 12 pt is 16 pixels at 96 DPI and 24 pixels at 144 DPI. Bitmap fonts may use the nearest available size.

The `font-size` key in `vtium.conf` sets the size in points. A point is 1/72 of an inch. vtium converts points to pixels at the display's density. A frit for an outline font may set its own starting size with a `size=` line. vtium chooses the size like this:

- When `font-size` is above 0, it wins over the frit's `size=`.
- When `font-size` is 0, the default, the frit's `size=` sets the size.
- When `font-size` is 0 and the frit has no `size=`, vtium picks a size from the display. For example, it uses 8×16 character cells at 640×480.

A bitmap font has a limited set of sizes, called strikes. The **Size** list in Looks offers point sizes that match the available strikes at your display's density. A bitmap can also scale by a whole multiple of its cell size.

## Switching and zooming

Run `vtium config look use NAME` inside vtium to try a look, just as you would with `u` in Looks. For example, if you already have the `monoid` font set installed and its fonts active, try a new look that uses it.

```
$ vtium config look add mono --frit monoid
$ vtium config look use mono
```

Press `k` during the countdown to keep the look until logout. Any other key or a timeout restores the previous look. Keeping a look assigns it to this display group in your draft. Save or run `vtium config install` to keep it across logins.

Press Ctrl+= to zoom in or Ctrl+- to zoom out. You can also hold Ctrl while scrolling the mouse wheel. In the default look, zooming may switch between Cullet Mono and Terminus as the [cell size changes](#the-built-in-looks).

Zoom and program-requested font changes (OSC 50) also last for the session. When the session ends, vtium returns to the installed font settings. If several consoles share a group, this happens when you close or log out of the originating console or end the last session. This includes closing the console with Ctrl+Super+Backspace or ending sessions on display loss with `when-display-lost = hangup`.

If vtium cannot read a font key, it logs the problem and skips the key. To keep your choice across logins, save the look's `font-name` and `font-size`. See [Size](#size) and [how vtium reloads the configuration](configure.md#the-file).
