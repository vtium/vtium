# Looks and effects

Suppose you want larger text on an external monitor but like the way your laptop screen looks. Give each screen its own display group in **Flow**, then assign a different look to each group. You can also reuse the same look across several groups.

## What a look holds

A look combines a font set, size, color scheme, pointer theme, and effects. A font set can use one font for regular text, another for symbols, and a third for emoji. You can change the size in one look without changing the font set that other looks share.

Run `vtium config tui` and open **Looks**. Select a look to preview it, or press Enter to edit it. On a vtium console, press `u` on a look to try it. Press `k` in the banner to keep it for this session. If the result is hard to read, wait for the countdown to end and the old look returns. Save the draft with Ctrl+S to make the change permanent. A new font from your home folder needs to be installed when you save before you can try it.

### Choosing fonts by role

You can mix bitmap and outline fonts in one set. In **Looks**, select a font set and press `s` to cycle through **Shell**, **Styles**, **Symbols**, and **Scripts**. Check the characters you use most before editing the set.

- **Regular** is the main text font in any writing system. The editor fills in active styles from the same family. You can change bold, italic, and bold italic separately. **Synthetic** means vtium thickens or slants the regular glyph.
- **Scripts** adds fonts for other writing systems. For example, you can choose Arabic for your regular text and add a font for Han characters.
- **Symbols and icons** can supply prompt separators. **Emoji** can use a color font. **Fallback** is the last font in the set.

In a font picker, Ctrl+A includes hidden families. Press it again to exclude them. Hiding a family in **Fonts** never removes it from an existing set.

For character groups such as box drawing, **Auto** uses vtium's own shapes when the font lacks a character. **None** displays the missing-character marker for the whole group. An inherited setting follows the font set. The default uses vtium's own shapes. A setting in `vtium.conf` takes precedence.

### How the settings fit together

In `vtium.conf`, each `[display-group NAME]` section selects a look with `look = NAME`. Groups without that setting use `default`. A `[look NAME]` section overrides individual settings from the top of the file. For example, you can set `palette` once for all displays and override it for the external monitor.

| To change | Set these keys in the look |
|---|---|
| Font set and size | `font-name`, `font-size`, or an explicit `cell` size |
| Text rendering | `font-hinting`, `font-line-spacing`, `font-ligatures` |
| Colors and effects | `palette`, `vtlook` |
| Display properties | `display-depth`, `display-dpi` |
| Mouse pointer | `pointer-theme` |

A display group can override the look's `display-dpi`. Use that override when two monitors share a look but have different pixel densities. Within a look, `font-size` takes precedence over `cell`.

See [The sections of vtium.conf](../head-file.md#reading-the-sections) for all the settings, including the login image. The fonts, color scheme, and files used by effects must be [active resources](resources.md).

## Two ways to change the colors

A **color scheme** assigns colors to the terminal's palette. For example, two schemes can give color 1 different shades of red. A program can change its console's palette with an escape sequence such as OSC 4. Resetting the palette restores the scheme's colors.

In **Looks**, you can create a color scheme or copy an existing one. Save installs your schemes in `/etc/vtium/palettes`. See [Color schemes](../palettes.md) for the file format.

An **effect** changes the whole image after vtium renders it, including the pointer, borders, and notices. For example, an amber tint turns even full-color images into shades of amber. Changing the palette in a program leaves the tint in place.

## A vtlook is a chain of filters

A `.vtlook` file lists the filters for an effect. vtium applies them in order. Six filters adjust the color of each pixel independently.

- `gamma` lightens or darkens the middle tones.
- `contrast` spreads the tones apart or pulls them together, and shifts their brightness.
- `tint` turns the screen toward one color, like a single-color phosphor. Its `floor` lifts the dark colors above black, so dark blue text stays visible under amber.
- `color-blind` shows the screen as a viewer with a color vision deficiency sees it, or corrects the colors for that viewer.
- `cube` maps each color through a color map, a `.cube` file that a color grading or calibration tool saves.
- `levels` maps black and white to colors of its own, so it can warm the screen for night work or dim it.

An optional `[requires]` section can restrict an effect to displays with particular capabilities, such as 24-bit color. Other displays in the same group can still show the unfiltered image.

Spatial filters also sample nearby pixels. The GPU supports all seven supplied shaders, including curvature and glow. The CPU supports scanlines and the phosphor mask. Two filters animate the image. `roll` moves a bar down the screen, and `afterglow` lets bright pixels fade gradually. See [Animated vtlooks](../looks.md#animated-vtlooks).

The `crt` preset combines several filters. A single filter section called `crt` has no shader, so vtium skips that section. See [Spatial filters](../looks.md#spatial-filters) and [Vtlook files](../looks.md) for the supported filters and their parameters.

## The presets and No filter

Open **Effects** to preview a preset without changing your console. Select a shader to see its parameters, license, and help. The preview uses your GPU or Mesa's software renderer when available. Otherwise, it uses the console's CPU renderer and lists any filters it skipped.

| Preset | What changes |
|---|---|
| `amber`, `green`, `white` | A monochrome tint like a phosphor monitor |
| `protanopia`, `deuteranopia`, `tritanopia` | Color correction for different forms of color blindness |
| `night`, `dim`, `high-contrast` | Warmer colors, lower brightness, or stronger contrast |
| `crt` | Scanlines, curvature, glow, and a phosphor mask |
| `crt-afterglow` | The CRT effect with a fading trail on the GPU |
| `sharpen` | Crisper edges on the GPU |

vtium installs these presets in `/usr/share/vtium/looks`. Put your own files in `/etc/vtium/looks`. A local file overrides a preset with the same name.

**No filter** is the built-in `default` effect. vtium uses it when no effect is selected or when an effect fails, for example because a color map is inactive. Check the log for the reason. A file cannot override `default`.

## How vtium draws a frame through a vtlook

vtium combines the color filters into a lookup table with 33 steps each for red, green, and blue. Each entry records the result of applying all the color filters to that color. For colors between entries, vtium blends the eight nearest values. Every display in the group shares the table.

After rotating the frame to match the display, the CPU looks up each color as it writes pixels to the display buffer. It reuses the last result for consecutive pixels of the same color. The GPU reads the same table as a 3D texture.

Run `vtium --version` and check for `filters` on the `features` line. The `vtium` and `vtium-git` packages include filters. The minspec build accepts the `vtlook` key but always uses **No filter**. See [An effect that does not apply](../troubleshooting.md#an-effect-that-does-not-apply).

## When a change takes effect

Saving on a vtium console asks running VTs to reload. If you save over SSH or in a desktop terminal, changes wait for the next login on each VT. The new color scheme, effects, and [active resources](resources.md#when-a-change-takes-effect) take effect on reload without ending your session. See [When settings take effect](../configure.md#the-file).
