# Fonts for other scripts

If you're missing characters, check which fonts cover your writing system. If accents touch the row above, [increase the line spacing](#change-the-line-spacing). For Han characters, you can [choose regional forms](#chinese-japanese-and-korean).

## Find a font by writing system

1. In `vtium config tui`, press `1` for **Fonts**. Press Home to select **Organize by**, then Enter until you see **Writing system**.
2. Open a region and script, such as **West Asia → Arabic**. Highlight a family to see a script sample. Press `s` to compare it with ordinary terminal text.
3. For a narrower search, choose **Writing system → Family** and open a group such as **Europe → Greek → Outline**.
4. If the font is inactive, press Space. Press `a` to [add the font to a set](tutorial-first-frit.md). Choose **Regular** for your main typeface or **Scripts** to fill gaps in another font.

You can mix bitmap and outline fonts. The ready-made sets below use Noto fonts, but you can choose any active fonts with the coverage you need.

![A multilingual test screen. Check the marks over Vietnamese vowels, the placement of punctuation, and joined Arabic letters.](showcase/scripts.png)

In command examples, `$` marks a command you run as yourself.

## The font sets

These sets use Noto Sans Mono for Latin text and to set the character cell size. A second font can supply letters and marks for another writing system. Each set also includes layers for icons, color emoji, and GNU Unifont. A layer is a list of extra fonts that several sets can share. See [the catalog of font sets](concepts/fonts.md#the-catalog-of-font-sets).

| Font set | For | Fonts | Line spacing |
|---|---|---|---|
| `noto-arabic` | Arabic, Persian and Urdu | Noto Sans Arabic | 30 |
| `noto-hebrew` | Hebrew, with vowel points and cantillation marks | Noto Sans Hebrew | 10 |
| `noto-indic` | Hindi, Bengali, Punjabi, Gujarati, Odia, Tamil, Telugu, Kannada, Malayalam and Sinhala | Noto Sans Devanagari, Bengali, Gurmukhi, Gujarati, Oriya, Tamil, Telugu, Kannada, Malayalam and Sinhala | 40 |
| `noto-thai-lao` | Thai and Lao | Noto Sans Thai and Noto Sans Lao | 25 |
| `noto-vietnamese` | Vietnamese | Noto Sans Mono alone | 25 |

Line spacing is a percentage of the text's height. vtium adds half of it above each row of text and half below. For example, at 32 pixels of text, the `noto-arabic` set's 30 adds 5 pixels above each row and 5 below it.

Marks can extend into this extra space without touching the letters in the next row. Box drawing still spans the full row height, so the lines of a box join.

With the `noto-indic` set, a syllable with a spacing vowel sign or a joined conjunct takes two character cells, so it draws at full size. You can set `cluster-width = single` for programs that count one cell. vtium shapes each syllable once across its cells, so Kannada and other conjuncts form as the font draws them. See [the shaping issue](https://github.com/vtium/vtium/issues/144) for details.

![Colored cells show how Tamil, Hindi, and Kannada syllables fit in one or two columns.](showcase/syllables.png)

## Chinese, Japanese and Korean

The same Han character can have different forms in China, Taiwan, Japan, and Korea. For example, compare 直, 骨, and 刃 in the four Noto Sans CJK faces. Choose a set for the forms you read.

| Font set | Regional forms | Font |
|---|---|---|
| `noto-cjk-sc` | Simplified Chinese (mainland China and Singapore) | Noto Sans CJK SC |
| `noto-cjk-tc` | Traditional Chinese (Taiwan) | Noto Sans CJK TC |
| `noto-cjk-jp` | Japanese | Noto Sans CJK JP |
| `noto-cjk-kr` | Korean | Noto Sans CJK KR |

All four sets cover Han, Japanese kana, and Korean Hangul. These characters occupy two cells each. The sets use Noto Sans Mono for Latin text and leave the line spacing unchanged.

## Install the font sets and their fonts

On Arch Linux, the optional `vtium-fonts` package installs the nine sets in `/etc/vtium/fonts/scripts/` and their layers in `/etc/vtium/fonts/layers/`. To install the package from the AUR, run the following commands.

```
$ git clone https://aur.archlinux.org/vtium-fonts.git
$ cd vtium-fonts
$ makepkg -si
```

The Noto fonts come from `noto-fonts`. For Chinese, Japanese, or Korean, also install `noto-fonts-cjk`. It's an optional dependency, so the package manager may leave it out. On other distributions, install Noto Sans Mono and the fonts listed for your script.

For prompt icons, install Symbols Nerd Font Mono. On Arch Linux the package is `ttf-nerd-fonts-symbols-mono`. The script sets look for this font through the `nerd-symbols` layer.

If you build from a checkout, `make install-fonts` stages the additional sets, their layers, and the list of font files to activate. Use a staging directory alongside the [console installation](install.md).

```
$ make install-fonts DESTDIR=DIR PREFIX=/usr
```

The list goes in `/usr/share/vtium/batch.d/vtium-fonts.conf` under the staging directory. You still need the font files on the target machine.

vtium skips a missing font and tries the next one in the set. Run this command to check which fonts you need.

```
$ vtium config fonts
```

The output lists the sets, any missing fonts, and links to their download pages where available. To check a specific file, give its path to `vtium config check`.

```
$ vtium config check /etc/vtium/fonts/scripts/noto-arabic.vtfrit
```

A good font set prints `ok` and the file's name.

## Use a font set

Under **Looks**, highlight a font set and press `s` until you reach the writing systems test card. Move between sets to compare the same text. A script sample in **Fonts** checks one family. This card shows how the full set works together.

To use a set wherever a look inherits the default font, put the following line at the top of `/etc/vtium/vtium.conf`, before the first section.

```
font-name=noto-arabic
```

To give one terminal its own font set, choose **Looks** in `vtium config tui`. Open a look and set **Font set** to `noto-arabic`. In **Flow**, assign that look to the terminal and press Ctrl+S to review the changes. Press Ctrl+S again to save.

On the command line, you can create a look named `arabic` and assign it to an existing display group named `console`. Substitute your own display group name.

```
$ vtium config look add arabic --frit noto-arabic
$ vtium config display-group set console --look arabic
$ vtium config install
```

The first two commands edit your draft. The last installs the draft, including the following sections.

```
[look arabic]
font-name = noto-arabic

[display-group console]
look = arabic
```

If you edit the file by hand, run `vtium check-config` and [reload the configuration](configure.md#the-file). See [Change vtium's configuration](change-the-configuration.md) for more examples.

## Change the line spacing

The `font-line-spacing` key overrides the spacing in the set. You can add up to 100 percent of the text height. For example, to increase the spacing in the `arabic` look from 30 to 40 percent, run these commands.

```
$ vtium config look set arabic --line-spacing 40
$ vtium config install
```

Try a paragraph with marks on consecutive lines. Increase the spacing just enough to separate them, since each increase leaves room for fewer rows.
