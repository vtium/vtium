# 1366x768

A common laptop panel: 1366×768, 24-bit color, drawn in `cullet-mono` at 8×19, 170×40 cells, the card on 2 screens and vtium's message bars on one more, shown together in the collage.

![1366x768](collage.png)

| Display | Class | Cell | Grid | Font | Screens |
|---|---|---|---|---|---|
| 1366×768, 24-bit color | order unknown | 8×19 | 170×40 | `cullet-mono`, the default font set [`console/cullet-mono.vtfrit`](https://github.com/vtium/vtium/blob/main/crates/vtium-config/frits/console/cullet-mono.vtfrit), as a default install has it | [screen-1.png](screen-1.png), [screen-2.png](screen-2.png), [screen-3.png](screen-3.png) |

## Why this font

This is what vtium draws here on a default install, with nothing configured. vtium's package installs Cullet Mono, Terminus and GNU Unifont, and with no font named vtium draws the font set cullet-mono. With `font-size=0`, vtium asks for 19 pixels here. See [the issue that sets the size `font-size=0` picks](https://github.com/vtium/vtium/issues/118). Cullet Mono, vtium's outline version of Terminus with Nerd Fonts' icons, draws at that height in 8×19 cells. The font set also names Symbols Nerd Font Mono and Noto Color Emoji, which a default install lacks, so they draw nothing here. GNU Unifont, the set's last layer, fits this cell. It draws in 1 bit each character Cullet Mono lacks: CJK, Hangul, emoji and most scripts among them. The outline profiles draw emoji in color from the font set jetbrains-mono.

## Configuration

[vtium.conf](vtium.conf):

```ini
# vtium's defaults, with no font named: vtium draws the default
# font set cullet-mono, and font-size=0 asks 19 pixels here, which
# Cullet Mono draws in 8x19 cells.
font-size=0
```

With no font named, the console loads the font set cullet-mono from vtium's catalog. The screens here draw the glyphs that the font helper, vtium-config, generates in the profile's character cell. It generates them from the font set and from the fonts every vtium build installs, Cullet Mono and GNU Unifont, and leaves out the layers whose fonts a default install lacks. `make specimens-fonts` keeps those fonts in its cache, each pinned by its SHA-256, and copies Cullet Mono from `make cullet-mono`. `tools/specimens/README.md` describes how. Where those fonts are missing, the check skips this profile while it is provisional, and fails it once it is accepted.
