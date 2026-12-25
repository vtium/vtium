# 1366x768

A common laptop panel: 1366×768, 24-bit color, drawn in `cullet-mono` at 8×19, 170×40 cells, the card on 15 screens and vtium's message bars on one more, shown together in the collage.

![1366x768](collage.png)

| Display | Class | Cell | Grid | Font | Screens |
|---|---|---|---|---|---|
| 1366×768, 24-bit color | order unknown | 8×19 | 170×40 | `cullet-mono`, a text font of the built-in look `default` [`cullet-mono.vtfrit`](https://github.com/vtium/vtium/blob/main/crates/vtium-settings/templates/looks/cullet-mono.vtfrit), with the look's [layers](https://github.com/vtium/vtium/blob/main/crates/vtium-settings/templates/looks/default.stack), as a default install has it | [screen-1.png](screen-1.png), [screen-2.png](screen-2.png), [screen-3.png](screen-3.png), [screen-4.png](screen-4.png), [screen-5.png](screen-5.png), [screen-6.png](screen-6.png), [screen-7.png](screen-7.png), [screen-8.png](screen-8.png), [screen-9.png](screen-9.png), [screen-10.png](screen-10.png), [screen-11.png](screen-11.png), [screen-12.png](screen-12.png), [screen-13.png](screen-13.png), [screen-14.png](screen-14.png), [screen-15.png](screen-15.png), [screen-16.png](screen-16.png) |

## Why this font

This is what vtium draws here on a default install, with nothing configured. vtium's package installs Cullet Mono, Terminus and GNU Unifont. With no font or look named, vtium draws its built-in look `default`, whose first font is Cullet Mono. With `font-size=0`, vtium asks for 19 pixels here. See [the issue that sets the size `font-size=0` picks](https://github.com/vtium/vtium/issues/118). Cullet Mono, vtium's outline version of Terminus with Nerd Fonts' icons, draws at that height in 8×19 cells. That meets the 8×16 cell the look asks of it, so Cullet Mono draws the text. See [the issue about the built-in looks](https://github.com/vtium/vtium/issues/485). The look also names Symbols Nerd Font Mono and Noto Color Emoji, which a default install lacks, so they draw nothing here. GNU Unifont, the look's last layer, fits this cell. It draws in 1 bit each character Cullet Mono lacks: CJK, Hangul, emoji and most scripts among them. The outline profiles draw emoji in color from the font set jetbrains-mono.

## Configuration

[vtium.conf](vtium.conf):

```ini
# vtium's defaults, with no font named: font-size=0 asks 19 pixels
# here, and the look default draws Cullet Mono in 8x19 cells.
font-size=0
```

With no font named, the console draws its built-in look `default`, which is compiled into vtium and reads no font set file. The specimens choose the look's font with the console's own code, and the screens here draw the glyphs that the font helper, vtium-font-helper, generates in the profile's character cell. It generates them from the fonts every vtium build installs, Cullet Mono, Terminus and GNU Unifont, and leaves out the layers whose fonts a default install lacks. `make specimens-fonts` keeps those fonts in its cache, each pinned by its SHA-256. It copies Cullet Mono from `make cullet-mono` and Terminus from `make font-files`. `tools/specimens/README.md` describes how. Where those fonts are missing, the check skips this profile while it is unapproved, and fails it once it is accepted.
