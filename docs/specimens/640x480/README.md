# 640x480

VGA, the smallest display with 80 columns of 16-pixel text: 640×480, 24-bit color, drawn in `vtium-builtin` at 8×16, 80×30 cells, the card on 3 screens and vtium's message bars on one more, shown together in the collage.

![640x480](collage.png)

| Display | Class | Cell | Grid | Font | Screens |
|---|---|---|---|---|---|
| 640×480, 24-bit color | small color LCD | 8×16 | 80×30 | `vtium-builtin`, built in | [screen-1.png](screen-1.png), [screen-2.png](screen-2.png), [screen-3.png](screen-3.png), [screen-4.png](screen-4.png) |

## Why this font

16-pixel cells leave at least 80×25 cells here, so `font-size=0` keeps its 16 pixels. See [the issue that sets the size `font-size=0` picks](https://github.com/vtium/vtium/issues/118). With no font installed, vtium draws its built-in font, the only font compiled into it. From 16 pixels it draws the font's 8×16 strike, cut from Terminus. See [ADR-1204](https://github.com/vtium/vtium/blob/main/docs/architecture/font/ADR-1204-vtium-draws-its-own-messages-in-one-small-built-in-font-and-ships-a-catalog-of-font-sets-built-from-layers-with-terminus-working-out-of-the-box.md). It costs no disk, because the built-in font is part of the vtium binary. The built-in font holds printable ASCII, Latin-1, box drawing, blocks and IBM code page 437, and nothing else, so every other character, CJK, Hangul, emoji and Nerd Font symbols among them, draws as a hollow box as wide as its cells. The outline profiles draw them from the font set jetbrains-mono.

## Configuration

[vtium.conf](vtium.conf):

```ini
# vtium's defaults: font-size=0 picks 16 pixels here, which draws
# the built-in font's 8x16 strike.
font-size=0
```

The console chooses this font by itself. The screens here draw vtium-font's built-in font directly.
