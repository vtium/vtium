# 640x480

VGA, the smallest display with 80 columns of 16-pixel text: 640×480, 24-bit color, drawn in `cullet-mono` at 7×16, 91×30 cells, the card on 3 screens and vtium's message bars on one more, shown together in the collage.

![640x480](collage.png)

| Display | Class | Cell | Grid | Font | Screens |
|---|---|---|---|---|---|
| 640×480, 24-bit color | small color LCD | 7×16 | 91×30 | `cullet-mono`, the default font set [`console/cullet-mono.vtfrit`](https://github.com/vtium/vtium/blob/main/crates/vtium-config/frits/console/cullet-mono.vtfrit), as a default install has it | [screen-1.png](screen-1.png), [screen-2.png](screen-2.png), [screen-3.png](screen-3.png), [screen-4.png](screen-4.png) |

## Why this font

This is what vtium draws here on a default install, with nothing configured. vtium's package installs Cullet Mono, Terminus and GNU Unifont, and with no font named vtium draws the font set cullet-mono. 16-pixel cells leave at least 80×25 of them here, so `font-size=0` keeps its 16 pixels. See [the issue that sets the size `font-size=0` picks](https://github.com/vtium/vtium/issues/118). Cullet Mono is vtium's outline version of Terminus, with Nerd Fonts' icons. At 16 pixels it gives a cell 7 pixels wide. The font set also names Symbols Nerd Font Mono and Noto Color Emoji, which a default install lacks, so they draw nothing here. GNU Unifont, the set's last layer, draws in 8×16 and 16×16, too wide for this 7-pixel cell, so it draws nothing here either. Every character Cullet Mono lacks draws in vtium's built-in font. CJK, Hangul and emoji, which the built-in font lacks too, draw as hollow boxes as wide as their cells. The profile `1366x768` shows Unifont drawing them in a cell it fits.

## Configuration

[vtium.conf](vtium.conf):

```ini
# vtium's defaults, with no font named: vtium draws the default
# font set cullet-mono, and font-size=0 picks 16 pixels here.
font-size=0
```

With no font named, the console loads the font set cullet-mono from vtium's catalog. The screens here draw the glyphs that the font helper, vtium-config, generates in the profile's character cell. It generates them from the font set and from the fonts every vtium build installs, Cullet Mono and GNU Unifont, and leaves out the layers whose fonts a default install lacks. `make specimens-fonts` keeps those fonts in its cache, each pinned by its SHA-256, and copies Cullet Mono from `make cullet-mono`. `tools/specimens/README.md` describes how. Where those fonts are missing, the check skips this profile while it is provisional, and fails it once it is accepted.
