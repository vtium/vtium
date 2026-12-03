# 320x240

minspec's display floor, a 320×240 SPI panel: 320×240, 24-bit color, drawn in `vtium-builtin` at 8×8, 40×30 cells, the card on 5 screens and vtium's message bars on two more, shown together in the collage.

![320x240](collage.png)

| Display | Class | Cell | Grid | Font | Screens |
|---|---|---|---|---|---|
| 320×240, 24-bit color | small color LCD | 8×8 | 40×30 | `vtium-builtin`, built in | [screen-1.png](screen-1.png), [screen-2.png](screen-2.png), [screen-3.png](screen-3.png), [screen-4.png](screen-4.png), [screen-5.png](screen-5.png), [screen-6.png](screen-6.png), [screen-7.png](screen-7.png) |

## Why this font

With no font installed, vtium draws its built-in font, the only font compiled into it. In character cells under 16 pixels high it draws the font's 8×8 strike, cut from Unscii-8. See [ADR-1204](https://github.com/vtium/vtium/blob/main/docs/architecture/font/ADR-1204-vtium-draws-its-own-messages-in-one-small-built-in-font-and-ships-a-catalog-of-font-sets-built-from-layers-with-terminus-working-out-of-the-box.md). With `font-size=0`, vtium takes the font's own smallest height where 16-pixel cells would leave fewer than 80×25 of them. See [the issue that sets the size `font-size=0` picks](https://github.com/vtium/vtium/issues/118). So vtium draws this display in 8×8 cells with no font keys at all. That is the most text the display holds at a size a person can still read. It costs no disk, because the built-in font is part of the vtium binary. The built-in font holds printable ASCII, Latin-1, box drawing, blocks and IBM code page 437, and nothing else, so every other character, CJK, Hangul, emoji and the private-use symbols among them, draws as a hollow box as wide as its cells.

## Configuration

[vtium.conf](vtium.conf):

```ini
# vtium's defaults: font-size=0 picks 8 pixels here, which
# draws the built-in font's 8x8 strike.
font-size=0
```

The console chooses this font by itself. The screens here draw vtium-font's built-in font directly.
