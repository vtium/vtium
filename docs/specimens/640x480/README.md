# 640x480

VGA, the smallest display with 80 columns of 16-pixel text: 640×480, 24-bit color, drawn in `terminus` at 8×16, 80×30 cells, the card on 18 screens and vtium's message bars on one more, shown together in the collage.

![640x480](collage.png)

| Display | Class | Cell | Grid | Font | Screens |
|---|---|---|---|---|---|
| 640×480, 24-bit color | small color LCD | 8×16 | 80×30 | `terminus`, a text font of the built-in look `default` [`terminus.vtfrit`](https://github.com/vtium/vtium/blob/main/crates/vtium-settings/templates/looks/terminus.vtfrit), with the look's [layers](https://github.com/vtium/vtium/blob/main/crates/vtium-settings/templates/looks/default.stack), as a default install has it | [screen-1.png](screen-1.png), [screen-2.png](screen-2.png), [screen-3.png](screen-3.png), [screen-4.png](screen-4.png), [screen-5.png](screen-5.png), [screen-6.png](screen-6.png), [screen-7.png](screen-7.png), [screen-8.png](screen-8.png), [screen-9.png](screen-9.png), [screen-10.png](screen-10.png), [screen-11.png](screen-11.png), [screen-12.png](screen-12.png), [screen-13.png](screen-13.png), [screen-14.png](screen-14.png), [screen-15.png](screen-15.png), [screen-16.png](screen-16.png), [screen-17.png](screen-17.png), [screen-18.png](screen-18.png), [screen-19.png](screen-19.png) |

## Why this font

This is what vtium draws here on a default install, with nothing configured. vtium's package installs Cullet Mono, Terminus and GNU Unifont. With no font or look named, vtium draws its built-in look `default`, whose fonts are Cullet Mono, then Terminus, then its built-in font. 16-pixel cells leave at least 80×25 of them here, so `font-size=0` keeps its 16 pixels. See [the issue that sets the size `font-size=0` picks](https://github.com/vtium/vtium/issues/118). Cullet Mono, vtium's outline version of Terminus, needs a cell of at least 8×16, so that Unifont's glyphs fit beside its own. At 16 pixels its cell is 7×16, so vtium draws the next font, bitmap Terminus, in 8×16 cells. Cullet Mono draws in 8×18 cells from 18 pixels. See [the issue about the built-in looks](https://github.com/vtium/vtium/issues/485). Behind Terminus, Cullet Mono's faces still draw the Nerd Fonts icons, in 1 bit. GNU Unifont, the look's last layer, draws CJK, Hangul and the other characters Terminus lacks. The look also names Symbols Nerd Font Mono and Noto Color Emoji, which a default install lacks, so they draw nothing here. Emoji draw in 1 bit from Unifont where it holds them. Every character that none of the look's fonts holds draws in vtium's built-in font.

## Configuration

[vtium.conf](vtium.conf):

```ini
# vtium's defaults, with no font named: font-size=0 picks 16 pixels
# here. Cullet Mono's 7x16 cell is under the 8x16 the look default
# asks of it, so vtium draws Terminus in 8x16 cells.
font-size=0
```

With no font named, the console draws its built-in look `default`, which is compiled into vtium and reads no font set file. The specimens choose the look's font with the console's own code, and the screens here draw the glyphs that the font helper, vtium-font-helper, generates in the profile's character cell. It generates them from the fonts every vtium build installs, Cullet Mono, Terminus and GNU Unifont, and leaves out the layers whose fonts a default install lacks. `make specimens-fonts` keeps those fonts in its cache, each pinned by its SHA-256. It copies Cullet Mono from `make cullet-mono` and Terminus from `make font-files`. `tools/specimens/README.md` describes how. Where those fonts are missing, the check skips this profile while it is unapproved, and fails it once it is accepted.
